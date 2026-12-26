//! Creating, verifying, restoring and expiring backups.

use crate::{
    core::Core,
    downloads::sha256_file,
    error::{AppError, Result},
    filesystem,
    processes::console::Stream,
    servers::{lifecycle, model::{ServerConfig, Status}, registry, runtime::Runtime, worlds},
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    pub server_id: String,
    pub server_name: String,
    pub name: String,
    pub created_at: String,
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub software: String,
    pub version: String,
    pub world_only: bool,
    /// manual, scheduled, pre_update, pre_reset, pre_delete or pre_restore.
    pub trigger: String,
    /// Configuration at the time, so a backup can become a new server.
    pub config: ServerConfig,
}

#[derive(Serialize)]
pub struct BackupView {
    #[serde(flatten)]
    pub backup: Backup,
    pub missing: bool,
}

pub fn list(core: &Core, server: Option<&str>) -> Result<Vec<BackupView>> {
    let v: Vec<Backup> = core.db.docs("SELECT data FROM backups WHERE ?1 IS NULL OR server_id=?1 ORDER BY created_at DESC", params![server])?;
    Ok(v.into_iter().map(|b| BackupView { missing: !b.path.is_file(), backup: b }).collect())
}

pub fn get(core: &Core, id: &str) -> Result<Backup> {
    core.db.docs("SELECT data FROM backups WHERE id=?1", [id])?.into_iter().next().ok_or_else(|| AppError::not_found("That backup"))
}

fn included(rel: &str, worlds: Option<&[String]>) -> bool {
    if rel.ends_with("session.lock") || rel.ends_with(".tmp") || rel.starts_with(".world-") {
        return false;
    }
    match worlds {
        Some(w) => w.iter().any(|w| rel == w || rel.starts_with(&format!("{w}/"))),
        None => !matches!(rel, "logs" | "crash-reports" | "cache" | "backups"),
    }
}

/// User-facing entry point: runs as the server's one job.
pub async fn create(core: &Arc<Core>, id: &str, world_only: bool, trigger: &str) -> Result<Backup> {
    let rt = registry::runtime(core, id)?;
    if !rt.status().is_idle() && rt.status() != Status::Running {
        return Err(AppError::new("state", "Wait until the server has finished starting or stopping."));
    }
    let cfg = registry::get(core, id)?;
    if cfg.launch.is_none() {
        return Err(AppError::new("state", "This server has not finished installing."));
    }
    let cancel = core.begin_job(id)?;
    registry::publish(core, id);
    let r = create_inner(core, &cfg, world_only, trigger, &cancel).await;
    core.end_job(id);
    registry::publish(core, id);
    if r.is_ok() {
        if let Err(e) = expire(core, &cfg) {
            log::warn!("could not remove old backups: {e}");
        }
    }
    r
}

/// Ask a running server to write everything and hold still.
async fn pause_saving(rt: &Runtime) -> Result<()> {
    let saved = rt.saved.notified();
    tokio::pin!(saved);
    saved.as_mut().enable();
    lifecycle::write_line(rt, "save-off")?;
    lifecycle::write_line(rt, "save-all flush")?;
    if tokio::time::timeout(Duration::from_secs(90), saved).await.is_err() {
        let _ = lifecycle::write_line(rt, "save-on");
        return Err(AppError::new("save", "The server did not confirm that the world was saved, so no backup was made. Stop the server and try again."));
    }
    Ok(())
}

/// Does the work without claiming the job slot, for callers that hold it.
pub async fn create_inner(core: &Arc<Core>, cfg: &ServerConfig, world_only: bool, trigger: &str, cancel: &CancellationToken) -> Result<Backup> {
    let rt = registry::runtime(core, &cfg.id)?;
    let running = rt.status() == Status::Running && !cfg.software.is_proxy();
    let names = world_only.then(|| {
        let a = worlds::active_name(&cfg.dir);
        vec![format!("{a}_nether"), format!("{a}_the_end"), a]
    });
    if world_only && !cfg.dir.join(names.as_ref().unwrap().last().unwrap()).is_dir() {
        return Err(AppError::new("no_world", "This server has no world yet."));
    }
    let now = chrono::Local::now();
    let id = uuid::Uuid::new_v4().to_string();
    let folder = core.backup_dir().join(&cfg.id);
    std::fs::create_dir_all(&folder).map_err(|e| AppError::from(e).context("The backup folder could not be created"))?;
    let path = filesystem::free_path(&folder.join(format!("{}.zip", now.format("%Y-%m-%d_%H-%M-%S"))));
    let part = path.with_extension("zip.part");

    if running {
        pause_saving(&rt).await?;
    }
    rt.console.lock().unwrap().push(Stream::System, "Backup started.");
    rt.flush.notify_one();
    let (core2, dir, part2, sid, cancel2) = (core.clone(), cfg.dir.clone(), part.clone(), cfg.id.clone(), cancel.clone());
    let level = core.prefs().compression_level;
    let work = tokio::task::spawn_blocking(move || -> Result<(u64, String)> {
        let total: u64 = walkdir::WalkDir::new(&dir)
            .min_depth(1)
            .into_iter()
            .filter_entry(|e| included(&e.path().strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/"), names.as_deref()))
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum();
        if crate::monitoring::free_space(part2.parent().unwrap()).is_some_and(|f| f < total / 4 + 50_000_000) {
            return Err(AppError::new("disk_full", "There is probably not enough disk space for this backup."));
        }
        let mut last = Instant::now();
        filesystem::zip_dir(&dir, &part2, level, &|r| included(r, names.as_deref()), &mut |done| {
            if cancel2.is_cancelled() {
                return Err(AppError::cancelled());
            }
            if last.elapsed() > Duration::from_millis(150) {
                last = Instant::now();
                core2.emit("backup-progress", &json!({ "id": sid, "done": done, "total": total }));
            }
            Ok(())
        })?;
        Ok((std::fs::metadata(&part2)?.len(), sha256_file(&part2)?))
    })
    .await;
    // Whatever happened, the server must resume saving.
    if running {
        let _ = lifecycle::write_line(&rt, "save-on");
    }
    core.emit("backup-progress", &json!({ "id": cfg.id, "done": 1, "total": 1, "finished": true }));
    let (size, sha256) = match work.map_err(AppError::from).and_then(|r| r) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            rt.console.lock().unwrap().push(Stream::System, &format!("Backup failed: {}", e.message));
            rt.flush.notify_one();
            return Err(e);
        }
    };
    std::fs::rename(&part, &path)?;
    let b = Backup {
        id,
        server_id: cfg.id.clone(),
        server_name: cfg.name.clone(),
        name: match trigger {
            "scheduled" => "Scheduled backup",
            "pre_update" => "Before version change",
            "pre_reset" => "Before world reset",
            "pre_delete" => "Before world deletion",
            "pre_restore" => "Before restore",
            _ => "Manual backup",
        }
        .into(),
        created_at: now.to_utc().to_rfc3339(),
        path,
        size,
        sha256,
        software: cfg.software.label().into(),
        version: cfg.version.clone(),
        world_only,
        trigger: trigger.into(),
        config: cfg.clone(),
    };
    let raw = serde_json::to_string(&b)?;
    core.db.with(|c| c.execute("INSERT INTO backups(id,server_id,created_at,data) VALUES(?1,?2,?3,?4)", params![b.id, b.server_id, b.created_at, raw]))?;
    rt.console.lock().unwrap().push(Stream::System, "Backup finished.");
    rt.flush.notify_one();
    core.emit("backups", &b.server_id);
    Ok(b)
}

pub fn delete(core: &Core, id: &str) -> Result<()> {
    let b = get(core, id)?;
    match std::fs::remove_file(&b.path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    core.db.with(|c| c.execute("DELETE FROM backups WHERE id=?1", [id]))?;
    core.emit("backups", &b.server_id);
    Ok(())
}

/// Which backups a policy no longer keeps. Only automatic, scheduled ones are
/// ever removed: anything a person or a safety step made stays.
fn to_expire(all: &[Backup], max_count: u32, max_bytes: u64) -> Vec<String> {
    let mut used: u64 = all.iter().filter(|b| b.trigger != "scheduled").map(|b| b.size).sum();
    let mut out = vec![];
    for (i, b) in all.iter().filter(|b| b.trigger == "scheduled").enumerate() {
        used += b.size;
        // The newest scheduled backup always survives.
        if i > 0 && (i >= max_count as usize || (max_bytes > 0 && used > max_bytes)) {
            used -= b.size;
            out.push(b.id.clone());
        }
    }
    out
}

fn expire(core: &Core, cfg: &ServerConfig) -> Result<()> {
    let all: Vec<Backup> = list(core, Some(&cfg.id))?.into_iter().map(|v| v.backup).collect();
    let p = &cfg.backup_policy;
    for id in to_expire(&all, p.max_count, p.max_total_gb as u64 * 1024 * 1024 * 1024) {
        delete(core, &id)?;
    }
    Ok(())
}

/// Compare the file with the hash taken when it was made, then read it all.
pub async fn verify(core: &Core, id: &str) -> Result<()> {
    let b = get(core, id)?;
    tokio::task::spawn_blocking(move || {
        if !b.path.is_file() {
            return Err(AppError::not_found("The backup file"));
        }
        if sha256_file(&b.path)? != b.sha256 {
            return Err(AppError::new("damaged", "This backup has changed since it was made and should not be trusted."));
        }
        read_through(&b.path)
    })
    .await?
}

fn read_through(p: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(p)?))?;
    for i in 0..z.len() {
        // Reading to the end makes the library check each entry's CRC.
        std::io::copy(&mut z.by_index(i)?, &mut std::io::sink()).map_err(|_| AppError::new("damaged", "This backup is damaged."))?;
    }
    Ok(())
}

pub async fn restore(core: &Arc<Core>, id: &str) -> Result<()> {
    let b = get(core, id)?;
    let cfg = registry::get(core, &b.server_id)?;
    verify(core, id).await?;
    let cancel = core.begin_job(&cfg.id)?;
    if let Err(e) = registry::transition(core, &cfg.id, Status::Updating) {
        core.end_job(&cfg.id);
        return Err(e);
    }
    let r = async {
        let safety = create_inner(core, &cfg, false, "pre_restore", &cancel).await?;
        let (dir, src, world_only) = (cfg.dir.clone(), b.path.clone(), b.world_only);
        tokio::task::spawn_blocking(move || swap_in(&dir, &src, world_only))
            .await?
            .map_err(|e| e.context(&format!("The restore did not complete. Your previous files are safe in the backup \"{}\" from just now", safety.name)))?;
        if !b.world_only {
            // Files and launch settings belong together.
            registry::update(core, &cfg.id, |c| {
                (c.software, c.version, c.build) = (b.config.software, b.config.version.clone(), b.config.build.clone());
                (c.launch, c.required_java, c.port) = (b.config.launch.clone(), b.config.required_java, b.config.port);
                Ok(())
            })?;
        }
        Ok(())
    }
    .await;
    core.end_job(&cfg.id);
    registry::transition(core, &cfg.id, Status::Stopped)?;
    r
}

/// Unpack next to the live files first, so nothing is removed until the whole
/// archive is known to extract.
fn swap_in(dir: &Path, archive: &Path, world_only: bool) -> Result<()> {
    let staging = dir.with_file_name(format!(".restore-{}", uuid::Uuid::new_v4().simple()));
    let r = (|| {
        filesystem::unzip(archive, &staging)?;
        let names: Vec<_> = std::fs::read_dir(&staging)?.flatten().map(|e| e.file_name()).collect();
        for e in std::fs::read_dir(dir)?.flatten() {
            let name = e.file_name();
            let text = name.to_string_lossy();
            if names.contains(&name) || (!world_only && included(&text, None)) {
                if e.path().is_dir() { std::fs::remove_dir_all(e.path())? } else { std::fs::remove_file(e.path())? }
            }
        }
        for n in names {
            std::fs::rename(staging.join(&n), dir.join(&n))?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    r
}

/// Turn a full backup into a separate server.
pub async fn restore_as_new(core: &Arc<Core>, id: &str, name: &str) -> Result<String> {
    let b = get(core, id)?;
    if b.world_only {
        return Err(AppError::invalid("Only full backups can become a new server."));
    }
    verify(core, id).await?;
    let mut cfg = b.config.clone();
    cfg.name = registry::valid_server_name(name)?;
    cfg.id = uuid::Uuid::new_v4().to_string();
    cfg.dir = registry::new_dir(&core.server_dir(), &cfg.name);
    (cfg.owns_dir, cfg.start_with_app, cfg.last_started_at) = (true, false, None);
    cfg.created_at = chrono::Utc::now().to_rfc3339();
    let (src, to) = (b.path.clone(), cfg.dir.clone());
    tokio::task::spawn_blocking(move || {
        filesystem::unzip(&src, &to).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&to);
        })
    })
    .await??;
    registry::set_port(&mut cfg, crate::servers::install::next_port(core)?)?;
    registry::insert(core, &cfg, Status::Stopped)?;
    Ok(cfg.id)
}

/// Runs due scheduled backups, one at a time.
pub async fn scheduler(core: Arc<Core>) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    // Do not retry a failing backup every minute.
    let mut failed: std::collections::HashMap<String, Instant> = Default::default();
    tick.tick().await;
    loop {
        tick.tick().await;
        for cfg in registry::all(&core).unwrap_or_default() {
            let Ok(rt) = registry::runtime(&core, &cfg.id) else { continue };
            let p = &cfg.backup_policy;
            let ready = rt.status() == Status::Running || rt.status().is_idle();
            if !p.enabled || cfg.launch.is_none() || !ready || core.job_running(&cfg.id) || failed.get(&cfg.id).is_some_and(|t| t.elapsed() < Duration::from_secs(3600)) {
                continue;
            }
            let last = list(&core, Some(&cfg.id)).unwrap_or_default().into_iter().find(|b| b.backup.trigger == "scheduled").map(|b| b.backup.created_at);
            if !due(last.as_deref(), cfg.last_started_at.as_deref(), p.every_hours, rt.status() == Status::Running) {
                continue;
            }
            match create(&core, &cfg.id, p.world_only, "scheduled").await {
                Ok(_) => {
                    failed.remove(&cfg.id);
                }
                Err(e) => {
                    log::error!("scheduled backup of {}: {e}", cfg.name);
                    failed.insert(cfg.id.clone(), Instant::now());
                    core.notify("Scheduled backup failed", &format!("{}: {}", cfg.name, e.message));
                }
            }
        }
    }
}

/// Skip idle servers that nobody has started since their last backup.
fn due(last: Option<&str>, started: Option<&str>, every_hours: u32, running: bool) -> bool {
    let parse = |s: &str| chrono::DateTime::parse_from_rfc3339(s).ok();
    let Some(started) = started.and_then(parse) else { return false };
    match last.and_then(parse) {
        None => true,
        Some(l) => (chrono::Utc::now() - l.to_utc()).num_minutes() >= every_hours as i64 * 60 && (running || started > l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(id: &str, trigger: &str, size: u64) -> Backup {
        let config = serde_json::from_value(json!({ "id": "s", "name": "S", "software": "vanilla", "version": "1", "dir": "/s", "min_ram_mb": 1, "max_ram_mb": 1, "port": 1, "created_at": "" })).unwrap();
        Backup { id: id.into(), server_id: "s".into(), server_name: "S".into(), name: String::new(), created_at: String::new(), path: "".into(), size, sha256: String::new(), software: String::new(), version: String::new(), world_only: false, trigger: trigger.into(), config }
    }

    #[test]
    fn retention_spares_manual_and_newest() {
        let all = [b("a", "scheduled", 10), b("m", "manual", 10), b("b", "scheduled", 10), b("c", "scheduled", 10)];
        assert_eq!(to_expire(&all, 2, 0), ["c"]);
        assert_eq!(to_expire(&all, 10, 25), ["b", "c"]);
        assert!(to_expire(&all[..2], 1, 1).is_empty());
    }

    #[test]
    fn filters() {
        assert!(included("world/region/r.mca", None));
        assert!(!included("world/session.lock", None));
        assert!(!included("logs", None));
        let w = ["world".to_string()];
        assert!(included("world/level.dat", Some(&w)));
        assert!(!included("world_old", Some(&w)));
        assert!(!included("plugins", Some(&w)));
    }

    #[test]
    fn schedule() {
        let ago = |h| (chrono::Utc::now() - chrono::Duration::hours(h)).to_rfc3339();
        assert!(!due(None, None, 24, false));
        assert!(due(None, Some(&ago(1)), 24, false));
        assert!(due(Some(&ago(25)), Some(&ago(50)), 24, true));
        assert!(!due(Some(&ago(25)), Some(&ago(50)), 24, false));
        assert!(!due(Some(&ago(2)), Some(&ago(1)), 24, true));
    }
}
