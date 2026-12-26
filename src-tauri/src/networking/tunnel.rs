//! Optional ngrok TCP tunnels, using the program the user installed and
//! signed in to. Nothing starts without an explicit request.

use crate::{core::Core, error::{AppError, Result}, processes, servers::{model::Status, registry}};
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, path::Path, process::Stdio, sync::{Arc, Mutex}};
use tokio::{io::{AsyncBufReadExt, BufReader}, process::Command, sync::oneshot};

#[derive(Default)]
pub struct Tunnels(Mutex<HashMap<String, Tunnel>>);

struct Tunnel {
    view: TunnelView,
    stop: Option<oneshot::Sender<()>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TunnelView {
    pub server_id: String,
    /// connecting, open, or failed.
    pub state: String,
    pub address: Option<String>,
    pub error: Option<String>,
}

pub fn get(core: &Core, id: &str) -> Option<TunnelView> {
    core.tunnels.0.lock().unwrap().get(id).map(|t| t.view.clone())
}

fn set(core: &Core, id: &str, f: impl FnOnce(&mut TunnelView)) {
    if let Some(t) = core.tunnels.0.lock().unwrap().get_mut(id) {
        f(&mut t.view);
        core.emit("tunnel", &t.view);
    }
}

pub fn start(core: &Arc<Core>, id: &str) -> Result<()> {
    let exe = core.prefs().ngrok_path.ok_or_else(|| AppError::new("ngrok_missing", "Choose where ngrok is installed first."))?;
    if !Path::new(&exe).is_file() {
        return Err(AppError::new("ngrok_missing", "ngrok was not found at the chosen location."));
    }
    let cfg = registry::get(core, id)?;
    if registry::runtime(core, id)?.status() != Status::Running {
        return Err(AppError::new("state", "Start the server before opening a tunnel."));
    }
    let mut map = core.tunnels.0.lock().unwrap();
    if map.get(id).is_some_and(|t| t.stop.is_some()) {
        return Err(AppError::new("state", "The tunnel is already open."));
    }
    let mut cmd = Command::new(&exe);
    cmd.args(["tcp", &cfg.port.to_string(), "--log", "stdout", "--log-format", "json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    processes::hide_window(&mut cmd);
    let mut child = cmd.spawn()?;
    let (tx, mut rx) = oneshot::channel();
    let view = TunnelView { server_id: id.into(), state: "connecting".into(), address: None, error: None };
    core.emit("tunnel", &view);
    map.insert(id.into(), Tunnel { view, stop: Some(tx) });
    drop(map);
    let (core, id) = (core.clone(), id.to_string());
    tokio::spawn(async move {
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut errs = BufReader::new(child.stderr.take().unwrap()).lines();
        let mut error = None;
        let mut requested = false;
        let mut watch = tokio::time::interval(std::time::Duration::from_secs(2));
        loop {
            tokio::select! {
                _ = &mut rx => { requested = true; break }
                // A public address must not outlive its server.
                _ = watch.tick() => if registry::runtime(&core, &id).map(|r| !r.status().is_live()).unwrap_or(true) { requested = true; break },
                l = lines.next_line() => match l {
                    Ok(Some(l)) => match read_log(&l) {
                        Some(Ok(a)) => set(&core, &id, |v| (v.state, v.address) = ("open".into(), Some(a))),
                        Some(Err(e)) => error = Some(e),
                        None => {}
                    },
                    _ => break,
                },
                Ok(Some(l)) = errs.next_line() => if error.is_none() && !l.trim().is_empty() { error = Some(l) },
            }
        }
        let _ = child.kill().await;
        if requested {
            core.tunnels.0.lock().unwrap().remove(&id);
            core.emit("tunnel", &TunnelView { server_id: id, state: "closed".into(), address: None, error: None });
        } else {
            if let Some(t) = core.tunnels.0.lock().unwrap().get_mut(&id) {
                t.stop = None;
            }
            set(&core, &id, |v| *v = TunnelView { server_id: v.server_id.clone(), state: "failed".into(), address: None, error: Some(error.unwrap_or_else(|| "ngrok stopped unexpectedly.".into())) });
        }
    });
    Ok(())
}

pub fn stop(core: &Core, id: &str) {
    let mut map = core.tunnels.0.lock().unwrap();
    if let Some(s) = map.get_mut(id).and_then(|t| t.stop.take()) {
        let _ = s.send(());
    } else {
        map.remove(id);
    }
}

/// An address, an error, or nothing of interest.
fn read_log(line: &str) -> Option<std::result::Result<String, String>> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v["msg"] == "started tunnel" {
        return v["url"].as_str().map(|u| Ok(u.trim_start_matches("tcp://").to_string()));
    }
    let bad = matches!(v["lvl"].as_str(), Some("eror" | "error" | "crit"));
    let e = v["err"].as_str().filter(|e| bad && *e != "<nil>")?;
    Some(Err(e.lines().next().unwrap_or(e).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_lines() {
        assert_eq!(read_log(r#"{"lvl":"info","msg":"started tunnel","url":"tcp://0.tcp.ngrok.io:12345"}"#), Some(Ok("0.tcp.ngrok.io:12345".into())));
        assert_eq!(read_log(r#"{"lvl":"eror","msg":"x","err":"authentication failed: bad\nmore"}"#), Some(Err("authentication failed: bad".into())));
        assert_eq!(read_log("noise"), None);
    }
}
