//! Live, in-memory state of one server.

use super::model::Status;
use crate::{monitoring::History, processes::console::Console};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, Notify};

#[derive(Debug, Clone, Serialize)]
pub struct OnlinePlayer {
    pub name: String,
    pub uuid: Option<String>,
    pub joined_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StopIntent {
    None,
    /// Asked to stop, from EmberHost, the console or in game.
    Graceful,
    Restart,
    Killed,
}

pub struct State {
    pub status: Status,
    pub pid: Option<u32>,
    pub stdin: Option<mpsc::UnboundedSender<String>>,
    pub started_at: Option<i64>,
    pub ready: bool,
    pub fault: bool,
    pub intent: StopIntent,
    pub players: BTreeMap<String, OnlinePlayer>,
    pub uuids: BTreeMap<String, String>,
    pub tps: Option<f32>,
    pub mspt: Option<f32>,
    /// While set, replies to our own tick query stay out of the console.
    pub quiet_until: Option<Instant>,
    pub crash_times: Vec<Instant>,
    /// Process left over from an earlier EmberHost session.
    pub orphan: Option<(u32, u64)>,
}

pub struct Runtime {
    pub id: String,
    pub state: Mutex<State>,
    pub console: Mutex<Console>,
    pub history: Mutex<History>,
    pub kill: Notify,
    pub exited: Notify,
    pub saved: Notify,
    pub flush: Notify,
}

impl Runtime {
    pub fn new(id: &str, status: Status) -> Self {
        Self {
            id: id.into(),
            state: Mutex::new(State {
                status,
                pid: None,
                stdin: None,
                started_at: None,
                ready: false,
                fault: false,
                intent: StopIntent::None,
                players: Default::default(),
                uuids: Default::default(),
                tps: None,
                mspt: None,
                quiet_until: None,
                crash_times: vec![],
                orphan: None,
            }),
            console: Default::default(),
            history: Default::default(),
            kill: Notify::new(),
            exited: Notify::new(),
            saved: Notify::new(),
            flush: Notify::new(),
        }
    }

    pub fn status(&self) -> Status {
        self.state.lock().unwrap().status
    }

    /// Resolves once the server is no longer live, or `false` on timeout.
    pub async fn wait_exit(&self, limit: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + limit;
        loop {
            let notified = self.exited.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if !self.status().is_live() {
                return true;
            }
            if tokio::time::timeout_at(deadline, notified).await.is_err() {
                return !self.status().is_live();
            }
        }
    }
}
