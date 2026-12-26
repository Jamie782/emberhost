//! The complete surface the interface can call. Each command validates by
//! delegating to a module that does; nothing here trusts its caller.

pub mod app;
pub mod manage;
pub mod servers;

use crate::core::Core;
use std::sync::Arc;

pub type S<'a> = tauri::State<'a, Arc<Core>>;

/// Run blocking file work without stalling the async runtime.
pub async fn blocking<T: Send + 'static>(
    core: &S<'_>,
    f: impl FnOnce(&Arc<Core>) -> crate::error::Result<T> + Send + 'static,
) -> crate::error::Result<T> {
    let core = Arc::clone(core);
    tokio::task::spawn_blocking(move || f(&core)).await?
}
