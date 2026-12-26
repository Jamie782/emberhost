//! Mods and plugins: what is installed, and where to get more.

mod providers;

pub use providers::{categories, search, versions, Hit, Release, SearchRequest};

use crate::{
    core::Core,
    downloads::{self, Checksum},
    error::{AppError, Result},
    filesystem,
    servers::{model::{ServerConfig, Software}, registry},
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, io::Read, path::{Path, PathBuf}, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Modrinth,
    Hangar,
    Curseforge,
}

/// Where an installed file came from. Files added by hand have no record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Origin {
    pub provider: Provider,
    pub project: String,
    pub title: String,
    pub version: String,
    pub icon: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Installed {
    pub file: String,
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub enabled: bool,
    pub size: u64,
    pub origin: Option<Origin>,
    /// Loader metadata could be read, so this looks like a real add-on.
    pub recognised: bool,
}

pub fn folder(cfg: &ServerConfig) -> Result<PathBuf> {
    let d = cfg.software.content_dir().ok_or_else(|| AppError::invalid(format!("{} does not support mods or plugins.", cfg.software.label())))?;
    Ok(cfg.dir.join(d))
}

struct Meta {
    name: String,
    version: Option<String>,
    description: Option<String>,
}

/// Read the little that is needed from whichever metadata file is present.
fn metadata(jar: &Path) -> Option<Meta> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(jar).ok()?)).ok()?;
    let mut read = |n: &str| {
        let mut s = String::new();
        z.by_name(n).ok()?.take(1 << 20).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let text = |v: &Value| v.as_str().map(String::from);
    if let Some(v) = read("fabric.mod.json").and_then(|s| serde_json::from_str::<Value>(&s.replace('\n', " ")).ok()) {
        return Some(Meta { name: text(&v["name"]).or(text(&v["id"]))?, version: text(&v["version"]), description: text(&v["description"]) });
    }
    if let Some(v) = read("quilt.mod.json").and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        let l = &v["quilt_loader"];
        return Some(Meta { name: text(&l["metadata"]["name"]).or(text(&l["id"]))?, version: text(&l["version"]), description: text(&l["metadata"]["description"]) });
    }
    if let Some(v) = read("velocity-plugin.json").and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        return Some(Meta { name: text(&v["name"]).or(text(&v["id"]))?, version: text(&v["version"]), description: text(&v["description"]) });
    }
    for (f, sep) in [("paper-plugin.yml", ':'), ("plugin.yml", ':'), ("META-INF/neoforge.mods.toml", '='), ("META-INF/mods.toml", '=')] {
        if let Some(s) = read(f) {
            let get = |k: &str| {
                s.lines().find_map(|l| {
                    // Only top-level YAML keys describe the plugin itself.
                    let l = if sep == ':' { l } else { l.trim_start() };
                    let v = l.strip_prefix(k)?.trim_start().strip_prefix(sep)?.trim();
                    let v = v.split(" #").next().unwrap_or(v).trim().trim_matches(['"', '\'']);
                    (!v.is_empty() && !v.starts_with("${") && v != "|" && v != ">").then(|| v.to_string())
                })
            };
            let name = if sep == ':' { get("name") } else { get("displayName").or(get("modId")) };
            return Some(Meta { name: name?, version: get("version"), description: get("description").filter(|d| !d.starts_with("'''")) });
        }
    }
    None
}

fn origins(core: &Core, id: &str) -> Result<HashMap<String, Origin>> {
    let rows: Vec<(String, String)> = core.db.with(|c| c.prepare("SELECT file,data FROM content WHERE server_id=?1")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())?;
    Ok(rows.into_iter().filter_map(|(f, d)| Some((f, serde_json::from_str(&d).ok()?))).collect())
}

fn remember(core: &Core, id: &str, file: &str, o: &Origin) -> Result<()> {
    let raw = serde_json::to_string(o)?;
    core.db.with(|c| c.execute("INSERT OR REPLACE INTO content(server_id,file,data) VALUES(?1,?2,?3)", params![id, file, raw]))?;
    Ok(())
}

fn forget(core: &Core, id: &str, file: &str) -> Result<()> {
    core.db.with(|c| c.execute("DELETE FROM content WHERE server_id=?1 AND file=?2", params![id, file]))?;
    Ok(())
}

pub fn installed(core: &Core, id: &str) -> Result<Vec<Installed>> {
    let cfg = registry::get(core, id)?;
    let dir = folder(&cfg)?;
    let origins = origins(core, id)?;
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let base = file.strip_suffix(".disabled").unwrap_or(&file).to_string();
        if !base.to_lowercase().ends_with(".jar") || !e.path().is_file() {
            continue;
        }
        let m = metadata(&e.path());
        let origin = origins.get(&base).cloned();
        out.push(Installed {
            enabled: base == file,
            size: e.metadata().map(|m| m.len()).unwrap_or(0),
            recognised: m.is_some(),
            name: origin.as_ref().map(|o| o.title.clone()).or(m.as_ref().map(|m| m.name.clone())).unwrap_or_else(|| base.trim_end_matches(".jar").into()),
            version: m.as_ref().and_then(|m| m.version.clone()).or(origin.as_ref().map(|o| o.version.clone())),
            description: m.and_then(|m| m.description),
            origin,
            file,
        });
    }
    out.sort_by_key(|i| i.name.to_lowercase());
    Ok(out)
}

fn idle(core: &Core, id: &str) -> Result<()> {
    // Windows locks loaded JARs, and swapping code under a live server is unsafe anywhere.
    if registry::runtime(core, id)?.status().is_live() {
        return Err(AppError::new("state", "Stop the server before changing installed mods or plugins."));
    }
    Ok(())
}

pub fn set_enabled(core: &Core, id: &str, file: &str, on: bool) -> Result<()> {
    idle(core, id)?;
    let dir = folder(&registry::get(core, id)?)?;
    let base = file.strip_suffix(".disabled").unwrap_or(file);
    let to = if on { base.to_string() } else { format!("{base}.disabled") };
    if to != file {
        filesystem::rename(&dir, file, &to)?;
    }
    Ok(())
}

pub fn uninstall(core: &Core, id: &str, file: &str) -> Result<()> {
    idle(core, id)?;
    let dir = folder(&registry::get(core, id)?)?;
    filesystem::valid_name(file)?;
    filesystem::delete(&dir, &[file.to_string()])?;
    forget(core, id, file.strip_suffix(".disabled").unwrap_or(file))
}

pub fn import_jars(core: &Core, id: &str, paths: &[String]) -> Result<Vec<Installed>> {
    idle(core, id)?;
    let dir = folder(&registry::get(core, id)?)?;
    for p in paths {
        if !p.to_lowercase().ends_with(".jar") || !crate::processes::jar_is_valid(Path::new(p)) {
            return Err(AppError::new("jar", format!("{} is not a valid JAR.", Path::new(p).file_name().unwrap_or_default().to_string_lossy())));
        }
    }
    std::fs::create_dir_all(&dir)?;
    filesystem::upload(&dir, "", paths)?;
    installed(core, id)
}

#[derive(Debug, Deserialize)]
pub struct InstallItem {
    pub provider: Provider,
    pub project: String,
    pub title: String,
    pub icon: Option<String>,
    pub release: Release,
    /// File this one replaces, when updating.
    pub replaces: Option<String>,
}

pub async fn install(core: &Arc<Core>, id: &str, items: Vec<InstallItem>) -> Result<()> {
    idle(core, id)?;
    let dir = folder(&registry::get(core, id)?)?;
    for i in &items {
        let r = &i.release;
        filesystem::valid_name(&r.file_name)?;
        if !r.file_name.to_lowercase().ends_with(".jar") {
            return Err(AppError::invalid(format!("{} is not a JAR, so it cannot be installed automatically.", r.file_name)));
        }
        let url = r.url.as_deref().ok_or_else(|| AppError::new("manual", format!("The author of {} only allows downloads from the project's website.", i.title)))?;
        providers::check_download_host(url)?;
        let to = dir.join(&r.file_name);
        downloads::fetch(core, url, &to, r.checksum.as_ref(), &Default::default(), &|d, t| {
            core.emit("content-progress", &json!({ "id": id, "project": i.project, "done": d, "total": t }));
        })
        .await?;
        if !crate::processes::jar_is_valid(&to) {
            let _ = std::fs::remove_file(&to);
            return Err(AppError::new("jar", format!("{} is damaged.", r.file_name)));
        }
        // Drop older files of the same project, including a disabled copy.
        for (f, o) in origins(core, id)? {
            if f != r.file_name && o.provider == i.provider && o.project == i.project {
                let _ = std::fs::remove_file(dir.join(&f));
                let _ = std::fs::remove_file(dir.join(format!("{f}.disabled")));
                forget(core, id, &f)?;
            }
        }
        if let Some(old) = i.replaces.as_deref().filter(|o| *o != r.file_name) {
            filesystem::valid_name(old)?;
            let _ = std::fs::remove_file(dir.join(old));
        }
        remember(core, id, &r.file_name, &Origin { provider: i.provider, project: i.project.clone(), title: i.title.clone(), version: r.version.clone(), icon: i.icon.clone() })?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Update {
    pub file: String,
    pub project: String,
    pub release: Release,
}

/// Modrinth recognises files by hash, so this also covers JARs added by hand.
pub async fn updates(core: &Arc<Core>, id: &str) -> Result<Vec<Update>> {
    let cfg = registry::get(core, id)?;
    let dir = folder(&cfg)?;
    let files: Vec<String> = installed(core, id)?.into_iter().map(|i| i.file).collect();
    let hashes: HashMap<String, String> = tokio::task::spawn_blocking(move || files.into_iter().filter_map(|f| Some((downloads::sha512_file(&dir.join(&f)).ok()?, f))).collect()).await?;
    if hashes.is_empty() {
        return Ok(vec![]);
    }
    let found = providers::modrinth_updates(core, &cfg, hashes.keys().cloned().collect()).await?;
    Ok(found
        .into_iter()
        .filter(|(h, (_, r))| r.checksum != Some(Checksum::Sha512(h.clone())))
        .filter_map(|(h, (project, release))| Some(Update { file: hashes.get(&h)?.clone(), project, release }))
        .collect())
}

/// Geyser and Floodgate from GeyserMC's own download service.
pub async fn install_crossplay(core: &Arc<Core>, id: &str) -> Result<()> {
    idle(core, id)?;
    let cfg = registry::get(core, id)?;
    let platform = match cfg.software {
        Software::Paper | Software::Purpur => "spigot",
        Software::Velocity => "velocity",
        Software::Fabric => "fabric",
        Software::Neoforge => "neoforge",
        _ => return Err(AppError::invalid("Bedrock cross-play needs Paper, Purpur, Velocity, Fabric or NeoForge.")),
    };
    let mut items = vec![];
    for (project, title) in [("geyser", "Geyser"), ("floodgate", "Floodgate")] {
        let base = format!("https://download.geysermc.org/v2/projects/{project}/versions/latest/builds/latest");
        let v: Value = downloads::json(core, &base).await?;
        let d = &v["downloads"][platform];
        let (Some(name), Some(sha)) = (d["name"].as_str(), d["sha256"].as_str()) else {
            return Err(AppError::new("no_build", format!("{title} has no download for {}.", cfg.software.label())));
        };
        items.push((title, project, name.to_string(), sha.to_string(), format!("{base}/downloads/{platform}"), v["version"].as_str().unwrap_or("latest").to_string()));
    }
    let dir = folder(&cfg)?;
    for (title, project, name, sha, url, version) in items {
        filesystem::valid_name(&name)?;
        downloads::fetch(core, &url, &dir.join(&name), Some(&Checksum::Sha256(sha)), &Default::default(), &|_, _| {}).await?;
        remember(core, id, &name, &Origin { provider: Provider::Modrinth, project: project.into(), title: title.into(), version, icon: None })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(p: &Path, file: &str, body: &str) {
        let mut w = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
        w.start_file(file, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(body.as_bytes()).unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn reads_metadata() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.jar");
        jar(&p, "plugin.yml", "name: Essentials\nversion: '2.20'\ncommands:\n  name: x\n");
        let m = metadata(&p).unwrap();
        assert_eq!((m.name.as_str(), m.version.as_deref()), ("Essentials", Some("2.20")));
        jar(&p, "META-INF/mods.toml", "[[mods]]\nmodId=\"jei\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Just Enough Items\" # x\n");
        let m = metadata(&p).unwrap();
        assert_eq!((m.name.as_str(), m.version), ("Just Enough Items", None));
        jar(&p, "x.txt", "");
        assert!(metadata(&p).is_none());
    }
}
