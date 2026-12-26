//! Starting, supervising and stopping server processes.

use super::{
    model::{Launch, ServerConfig, Status},
    registry::{self, publish, runtime, transition},
    runtime::{OnlinePlayer, Runtime, StopIntent},
};
use crate::{
    core::Core,
    diagnostics::{self, CrashReport, ExitKind, Finding},
    error::{AppError, Result},
    java,
    processes::{self, console::Stream, log_parser::{self, LogEvent}},
};
use serde_json::json;
use std::{
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::mpsc,
};

/// Stop restarting automatically after this many crashes in the window.
const MAX_AUTO_RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(600);

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

struct Prepared {
    cfg: ServerConfig,
    java: java::JavaRuntime,
    args: Vec<String>,
}

/// Everything that can be checked before launching Java.
async fn preflight(core: &Arc<Core>, id: &str) -> Result<Prepared> {
    let cfg = registry::sync_port(core, &registry::get(core, id)?)?;
    if !cfg.dir.is_dir() {
        return Err(AppError::new("missing_dir", format!("The server's folder is missing: {}", cfg.dir.display())));
    }
    let args = processes::java_args(&cfg, &core.prefs().default_jvm_args)?;
    let (Launch::Jar { path } | Launch::ArgsFile { path }) = cfg.launch.as_ref().unwrap();
    let file = cfg.dir.join(path);
    if !file.is_file() {
        return Err(AppError::new("missing", format!("{path} is missing from the server's folder.")));
    }
    if matches!(cfg.launch, Some(Launch::Jar { .. })) && !processes::jar_is_valid(&file) {
        return Err(AppError::new("jar", format!("{path} is damaged.")));
    }
    if !processes::port_free(cfg.port) {
        return Err(AppError::new("port", format!("Port {} is already in use by another application.", cfg.port)));
    }
    let java = java::pick(core, cfg.java_path.as_deref(), cfg.required_java).await?;
    if let Some(r) = cfg.required_java.filter(|r| java.major < *r) {
        return Err(AppError::new("java", format!("This server needs Java {r}, but it is set to use Java {}.", java.major)));
    }
    Ok(Prepared { cfg, java, args })
}

pub async fn start(core: &Arc<Core>, id: &str) -> Result<()> {
    let rt = runtime(core, id)?;
    {
        let mut st = rt.state.lock().unwrap();
        if let Some((pid, started)) = st.orphan {
            if processes::is_same_process(pid, started) {
                return Err(AppError::new("orphan", "This server is still running from an earlier session. End that process first."));
            }
            st.orphan = None;
        }
    }
    let cfg = registry::get(core, id)?;
    // Not a failure: the interface asks for consent and tries again.
    if cfg.dir.is_dir() && cfg.launch.is_some() && !cfg.software.is_proxy() && !registry::eula_accepted(&cfg.dir) {
        return Err(AppError::new("eula", "Accept the Minecraft EULA before starting this server."));
    }
    if core.job_running(id) {
        return Err(AppError::new("busy", "Wait for the current backup or installation to finish."));
    }
    // From here only one caller can win.
    transition(core, id, Status::Starting)?;
    let _ = diagnostics::dismiss(core, id);
    launch(core, &rt, id).await
}

async fn launch(core: &Arc<Core>, rt: &Arc<Runtime>, id: &str) -> Result<()> {
    let result = match preflight(core, id).await {
        Ok(p) => spawn(core, rt, p),
        Err(e) => Err(e),
    };
    if let Err(e) = &result {
        rt.console.lock().unwrap().push(Stream::System, &format!("Could not start: {}", e.message));
        rt.flush.notify_one();
        let cfg = registry::get(core, id)?;
        let mut found = diagnostics::finding(&e.code, vec![]).unwrap_or(Finding { id: e.code.clone(), cause: String::new(), fix: "Correct the problem, then try again.".into(), lines: vec![] });
        found.cause = e.message.clone();
        if e.code == "java_missing" {
            found.fix = "Download the matching Java version in Settings, Java.".into();
        }
        report(core, rt, &cfg, ExitKind::FailedStart, None, vec![found], None);
        rt.state.lock().unwrap().intent = StopIntent::None;
        // Someone may have pressed Stop while the checks were running.
        transition(core, id, Status::Failed).or_else(|_| transition(core, id, Status::Stopped))?;
        rt.exited.notify_waiters();
    }
    result
}

fn spawn(core: &Arc<Core>, rt: &Arc<Runtime>, p: Prepared) -> Result<()> {
    let Prepared { cfg, java, args } = p;
    let mut cmd = Command::new(&java.path);
    cmd.args(&args).current_dir(&cfg.dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(false);
    processes::hide_window(&mut cmd);
    // A terminal's Ctrl+C must reach EmberHost, not the servers under it.
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.spawn().map_err(|e| AppError::from(e).context("Java could not be started"))?;
    let pid = child.id();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let mut stdin = child.stdin.take().expect("stdin is piped");
    tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                break;
            }
        }
    });
    {
        let mut st = rt.state.lock().unwrap();
        st.pid = pid;
        st.stdin = Some(tx);
        st.started_at = Some(now());
        (st.ready, st.fault) = (false, false);
        st.players.clear();
        (st.tps, st.mspt) = (None, None);
        // A stop that arrived during preflight must still be honoured.
        if st.intent == StopIntent::Restart {
            st.intent = StopIntent::None;
        }
        if st.intent == StopIntent::Graceful {
            if let Some(s) = &st.stdin {
                let _ = s.send(format!("{}\n", cfg.software.stop_command()));
            }
        }
    }
    rt.history.lock().unwrap().restart();
    if let Some(pid) = pid {
        registry::remember_pid(core, &cfg.id, processes::start_time(pid).map(|t| (pid, t)));
    }
    rt.console.lock().unwrap().push(Stream::System, &format!("Starting {} {} with Java {} ({} MB)", cfg.software.label(), cfg.version, java.version, cfg.max_ram_mb));
    let at = chrono::Utc::now().to_rfc3339();
    registry::update(core, &cfg.id, |c| {
        c.last_started_at = Some(at);
        Ok(())
    })?;
    let out = tokio::spawn(pump(core.clone(), rt.clone(), child.stdout.take().unwrap(), Stream::Stdout));
    let err = tokio::spawn(pump(core.clone(), rt.clone(), child.stderr.take().unwrap(), Stream::Stderr));
    let flusher = tokio::spawn(flush_loop(core.clone(), rt.clone()));
    tokio::spawn(supervise(core.clone(), rt.clone(), cfg, java.version, child, out, err, flusher));
    Ok(())
}

/// Read raw bytes so a stray non-UTF-8 character cannot end the console.
async fn pump(core: Arc<Core>, rt: Arc<Runtime>, src: impl AsyncRead + Unpin, stream: Stream) {
    let mut r = BufReader::with_capacity(64 * 1024, src);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match r.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => handle_line(&core, &rt, &String::from_utf8_lossy(&buf), stream),
        }
    }
}

fn handle_line(core: &Core, rt: &Runtime, raw: &str, stream: Stream) {
    let raw = raw.trim_end();
    let plain = log_parser::plain(raw);
    let event = log_parser::parse(&plain);
    let mut changed = false;
    let mut quiet = false;
    {
        let mut st = rt.state.lock().unwrap();
        if st.quiet_until.is_some_and(|t| t > Instant::now()) {
            quiet = log_parser::is_tick_reply(&plain);
        }
        match event {
            Some(LogEvent::Ready) if st.status == Status::Starting => {
                st.status = Status::Running;
                st.ready = true;
                changed = true;
            }
            Some(LogEvent::Fault) => st.fault = true,
            // A server that never got ready, or that reported a crash, also
            // logs this on its way out; that is not a requested stop.
            Some(LogEvent::Stopping) if st.intent == StopIntent::None && st.ready && !st.fault => {
                st.intent = StopIntent::Graceful;
                st.status = Status::Stopping;
                changed = true;
            }
            Some(LogEvent::Joined(name)) => {
                let uuid = st.uuids.get(&name).cloned();
                st.players.insert(name.clone(), OnlinePlayer { name, uuid, joined_at: now() });
                changed = true;
            }
            Some(LogEvent::Left(name)) => changed = st.players.remove(&name).is_some(),
            Some(LogEvent::Uuid { name, uuid }) => {
                st.uuids.insert(name, uuid);
            }
            Some(LogEvent::Saved) => rt.saved.notify_waiters(),
            Some(LogEvent::Tps(v)) => st.tps = Some(v),
            Some(LogEvent::Mspt(v)) => st.mspt = Some(v),
            _ => {}
        }
    }
    if !quiet && !plain.starts_with("Picked up JAVA_TOOL_OPTIONS") {
        rt.console.lock().unwrap().push(stream, raw);
        rt.flush.notify_one();
    }
    if changed {
        publish(core, &rt.id);
    }
}

/// Deliver console output in batches so a chatty server cannot flood the UI.
async fn flush_loop(core: Arc<Core>, rt: Arc<Runtime>) {
    loop {
        rt.flush.notified().await;
        flush(&core, &rt);
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
}

fn flush(core: &Core, rt: &Runtime) {
    let lines = rt.console.lock().unwrap().take_pending();
    if !lines.is_empty() {
        core.emit("console", &json!({ "id": rt.id, "lines": lines }));
    }
}

#[allow(clippy::too_many_arguments)]
async fn supervise(
    core: Arc<Core>,
    rt: Arc<Runtime>,
    cfg: ServerConfig,
    java: String,
    mut child: Child,
    out: tokio::task::JoinHandle<()>,
    err: tokio::task::JoinHandle<()>,
    flusher: tokio::task::JoinHandle<()>,
) {
    let exit = loop {
        tokio::select! {
            r = child.wait() => break r,
            _ = rt.kill.notified() => {
                if let Err(e) = child.start_kill() {
                    log::error!("could not end process: {e}");
                }
            }
        }
    };
    // Grandchildren may hold the pipes open; do not wait for them forever.
    let _ = tokio::time::timeout(Duration::from_secs(3), async { let _ = tokio::join!(out, err); }).await;
    let code = exit.ok().and_then(|s| s.code());
    let (intent, ready, started) = {
        let mut st = rt.state.lock().unwrap();
        let v = (st.intent, st.ready, st.started_at);
        st.intent = StopIntent::None;
        st.pid = None;
        st.stdin = None;
        st.started_at = None;
        st.players.clear();
        (st.tps, st.mspt) = (None, None);
        v
    };
    registry::remember_pid(&core, &cfg.id, None);
    let code_text = code.map(|c| c.to_string()).unwrap_or_else(|| "none".into());
    rt.console.lock().unwrap().push(Stream::System, &format!("Server process ended (exit code {code_text})"));

    let next = match intent {
        StopIntent::Graceful | StopIntent::Killed => Status::Stopped,
        StopIntent::Restart => Status::Restarting,
        StopIntent::None if ready => Status::Crashed,
        StopIntent::None => Status::Failed,
    };
    if intent == StopIntent::Killed {
        rt.console.lock().unwrap().push(Stream::System, "The process was ended by force.");
    }
    if matches!(next, Status::Crashed | Status::Failed) {
        let kind = if ready { ExitKind::Crash } else { ExitKind::FailedStart };
        let findings = diagnostics::analyse(&rt.console.lock().unwrap().tail(400));
        report(&core, &rt, &cfg, kind, code, findings, started.map(|s| (s, java)));
    }
    flusher.abort();
    flush(&core, &rt);
    if rt.status() != next {
        if let Err(e) = transition(&core, &cfg.id, next) {
            log::error!("{}: {e}", cfg.name);
        }
    }
    rt.exited.notify_waiters();

    if next == Status::Restarting {
        relaunch(&core, &rt).await;
    } else if next == Status::Crashed {
        core.notify(&format!("{} crashed", cfg.name), "It stopped unexpectedly. Open EmberHost to see why.");
        auto_restart(&core, &rt).await;
    }
}

async fn relaunch(core: &Arc<Core>, rt: &Arc<Runtime>) {
    if transition(core, &rt.id, Status::Starting).is_ok() {
        // Boxed because launching can lead back here.
        let fut: std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send>> = Box::pin({
            let (core, rt) = (core.clone(), rt.clone());
            async move { launch(&core, &rt, &rt.id).await }
        });
        if let Err(e) = fut.await {
            log::warn!("restart failed: {e}");
        }
    }
}

async fn auto_restart(core: &Arc<Core>, rt: &Arc<Runtime>) {
    if !registry::get(core, &rt.id).is_ok_and(|c| c.auto_restart) {
        return;
    }
    let recent = {
        let mut st = rt.state.lock().unwrap();
        st.crash_times.retain(|t| t.elapsed() < RESTART_WINDOW);
        st.crash_times.push(Instant::now());
        st.crash_times.len()
    };
    let say = |m: &str| {
        rt.console.lock().unwrap().push(Stream::System, m);
        flush(core, rt);
    };
    if recent > MAX_AUTO_RESTARTS {
        return say("Automatic restart paused: the server keeps crashing.");
    }
    say("Restarting automatically in 5 seconds.");
    tokio::time::sleep(Duration::from_secs(5)).await;
    if rt.status() == Status::Crashed && !core.job_running(&rt.id) {
        relaunch(core, rt).await;
    }
}

fn report(core: &Core, rt: &Runtime, cfg: &ServerConfig, kind: ExitKind, exit_code: Option<i32>, findings: Vec<Finding>, run: Option<(i64, String)>) {
    let r = CrashReport {
        id: uuid::Uuid::new_v4().to_string(),
        server_id: cfg.id.clone(),
        server_name: cfg.name.clone(),
        created_at: chrono::Utc::now().to_rfc3339(),
        kind,
        exit_code,
        uptime_secs: run.as_ref().map(|(s, _)| (now() - s) / 1000),
        software: cfg.software.label().into(),
        version: cfg.version.clone(),
        crash_file: run.as_ref().and_then(|(s, _)| diagnostics::newest_crash_file(cfg, *s)),
        java: run.map(|(_, j)| j),
        findings,
        tail: rt.console.lock().unwrap().tail(120),
    };
    if let Err(e) = diagnostics::save(core, &r) {
        log::error!("could not save crash report: {e}");
    }
}

/// Ask the server to stop. Never forces it: when the timeout passes the
/// interface is told, and only the person can decide to end the process.
pub async fn stop(core: &Arc<Core>, id: &str) -> Result<()> {
    request_stop(core, id, StopIntent::Graceful)
}

pub async fn restart(core: &Arc<Core>, id: &str) -> Result<()> {
    if runtime(core, id)?.status().is_idle() {
        return start(core, id).await;
    }
    request_stop(core, id, StopIntent::Restart)
}

fn request_stop(core: &Arc<Core>, id: &str, intent: StopIntent) -> Result<()> {
    let rt = runtime(core, id)?;
    let cfg = registry::get(core, id)?;
    let restarting = intent == StopIntent::Restart;
    transition(core, id, if restarting { Status::Restarting } else { Status::Stopping })?;
    {
        let mut st = rt.state.lock().unwrap();
        st.intent = intent;
        if let Some(s) = &st.stdin {
            let _ = s.send(format!("{}\n", cfg.software.stop_command()));
        }
    }
    rt.console.lock().unwrap().push(Stream::System, if restarting { "Restarting…" } else { "Stopping…" });
    rt.flush.notify_one();
    let limit = Duration::from_secs(core.prefs().stop_timeout_secs as u64);
    let core = core.clone();
    tokio::spawn(async move {
        let before = rt.state.lock().unwrap().pid;
        tokio::time::sleep(limit).await;
        let (pid, status) = { let s = rt.state.lock().unwrap(); (s.pid, s.status) };
        if pid.is_some() && pid == before && matches!(status, Status::Stopping | Status::Restarting) {
            core.emit("stop-timeout", &json!({ "id": rt.id, "name": cfg.name, "seconds": limit.as_secs() }));
        }
    });
    Ok(())
}

/// End the process immediately. Only reachable after explicit confirmation.
pub fn kill(core: &Core, id: &str) -> Result<()> {
    let rt = runtime(core, id)?;
    let mut st = rt.state.lock().unwrap();
    if let Some((pid, started)) = st.orphan.take() {
        drop(st);
        processes::kill_pid(pid, started);
        registry::remember_pid(core, id, None);
        publish(core, id);
        return Ok(());
    }
    if st.pid.is_none() {
        return Err(AppError::new("state", "The server is not running."));
    }
    st.intent = StopIntent::Killed;
    st.status = Status::Stopping;
    drop(st);
    publish(core, id);
    rt.kill.notify_one();
    Ok(())
}

pub fn clean_command(cmd: &str) -> Result<&str> {
    let c = cmd.trim();
    if c.is_empty() || c.len() > 4000 || c.chars().any(char::is_control) {
        return Err(AppError::invalid("That command is empty or contains characters a console cannot accept."));
    }
    Ok(c)
}

pub fn send(core: &Arc<Core>, id: &str, cmd: &str) -> Result<()> {
    let rt = runtime(core, id)?;
    let cmd = clean_command(cmd)?;
    // The server's own console takes no slash.
    let cmd = cmd.strip_prefix('/').unwrap_or(cmd);
    if cmd.eq_ignore_ascii_case("stop") || (cmd == "shutdown" || cmd == "end") && registry::get(core, id)?.software.is_proxy() {
        return request_stop(core, id, StopIntent::Graceful);
    }
    write_line(&rt, cmd)?;
    rt.console.lock().unwrap().push(Stream::Input, cmd);
    rt.flush.notify_one();
    Ok(())
}

/// Send without echoing, for EmberHost's own housekeeping.
pub fn write_line(rt: &Runtime, cmd: &str) -> Result<()> {
    let st = rt.state.lock().unwrap();
    let tx = st.stdin.as_ref().ok_or_else(|| AppError::new("state", "The server is not running."))?;
    tx.send(format!("{cmd}\n")).map_err(|_| AppError::new("state", "The server is no longer accepting commands."))
}

/// Ask for tick timings; answers arrive through the log.
pub fn query_ticks(core: &Core, id: &str) -> Result<()> {
    let rt = runtime(core, id)?;
    let cfg = registry::get(core, id)?;
    if rt.status() != Status::Running || cfg.software.is_proxy() {
        return Ok(());
    }
    rt.state.lock().unwrap().quiet_until = Some(Instant::now() + Duration::from_secs(3));
    if cfg.software.is_bukkit() {
        write_line(&rt, "tps")?;
        write_line(&rt, "mspt")
    } else if crate::providers::cmp(&cfg.version, "1.20.3").is_ge() {
        write_line(&rt, "tick query")
    } else {
        Ok(())
    }
}

/// Stop everything and wait. Returns the names of servers still running.
pub async fn stop_all(core: &Arc<Core>) -> Vec<String> {
    let live: Vec<Arc<Runtime>> = core.runtimes.lock().unwrap().values().filter(|r| r.status().is_live()).cloned().collect();
    for rt in &live {
        if rt.status() == Status::Restarting {
            rt.state.lock().unwrap().intent = StopIntent::Graceful;
        } else {
            let _ = stop(core, &rt.id).await;
        }
    }
    let limit = Duration::from_secs(core.prefs().stop_timeout_secs as u64);
    let done = futures_util::future::join_all(live.iter().map(|r| r.wait_exit(limit))).await;
    live.iter().zip(done).filter(|(_, ok)| !ok).filter_map(|(r, _)| registry::get(core, &r.id).ok()).map(|c| c.name).collect()
}

pub fn live_count(core: &Core) -> usize {
    core.runtimes.lock().unwrap().values().filter(|r| r.status().is_live()).count()
}
