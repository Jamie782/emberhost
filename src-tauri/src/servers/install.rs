//! Creating servers and changing their software version.

use super::{
    model::{Launch, PendingInstall, ServerConfig, Software, Status},
    properties,
    registry::{self, transition},
};
use crate::{
    core::Core,
    downloads,
    error::{AppError, Result},
    java,
    providers::{self, Kind},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};
use tokio::{io::AsyncBufReadExt, process::Command};
use tokio_util::sync::CancellationToken;

/// Order matches the list shown while installing.
pub const STEPS: [&str; 7] = ["directory", "java", "download", "verify", "dependencies", "configuration", "finish"];

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Path of a PNG chosen by the user.
    pub icon: Option<String>,
    /// Parent folder; the server gets its own folder inside.
    pub parent_dir: Option<String>,
    pub software: Software,
    pub version: String,
    pub build: Option<String>,
    pub custom_jar: Option<String>,
    pub min_ram_mb: u32,
    pub max_ram_mb: u32,
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: String,
    pub port: u16,
    #[serde(default)]
    pub properties: Vec<(String, String)>,
    pub eula_accepted: bool,
}

#[derive(Serialize)]
struct Progress<'a> {
    id: &'a str,
    step: &'a str,
    detail: String,
    done: u64,
    total: Option<u64>,
    /// "running", "done", "failed" or "cancelled".
    state: &'a str,
    error: Option<String>,
}

struct Reporter {
    core: Arc<Core>,
    id: String,
    step: std::sync::Mutex<&'static str>,
}

impl Reporter {
    fn step(&self, step: &'static str, detail: impl Into<String>) {
        *self.step.lock().unwrap() = step;
        self.send("running", detail.into(), 0, None, None);
    }
    fn bytes(&self, done: u64, total: Option<u64>) {
        self.send("running", String::new(), done, total, None);
    }
    fn send(&self, state: &str, detail: String, done: u64, total: Option<u64>, error: Option<String>) {
        let step = *self.step.lock().unwrap();
        self.core.emit("progress", &Progress { id: &self.id, step, detail, done, total, state, error });
    }
}

pub fn valid_properties(list: &[(String, String)]) -> Result<()> {
    match list.iter().find(|(k, _)| !properties::valid_key(k)) {
        Some((k, _)) => Err(AppError::invalid(format!("\"{k}\" is not a valid setting name."))),
        None => Ok(()),
    }
}

/// Record the server and install it in the background. Returns its id.
pub fn create(core: &Arc<Core>, req: CreateRequest) -> Result<String> {
    if !req.eula_accepted && !req.software.is_proxy() {
        return Err(AppError::new("eula", "Accept the Minecraft EULA to create this server."));
    }
    registry::valid_memory(req.min_ram_mb, req.max_ram_mb)?;
    crate::processes::validate_jvm_args(&req.jvm_args)?;
    valid_properties(&req.properties)?;
    if req.port == 0 {
        return Err(AppError::invalid("Choose a port between 1 and 65535."));
    }
    if req.software == Software::Custom {
        let jar = req.custom_jar.as_deref().ok_or_else(|| AppError::invalid("Choose the server JAR to use."))?;
        if !crate::processes::jar_is_valid(Path::new(jar)) {
            return Err(AppError::new("jar", "The chosen file is not a valid JAR."));
        }
    }
    if let Some(i) = &req.icon {
        check_icon(Path::new(i))?;
    }
    let name = registry::valid_server_name(&req.name)?;
    let parent = req.parent_dir.filter(|p| !p.is_empty()).map(PathBuf::from).unwrap_or_else(|| core.server_dir());
    if !parent.is_absolute() {
        return Err(AppError::invalid("Choose a full folder path for the server."));
    }
    let prefs = core.prefs();
    let cfg = ServerConfig {
        id: uuid::Uuid::new_v4().to_string(),
        dir: registry::new_dir(&parent, &name),
        name,
        description: req.description,
        software: req.software,
        version: req.version,
        build: req.build.filter(|b| !b.is_empty()),
        owns_dir: true,
        launch: None,
        java_path: req.java_path.filter(|j| !j.is_empty()),
        required_java: None,
        min_ram_mb: req.min_ram_mb,
        max_ram_mb: req.max_ram_mb,
        jvm_args: req.jvm_args,
        port: req.port,
        auto_restart: prefs.auto_restart,
        start_with_app: false,
        backup_policy: prefs.backup_policy,
        created_at: chrono::Utc::now().to_rfc3339(),
        last_started_at: None,
        pending: Some(PendingInstall { eula_accepted: req.eula_accepted, properties: req.properties, custom_jar: req.custom_jar, icon: req.icon }),
    };
    std::fs::create_dir_all(&cfg.dir).map_err(|e| AppError::from(e).context("The server folder could not be created"))?;
    registry::insert(core, &cfg, Status::Installing)?;
    run(core, cfg.id.clone())?;
    Ok(cfg.id)
}

/// Try a failed or cancelled installation again.
pub fn retry(core: &Arc<Core>, id: &str) -> Result<()> {
    let cfg = registry::get(core, id)?;
    if cfg.pending.is_none() {
        return Err(AppError::invalid("This server is already installed."));
    }
    transition(core, id, Status::Installing)?;
    run(core, id.into())
}

fn run(core: &Arc<Core>, id: String) -> Result<()> {
    let cancel = core.begin_job(&id)?;
    let core = core.clone();
    tokio::spawn(async move {
        let rep = Reporter { core: core.clone(), id: id.clone(), step: std::sync::Mutex::new("directory") };
        let result = install(&core, &id, &rep, &cancel).await;
        core.end_job(&id);
        finish(&core, &id, &rep, result);
    });
    Ok(())
}

fn finish(core: &Core, id: &str, rep: &Reporter, result: Result<()>) {
    let next = if result.is_ok() { Status::Stopped } else { Status::Failed };
    if let Err(e) = transition(core, id, next) {
        log::error!("after install: {e}");
    }
    match result {
        Ok(()) => rep.send("done", String::new(), 1, Some(1), None),
        Err(e) if e.code == "cancelled" => rep.send("cancelled", String::new(), 0, None, None),
        Err(e) => {
            log::error!("installation of {id} failed: {e}");
            rep.send("failed", String::new(), 0, None, Some(e.message));
        }
    }
}

async fn install(core: &Arc<Core>, id: &str, rep: &Reporter, cancel: &CancellationToken) -> Result<()> {
    let cfg = registry::get(core, id)?;
    let pending = cfg.pending.clone().unwrap_or_default();
    rep.step("directory", cfg.dir.to_string_lossy());
    tokio::fs::create_dir_all(&cfg.dir).await?;

    let (launch, required, build) = if cfg.software == Software::Custom {
        let src = PathBuf::from(pending.custom_jar.clone().unwrap_or_default());
        rep.step("java", "");
        let required = jar_java(&src);
        ensure_java(core, &cfg, required, rep, cancel).await?;
        rep.step("download", "Copying your JAR");
        tokio::fs::copy(&src, cfg.dir.join("server.jar")).await?;
        (Launch::Jar { path: "server.jar".into() }, required, None)
    } else {
        software(core, &cfg, rep, cancel).await?
    };

    rep.step("configuration", "");
    if !cfg.software.is_proxy() {
        let mut props = pending.properties.clone();
        props.retain(|(k, _)| k != "server-port");
        props.push(("server-port".into(), cfg.port.to_string()));
        properties::write(&cfg.dir, &props)?;
        if pending.eula_accepted {
            accept_eula(&cfg.dir)?;
        }
    } else if !cfg.dir.join("velocity.toml").exists() {
        velocity_defaults(core, &cfg, &launch, required, cancel).await?;
    }
    if let Some(i) = &pending.icon {
        tokio::fs::copy(i, cfg.dir.join("server-icon.png")).await?;
    }
    if cancel.is_cancelled() {
        return Err(AppError::cancelled());
    }
    rep.step("finish", "");
    registry::update(core, id, |c| {
        c.launch = Some(launch);
        c.required_java = required;
        c.build = build.or(c.build.take());
        c.pending = None;
        Ok(())
    })?;
    Ok(())
}

/// Consent is recorded exactly the way Mojang's server expects it.
pub fn accept_eula(dir: &Path) -> Result<()> {
    let text = format!("# Accepted by the user in EmberHost on {}\n# https://aka.ms/MinecraftEULA\neula=true\n", chrono::Utc::now().to_rfc3339());
    crate::filesystem::write_atomic(&dir.join("eula.txt"), text.as_bytes())
}

/// Velocity writes its configuration on first run, so run it once to get the
/// real defaults, then set the port the user chose.
async fn velocity_defaults(core: &Arc<Core>, cfg: &ServerConfig, launch: &Launch, required: Option<u32>, cancel: &CancellationToken) -> Result<()> {
    let Launch::Jar { path } = launch else { return Ok(()) };
    let j = java::pick(core, cfg.java_path.as_deref(), required).await?;
    let mut cmd = Command::new(&j.path);
    cmd.args(["-Xmx512M", "-jar", path]).current_dir(&cfg.dir).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
    crate::processes::hide_window(&mut cmd);
    let mut child = cmd.spawn()?;
    let file = cfg.dir.join("velocity.toml");
    for _ in 0..120 {
        if cancel.is_cancelled() {
            return Err(AppError::cancelled());
        }
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > 0) || child.try_wait()?.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    if let Some(mut i) = child.stdin.take() {
        let _ = tokio::io::AsyncWriteExt::write_all(&mut i, b"shutdown\n").await;
    }
    if tokio::time::timeout(std::time::Duration::from_secs(15), child.wait()).await.is_err() {
        child.kill().await?;
    }
    registry::set_port(&mut cfg.clone(), cfg.port)
}

async fn ensure_java(core: &Arc<Core>, cfg: &ServerConfig, required: Option<u32>, rep: &Reporter, cancel: &CancellationToken) -> Result<java::JavaRuntime> {
    match java::pick(core, cfg.java_path.as_deref(), required).await {
        Ok(j) => Ok(j),
        Err(e) if e.code == "java_missing" => {
            let major = match required {
                // Adoptium no longer ships 16; 17 runs the one release that asks for it.
                Some(16) => 17,
                Some(r) => r,
                None => java::available(core).await?.into_iter().max().unwrap_or(21),
            };
            rep.step("java", format!("Downloading Java {major}"));
            java::install(core, major, cancel, &|d, t| rep.bytes(d, t)).await
        }
        Err(e) => Err(e),
    }
}

async fn software(core: &Arc<Core>, cfg: &ServerConfig, rep: &Reporter, cancel: &CancellationToken) -> Result<(Launch, Option<u32>, Option<String>)> {
    rep.step("java", "");
    let art = tokio::select! {
        _ = cancel.cancelled() => return Err(AppError::cancelled()),
        a = providers::resolve(core, cfg.software, &cfg.version, cfg.build.as_deref()) => a?,
    };
    let java = ensure_java(core, cfg, art.java, rep, cancel).await?;

    let installer = !matches!(art.kind, Kind::ServerJar(_));
    let file = match &art.kind {
        Kind::ServerJar(name) => cfg.dir.join(name),
        _ => core.cache_dir().join(format!("installer-{}.jar", cfg.id)),
    };
    rep.step("download", format!("{} {}", cfg.software.label(), cfg.version));
    downloads::fetch(core, &art.url, &file, art.checksum.as_ref(), cancel, &|d, t| rep.bytes(d, t)).await?;
    rep.step(
        "verify",
        match &art.checksum {
            Some(c) => format!("{} checksum matches", c.label()),
            None => "No published checksum; file structure checked".into(),
        },
    );
    if !crate::processes::jar_is_valid(&file) {
        let _ = std::fs::remove_file(&file);
        return Err(AppError::new("jar", "The downloaded file is not a valid JAR."));
    }

    rep.step("dependencies", if installer { "Running the official installer" } else { "" });
    let launch = match &art.kind {
        Kind::ServerJar(name) => Launch::Jar { path: name.clone() },
        Kind::QuiltInstaller { loader } => {
            let args = ["install", "server", &cfg.version, loader, "--download-server", "--install-dir=."];
            run_installer(&java, &file, &args, &cfg.dir, rep, cancel).await?;
            Launch::Jar { path: "quilt-server-launch.jar".into() }
        }
        Kind::ForgeInstaller | Kind::NeoforgeInstaller => {
            run_installer(&java, &file, &["--installServer"], &cfg.dir, rep, cancel).await?;
            find_forge_launch(&cfg.dir, art.build.as_deref().unwrap_or(""))
                .ok_or_else(|| AppError::new("installer", "The installer finished but left no way to start the server."))?
        }
    };
    if installer {
        let _ = std::fs::remove_file(&file);
    }
    let (Launch::Jar { path } | Launch::ArgsFile { path }) = &launch;
    if !cfg.dir.join(path).is_file() {
        return Err(AppError::new("installer", format!("The installation did not produce {path}.")));
    }
    Ok((launch, art.java, art.build))
}

async fn run_installer(java: &java::JavaRuntime, jar: &Path, args: &[&str], dir: &Path, rep: &Reporter, cancel: &CancellationToken) -> Result<()> {
    let mut cmd = Command::new(&java.path);
    cmd.arg("-jar").arg(jar).args(args).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    crate::processes::hide_window(&mut cmd);
    let mut child = cmd.spawn()?;
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).split(b'\n');
    let mut tail: Vec<String> = vec![];
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                child.kill().await?;
                return Err(AppError::cancelled());
            }
            l = lines.next_segment() => match l? {
                Some(l) => {
                    let l = String::from_utf8_lossy(&l).trim().to_string();
                    if !l.is_empty() {
                        rep.step("dependencies", l.chars().take(120).collect::<String>());
                        tail.push(l);
                        if tail.len() > 5 { tail.remove(0); }
                    }
                }
                None => break,
            }
        }
    }
    if !child.wait().await?.success() {
        return Err(AppError::new("installer", format!("The installer failed: {}", tail.join(" / "))));
    }
    Ok(())
}

pub fn find_forge_launch(dir: &Path, build: &str) -> Option<Launch> {
    let args = if cfg!(windows) { "win_args.txt" } else { "unix_args.txt" };
    for base in ["libraries/net/neoforged/neoforge", "libraries/net/minecraftforge/forge"] {
        let mut found: Vec<String> = std::fs::read_dir(dir.join(base))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join(args).is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        found.sort_by(|a, b| providers::cmp(b, a));
        // After an upgrade the old version's files remain; prefer the new one.
        if let Some(v) = found.iter().find(|v| !build.is_empty() && v.ends_with(build)).or(found.first()) {
            return Some(Launch::ArgsFile { path: format!("{base}/{v}/{args}") });
        }
    }
    let mut jars: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("forge-") && n.ends_with(".jar") && !n.contains("installer"))
        .collect();
    jars.sort();
    jars.pop().map(|path| Launch::Jar { path })
}

/// Java version a vanilla-style JAR declares about itself.
pub fn jar_java(jar: &Path) -> Option<u32> {
    jar_version(jar)?.1
}

pub fn jar_version(jar: &Path) -> Option<(String, Option<u32>)> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
    let v: serde_json::Value = serde_json::from_reader(z.by_name("version.json").ok()?).ok()?;
    Some((v["id"].as_str()?.to_string(), v["java_version"].as_u64().map(|n| n as u32)))
}

/// Minecraft only shows 64 by 64 PNG icons.
pub fn check_icon(p: &Path) -> Result<()> {
    let b = std::fs::read(p)?;
    let ok = b.len() > 24 && b.starts_with(b"\x89PNG\r\n\x1a\n") && b[16..24] == [0, 0, 0, 64, 0, 0, 0, 64];
    ok.then_some(()).ok_or_else(|| AppError::invalid("The server icon must be a PNG of exactly 64 × 64 pixels."))
}

/// Move an installed server to another version, after backing it up.
pub fn change_version(core: &Arc<Core>, id: &str, software_: Software, version: String, build: Option<String>) -> Result<()> {
    let old = registry::get(core, id)?;
    if software_ == Software::Custom || software_.is_proxy() != old.software.is_proxy() {
        return Err(AppError::invalid("That change is not possible. Create a new server instead."));
    }
    let cancel = core.begin_job(id)?;
    if let Err(e) = transition(core, id, Status::Updating) {
        core.end_job(id);
        return Err(e);
    }
    let (core, id) = (core.clone(), id.to_string());
    tokio::spawn(async move {
        let rep = Reporter { core: core.clone(), id: id.clone(), step: std::sync::Mutex::new("directory") };
        let mut failed_safely = false;
        let result = async {
            rep.step("directory", "Backing up first");
            crate::backups::create_inner(&core, &old, false, "pre_update", &cancel).await?;
            let mut next = old.clone();
            (next.software, next.version, next.build) = (software_, version, build.filter(|b| !b.is_empty()));
            next.java_path = None;
            let r = software(&core, &next, &rep, &cancel).await;
            // The registry still points at the old version until this succeeds.
            failed_safely = r.is_err();
            let (launch, required, build) = r?;
            registry::update(&core, &id, |c| {
                (c.software, c.version, c.build) = (next.software, next.version, build);
                (c.launch, c.required_java, c.java_path) = (Some(launch), required, None);
                Ok(())
            })
        }
        .await;
        core.end_job(&id);
        match result {
            Ok(_) => finish(&core, &id, &rep, Ok(())),
            Err(e) => {
                let _ = transition(&core, &id, Status::Stopped);
                let state = if e.code == "cancelled" { "cancelled" } else { "failed" };
                rep.send(state, String::new(), 0, None, Some(e.message));
                core.emit("job-note", &json!({ "id": id, "unchanged": failed_safely }));
            }
        }
    });
    Ok(())
}

/// Copy a stopped server, world included.
pub async fn duplicate(core: &Arc<Core>, id: &str, name: &str) -> Result<String> {
    let src = registry::get(core, id)?;
    if !registry::runtime(core, id)?.status().is_idle() || src.launch.is_none() {
        return Err(AppError::new("state", "Stop the server before duplicating it."));
    }
    let name = registry::valid_server_name(name)?;
    let _t = core.begin_job(id)?;
    registry::publish(core, id);
    let result = async {
        let mut cfg = src.clone();
        cfg.id = uuid::Uuid::new_v4().to_string();
        cfg.dir = registry::new_dir(src.dir.parent().unwrap_or(&core.server_dir()), &name);
        cfg.owns_dir = true;
        cfg.name = name;
        cfg.last_started_at = None;
        cfg.start_with_app = false;
        cfg.created_at = chrono::Utc::now().to_rfc3339();
        let (from, to) = (src.dir.clone(), cfg.dir.clone());
        tokio::task::spawn_blocking(move || {
            crate::filesystem::copy_dir(&from, &to, &|r| !r.ends_with("session.lock") && r != "logs" && r != "crash-reports").inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&to);
            })
        })
        .await??;
        registry::set_port(&mut cfg, next_port(core)?)?;
        registry::insert(core, &cfg, Status::Stopped)?;
        Ok(cfg.id)
    }
    .await;
    core.end_job(id);
    registry::publish(core, id);
    result
}

/// First port no EmberHost server uses and nothing else is listening on.
pub fn next_port(core: &Core) -> Result<u16> {
    let used: Vec<u16> = registry::all(core)?.iter().map(|c| c.port).collect();
    (core.prefs().default_port..=65535)
        .take(2000)
        .find(|p| !used.contains(p) && crate::processes::port_free(*p))
        .ok_or_else(|| AppError::new("port", "No free port was found."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_launch_prefers_requested_build() {
        let d = tempfile::tempdir().unwrap();
        let args = if cfg!(windows) { "win_args.txt" } else { "unix_args.txt" };
        for v in ["21.4.10", "21.4.9"] {
            let p = d.path().join("libraries/net/neoforged/neoforge").join(v);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join(args), "").unwrap();
        }
        let path = |b| match find_forge_launch(d.path(), b).unwrap() { Launch::ArgsFile { path } => path, _ => panic!() };
        assert!(path("21.4.9").contains("/21.4.9/"));
        assert!(path("").contains("/21.4.10/"));
    }
}
