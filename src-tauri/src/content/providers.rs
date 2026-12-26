//! Modrinth, Hangar and CurseForge, reduced to one shape.

use super::Provider;
use crate::{
    core::Core,
    downloads::{self, Checksum},
    error::{AppError, Result},
    servers::{model::{ServerConfig, Software}, registry},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

const MODRINTH: &str = "https://api.modrinth.com/v2";
const HANGAR: &str = "https://hangar.papermc.io/api/v1";
const CURSEFORGE: &str = "https://api.curseforge.com/v1";
const PAGE: u32 = 20;

#[derive(Debug, Deserialize)]
pub struct SearchRequest {
    pub provider: Provider,
    pub query: String,
    pub category: Option<String>,
    /// Match the server's Minecraft version.
    pub match_version: bool,
    pub sort: String,
    pub page: u32,
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub provider: Provider,
    pub project: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub icon: Option<String>,
    pub downloads: u64,
    pub url: String,
}

#[derive(Debug, Serialize)]
pub struct Results {
    pub hits: Vec<Hit>,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    pub project: String,
    pub title: String,
    pub icon: Option<String>,
    pub required: bool,
    /// The version to install, when the provider could name a compatible one.
    pub release: Option<Box<Release>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub id: String,
    pub version: String,
    pub channel: String,
    pub date: String,
    pub game_versions: Vec<String>,
    pub file_name: String,
    pub size: u64,
    /// None when the author only allows downloads from the website.
    pub url: Option<String>,
    pub checksum: Option<Checksum>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

pub fn check_download_host(url: &str) -> Result<()> {
    let host = reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    let ok = ["cdn.modrinth.com", "hangar.papermc.io", "hangarcdn.papermc.io", "edge.forgecdn.net", "mediafilez.forgecdn.net"].contains(&host.as_str());
    ok.then_some(()).ok_or_else(|| AppError::new("untrusted", format!("Refused a download from an unexpected address ({host}).")))
}

/// Quilt loads most Fabric mods; Purpur runs Paper plugins.
fn loaders(sw: Software) -> &'static [&'static str] {
    match sw {
        Software::Paper => &["paper", "spigot", "bukkit"],
        Software::Purpur => &["purpur", "paper", "spigot", "bukkit"],
        Software::Velocity => &["velocity"],
        Software::Fabric => &["fabric"],
        Software::Quilt => &["quilt", "fabric"],
        Software::Forge => &["forge"],
        Software::Neoforge => &["neoforge"],
        _ => &[],
    }
}

fn hangar_platform(sw: Software) -> Result<&'static str> {
    match sw {
        Software::Paper | Software::Purpur => Ok("PAPER"),
        Software::Velocity => Ok("VELOCITY"),
        _ => Err(AppError::invalid("Hangar only offers plugins for Paper, Purpur and Velocity.")),
    }
}

async fn curse<T: serde::de::DeserializeOwned>(core: &Core, path: &str, query: &[(&str, String)]) -> Result<T> {
    let key = crate::credentials::get("curseforge")?.ok_or_else(|| AppError::new("api_key", "CurseForge needs an API key. Add yours in Settings, Advanced."))?;
    let r = core.http.get(format!("{CURSEFORGE}{path}")).query(query).header("x-api-key", key).send().await?;
    if r.status() == 403 {
        return Err(AppError::new("api_key", "CurseForge rejected the API key."));
    }
    Ok(r.error_for_status()?.json().await?)
}

pub async fn categories(core: &Core, id: &str, provider: Provider) -> Result<Vec<String>> {
    let cfg = registry::get(core, id)?;
    if provider != Provider::Modrinth {
        // Hangar's categories are a fixed part of its public API.
        return Ok(if provider == Provider::Hangar {
            ["admin_tools", "chat", "dev_tools", "economy", "gameplay", "games", "protection", "role_playing", "world_management", "misc"].map(String::from).to_vec()
        } else {
            vec![]
        });
    }
    let all: Vec<Value> = downloads::json(core, &format!("{MODRINTH}/tag/category")).await?;
    let kind = if cfg.software.content_dir() == Some("plugins") { ["mod", "plugin"] } else { ["mod", "mod"] };
    let mut out: Vec<String> = all.iter().filter(|c| c["header"] == "categories" && kind.contains(&c["project_type"].as_str().unwrap_or(""))).map(|c| s(&c["name"])).collect();
    out.sort();
    out.dedup();
    Ok(out)
}

pub async fn search(core: &Core, id: &str, q: SearchRequest) -> Result<Results> {
    let cfg = registry::get(core, id)?;
    let offset = q.page.min(400) * PAGE;
    match q.provider {
        Provider::Modrinth => {
            let mut facets = vec![loaders(cfg.software).iter().map(|l| format!("categories:{l}")).collect::<Vec<_>>()];
            if cfg.software.content_dir() == Some("mods") {
                facets.push(vec!["server_side:required".into(), "server_side:optional".into()]);
            }
            if q.match_version && !cfg.software.is_proxy() {
                facets.push(vec![format!("versions:{}", cfg.version)]);
            }
            if let Some(c) = q.category.filter(|c| !c.is_empty()) {
                facets.push(vec![format!("categories:{c}")]);
            }
            let index = if ["relevance", "downloads", "updated", "newest"].contains(&q.sort.as_str()) { q.sort } else { "relevance".into() };
            let v: Value = core
                .http
                .get(format!("{MODRINTH}/search"))
                .query(&[("query", q.query), ("facets", serde_json::to_string(&facets)?), ("index", index), ("limit", PAGE.to_string()), ("offset", offset.to_string())])
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let hits = v["hits"].as_array().into_iter().flatten().map(|h| Hit {
                provider: Provider::Modrinth,
                project: s(&h["project_id"]),
                title: s(&h["title"]),
                description: s(&h["description"]),
                author: s(&h["author"]),
                icon: h["icon_url"].as_str().filter(|i| !i.is_empty()).map(String::from),
                downloads: h["downloads"].as_u64().unwrap_or(0),
                url: format!("https://modrinth.com/project/{}", s(&h["slug"])),
            });
            Ok(Results { hits: hits.collect(), total: v["total_hits"].as_u64().unwrap_or(0) })
        }
        Provider::Hangar => {
            let platform = hangar_platform(cfg.software)?;
            let mut p = vec![("query", q.query), ("limit", PAGE.to_string()), ("offset", offset.to_string()), ("platform", platform.to_string())];
            p.push(("sort", match q.sort.as_str() { "updated" => "-updated", "newest" => "-newest", _ => "-downloads" }.into()));
            if q.match_version && !cfg.software.is_proxy() {
                p.push(("version", cfg.version.clone()));
            }
            if let Some(c) = q.category.filter(|c| !c.is_empty()) {
                p.push(("category", c));
            }
            let v: Value = core.http.get(format!("{HANGAR}/projects")).query(&p).send().await?.error_for_status()?.json().await?;
            let hits = v["result"].as_array().into_iter().flatten().map(|h| {
                let (owner, slug) = (s(&h["namespace"]["owner"]), s(&h["namespace"]["slug"]));
                Hit {
                    provider: Provider::Hangar,
                    title: s(&h["name"]),
                    description: s(&h["description"]),
                    icon: h["avatarUrl"].as_str().map(String::from),
                    downloads: h["stats"]["downloads"].as_u64().unwrap_or(0),
                    url: format!("https://hangar.papermc.io/{owner}/{slug}"),
                    project: slug,
                    author: owner,
                }
            });
            Ok(Results { hits: hits.collect(), total: v["pagination"]["count"].as_u64().unwrap_or(0) })
        }
        Provider::Curseforge => {
            let mods = cfg.software.content_dir() == Some("mods");
            let mut p = vec![("gameId", "432".into()), ("classId", if mods { "6" } else { "5" }.to_string()), ("searchFilter", q.query), ("pageSize", PAGE.to_string()), ("index", offset.to_string()), ("sortOrder", "desc".into())];
            p.push(("sortField", match q.sort.as_str() { "updated" => "3", "newest" => "11", "downloads" => "6", _ => "2" }.into()));
            if q.match_version {
                p.push(("gameVersion", cfg.version.clone()));
            }
            if mods {
                p.push(("modLoaderType", curse_loader(cfg.software).to_string()));
            }
            let v: Value = curse(core, "/mods/search", &p).await?;
            let hits = v["data"].as_array().into_iter().flatten().map(|h| Hit {
                provider: Provider::Curseforge,
                project: h["id"].to_string(),
                title: s(&h["name"]),
                description: s(&h["summary"]),
                author: s(&h["authors"][0]["name"]),
                icon: h["logo"]["thumbnailUrl"].as_str().map(String::from),
                downloads: h["downloadCount"].as_f64().unwrap_or(0.0) as u64,
                url: s(&h["links"]["websiteUrl"]),
            });
            Ok(Results { hits: hits.collect(), total: v["pagination"]["totalCount"].as_u64().unwrap_or(0) })
        }
    }
}

fn curse_loader(sw: Software) -> u8 {
    match sw {
        Software::Forge => 1,
        Software::Fabric => 4,
        Software::Quilt => 5,
        Software::Neoforge => 6,
        _ => 0,
    }
}

fn project_id(p: &str) -> Result<&str> {
    let ok = !p.is_empty() && p.len() < 100 && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    ok.then_some(p).ok_or_else(|| AppError::invalid("That project is not valid."))
}

fn modrinth_release(v: &Value) -> Option<Release> {
    let files = v["files"].as_array()?;
    let f = files.iter().find(|f| f["primary"] == true).or(files.first())?;
    Some(Release {
        id: s(&v["id"]),
        version: s(&v["version_number"]),
        channel: s(&v["version_type"]),
        date: s(&v["date_published"]),
        game_versions: serde_json::from_value(v["game_versions"].clone()).unwrap_or_default(),
        file_name: s(&f["filename"]),
        size: f["size"].as_u64().unwrap_or(0),
        url: f["url"].as_str().map(String::from),
        checksum: f["hashes"]["sha512"].as_str().map(|h| Checksum::Sha512(h.into())),
        dependencies: vec![],
    })
}

async fn modrinth_versions(core: &Core, cfg: &ServerConfig, project: &str) -> Result<Vec<Value>> {
    let mut q = vec![("loaders", serde_json::to_string(loaders(cfg.software))?)];
    if !cfg.software.is_proxy() {
        q.push(("game_versions", serde_json::to_string(&[&cfg.version])?));
    }
    Ok(core.http.get(format!("{MODRINTH}/project/{}/version", project_id(project)?)).query(&q).send().await?.error_for_status()?.json().await?)
}

/// Releases that fit this server, newest first. Dependencies are resolved for
/// the newest few only; older ones list them without a chosen file.
pub async fn versions(core: &Core, id: &str, provider: Provider, project: &str) -> Result<Vec<Release>> {
    let cfg = registry::get(core, id)?;
    match provider {
        Provider::Modrinth => {
            let raw = modrinth_versions(core, &cfg, project).await?;
            let mut out = vec![];
            for v in raw.iter().take(30) {
                let Some(mut r) = modrinth_release(v) else { continue };
                if out.len() < 5 {
                    for d in v["dependencies"].as_array().into_iter().flatten() {
                        let required = d["dependency_type"] == "required";
                        let (true, Some(p)) = (required || d["dependency_type"] == "optional", d["project_id"].as_str()) else { continue };
                        let info: Value = downloads::json(core, &format!("{MODRINTH}/project/{}", project_id(p)?)).await?;
                        let release = if required {
                            modrinth_versions(core, &cfg, p).await?.iter().find_map(modrinth_release).map(Box::new)
                        } else {
                            None
                        };
                        r.dependencies.push(Dependency { project: p.into(), title: s(&info["title"]), icon: info["icon_url"].as_str().map(String::from), required, release });
                    }
                }
                out.push(r);
            }
            Ok(out)
        }
        Provider::Hangar => {
            let platform = hangar_platform(cfg.software)?;
            let mut q = vec![("limit", "20".to_string()), ("offset", "0".into()), ("platform", platform.into())];
            if !cfg.software.is_proxy() {
                q.push(("platformVersion", cfg.version.clone()));
            }
            let v: Value = core.http.get(format!("{HANGAR}/projects/{}/versions", project_id(project)?)).query(&q).send().await?.error_for_status()?.json().await?;
            Ok(v["result"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| {
                    let d = &v["downloads"][platform];
                    Release {
                        id: s(&v["name"]),
                        version: s(&v["name"]),
                        channel: s(&v["channel"]["name"]).to_lowercase(),
                        date: s(&v["createdAt"]),
                        game_versions: serde_json::from_value(v["platformDependencies"][platform].clone()).unwrap_or_default(),
                        file_name: d["fileInfo"]["name"].as_str().map(String::from).unwrap_or_else(|| format!("{project}.jar")),
                        size: d["fileInfo"]["sizeBytes"].as_u64().unwrap_or(0),
                        url: d["downloadUrl"].as_str().map(String::from),
                        checksum: d["fileInfo"]["sha256Hash"].as_str().map(|h| Checksum::Sha256(h.into())),
                        dependencies: v["pluginDependencies"][platform]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|d| Dependency { project: s(&d["name"]), title: s(&d["name"]), icon: None, required: d["required"] == true, release: None })
                            .collect(),
                    }
                })
                .collect())
        }
        Provider::Curseforge => {
            let mut q = vec![("gameVersion", cfg.version.clone()), ("pageSize", "20".into())];
            if cfg.software.content_dir() == Some("mods") {
                q.push(("modLoaderType", curse_loader(cfg.software).to_string()));
            }
            let v: Value = curse(core, &format!("/mods/{}/files", project_id(project)?), &q).await?;
            let mut out = vec![];
            for f in v["data"].as_array().into_iter().flatten() {
                let mut dependencies = vec![];
                if out.is_empty() {
                    for d in f["dependencies"].as_array().into_iter().flatten().filter(|d| d["relationType"] == 3) {
                        let p = d["modId"].to_string();
                        let info: Value = curse(core, &format!("/mods/{p}"), &[]).await?;
                        let files: Value = curse(core, &format!("/mods/{p}/files"), &q).await?;
                        dependencies.push(Dependency {
                            title: s(&info["data"]["name"]),
                            icon: info["data"]["logo"]["thumbnailUrl"].as_str().map(String::from),
                            required: true,
                            release: files["data"].get(0).map(|f| Box::new(curse_release(f, vec![]))),
                            project: p,
                        });
                    }
                }
                out.push(curse_release(f, dependencies));
            }
            Ok(out)
        }
    }
}

fn curse_release(f: &Value, dependencies: Vec<Dependency>) -> Release {
    let sha1 = f["hashes"].as_array().and_then(|h| h.iter().find(|h| h["algo"] == 1)).and_then(|h| h["value"].as_str());
    Release {
        id: f["id"].to_string(),
        version: s(&f["displayName"]),
        channel: match f["releaseType"].as_u64() { Some(1) => "release", Some(2) => "beta", _ => "alpha" }.into(),
        date: s(&f["fileDate"]),
        game_versions: serde_json::from_value(f["gameVersions"].clone()).unwrap_or_default(),
        file_name: s(&f["fileName"]),
        size: f["fileLength"].as_u64().unwrap_or(0),
        // Null when the author opted out of third-party downloads. Respect it.
        url: f["downloadUrl"].as_str().map(String::from),
        checksum: sha1.map(|h| Checksum::Sha1(h.into())),
        dependencies,
    }
}

pub async fn modrinth_updates(core: &Core, cfg: &ServerConfig, hashes: Vec<String>) -> Result<HashMap<String, (String, Release)>> {
    let body = json!({ "hashes": hashes, "algorithm": "sha512", "loaders": loaders(cfg.software), "game_versions": [cfg.version] });
    let v: HashMap<String, Value> = core.http.post(format!("{MODRINTH}/version_files/update")).json(&body).send().await?.error_for_status()?.json().await?;
    Ok(v.into_iter().filter_map(|(h, v)| Some((h, (s(&v["project_id"]), modrinth_release(&v)?)))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_hosts_may_serve_files() {
        assert!(check_download_host("https://cdn.modrinth.com/data/x/y.jar").is_ok());
        for bad in ["https://evil.example/cdn.modrinth.com", "https://cdn.modrinth.com.evil.example/x", "https://cdn.modrinth.com@evil.example/x", "nonsense"] {
            assert!(check_download_host(bad).is_err(), "{bad}");
        }
    }
}
