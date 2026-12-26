//! Building Java command lines and talking to operating system processes.

pub mod console;
pub mod log_parser;

use crate::{
    error::{AppError, Result},
    servers::model::{Launch, ServerConfig, Software},
};
use std::path::Path;
use tokio::process::Command;

/// Keep Windows from flashing a console window for background programs.
pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Split a user's argument string, honouring single and double quotes.
/// Nothing here is ever passed to a shell.
pub fn split_args(s: &str) -> Result<Vec<String>> {
    let (mut out, mut cur, mut quote, mut started) = (vec![], String::new(), None, false);
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                started = false;
            }
            (None, c) => cur.push(c),
        }
    }
    if quote.is_some() {
        return Err(AppError::invalid("The JVM arguments contain an unclosed quote."));
    }
    if started || !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

/// Reject arguments that EmberHost controls elsewhere or that would replace
/// the program being run.
pub fn validate_jvm_args(s: &str) -> Result<()> {
    for a in split_args(s)? {
        if a.starts_with("-Xmx") || a.starts_with("-Xms") {
            return Err(AppError::invalid("Set memory with the memory controls instead of -Xmx or -Xms."));
        }
        if matches!(a.as_str(), "-jar" | "-cp" | "-classpath" | "--class-path" | "-version" | "-help") {
            return Err(AppError::invalid(format!("{a} cannot be used here, because EmberHost chooses what to run.")));
        }
    }
    Ok(())
}

pub fn java_args(cfg: &ServerConfig, default_jvm_args: &str) -> Result<Vec<String>> {
    let launch = cfg.launch.as_ref().ok_or_else(|| AppError::new("not_installed", "This server has not finished installing."))?;
    let mut a = vec![format!("-Xms{}M", cfg.min_ram_mb.min(cfg.max_ram_mb)), format!("-Xmx{}M", cfg.max_ram_mb)];
    // Without these, Java on Windows writes the legacy code page to a pipe.
    a.extend(["-Dfile.encoding=UTF-8", "-Dstdout.encoding=UTF-8", "-Dstderr.encoding=UTF-8", "-Dstdin.encoding=UTF-8"].map(String::from));
    if cfg.software.is_bukkit() || cfg.software.is_proxy() {
        a.extend(["-Dterminal.jline=false", "-Dterminal.ansi=true"].map(String::from));
    }
    let own = if cfg.jvm_args.trim().is_empty() { default_jvm_args } else { &cfg.jvm_args };
    validate_jvm_args(own)?;
    a.extend(split_args(own)?);
    match launch {
        Launch::Jar { path } => a.extend(["-jar".to_string(), path.clone()]),
        Launch::ArgsFile { path } => a.push(format!("@{path}")),
    }
    if cfg.software != Software::Velocity {
        a.push("nogui".into());
    }
    Ok(a)
}

/// Is `pid` still the process we started? Pids are reused, so compare start times.
pub fn is_same_process(pid: u32, started: u64) -> bool {
    start_time(pid).is_some_and(|t| t.abs_diff(started) <= 2)
}

pub fn start_time(pid: u32) -> Option<u64> {
    use sysinfo::*;
    let mut s = System::new();
    let pid = Pid::from_u32(pid);
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    s.process(pid).filter(|p| p.status() != ProcessStatus::Zombie).map(|p| p.start_time())
}

pub fn kill_pid(pid: u32, started: u64) -> bool {
    use sysinfo::*;
    if !is_same_process(pid, started) {
        return false;
    }
    let mut s = System::new();
    let pid = Pid::from_u32(pid);
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    s.process(pid).is_some_and(|p| p.kill())
}

pub fn port_free(port: u16) -> bool {
    std::net::TcpListener::bind(("0.0.0.0", port)).is_ok()
}

pub fn jar_is_valid(p: &Path) -> bool {
    std::fs::File::open(p).ok().and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok()).is_some_and(|z| !z.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting() {
        assert_eq!(split_args(r#"-XX:+UseG1GC  -Da="b c" '' "#).unwrap(), ["-XX:+UseG1GC", "-Da=b c", ""]);
        assert!(split_args("\"open").is_err());
    }

    #[test]
    fn reserved_arguments() {
        assert!(validate_jvm_args("-Xmx9G").is_err());
        assert!(validate_jvm_args("-jar evil.jar").is_err());
        assert!(validate_jvm_args("-XX:+UseZGC").is_ok());
    }

    #[test]
    fn own_process_is_recognised() {
        let pid = std::process::id();
        let t = start_time(pid).unwrap();
        assert!(is_same_process(pid, t));
        assert!(!is_same_process(pid, t + 500));
    }
}
