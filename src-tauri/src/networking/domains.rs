//! Custom domains. EmberHost works out which DNS records a name needs and
//! checks them the way a Minecraft client does. It never changes DNS itself.

use super::{split_address, tunnel};
use crate::{core::Core, error::{AppError, Result}, servers::registry};
use hickory_resolver::{proto::rr::RData, ResolveError, TokioResolver};
use serde::{Deserialize, Serialize};
use std::{net::{IpAddr, Ipv4Addr}, time::Duration};

const DEFAULT_PORT: u16 = 25565;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Check {
    pub ok: bool,
    pub message: String,
    /// What the records had to lead to when this was checked.
    pub target: String,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Domain {
    name: String,
    check: Option<Check>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Record {
    pub kind: &'static str,
    pub name: String,
    pub value: String,
    /// Priority, weight and port, which only SRV records have.
    pub srv: Option<(u16, u16, u16)>,
}

#[derive(Debug, Serialize)]
pub struct DomainView {
    pub name: String,
    pub records: Vec<Record>,
    pub check: Option<Check>,
}

fn key(id: &str) -> String {
    format!("domains:{id}")
}

fn load(core: &Core, id: &str) -> Result<Vec<Domain>> {
    Ok(core.db.get_setting(&key(id))?.unwrap_or_default())
}

/// Lowercase ASCII form of a domain, accepting a pasted link and accents.
pub fn normalise(input: &str) -> Result<String> {
    let bad = || AppError::invalid("Enter a domain you own, such as play.example.com.");
    let s = input.trim();
    let s = s.split_once("://").map_or(s, |(_, r)| r).trim_end_matches(['/', '.']);
    if s.is_empty() || s.contains(['/', ':', '@', '?', '#', ' ', '\\', '%']) {
        return Err(bad());
    }
    let url = reqwest::Url::parse(&format!("http://{s}/")).map_err(|_| bad())?;
    let name = url.host_str().ok_or_else(bad)?.to_string();
    let label = |l: &str| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if name.len() > 230 || !name.contains('.') || name.parse::<IpAddr>().is_ok() || !name.split('.').all(label) {
        return Err(bad());
    }
    Ok(name)
}

/// Where friends reach this server today: the saved address, or an open tunnel.
pub fn target(core: &Core, id: &str) -> Result<Option<(String, u16)>> {
    let saved: Option<String> = core.db.get_setting(&format!("public:{id}"))?;
    let address = saved.or_else(|| tunnel::get(core, id).filter(|t| t.state == "open").and_then(|t| t.address));
    Ok(address.and_then(|a| split_address(&a).ok()).map(|(h, p)| (h.to_lowercase(), p)))
}

fn show((host, port): &(String, u16)) -> String {
    super::with_port(host, *port)
}

/// An IP address needs an A record, plus SRV when the port is not the usual
/// one. A tunnel's own name needs only SRV, which also works on a bare domain.
pub fn records(domain: &str, target: &(String, u16)) -> Vec<Record> {
    let (host, port) = target;
    if host == domain {
        return vec![];
    }
    let srv = |to: &str| Record { kind: "SRV", name: format!("_minecraft._tcp.{domain}"), value: to.into(), srv: Some((0, 5, *port)) };
    if host.parse::<Ipv4Addr>().is_err() {
        return vec![srv(host)];
    }
    let mut r = vec![Record { kind: "A", name: domain.into(), value: host.clone(), srv: None }];
    if *port != DEFAULT_PORT {
        r.push(srv(domain));
    }
    r
}

pub fn list(core: &Core, id: &str) -> Result<Vec<DomainView>> {
    let target = target(core, id)?;
    let now = target.as_ref().map(show);
    Ok(load(core, id)?
        .into_iter()
        .map(|d| DomainView {
            records: target.as_ref().map(|t| records(&d.name, t)).unwrap_or_default(),
            // A check of an address that has since changed proves nothing.
            check: d.check.filter(|c| Some(&c.target) == now.as_ref()),
            name: d.name,
        })
        .collect())
}

pub fn add(core: &Core, id: &str, input: &str) -> Result<()> {
    let name = normalise(input)?;
    registry::get(core, id)?;
    for s in registry::all(core)? {
        if load(core, &s.id)?.iter().any(|d| d.name == name) {
            return Err(AppError::invalid(if s.id == id { "This domain is already on the list.".into() } else { format!("{name} already belongs to {}. Use another name, such as a subdomain.", s.name) }));
        }
    }
    let mut all = load(core, id)?;
    if all.len() >= 20 {
        return Err(AppError::invalid("A server can have up to 20 domains."));
    }
    all.push(Domain { name, check: None });
    core.db.set_setting(&key(id), &all)
}

pub fn remove(core: &Core, id: &str, name: &str) -> Result<()> {
    let mut all = load(core, id)?;
    all.retain(|d| d.name != name);
    core.db.set_setting(&key(id), &all)
}

fn tidy(n: &str) -> String {
    n.trim_end_matches('.').to_lowercase()
}

fn unless_missing<T>(r: std::result::Result<T, ResolveError>) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.is_no_records_found() || e.is_nx_domain() => Ok(None),
        Err(e) => {
            log::warn!("DNS lookup failed: {e}");
            Err(AppError::new("dns", "The DNS server did not answer. Check your internet connection and try again."))
        }
    }
}

async fn ips(r: &TokioResolver, host: &str) -> Result<Vec<IpAddr>> {
    if let Ok(ip) = host.parse() {
        return Ok(vec![ip]);
    }
    // The final dot stops the system's own search suffix from being tried.
    Ok(unless_missing(r.lookup_ip(format!("{host}.")).await)?.map(|l| l.iter().collect()).unwrap_or_default())
}

/// Follow the domain like the game does: SRV first, then the name itself.
async fn follow(r: &TokioResolver, domain: &str, want: &(String, u16)) -> Result<(bool, String)> {
    let srv = unless_missing(r.srv_lookup(format!("_minecraft._tcp.{domain}.")).await)?.and_then(|l| {
        l.as_lookup().record_iter().find_map(|r| match r.data() {
            RData::SRV(s) => Some((tidy(&s.target().to_ascii()), s.port())),
            _ => None,
        })
    });
    let has_srv = srv.is_some();
    let end = srv.unwrap_or_else(|| (domain.to_string(), DEFAULT_PORT));
    let found = ips(r, &end.0).await?;
    if found.is_empty() && !(has_srv && end.0 == want.0) {
        return Ok((false, if has_srv { format!("The SRV record leads to {}, but that name has no address yet.", end.0) } else { "No records found yet. New ones can take up to an hour to appear.".into() }));
    }
    let same_host = end.0 == want.0 || ips(r, &want.0).await?.iter().any(|i| found.contains(i));
    if same_host && end.1 == want.1 {
        return Ok((true, format!("Leads to {}.", show(want))));
    }
    let at = if end.0 == domain { found.first().map(|i| i.to_string()).unwrap_or(end.0) } else { end.0 };
    Ok((
        false,
        if same_host && !has_srv {
            format!("The address is right, but players land on port {DEFAULT_PORT}. Add the SRV record for port {}.", want.1)
        } else {
            format!("Leads to {}, but should lead to {}.", show(&(at, end.1)), show(want))
        },
    ))
}

pub async fn check(core: &Core, id: &str, name: &str) -> Result<Check> {
    let want = target(core, id)?.ok_or_else(|| AppError::invalid("Set the server's public address first."))?;
    if !load(core, id)?.iter().any(|d| d.name == name) {
        return Err(AppError::not_found("This domain"));
    }
    if want.0 == name {
        return Err(AppError::invalid("The public address is this same domain. Set it to your public IP or tunnel address instead."));
    }
    // A new resolver each time, so an earlier "not found" is not remembered.
    let mut b = TokioResolver::builder_tokio().map_err(|e| AppError::new("dns", format!("This computer's DNS settings could not be read: {e}")))?;
    b.options_mut().timeout = Duration::from_secs(4);
    let (ok, message) = follow(&b.build(), name, &want).await?;
    let c = Check { ok, message, target: show(&want), checked_at: chrono::Utc::now().to_rfc3339() };
    // Read again: the list may have changed while DNS was answering.
    let mut all = load(core, id)?;
    if let Some(d) = all.iter_mut().find(|d| d.name == name) {
        d.check = Some(c.clone());
        core.db.set_setting(&key(id), &all)?;
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_resolver::{
        config::{NameServerConfig, ResolverConfig},
        name_server::TokioConnectionProvider,
        proto::{op::{Message, MessageType, ResponseCode}, rr::{rdata::{A, SRV}, Name, Record as Rr, RecordType}, xfer::Protocol},
    };

    #[test]
    fn names() {
        assert_eq!(normalise(" https://Play.Example.com/ ").unwrap(), "play.example.com");
        assert_eq!(normalise("münchen.de").unwrap(), "xn--mnchen-3ya.de");
        for bad in ["", "localhost", "1.2.3.4", "a..b", "a b.com", "x.com:25565", "x.com/y", "-a.com", "a_b.com", "u@x.com"] {
            assert!(normalise(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn needed_records() {
        let kinds = |h: &str, p| records("play.x.com", &(h.to_string(), p)).into_iter().map(|r| (r.kind, r.value)).collect::<Vec<_>>();
        assert_eq!(kinds("203.0.113.5", 25565), [("A", "203.0.113.5".into())]);
        assert_eq!(kinds("203.0.113.5", 25570), [("A", "203.0.113.5".into()), ("SRV", "play.x.com".into())]);
        assert_eq!(kinds("4.tcp.ngrok.io", 17000), [("SRV", "4.tcp.ngrok.io".to_string())]);
        assert!(kinds("play.x.com", 25565).is_empty());
    }

    /// A tiny DNS server on this machine with a fixed set of names.
    async fn dns() -> TokioResolver {
        let sock = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = sock.local_addr().unwrap();
        tokio::spawn(async move {
            let mut buf = [0; 1024];
            while let Ok((n, from)) = sock.recv_from(&mut buf).await {
                let q = Message::from_vec(&buf[..n]).unwrap();
                let ask = q.queries()[0].clone();
                let name = tidy(&ask.name().to_ascii());
                let a = |ip: [u8; 4]| RData::A(A(ip.into()));
                let srv = |port, to: &str| RData::SRV(SRV::new(0, 5, port, Name::from_ascii(to).unwrap()));
                let data = match (ask.query_type(), name.as_str()) {
                    (RecordType::A, "ip.test" | "both.test" | "tunnel.test") => Some(a([203, 0, 113, 5])),
                    (RecordType::A, "other.test") => Some(a([198, 51, 100, 1])),
                    (RecordType::SRV, "_minecraft._tcp.both.test") => Some(srv(25570, "both.test.")),
                    (RecordType::SRV, "_minecraft._tcp.srv.test") => Some(srv(17000, "Tunnel.test.")),
                    (RecordType::SRV, "_minecraft._tcp.dangling.test") => Some(srv(17000, "nowhere.test.")),
                    _ => None,
                };
                let mut m = Message::new();
                m.set_id(q.id()).set_message_type(MessageType::Response).set_recursion_available(true).add_query(ask.clone());
                match data {
                    Some(d) => {
                        m.add_answer(Rr::from_rdata(ask.name().clone(), 60, d));
                    }
                    None => {
                        m.set_response_code(ResponseCode::NXDomain);
                    }
                }
                let _ = sock.send_to(&m.to_vec().unwrap(), from).await;
            }
        });
        let mut c = ResolverConfig::new();
        c.add_name_server(NameServerConfig::new(addr, Protocol::Udp));
        TokioResolver::builder_with_config(c, TokioConnectionProvider::default()).build()
    }

    #[tokio::test]
    async fn follows_records_like_the_game() {
        let r = dns().await;
        let go = |d: &'static str, h: &'static str, p: u16| {
            let r = r.clone();
            async move { follow(&r, d, &(h.to_string(), p)).await.unwrap() }
        };
        assert!(go("ip.test", "203.0.113.5", 25565).await.0);
        assert!(go("both.test", "203.0.113.5", 25570).await.0);
        assert!(go("srv.test", "tunnel.test", 17000).await.0);
        let (ok, m) = go("ip.test", "203.0.113.5", 25570).await;
        assert!(!ok && m.contains("Add the SRV record"), "{m}");
        let (ok, m) = go("other.test", "203.0.113.5", 25565).await;
        assert!(!ok && m.contains("198.51.100.1"), "{m}");
        let (ok, m) = go("missing.test", "203.0.113.5", 25565).await;
        assert!(!ok && m.contains("No records"), "{m}");
        let (ok, m) = go("dangling.test", "203.0.113.5", 17000).await;
        assert!(!ok && m.contains("no address yet"), "{m}");
        assert!(!go("srv.test", "tunnel.test", 17001).await.0);
    }
}
