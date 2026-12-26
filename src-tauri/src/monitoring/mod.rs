//! Real resource usage, measured from the operating system.

use crate::{core::Core, servers::{model::Status, registry}};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::Path,
    sync::Arc,
    time::Duration,
};
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const EVERY: Duration = Duration::from_secs(2);
const FINE: usize = 1800; // one hour at two seconds
const COARSE: usize = 1440; // one day at one minute

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Sample {
    pub time: i64,
    /// Share of the whole computer, 0 to 100.
    pub cpu: f32,
    pub memory: u64,
    pub players: usize,
    pub tps: Option<f32>,
    pub mspt: Option<f32>,
}

#[derive(Default)]
pub struct History {
    fine: VecDeque<Sample>,
    coarse: VecDeque<Sample>,
}

impl History {
    pub fn push(&mut self, s: Sample) {
        if self.coarse.back().is_none_or(|l| s.time - l.time >= 60_000) {
            if self.coarse.len() == COARSE {
                self.coarse.pop_front();
            }
            // Average the minute that just ended, so spikes are not sampled by luck.
            let recent: Vec<&Sample> = self.fine.iter().rev().take(30).collect();
            let n = recent.len().max(1);
            self.coarse.push_back(if recent.is_empty() { s } else {
                Sample {
                    cpu: recent.iter().map(|r| r.cpu).sum::<f32>() / n as f32,
                    memory: recent.iter().map(|r| r.memory).sum::<u64>() / n as u64,
                    ..s
                }
            });
        }
        if self.fine.len() == FINE {
            self.fine.pop_front();
        }
        self.fine.push_back(s);
    }
    /// A new process starts a new recent history; the day view keeps going.
    pub fn restart(&mut self) {
        self.fine.clear();
    }
    pub fn range(&self, minutes: i64) -> Vec<Sample> {
        let from = chrono::Utc::now().timestamp_millis() - minutes * 60_000;
        let src = if minutes > 60 { &self.coarse } else { &self.fine };
        let v: Vec<Sample> = src.iter().filter(|s| s.time >= from).copied().collect();
        // More points than pixels only slows the chart down.
        let step = v.len().div_ceil(360).max(1);
        v.into_iter().step_by(step).collect()
    }
}

#[derive(Serialize)]
struct Metrics {
    servers: HashMap<String, Sample>,
    memory_used: u64,
}

#[derive(Serialize)]
pub struct SystemInfo {
    pub total_memory_mb: u64,
    pub available_memory_mb: u64,
    /// What servers may use together.
    pub budget_mb: u64,
    pub cpus: usize,
    pub os: String,
    pub arch: String,
}

/// Leave room for the system: a quarter of memory, at least 2 GB, at most 8 GB.
pub fn budget(total_mb: u64, chosen: u32) -> u64 {
    if chosen > 0 {
        return (chosen as u64).min(total_mb);
    }
    total_mb.saturating_sub((total_mb / 4).clamp(2048, 8192)).max(1024)
}

pub fn system(core: &Core) -> SystemInfo {
    let mut s = System::new();
    s.refresh_memory();
    let total = s.total_memory() / 1048576;
    SystemInfo {
        total_memory_mb: total,
        available_memory_mb: s.available_memory() / 1048576,
        budget_mb: budget(total, core.prefs().memory_budget_mb),
        cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        os: System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
        arch: std::env::consts::ARCH.into(),
    }
}

pub fn free_space(path: &Path) -> Option<u64> {
    let disks = Disks::new_with_refreshed_list();
    let mut p = path;
    while !p.exists() {
        p = p.parent()?;
    }
    let real = p.canonicalize().ok()?;
    // Windows canonical paths carry a \\?\ prefix that mount points lack.
    let text = real.to_string_lossy().replace(r"\\?\", "");
    disks.iter().filter(|d| Path::new(&text).starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space())
}

/// CPU and memory of a process and everything it started.
fn tree_usage(sys: &System, root: Pid, cpus: f32) -> Option<(f32, u64)> {
    sys.process(root)?;
    let mut set = HashSet::from([root]);
    loop {
        let before = set.len();
        // Linux lists threads as processes; those share memory with their owner.
        let more: Vec<Pid> = sys.processes().iter().filter(|(p, i)| i.thread_kind().is_none() && !set.contains(p) && i.parent().is_some_and(|x| set.contains(&x))).map(|(p, _)| *p).collect();
        set.extend(more);
        if set.len() == before {
            break;
        }
    }
    let sum = set.iter().filter_map(|p| sys.process(*p)).fold((0.0, 0), |(c, m), p| (c + p.cpu_usage(), m + p.memory()));
    Some(((sum.0 / cpus).clamp(0.0, 100.0), sum.1))
}

pub async fn run(core: Arc<Core>) {
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let mut sys = System::new();
    let mut tick = tokio::time::interval(EVERY);
    let mut was_live = false;
    loop {
        tick.tick().await;
        let live: Vec<_> = core
            .runtimes
            .lock()
            .unwrap()
            .values()
            .filter_map(|r| {
                let s = r.state.lock().unwrap();
                s.pid.map(|p| (r.clone(), p, s.players.len(), s.tps, s.mspt))
            })
            .collect();
        if live.is_empty() {
            if was_live {
                core.emit("metrics", &Metrics { servers: HashMap::new(), memory_used: 0 });
            }
            was_live = false;
            continue;
        }
        was_live = true;
        sys = match tokio::task::spawn_blocking(move || {
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_memory());
            sys
        })
        .await
        {
            Ok(s) => s,
            Err(_) => return,
        };
        let time = chrono::Utc::now().timestamp_millis();
        let mut m = Metrics { servers: HashMap::new(), memory_used: 0 };
        for (rt, pid, players, tps, mspt) in live {
            if let Some((cpu, memory)) = tree_usage(&sys, Pid::from_u32(pid), cpus) {
                let s = Sample { time, cpu, memory, players, tps, mspt };
                rt.history.lock().unwrap().push(s);
                m.memory_used += memory;
                m.servers.insert(rt.id.clone(), s);
            }
        }
        core.emit("metrics", &m);
    }
}

/// Memory promised to servers that are live, plus those about to start.
pub fn allocated_mb(core: &Core, extra: &[String]) -> u64 {
    registry::all(core)
        .unwrap_or_default()
        .iter()
        .filter(|c| extra.contains(&c.id) || registry::runtime(core, &c.id).is_ok_and(|r| matches!(r.status(), Status::Running | Status::Starting | Status::Restarting | Status::Stopping)))
        .map(|c| c.max_ram_mb as u64)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets() {
        assert_eq!(budget(16384, 0), 12288);
        assert_eq!(budget(4096, 0), 2048);
        assert_eq!(budget(16384, 6000), 6000);
        assert_eq!(budget(8192, 99999), 8192);
    }

    #[test]
    fn own_process_is_measured() {
        let mut s = System::new();
        s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_memory());
        let (cpu, mem) = tree_usage(&s, Pid::from_u32(std::process::id()), 4.0).unwrap();
        assert!((0.0..=100.0).contains(&cpu) && mem > 500_000);
    }
}
