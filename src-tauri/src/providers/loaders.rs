//! Mod loaders: Fabric and Quilt (metadata services), Forge and NeoForge
//! (Maven repositories with an installer).

use super::{cmp, Artifact, Build, Kind, Version};
use crate::{core::Core, downloads::{self, Checksum}, error::{AppError, Result}};
use serde::Deserialize;

pub const FABRIC: &str = "https://meta.fabricmc.net/v2/versions";
pub const QUILT: &str = "https://meta.quiltmc.org/v3/versions";

#[derive(Clone, Copy)]
pub struct Maven {
    base: &'static str,
    artifact: &'static str,
    neo: bool,
}
pub const FORGE: Maven = Maven { base: "https://maven.minecraftforge.net/net/minecraftforge/forge", artifact: "forge", neo: false };
pub const NEOFORGE: Maven = Maven { base: "https://maven.neoforged.net/releases/net/neoforged/neoforge", artifact: "neoforge", neo: true };

#[derive(Deserialize)]
struct Game {
    version: String,
    #[serde(default)]
    stable: bool,
}
#[derive(Deserialize)]
struct Loader {
    version: String,
    stable: Option<bool>,
}
#[derive(Deserialize)]
struct QuiltInstaller {
    url: String,
}

pub async fn meta_versions(core: &Core, base: &str) -> Result<Vec<Version>> {
    let g: Vec<Game> = downloads::json(core, &format!("{base}/game")).await?;
    Ok(g.into_iter().map(|g| Version { id: g.version, stable: g.stable, released: None }).collect())
}

pub async fn meta_builds(core: &Core, base: &str) -> Result<Vec<Build>> {
    let l: Vec<Loader> = downloads::json(core, &format!("{base}/loader")).await?;
    let mut out: Vec<Build> = l
        .into_iter()
        .map(|l| Build { label: format!("Loader {}", l.version), stable: l.stable.unwrap_or(!l.version.contains('-')), id: l.version })
        .collect();
    out.sort_by(|a, b| cmp(&b.id, &a.id));
    Ok(out)
}

pub async fn fabric(core: &Core, version: &str, loader: &str) -> Result<Artifact> {
    let inst: Vec<Loader> = downloads::json(core, &format!("{FABRIC}/installer")).await?;
    let i = inst.iter().find(|i| i.stable == Some(true)).or(inst.first()).ok_or_else(|| AppError::new("no_build", "Fabric published no installer."))?;
    Ok(Artifact {
        url: format!("{FABRIC}/loader/{}/{loader}/{}/server/jar", urlencoding::encode(version), i.version),
        // Fabric builds this launcher on request and publishes no checksum.
        checksum: None,
        kind: Kind::ServerJar("fabric-server-launch.jar".into()),
        build: Some(loader.into()),
        java: None,
    })
}

pub async fn quilt(core: &Core, loader: &str) -> Result<Artifact> {
    let inst: Vec<QuiltInstaller> = downloads::json(core, &format!("{QUILT}/installer")).await?;
    let url = inst.into_iter().next().ok_or_else(|| AppError::new("no_build", "Quilt published no installer."))?.url;
    Ok(Artifact { checksum: maven_sha(core, &url).await, url, kind: Kind::QuiltInstaller { loader: loader.into() }, build: Some(loader.into()), java: None })
}

async fn maven_sha(core: &Core, url: &str) -> Option<Checksum> {
    let s = downloads::text(core, &format!("{url}.sha1")).await.ok()?;
    let h = s.split_whitespace().next()?.to_string();
    (h.len() == 40).then_some(Checksum::Sha1(h))
}

fn parse_metadata(xml: &str) -> Vec<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let (mut out, mut inside) = (vec![], false);
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => inside = e.name().as_ref() == b"version",
            Ok(Event::Text(t)) if inside => out.push(t.unescape().unwrap_or_default().trim().to_string()),
            Ok(Event::End(_)) => inside = false,
            Ok(Event::Eof) | Err(_) => return out,
            _ => {}
        }
    }
}

/// NeoForge numbers follow Minecraft's: 21.4.x is for 1.21.4 and, since
/// Minecraft moved to year-based versions, 26.1.2.x is for 26.1.2.
fn neo_minecraft(v: &str) -> Option<String> {
    let snapshot = v.split_once('+').map(|(_, s)| format!("-{s}")).unwrap_or_default();
    let nums: Vec<&str> = v.split(['-', '+']).next()?.split('.').collect();
    let major: u32 = nums.first()?.parse().ok()?;
    let minor: u32 = nums.get(1)?.parse().ok()?;
    Some(if major >= 26 {
        let patch: u32 = nums.get(2)?.parse().ok()?;
        if patch == 0 { format!("{major}.{minor}{snapshot}") } else { format!("{major}.{minor}.{patch}{snapshot}") }
    } else if major >= 20 {
        if minor == 0 { format!("1.{major}") } else { format!("1.{major}.{minor}") }
    } else {
        return None;
    })
}

fn split(m: Maven, full: &str) -> Option<(String, String)> {
    if m.neo {
        Some((neo_minecraft(full)?, full.to_string()))
    } else {
        full.split_once('-').map(|(mc, b)| (mc.replace('_', "-"), b.to_string()))
    }
}

async fn all(core: &Core, m: Maven) -> Result<Vec<(String, String)>> {
    let xml = downloads::text(core, &format!("{}/maven-metadata.xml", m.base)).await?;
    Ok(parse_metadata(&xml).iter().filter_map(|v| split(m, v)).collect())
}

pub async fn maven_versions(core: &Core, m: Maven) -> Result<Vec<Version>> {
    let mut ids: Vec<String> = all(core, m).await?.into_iter().map(|(mc, _)| mc).collect();
    ids.sort_by(|a, b| cmp(b, a));
    ids.dedup();
    // Installers before 1.6 do not support unattended server installs.
    ids.retain(|v| cmp(v, "1.6").is_ge());
    Ok(ids.into_iter().map(|id| Version { stable: !id.contains('-'), id, released: None }).collect())
}

pub async fn maven_builds(core: &Core, m: Maven, version: &str) -> Result<Vec<Build>> {
    let mut out: Vec<Build> = all(core, m)
        .await?
        .into_iter()
        .filter(|(mc, _)| mc == version)
        .map(|(_, b)| Build { label: if m.neo { format!("NeoForge {b}") } else { format!("Forge {b}") }, stable: !b.contains("beta") && !b.contains("alpha"), id: b })
        .collect();
    out.sort_by(|a, b| cmp(&b.id, &a.id));
    Ok(out)
}

pub async fn maven_installer(core: &Core, m: Maven, version: &str, build: &str) -> Result<Artifact> {
    let full = if m.neo { build.to_string() } else { format!("{}-{build}", version.replace('-', "_")) };
    let url = format!("{}/{full}/{}-{full}-installer.jar", m.base, m.artifact);
    Ok(Artifact {
        checksum: maven_sha(core, &url).await,
        url,
        kind: if m.neo { Kind::NeoforgeInstaller } else { Kind::ForgeInstaller },
        build: Some(build.into()),
        java: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_numbering() {
        for (neo, mc) in [("21.4.121-beta", "1.21.4"), ("21.0.167", "1.21"), ("20.2.88", "1.20.2"), ("26.1.0.5-beta", "26.1"), ("26.1.2.3", "26.1.2")] {
            assert_eq!(neo_minecraft(neo).as_deref(), Some(mc));
        }
        assert_eq!(neo_minecraft("0.25w14craftmine.3-beta"), None);
    }

    #[test]
    fn forge_numbering_and_metadata() {
        let v = parse_metadata("<metadata><versioning><latest>x</latest><versions><version>1.21.4-54.0.1</version><version>1.20.1-47.2.0</version></versions></versioning></metadata>");
        assert_eq!(v, ["1.21.4-54.0.1", "1.20.1-47.2.0"]);
        assert_eq!(split(FORGE, &v[0]), Some(("1.21.4".into(), "54.0.1".into())));
    }
}
