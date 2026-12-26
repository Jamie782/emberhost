//! Backend to interface events. Core modules depend on this trait rather than
//! on Tauri, which keeps them testable without a window.

use serde::Serialize;
use serde_json::Value;

pub trait EventSink: Send + Sync {
    fn emit(&self, name: &str, payload: Value);
    /// Desktop notification; implementations decide whether to show it.
    fn notify(&self, _title: &str, _body: &str) {}
}

pub struct NullSink;
impl EventSink for NullSink {
    fn emit(&self, _: &str, _: Value) {}
}

pub fn emit<T: Serialize>(sink: &dyn EventSink, name: &str, payload: &T) {
    match serde_json::to_value(payload) {
        Ok(v) => sink.emit(name, v),
        Err(e) => log::error!("could not serialise event {name}: {e}"),
    }
}
