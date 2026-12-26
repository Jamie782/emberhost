//! PaperMC's Fill v3 service: Paper and Velocity.

use super::{cmp, Artifact, Build, Kind, Version};
use crate::{core::Core, downloads::{self, Checksum}, error::{AppError, Result}};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

const API: &str = "https://fill.papermc.io/v3/projects";

#[derive(Deserialize)]
struct Project {
    versions: HashMap<String, Vec<String>>,
}
#[derive(Deserialize)]
struct FillBuild {
    id: u64,
    channel: String,
    downloads: HashMap<String, Download>,
}
#[derive(Deserialize)]
struct Download {
    checksums: HashMap<String, String>,
    url: String,
}

pub async fn versions(core: &Core, project: &str) -> Result<Vec<Version>> {
    let p: Project = downloads::json(core, &format!("{API}/{project}")).await?;
    let mut v: Vec<Version> = p
        .versions
        .into_values()
        .flatten()
        .map(|id| Version { stable: !id.contains('-'), id, released: None })
        .collect();
    v.sort_by(|a, b| cmp(&b.id, &a.id));
    Ok(v)
}

async fn list(core: &Core, project: &str, version: &str) -> Result<Vec<FillBuild>> {
    let mut b: Vec<FillBuild> = downloads::json(core, &format!("{API}/{project}/versions/{version}/builds")).await?;
    b.sort_by_key(|b| std::cmp::Reverse(b.id));
    Ok(b)
}

pub async fn builds(core: &Core, project: &str, version: &str) -> Result<Vec<Build>> {
    Ok(list(core, project, version)
        .await?
        .into_iter()
        .map(|b| Build {
            label: format!("Build {}{}", b.id, if is_stable(&b.channel) { String::new() } else { format!(" ({})", b.channel.to_lowercase()) }),
            stable: is_stable(&b.channel),
            id: b.id.to_string(),
        })
        .collect())
}

fn is_stable(channel: &str) -> bool {
    matches!(channel, "STABLE" | "RECOMMENDED")
}

pub async fn java(core: &Core, project: &str, version: &str) -> Result<Option<u32>> {
    let v: Value = downloads::json(core, &format!("{API}/{project}/versions/{version}")).await?;
    Ok(v.pointer("/version/java/version/minimum").and_then(Value::as_u64).map(|n| n as u32))
}

pub async fn resolve(core: &Core, project: &str, version: &str, build: &str) -> Result<Artifact> {
    let b = list(core, project, version)
        .await?
        .into_iter()
        .find(|b| b.id.to_string() == build)
        .ok_or_else(|| AppError::not_found(&format!("Build {build}")))?;
    let d = b.downloads.get("server:default").ok_or_else(|| AppError::new("no_build", "This build has no server download."))?;
    Ok(Artifact {
        url: d.url.clone(),
        checksum: d.checksums.get("sha256").cloned().map(Checksum::Sha256),
        kind: Kind::ServerJar(format!("{project}.jar")),
        build: Some(build.into()),
        java: java(core, project, version).await.ok().flatten(),
    })
}
