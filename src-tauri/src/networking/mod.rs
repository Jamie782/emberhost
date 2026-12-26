//! Addresses, reachability checks and optional tunnels.

pub mod domains;
pub mod tunnel;

use crate::{core::Core, downloads, error::{AppError, Result}, servers::{properties, registry}};
use serde::Serialize;
use serde_json::Value;
use std::{net::{IpAddr, UdpSocket}, time::{Duration, Instant}};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpStream};

#[derive(Serialize)]
pub struct NetworkInfo {
    pub port: u16,
    pub local: String,
    pub lan: Option<String>,
    pub bound_ip: Option<String>,
    pub online_mode: bool,
    pub whitelist: bool,
    pub bedrock_port: Option<u16>,
    pub geyser: bool,
    pub floodgate: bool,
    pub public_address: Option<String>,
    /// What custom domains have to lead to: the public address or an open tunnel.
    pub domain_target: Option<String>,
    pub domains: Vec<domains::DomainView>,
}

#[derive(Serialize)]
pub struct Ping {
    pub ok: bool,
    pub latency_ms: Option<u64>,
    pub version: Option<String>,
    pub players: Option<u64>,
    pub error: Option<String>,
}

/// Address other devices on this network can use. No packet is sent:
/// connecting a UDP socket only asks the system which route it would take.
pub fn lan_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

pub fn with_port(host: &str, port: u16) -> String {
    if port == 25565 { host.to_string() } else { format!("{host}:{port}") }
}

fn has_plugin(dir: &std::path::Path, folder: &str, prefix: &str) -> bool {
    std::fs::read_dir(dir.join(folder)).into_iter().flatten().flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        n.starts_with(prefix) && n.ends_with(".jar")
    })
}

fn geyser_config(dir: &std::path::Path, folder: &str) -> Option<String> {
    let parent = if folder == "mods" { dir.join("config") } else { dir.join(folder) };
    std::fs::read_dir(parent).ok()?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Geyser")).find_map(|e| std::fs::read_to_string(e.path().join("config.yml")).ok())
}

fn bedrock_port(config: &str) -> Option<u16> {
    let mut inside = false;
    for l in config.lines() {
        if l.starts_with("bedrock:") {
            inside = true;
        } else if inside && !l.is_empty() && !l.starts_with([' ', '#']) {
            break;
        } else if inside {
            if let Some(v) = l.trim().strip_prefix("port:") {
                return v.trim().parse().ok();
            }
        }
    }
    None
}

pub fn info(core: &Core, id: &str) -> Result<NetworkInfo> {
    let cfg = registry::sync_port(core, &registry::get(core, id)?)?;
    let p = properties::read(&cfg.dir);
    let folder = cfg.software.content_dir().unwrap_or("plugins");
    let geyser = has_plugin(&cfg.dir, folder, "geyser");
    Ok(NetworkInfo {
        port: cfg.port,
        local: with_port("localhost", cfg.port),
        lan: lan_ip().map(|i| with_port(&i.to_string(), cfg.port)),
        bound_ip: p.get("server-ip").cloned().filter(|s| !s.is_empty()),
        online_mode: p.get("online-mode").is_none_or(|v| v != "false"),
        whitelist: p.get("white-list").is_some_and(|v| v == "true"),
        bedrock_port: geyser.then(|| geyser_config(&cfg.dir, folder).as_deref().and_then(bedrock_port)).flatten(),
        geyser,
        floodgate: has_plugin(&cfg.dir, folder, "floodgate"),
        public_address: core.db.get_setting(&format!("public:{id}"))?,
        domain_target: domains::target(core, id)?.map(|(h, p)| with_port(&h, p)),
        domains: domains::list(core, id)?,
    })
}

fn varint(mut v: u32, out: &mut Vec<u8>) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            return out.push(b);
        }
        out.push(b | 0x80);
    }
}

async fn read_varint(s: &mut TcpStream) -> std::io::Result<u32> {
    let mut v = 0u32;
    for i in 0..5 {
        let b = s.read_u8().await?;
        v |= ((b & 0x7f) as u32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(std::io::ErrorKind::InvalidData.into())
}

/// Minecraft's own status request: proves a real server is answering, which
/// an open port alone does not.
async fn status(host: &str, port: u16) -> std::io::Result<Value> {
    let mut s = TcpStream::connect((host, port)).await?;
    let mut hello = vec![0x00];
    varint(u32::MAX, &mut hello); // protocol -1: "just asking"
    varint(host.len() as u32, &mut hello);
    hello.extend(host.as_bytes());
    hello.extend(port.to_be_bytes());
    varint(1, &mut hello);
    let mut out = vec![];
    varint(hello.len() as u32, &mut out);
    out.extend(hello);
    out.extend([1, 0]);
    s.write_all(&out).await?;
    read_varint(&mut s).await?;
    read_varint(&mut s).await?;
    let n = read_varint(&mut s).await? as usize;
    if n > 1 << 20 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut buf = vec![0; n];
    s.read_exact(&mut buf).await?;
    serde_json::from_slice(&buf).map_err(|_| std::io::ErrorKind::InvalidData.into())
}

pub async fn ping(host: &str, port: u16) -> Ping {
    let t = Instant::now();
    let fail = |e: &str| Ping { ok: false, latency_ms: None, version: None, players: None, error: Some(e.into()) };
    let ask = async {
        match status(host, port).await {
            // A server that has only just started hangs up on the first request.
            Err(e) if e.kind() != std::io::ErrorKind::ConnectionRefused => {
                tokio::time::sleep(Duration::from_millis(1200)).await;
                status(host, port).await
            }
            r => r,
        }
    };
    match tokio::time::timeout(Duration::from_secs(6), ask).await {
        Ok(Ok(v)) => Ping {
            ok: true,
            latency_ms: Some(t.elapsed().as_millis() as u64),
            version: v.pointer("/version/name").and_then(Value::as_str).map(String::from),
            players: v.pointer("/players/online").and_then(Value::as_u64),
            error: None,
        },
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => fail("Nothing is listening on this address."),
        Ok(Err(_)) => fail("Something answered, but not a Minecraft server."),
        Err(_) => fail("No answer within 5 seconds."),
    }
}

pub fn split_address(a: &str) -> Result<(String, u16)> {
    let a = a.trim();
    let bad = || AppError::invalid("Enter an address such as play.example.com or 203.0.113.5:25565.");
    let (h, p) = match a.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| bad())?),
        None => (a, 25565),
    };
    if h.is_empty() || h.len() > 253 || !h.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) {
        return Err(bad());
    }
    Ok((h.to_string(), p))
}

#[derive(Serialize)]
pub struct PublicCheck {
    pub address: String,
    pub reachable: bool,
    pub checked_at: String,
}

async fn public_ip(core: &Core) -> Result<std::net::Ipv4Addr> {
    let t = downloads::text(core, "https://api.ipify.org").await?;
    t.trim().parse().map_err(|_| AppError::new("network", "Your public IP address could not be found."))
}

/// Look up this connection's public IP and save it as the public address.
/// Runs only on request, because it contacts an outside service.
pub async fn use_public_ip(core: &Core, id: &str) -> Result<String> {
    let cfg = registry::get(core, id)?;
    let a = with_port(&public_ip(core).await?.to_string(), cfg.port);
    set_public_address(core, id, &a)?;
    Ok(a)
}

/// Ask an outside service to connect, because a computer cannot reliably test
/// its own public address from behind its own router. Runs only on request.
pub async fn public_check(core: &Core, id: &str, address: Option<String>) -> Result<PublicCheck> {
    let cfg = registry::get(core, id)?;
    // Without a port the service follows SRV records, as the game does.
    let address = match address.filter(|a| !a.trim().is_empty()) {
        Some(a) => split_address(&a).map(|(h, p)| with_port(&h, p))?,
        None => format!("{}:{}", public_ip(core).await?, cfg.port),
    };
    let v: Value = downloads::json(core, &format!("https://api.mcsrvstat.us/3/{address}")).await?;
    Ok(PublicCheck {
        address,
        reachable: v["online"].as_bool().ok_or_else(|| AppError::new("network", "The checking service gave no clear answer."))?,
        checked_at: chrono::Utc::now().to_rfc3339(),
    })
}

pub fn set_public_address(core: &Core, id: &str, address: &str) -> Result<()> {
    let key = format!("public:{id}");
    if address.trim().is_empty() {
        core.db.with(|c| c.execute("DELETE FROM settings WHERE key=?1", [&key]))?;
        return Ok(());
    }
    split_address(address)?;
    core.db.set_setting(&key, &address.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(split_address("a.b.c:123").unwrap(), ("a.b.c".into(), 123));
        assert_eq!(split_address("a.b.c").unwrap().1, 25565);
        for bad in ["", "a b", "a:b", "http://x", "x/y"] {
            assert!(split_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn geyser_port() {
        assert_eq!(bedrock_port("# c\nbedrock:\n  # x\n  address: 0.0.0.0\n  port: 19133\njava:\n  port: 1\n"), Some(19133));
        assert_eq!(bedrock_port("java:\n  port: 1\n"), None);
    }

    #[tokio::test]
    async fn status_ping_reads_a_reply() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut b = [0; 64];
            let _ = s.read(&mut b).await;
            let body = br#"{"version":{"name":"1.21.4"},"players":{"online":3}}"#;
            let mut p = vec![0];
            varint(body.len() as u32, &mut p);
            p.extend(body);
            let mut o = vec![];
            varint(p.len() as u32, &mut o);
            o.extend(p);
            s.write_all(&o).await.unwrap();
        });
        let p = ping("127.0.0.1", port).await;
        assert!(p.ok);
        assert_eq!((p.version.as_deref(), p.players), (Some("1.21.4"), Some(3)));
    }
}
