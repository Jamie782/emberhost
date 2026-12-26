//! Server software sources. Versions always come from the project's own
//! service; nothing here hardcodes a "latest" release.

mod loaders;
mod mojang;
mod papermc;
mod purpur;

use crate::{
    core::Core,
    downloads::Checksum,
    error::{AppError, Result},
    servers::model::Software,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Version {
    pub id: String,
    pub stable: bool,
    /// When Mojang released this Minecraft version, if known.
    pub released: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Build {
    pub id: String,
    pub label: String,
    pub stable: bool,
}

#[derive(Debug, Clone)]
pub enum Kind {
    /// Save as this file name and run it.
    ServerJar(String),
    ForgeInstaller,
    NeoforgeInstaller,
    QuiltInstaller { loader: String },
}

#[derive(Debug, Clone)]
pub struct Artifact {
    pub url: String,
    pub checksum: Option<Checksum>,
    pub kind: Kind,
    pub build: Option<String>,
    pub java: Option<u32>,
}

pub async fn versions(core: &Core, software: Software) -> Result<Vec<Version>> {
    let mut v = list(core, software).await?;
    if v.iter().any(|v| v.released.is_none()) && !software.is_proxy() {
        // Dates are a nicety; the list works without them.
        if let Ok(m) = mojang::versions(core).await {
            let dates: std::collections::HashMap<_, _> = m.into_iter().map(|m| (m.id, m.released)).collect();
            v.iter_mut().for_each(|v| v.released = dates.get(&v.id).cloned().flatten());
        }
    }
    Ok(v)
}

async fn list(core: &Core, software: Software) -> Result<Vec<Version>> {
    match software {
        Software::Vanilla | Software::Custom => mojang::versions(core).await,
        Software::Paper => papermc::versions(core, "paper").await,
        Software::Velocity => papermc::versions(core, "velocity").await,
        Software::Purpur => purpur::versions(core).await,
        Software::Fabric => loaders::meta_versions(core, loaders::FABRIC).await,
        Software::Quilt => loaders::meta_versions(core, loaders::QUILT).await,
        Software::Forge => loaders::maven_versions(core, loaders::FORGE).await,
        Software::Neoforge => loaders::maven_versions(core, loaders::NEOFORGE).await,
    }
}

/// Builds for one version, newest first.
pub async fn builds(core: &Core, software: Software, version: &str) -> Result<Vec<Build>> {
    check(version)?;
    match software {
        Software::Vanilla | Software::Custom => Ok(vec![]),
        Software::Paper => papermc::builds(core, "paper", version).await,
        Software::Velocity => papermc::builds(core, "velocity", version).await,
        Software::Purpur => purpur::builds(core, version).await,
        Software::Fabric => loaders::meta_builds(core, loaders::FABRIC).await,
        Software::Quilt => loaders::meta_builds(core, loaders::QUILT).await,
        Software::Forge => loaders::maven_builds(core, loaders::FORGE, version).await,
        Software::Neoforge => loaders::maven_builds(core, loaders::NEOFORGE, version).await,
    }
}

pub async fn resolve(core: &Core, software: Software, version: &str, build: Option<&str>) -> Result<Artifact> {
    check(version)?;
    if let Some(b) = build {
        check(b)?;
    }
    let build = match build {
        Some(b) if !b.is_empty() => Some(b.to_string()),
        _ => {
            let list = builds(core, software, version).await?;
            list.iter().find(|b| b.stable).or(list.first()).map(|b| b.id.clone())
        }
    };
    let need = || build.clone().ok_or_else(|| AppError::new("no_build", format!("{} has no build for {version}.", software.label())));
    let mut a = match software {
        Software::Vanilla => return mojang::resolve(core, version).await,
        Software::Custom => return Err(AppError::invalid("Custom servers use a file you choose.")),
        Software::Paper => papermc::resolve(core, "paper", version, &need()?).await?,
        Software::Velocity => papermc::resolve(core, "velocity", version, &need()?).await?,
        Software::Purpur => purpur::resolve(core, version, &need()?).await?,
        Software::Fabric => loaders::fabric(core, version, &need()?).await?,
        Software::Quilt => loaders::quilt(core, &need()?).await?,
        Software::Forge => loaders::maven_installer(core, loaders::FORGE, version, &need()?).await?,
        Software::Neoforge => loaders::maven_installer(core, loaders::NEOFORGE, version, &need()?).await?,
    };
    if a.java.is_none() && !software.is_proxy() {
        a.java = mojang::java_for(core, version).await.ok().flatten();
    }
    Ok(a)
}

pub async fn required_java(core: &Core, software: Software, version: &str) -> Result<Option<u32>> {
    check(version)?;
    match software {
        Software::Velocity => papermc::java(core, "velocity", version).await,
        Software::Paper => match papermc::java(core, "paper", version).await {
            Ok(Some(j)) => Ok(Some(j)),
            _ => mojang::java_for(core, version).await,
        },
        _ => mojang::java_for(core, version).await,
    }
}

/// Versions end up in URLs and file names, so keep them to a plain alphabet.
fn check(v: &str) -> Result<()> {
    let ok = !v.is_empty() && v.len() < 80 && !v.contains("..") && v.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+ ".contains(c));
    ok.then_some(()).ok_or_else(|| AppError::invalid("That version name is not valid."))
}

/// Compare dotted versions numerically: 1.21.10 is newer than 1.21.9.
pub fn cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(0)).collect()
    };
    let pre = |s: &str| ["pre", "rc", "snapshot", "alpha", "beta"].iter().any(|p| s.to_ascii_lowercase().contains(p));
    let base = |s: &str| s.split(['-', ' ', '+']).next().unwrap_or("").to_string();
    key(&base(a)).cmp(&key(&base(b))).then_with(|| pre(b).cmp(&pre(a))).then_with(|| key(a).cmp(&key(b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    #[test]
    fn version_order() {
        assert_eq!(cmp("1.21.10", "1.21.9"), Greater);
        assert_eq!(cmp("26.1", "1.21.11"), Greater);
        assert_eq!(cmp("1.21", "1.21-pre1"), Greater);
        assert_eq!(cmp("1.20.4", "1.20.4"), Equal);
    }

    #[test]
    fn version_names_cannot_rewrite_urls() {
        assert!(check("1.21.4").is_ok());
        for bad in ["", "../x", "1/2", "a?b", "a#b", "a%2e"] {
            assert!(check(bad).is_err());
        }
    }
}
