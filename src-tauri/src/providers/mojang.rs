use super::{Artifact, Kind, Version};
use crate::{core::Core, downloads::{self, Checksum}, error::{AppError, Result}};
use serde::Deserialize;

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
    #[serde(rename = "releaseTime")]
    released: Option<String>,
}
#[derive(Deserialize)]
struct Detail {
    #[serde(default)]
    downloads: std::collections::HashMap<String, File>,
    #[serde(rename = "javaVersion")]
    java: Option<Java>,
}
#[derive(Deserialize)]
struct File {
    url: String,
    sha1: String,
}
#[derive(Deserialize)]
struct Java {
    #[serde(rename = "majorVersion")]
    major: u32,
}

pub async fn versions(core: &Core) -> Result<Vec<Version>> {
    let m: Manifest = downloads::json(core, MANIFEST).await?;
    Ok(m.versions
        .into_iter()
        .filter(|v| v.kind == "release" || v.kind == "snapshot")
        .map(|v| Version { stable: v.kind == "release", id: v.id, released: v.released })
        .collect())
}

async fn detail(core: &Core, version: &str) -> Result<Detail> {
    let m: Manifest = downloads::json(core, MANIFEST).await?;
    let v = m.versions.iter().find(|v| v.id == version).ok_or_else(|| AppError::not_found(&format!("Minecraft {version}")))?;
    downloads::json(core, &v.url).await
}

pub async fn java_for(core: &Core, version: &str) -> Result<Option<u32>> {
    // Very old entries omit the field; they ran on Java 8.
    Ok(Some(detail(core, version).await?.java.map(|j| j.major).unwrap_or(8)))
}

pub async fn resolve(core: &Core, version: &str) -> Result<Artifact> {
    let d = detail(core, version).await?;
    let f = d.downloads.get("server").ok_or_else(|| AppError::new("no_build", format!("Mojang does not offer a server for {version}.")))?;
    Ok(Artifact {
        url: f.url.clone(),
        checksum: Some(Checksum::Sha1(f.sha1.clone())),
        kind: Kind::ServerJar("server.jar".into()),
        build: None,
        java: Some(d.java.map(|j| j.major).unwrap_or(8)),
    })
}
