//! The persistent list of servers and the view of it the interface sees.

use super::{
    model::{ServerConfig, Status},
    runtime::Runtime,
};
use crate::{
    core::Core,
    error::{AppError, Result},
    processes,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};

#[derive(Debug, Clone, Serialize)]
pub struct ServerView {
    #[serde(flatten)]
    pub config: ServerConfig,
    pub status: Status,
    pub players: usize,
    pub max_players: Option<u32>,
    pub started_at: Option<i64>,
    pub icon: Option<String>,
    pub eula: bool,
    /// Still running from an earlier session, outside EmberHost's control.
    pub orphaned: bool,
    pub missing: bool,
    pub busy: bool,
}

/// Rebuild runtimes at launch. Transitional states cannot survive a restart.
pub fn restore_runtimes(core: &Arc<Core>) -> Result<()> {
    type Row = (String, String, Option<u32>, Option<i64>);
    let rows: Vec<Row> = core.db.with(|c| {
        c.prepare("SELECT id,last_status,pid,pid_started FROM servers")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect()
    })?;
    let mut map = core.runtimes.lock().unwrap();
    for (id, last, pid, started) in rows {
        let status = match last.as_str() {
            "crashed" => Status::Crashed,
            "failed" | "installing" | "updating" => Status::Failed,
            _ => Status::Stopped,
        };
        let rt = Runtime::new(&id, status);
        if let (Some(p), Some(s)) = (pid, started) {
            if processes::is_same_process(p, s as u64) {
                rt.state.lock().unwrap().orphan = Some((p, s as u64));
            }
        }
        map.insert(id, Arc::new(rt));
    }
    Ok(())
}

pub fn runtime(core: &Core, id: &str) -> Result<Arc<Runtime>> {
    core.runtimes.lock().unwrap().get(id).cloned().ok_or_else(|| AppError::not_found("That server"))
}

pub fn get(core: &Core, id: &str) -> Result<ServerConfig> {
    let raw: Option<String> = core.db.with(|c| c.query_row("SELECT config FROM servers WHERE id=?1", [id], |r| r.get(0)).optional())?;
    Ok(serde_json::from_str(&raw.ok_or_else(|| AppError::not_found("That server"))?)?)
}

pub fn all(core: &Core) -> Result<Vec<ServerConfig>> {
    core.db.docs("SELECT config FROM servers ORDER BY position, rowid", [])
}

pub fn insert(core: &Core, cfg: &ServerConfig, status: Status) -> Result<()> {
    let raw = serde_json::to_string(cfg)?;
    core.db.with(|c| {
        c.execute(
            "INSERT INTO servers(id,position,config,last_status) VALUES(?1,(SELECT COALESCE(MAX(position),0)+1 FROM servers),?2,?3)",
            params![cfg.id, raw, status.as_str()],
        )
    })?;
    core.runtimes.lock().unwrap().insert(cfg.id.clone(), Arc::new(Runtime::new(&cfg.id, status)));
    publish(core, &cfg.id);
    Ok(())
}

/// Read, change and store a configuration, then tell the interface.
pub fn update(core: &Core, id: &str, f: impl FnOnce(&mut ServerConfig) -> Result<()>) -> Result<ServerConfig> {
    let mut cfg = get(core, id)?;
    f(&mut cfg)?;
    let raw = serde_json::to_string(&cfg)?;
    core.db.with(|c| c.execute("UPDATE servers SET config=?2 WHERE id=?1", params![id, raw]))?;
    publish(core, id);
    Ok(cfg)
}

/// Move to a new status, enforcing the lifecycle. Returns the old one.
pub fn transition(core: &Core, id: &str, next: Status) -> Result<Status> {
    let rt = runtime(core, id)?;
    let old = {
        let mut st = rt.state.lock().unwrap();
        let old = st.status;
        if old == next {
            return Err(AppError::new("state", format!("The server is already {}.", next.as_str())));
        }
        if !old.can_become(next) {
            return Err(AppError::new("state", format!("The server is {}, so that is not possible right now.", old.as_str())));
        }
        st.status = next;
        old
    };
    core.db.with(|c| c.execute("UPDATE servers SET last_status=?2 WHERE id=?1", params![id, next.as_str()]))?;
    log::debug!("{id}: {} -> {}", old.as_str(), next.as_str());
    publish(core, id);
    Ok(old)
}

pub fn remember_pid(core: &Core, id: &str, pid: Option<(u32, u64)>) {
    let r = core.db.with(|c| {
        c.execute("UPDATE servers SET pid=?2, pid_started=?3 WHERE id=?1", params![id, pid.map(|p| p.0), pid.map(|p| p.1 as i64)])
    });
    if let Err(e) = r {
        log::error!("could not record process id: {e}");
    }
}

pub fn eula_accepted(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("eula.txt"))
        .is_ok_and(|t| super::properties::parse(&t).get("eula").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")))
}

fn icon(dir: &Path) -> Option<String> {
    use base64::Engine;
    let b = std::fs::read(dir.join("server-icon.png")).ok().filter(|b| b.len() < 200_000)?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

pub fn view(core: &Core, config: ServerConfig) -> Result<ServerView> {
    let rt = runtime(core, &config.id)?;
    let props = super::properties::read(&config.dir);
    let st = rt.state.lock().unwrap();
    Ok(ServerView {
        status: st.status,
        players: st.players.len(),
        started_at: st.started_at,
        orphaned: st.orphan.is_some(),
        max_players: props.get("max-players").and_then(|v| v.parse().ok()),
        icon: icon(&config.dir),
        eula: config.software.is_proxy() || eula_accepted(&config.dir),
        missing: !config.dir.is_dir() && st.status != Status::Installing,
        busy: core.job_running(&config.id),
        config,
    })
}

pub fn views(core: &Core) -> Result<Vec<ServerView>> {
    all(core)?.into_iter().map(|c| view(core, c)).collect()
}

pub fn publish(core: &Core, id: &str) {
    if let Ok(v) = get(core, id).and_then(|c| view(core, c)) {
        core.emit("server", &v);
    }
}

#[derive(Debug, Deserialize)]
pub struct Changes {
    pub name: Option<String>,
    pub description: Option<String>,
    pub min_ram_mb: Option<u32>,
    pub max_ram_mb: Option<u32>,
    pub jvm_args: Option<String>,
    /// Empty string means automatic.
    pub java_path: Option<String>,
    pub port: Option<u16>,
    pub auto_restart: Option<bool>,
    pub start_with_app: Option<bool>,
    pub backup_policy: Option<crate::preferences::BackupPolicy>,
}

pub fn valid_server_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 60 || n.chars().any(char::is_control) {
        return Err(AppError::invalid("Give the server a name of 1 to 60 characters."));
    }
    Ok(n.to_string())
}

pub fn valid_memory(min: u32, max: u32) -> Result<()> {
    if min < 128 || max < 256 || min > max {
        return Err(AppError::invalid("Maximum memory must be at least 256 MB and not below the minimum."));
    }
    Ok(())
}

pub fn apply(core: &Core, id: &str, ch: Changes) -> Result<ServerConfig> {
    let port = ch.port;
    let cfg = update(core, id, |c| {
        if let Some(n) = &ch.name {
            c.name = valid_server_name(n)?;
        }
        if let Some(d) = ch.description {
            c.description = d.chars().take(500).collect();
        }
        c.min_ram_mb = ch.min_ram_mb.unwrap_or(c.min_ram_mb);
        c.max_ram_mb = ch.max_ram_mb.unwrap_or(c.max_ram_mb);
        valid_memory(c.min_ram_mb, c.max_ram_mb)?;
        if let Some(a) = ch.jvm_args {
            processes::validate_jvm_args(&a)?;
            c.jvm_args = a.trim().to_string();
        }
        if let Some(j) = ch.java_path {
            c.java_path = Some(j).filter(|j| !j.is_empty());
        }
        if let Some(p) = port {
            if p == 0 {
                return Err(AppError::invalid("Choose a port between 1 and 65535."));
            }
            set_port(c, p)?;
        }
        c.auto_restart = ch.auto_restart.unwrap_or(c.auto_restart);
        c.start_with_app = ch.start_with_app.unwrap_or(c.start_with_app);
        if let Some(b) = ch.backup_policy {
            c.backup_policy = b;
        }
        Ok(())
    })?;
    Ok(cfg)
}

/// The port lives in the server's own configuration; ours mirrors it.
pub fn set_port(cfg: &mut ServerConfig, port: u16) -> Result<()> {
    if cfg.software.is_proxy() {
        let p = cfg.dir.join("velocity.toml");
        if let Ok(text) = std::fs::read_to_string(&p) {
            crate::filesystem::write_atomic(&p, velocity_with_port(&text, port).as_bytes())?;
        }
    } else {
        super::properties::write(&cfg.dir, &[("server-port".into(), port.to_string())])?;
    }
    cfg.port = port;
    Ok(())
}

pub fn velocity_with_port(text: &str, port: u16) -> String {
    static BIND: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#"(?m)^(\s*bind\s*=\s*"[^"]*:)\d+(")"#).unwrap());
    BIND.replace(text, format!("${{1}}{port}${{2}}")).into_owned()
}

/// Pick up a port changed by hand in the server's files.
pub fn sync_port(core: &Core, cfg: &ServerConfig) -> Result<ServerConfig> {
    let found = if cfg.software.is_proxy() {
        std::fs::read_to_string(cfg.dir.join("velocity.toml")).ok().and_then(|t| {
            let line = t.lines().find(|l| l.trim_start().starts_with("bind"))?.trim_end().trim_end_matches('"').to_string();
            line.rsplit(':').next()?.parse::<u16>().ok()
        })
    } else {
        super::properties::read(&cfg.dir).get("server-port").and_then(|p| p.trim().parse().ok())
    };
    match found {
        Some(p) if p != cfg.port && p != 0 => update(core, &cfg.id, |c| {
            c.port = p;
            Ok(())
        }),
        _ => Ok(cfg.clone()),
    }
}

pub fn remove(core: &Core, id: &str, delete_files: bool) -> Result<()> {
    let rt = runtime(core, id)?;
    if !rt.status().is_idle() || core.job_running(id) {
        return Err(AppError::new("state", "Stop the server before removing it."));
    }
    let cfg = get(core, id)?;
    if delete_files && cfg.dir.is_dir() {
        // Never delete a folder that holds another server or EmberHost itself.
        let shared = all(core)?.iter().any(|o| o.id != id && (o.dir.starts_with(&cfg.dir) || cfg.dir.starts_with(&o.dir)));
        if shared || core.data_dir.starts_with(&cfg.dir) || cfg.dir.parent().is_none() || dirs::home_dir().is_some_and(|h| h.starts_with(&cfg.dir)) {
            return Err(AppError::new("forbidden", "This folder contains more than this server, so EmberHost will not delete it."));
        }
        std::fs::remove_dir_all(&cfg.dir)?;
    }
    core.db.with(|c| {
        c.execute("DELETE FROM servers WHERE id=?1", [id])?;
        c.execute("DELETE FROM crashes WHERE server_id=?1", [id])?;
        c.execute("DELETE FROM settings WHERE key IN ('public:' || ?1, 'domains:' || ?1)", [id])?;
        c.execute("DELETE FROM content WHERE server_id=?1", [id])
    })?;
    core.runtimes.lock().unwrap().remove(id);
    core.emit("server-removed", &id);
    Ok(())
}

/// Folder name derived from a server name, unique inside the servers folder.
pub fn new_dir(parent: &Path, name: &str) -> std::path::PathBuf {
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '-' }).collect();
    let slug = slug.trim_matches([' ', '-', '.']).to_string();
    let slug = if crate::filesystem::valid_name(&slug).is_ok() { slug } else { "server".into() };
    crate::filesystem::free_path(&parent.join(slug))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_safe() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(new_dir(d.path(), "../../etc").file_name().unwrap(), "etc");
        assert_eq!(new_dir(d.path(), "NUL").file_name().unwrap(), "server");
        std::fs::create_dir(d.path().join("Survival")).unwrap();
        assert_eq!(new_dir(d.path(), "Survival").file_name().unwrap(), "Survival (2)");
    }

    #[test]
    fn velocity_port() {
        assert_eq!(velocity_with_port("a=1\nbind = \"0.0.0.0:25565\"\n", 7777), "a=1\nbind = \"0.0.0.0:7777\"\n");
    }
}
