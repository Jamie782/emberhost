use super::{cmp, Artifact, Build, Kind, Version};
use crate::{core::Core, downloads::{self, Checksum}, error::Result};
use serde::Deserialize;

const API: &str = "https://api.purpurmc.org/v2/purpur";

#[derive(Deserialize)]
struct Project {
    versions: Vec<String>,
}
#[derive(Deserialize)]
struct Detail {
    builds: Builds,
}
#[derive(Deserialize)]
struct Builds {
    latest: String,
    all: Vec<String>,
}
#[derive(Deserialize)]
struct One {
    md5: Option<String>,
}

pub async fn versions(core: &Core) -> Result<Vec<Version>> {
    let p: Project = downloads::json(core, API).await?;
    let mut v: Vec<Version> = p.versions.into_iter().map(|id| Version { stable: !id.contains('-'), id, released: None }).collect();
    v.sort_by(|a, b| cmp(&b.id, &a.id));
    Ok(v)
}

pub async fn builds(core: &Core, version: &str) -> Result<Vec<Build>> {
    let d: Detail = downloads::json(core, &format!("{API}/{version}")).await?;
    // `latest` is the newest build that compiled, so it is the safe default.
    let mut out: Vec<Build> = d
        .builds
        .all
        .into_iter()
        .map(|id| Build { label: format!("Build {id}"), stable: id == d.builds.latest, id })
        .collect();
    out.sort_by(|a, b| cmp(&b.id, &a.id));
    Ok(out)
}

pub async fn resolve(core: &Core, version: &str, build: &str) -> Result<Artifact> {
    let one: One = downloads::json(core, &format!("{API}/{version}/{build}")).await?;
    Ok(Artifact {
        url: format!("{API}/{version}/{build}/download"),
        checksum: one.md5.filter(|m| !m.is_empty()).map(Checksum::Md5),
        kind: Kind::ServerJar("purpur.jar".into()),
        build: Some(build.into()),
        java: None,
    })
}
