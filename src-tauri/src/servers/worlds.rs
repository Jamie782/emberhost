//! World folders: a world is any folder in the server that has a level.dat.

use super::{model::ServerConfig, properties, registry};
use crate::{
    core::Core,
    error::{AppError, Result},
    filesystem,
};
use serde::Serialize;
use std::{path::{Path, PathBuf}, sync::Arc};

#[derive(Serialize)]
pub struct World {
    pub name: String,
    pub active: bool,
    /// Chosen but not generated yet.
    pub pending: bool,
    pub size: u64,
    pub modified: Option<i64>,
    /// Bukkit keeps these dimensions in folders of their own.
    pub companions: Vec<String>,
}

pub fn active_name(dir: &Path) -> String {
    properties::read(dir).get("level-name").cloned().filter(|n| !n.is_empty()).unwrap_or_else(|| "world".into())
}

fn companions(dir: &Path, name: &str) -> Vec<String> {
    ["_nether", "_the_end"].iter().map(|s| format!("{name}{s}")).filter(|n| dir.join(n).is_dir()).collect()
}

pub fn list(cfg: &ServerConfig) -> Result<Vec<World>> {
    let active = active_name(&cfg.dir);
    let mut names: Vec<String> = std::fs::read_dir(&cfg.dir)?
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let all = names.clone();
    names.retain(|n| !["_nether", "_the_end"].iter().any(|s| n.strip_suffix(s).is_some_and(|b| all.iter().any(|a| a == b))));
    let pending = !names.contains(&active);
    if pending {
        names.insert(0, active.clone());
    }
    Ok(names
        .into_iter()
        .map(|n| {
            let comp = companions(&cfg.dir, &n);
            let modified = std::fs::metadata(cfg.dir.join(&n).join("level.dat")).and_then(|m| m.modified()).ok();
            World {
                active: n == active,
                pending: pending && n == active,
                size: std::iter::once(&n).chain(&comp).map(|w| filesystem::dir_size(&cfg.dir.join(w))).sum(),
                modified: modified.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64),
                companions: comp,
                name: n,
            }
        })
        .collect())
}

/// Every world change needs the server stopped: Minecraft holds these files.
fn stopped(core: &Core, id: &str) -> Result<ServerConfig> {
    if !registry::runtime(core, id)?.status().is_idle() || core.job_running(id) {
        return Err(AppError::new("state", "Stop the server before changing its worlds."));
    }
    registry::get(core, id)
}

fn folder(cfg: &ServerConfig, name: &str) -> Result<PathBuf> {
    filesystem::valid_name(name)?;
    let p = filesystem::resolve(&cfg.dir, name)?;
    if !p.join("level.dat").is_file() {
        return Err(AppError::not_found("That world"));
    }
    Ok(p)
}

pub fn activate(core: &Core, id: &str, name: &str) -> Result<()> {
    let cfg = stopped(core, id)?;
    folder(&cfg, name)?;
    properties::write(&cfg.dir, &[("level-name".into(), name.into())])
}

/// Point the server at a new world; Minecraft generates it on the next start.
pub fn create(core: &Core, id: &str, name: &str, seed: &str, level_type: &str) -> Result<()> {
    let cfg = stopped(core, id)?;
    filesystem::valid_name(name)?;
    if cfg.dir.join(name).exists() {
        return Err(AppError::new("exists", "A folder with that name already exists."));
    }
    properties::write(&cfg.dir, &[("level-name".into(), name.into()), ("level-seed".into(), seed.trim().into()), ("level-type".into(), level_type.into())])
}

pub fn rename(core: &Core, id: &str, from: &str, to: &str) -> Result<()> {
    let cfg = stopped(core, id)?;
    folder(&cfg, from)?;
    filesystem::valid_name(to)?;
    let extra = companions(&cfg.dir, from);
    filesystem::rename(&cfg.dir, from, to)?;
    for c in extra {
        filesystem::rename(&cfg.dir, &c, &c.replacen(from, to, 1))?;
    }
    if active_name(&cfg.dir) == from {
        properties::write(&cfg.dir, &[("level-name".into(), to.into())])?;
    }
    Ok(())
}

/// Import a world from a folder or ZIP, wherever its level.dat sits inside.
pub fn import(core: &Core, id: &str, source: &str, name: &str) -> Result<()> {
    let cfg = stopped(core, id)?;
    filesystem::valid_name(name)?;
    let to = cfg.dir.join(name);
    if to.exists() {
        return Err(AppError::new("exists", "A folder with that name already exists."));
    }
    let src = Path::new(source);
    let staging = cfg.dir.join(format!(".world-{}", uuid::Uuid::new_v4().simple()));
    let r = (|| {
        let base = if src.is_file() {
            filesystem::unzip(src, &staging)?;
            staging.clone()
        } else {
            src.to_path_buf()
        };
        let level = walkdir::WalkDir::new(&base)
            .max_depth(4)
            .sort_by_file_name()
            .into_iter()
            .flatten()
            .find(|e| e.file_name() == "level.dat")
            .ok_or_else(|| AppError::new("not_a_world", "No Minecraft world was found there."))?;
        filesystem::copy_dir(level.path().parent().unwrap(), &to, &|r| r != "session.lock")
    })();
    let _ = std::fs::remove_dir_all(&staging);
    r.inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&to);
    })
}

pub fn export(core: &Core, id: &str, name: &str, dest: &str) -> Result<()> {
    let cfg = stopped(core, id)?;
    folder(&cfg, name)?;
    let mut keep = vec![name.to_string()];
    keep.extend(companions(&cfg.dir, name));
    filesystem::zip_dir(&cfg.dir, Path::new(dest), 6, &|r| keep.iter().any(|k| r == k || r.starts_with(&format!("{k}/"))) && !r.ends_with("session.lock"), &mut |_| Ok(()))?;
    Ok(())
}

/// Delete a world's folders, after a backup. With `seed`, it is regenerated.
pub async fn remove(core: &Arc<Core>, id: &str, name: &str, seed: Option<String>) -> Result<()> {
    let cfg = stopped(core, id)?;
    folder(&cfg, name)?;
    let active = active_name(&cfg.dir) == name;
    if seed.is_none() && active {
        return Err(AppError::invalid("This world is in use. Switch to another world first, or reset it."));
    }
    let cancel = core.begin_job(id)?;
    registry::publish(core, id);
    let r = async {
        crate::backups::create_inner(core, &cfg, false, if seed.is_some() { "pre_reset" } else { "pre_delete" }, &cancel).await?;
        let mut all = companions(&cfg.dir, name);
        all.push(name.to_string());
        let dir = cfg.dir.clone();
        tokio::task::spawn_blocking(move || filesystem::delete(&dir, &all)).await??;
        if let Some(s) = seed {
            properties::write(&cfg.dir, &[("level-seed".into(), s.trim().into())])?;
        }
        Ok(())
    }
    .await;
    core.end_job(id);
    registry::publish(core, id);
    r
}
