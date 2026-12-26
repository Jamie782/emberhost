use super::S;
use crate::{
    credentials,
    error::{AppError, Result},
    java::{self, JavaRuntime},
    monitoring::{self, SystemInfo},
    preferences::{self, Preferences},
    servers::lifecycle,
};
use serde::Serialize;
use serde_json::json;
use tauri::{command, AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

/// Set at build time by whoever publishes releases, for example "owner/repo".
const UPDATE_REPO: Option<&str> = option_env!("EMBERHOST_UPDATE_REPO");

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    target: String,
    debug: bool,
    data_dir: String,
    server_dir: String,
    backup_dir: String,
    update_feed: bool,
    system: SystemInfo,
}

#[command]
pub async fn app_info(core: S<'_>) -> Result<AppInfo> {
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        target: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        debug: cfg!(debug_assertions),
        data_dir: core.data_dir.display().to_string(),
        server_dir: core.server_dir().display().to_string(),
        backup_dir: core.backup_dir().display().to_string(),
        update_feed: UPDATE_REPO.is_some(),
        system: monitoring::system(&core),
    })
}

#[command]
pub async fn get_preferences(core: S<'_>) -> Result<Preferences> {
    Ok(core.prefs())
}

#[command]
pub async fn set_preferences(app: AppHandle, core: S<'_>, preferences: Preferences) -> Result<Preferences> {
    for d in [&preferences.server_dir, &preferences.backup_dir].into_iter().flatten() {
        if !std::path::Path::new(d).is_absolute() {
            return Err(AppError::invalid("Choose a full folder path."));
        }
    }
    crate::processes::validate_jvm_args(&preferences.default_jvm_args)?;
    crate::logging::detailed(preferences.developer_mode);
    let old = core.prefs();
    if old.launch_on_startup != preferences.launch_on_startup {
        let a = app.autolaunch();
        let r = if preferences.launch_on_startup { a.enable() } else { a.disable() };
        r.map_err(|e| AppError::new("autostart", format!("The startup setting could not be changed: {e}")))?;
    }
    let saved = preferences::save(&core.db, preferences)?;
    *core.prefs.write().unwrap() = saved.clone();
    core.emit("preferences", &saved);
    Ok(saved)
}

#[command]
pub async fn reset_preferences(app: AppHandle, core: S<'_>) -> Result<Preferences> {
    set_preferences(app, core, Preferences::default()).await
}

#[command]
pub async fn export_preferences(core: S<'_>, path: String) -> Result<()> {
    crate::filesystem::write_atomic(path.as_ref(), &serde_json::to_vec_pretty(&core.prefs())?)
}

#[command]
pub async fn read_preferences_file(path: String) -> Result<Preferences> {
    let raw = std::fs::read(path)?;
    serde_json::from_slice::<Preferences>(&raw).map(Preferences::sanitised).map_err(|_| AppError::invalid("That file does not contain EmberHost settings."))
}

#[command]
pub async fn list_java(core: S<'_>) -> Result<Vec<JavaRuntime>> {
    Ok(java::detect(&core).await)
}
#[command]
pub async fn add_java(core: S<'_>, path: String) -> Result<JavaRuntime> {
    let j = java::probe(&core, path.as_ref()).await?;
    let mut p = core.prefs();
    if !p.java_paths.contains(&path) {
        p.java_paths.push(path);
        *core.prefs.write().unwrap() = preferences::save(&core.db, p)?;
        core.emit("preferences", &core.prefs());
    }
    Ok(j)
}
#[command]
pub async fn available_java(core: S<'_>) -> Result<Vec<u32>> {
    java::available(&core).await
}
#[command]
pub async fn install_java(core: S<'_>, major: u32) -> Result<JavaRuntime> {
    let key = "java";
    let cancel = core.begin_job(key)?;
    let c = core.inner().clone();
    let r = java::install(&core, major, &cancel, &move |d, t| c.emit("java-progress", &json!({ "major": major, "done": d, "total": t }))).await;
    core.end_job(key);
    r
}

#[command]
pub async fn has_credential(name: String) -> Result<bool> {
    check(&name)?;
    Ok(credentials::get(&name)?.is_some())
}
#[command]
pub async fn set_credential(name: String, value: String) -> Result<()> {
    check(&name)?;
    credentials::set(&name, &value)
}
fn check(name: &str) -> Result<()> {
    (name == "curseforge").then_some(()).ok_or_else(|| AppError::invalid("Unknown credential."))
}

#[derive(Serialize)]
pub struct UpdateInfo {
    configured: bool,
    latest: Option<String>,
    newer: bool,
    url: Option<String>,
}
#[command]
pub async fn check_updates(core: S<'_>) -> Result<UpdateInfo> {
    let Some(repo) = UPDATE_REPO else {
        return Ok(UpdateInfo { configured: false, latest: None, newer: false, url: None });
    };
    let v: serde_json::Value = crate::downloads::json(&core, &format!("https://api.github.com/repos/{repo}/releases/latest")).await?;
    let latest = v["tag_name"].as_str().map(|t| t.trim_start_matches('v').to_string());
    let newer = latest.as_deref().is_some_and(|l| crate::providers::cmp(l, env!("CARGO_PKG_VERSION")).is_gt());
    Ok(UpdateInfo { configured: true, latest, newer, url: v["html_url"].as_str().map(String::from) })
}

#[command]
pub async fn read_app_log(core: S<'_>) -> Result<String> {
    let text = std::fs::read(core.data_dir.join("emberhost.log")).unwrap_or_default();
    let from = text.len().saturating_sub(200_000);
    Ok(String::from_utf8_lossy(&text[from..]).into_owned())
}
#[command]
pub async fn open_data_dir(core: S<'_>) -> Result<()> {
    super::manage::open_dir(&core.data_dir)
}

// Window and shutdown

#[command]
pub async fn hide_to_tray(app: AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window("main") {
        w.hide().map_err(|e| AppError::new("window", e.to_string()))?;
    }
    Ok(())
}

/// Quit, but only once no server is left running. Names any that would not stop.
#[command]
pub async fn stop_all_and_quit(app: AppHandle, core: S<'_>) -> Result<Vec<String>> {
    let left = lifecycle::stop_all(&core).await;
    if left.is_empty() {
        app.exit(0);
    }
    Ok(left)
}
