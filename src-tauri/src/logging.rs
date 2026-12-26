//! A small file logger. Server consoles are never written here.

use std::{fs::{File, OpenOptions}, io::Write, path::Path, sync::Mutex};

struct FileLog(Mutex<File>);

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn || (m.target().starts_with("emberhost") && m.level() <= log::max_level())
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            let line = format!("{} {:5} {} {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), r.level(), r.target(), r.args());
            if cfg!(debug_assertions) {
                eprint!("{line}");
            }
            if let Ok(mut f) = self.0.lock() {
                let _ = f.write_all(line.as_bytes());
            }
        }
    }
    fn flush(&self) {}
}

/// Debug messages from EmberHost itself, for developer mode.
pub fn detailed(on: bool) {
    log::set_max_level(if on { log::LevelFilter::Debug } else { log::LevelFilter::Info });
}

pub fn init(dir: &Path) {
    let path = dir.join("emberhost.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 2_000_000) {
        let _ = std::fs::rename(&path, dir.join("emberhost.old.log"));
    }
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(path) {
        if log::set_boxed_logger(Box::new(FileLog(Mutex::new(f)))).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
    }
}
