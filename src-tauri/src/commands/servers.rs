use super::{blocking, S};
use crate::{
    diagnostics::{self, CrashReport},
    error::Result,
    monitoring::{self, Sample},
    processes::console::Line,
    providers::{self, Build, Version},
    servers::{
        import::{self, Detected, ImportRequest},
        install::{self, CreateRequest},
        lifecycle,
        model::Software,
        players::{self, Action, Player},
        properties,
        registry::{self, Changes, ServerView},
        worlds::{self, World},
    },
};
use std::collections::BTreeMap;
use tauri::command;

#[command]
pub async fn list_servers(core: S<'_>) -> Result<Vec<ServerView>> {
    blocking(&core, |c| registry::views(c)).await
}
#[command]
pub async fn create_server(core: S<'_>, request: CreateRequest) -> Result<String> {
    install::create(&core, request)
}
#[command]
pub async fn retry_install(core: S<'_>, id: String) -> Result<()> {
    install::retry(&core, &id)
}
#[command]
pub async fn cancel_job(core: S<'_>, id: String) -> Result<()> {
    core.cancel_job(&id);
    Ok(())
}
#[command]
pub async fn change_version(core: S<'_>, id: String, software: Software, version: String, build: Option<String>) -> Result<()> {
    install::change_version(&core, &id, software, version, build)
}
#[command]
pub async fn update_server(core: S<'_>, id: String, changes: Changes) -> Result<()> {
    registry::apply(&core, &id, changes).map(|_| ())
}
#[command]
pub async fn set_server_icon(core: S<'_>, id: String, path: Option<String>) -> Result<()> {
    let cfg = registry::get(&core, &id)?;
    let to = cfg.dir.join("server-icon.png");
    match path {
        Some(p) => {
            install::check_icon(p.as_ref())?;
            std::fs::copy(p, to)?;
        }
        None if to.exists() => std::fs::remove_file(to)?,
        None => {}
    }
    registry::publish(&core, &id);
    Ok(())
}
#[command]
pub async fn delete_server(core: S<'_>, id: String, delete_files: bool) -> Result<()> {
    blocking(&core, move |c| registry::remove(c, &id, delete_files)).await
}
#[command]
pub async fn duplicate_server(core: S<'_>, id: String, name: String) -> Result<String> {
    install::duplicate(&core, &id, &name).await
}
#[command]
pub async fn inspect_import(path: String) -> Result<Detected> {
    tokio::task::spawn_blocking(move || import::detect(path.as_ref())).await?
}
#[command]
pub async fn import_server(core: S<'_>, request: ImportRequest) -> Result<String> {
    blocking(&core, move |c| import::run(c, request)).await
}
#[command]
pub async fn accept_eula(core: S<'_>, id: String) -> Result<()> {
    install::accept_eula(&registry::get(&core, &id)?.dir)?;
    registry::publish(&core, &id);
    Ok(())
}
#[command]
pub async fn next_port(core: S<'_>) -> Result<u16> {
    install::next_port(&core)
}
#[command]
pub async fn port_status(core: S<'_>, port: u16, except: Option<String>) -> Result<Option<String>> {
    if let Some(o) = registry::all(&core)?.into_iter().find(|c| c.port == port && Some(&c.id) != except.as_ref()) {
        return Ok(Some(format!("{} also uses this port. They cannot run at the same time.", o.name)));
    }
    Ok((!crate::processes::port_free(port)).then(|| "Another application is using this port right now.".into()))
}

#[command]
pub async fn start_server(core: S<'_>, id: String) -> Result<()> {
    lifecycle::start(&core, &id).await
}
#[command]
pub async fn stop_server(core: S<'_>, id: String) -> Result<()> {
    lifecycle::stop(&core, &id).await
}
#[command]
pub async fn restart_server(core: S<'_>, id: String) -> Result<()> {
    lifecycle::restart(&core, &id).await
}
#[command]
pub async fn kill_server(core: S<'_>, id: String) -> Result<()> {
    lifecycle::kill(&core, &id)
}
#[command]
pub async fn send_command(core: S<'_>, id: String, command: String) -> Result<()> {
    lifecycle::send(&core, &id, &command)
}
#[command]
pub async fn get_console(core: S<'_>, id: String) -> Result<Vec<Line>> {
    Ok(registry::runtime(&core, &id)?.console.lock().unwrap().snapshot())
}
#[command]
pub async fn export_console(core: S<'_>, id: String, path: String) -> Result<()> {
    let lines = registry::runtime(&core, &id)?.console.lock().unwrap().snapshot();
    let text: String = lines
        .iter()
        .map(|l| {
            let t = chrono::DateTime::from_timestamp_millis(l.time).unwrap_or_default().with_timezone(&chrono::Local);
            format!("{} {}\n", t.format("%Y-%m-%d %H:%M:%S"), crate::processes::log_parser::plain(&l.text))
        })
        .collect();
    crate::filesystem::write_atomic(path.as_ref(), text.as_bytes())
}
#[command]
pub async fn query_ticks(core: S<'_>, id: String) -> Result<()> {
    lifecycle::query_ticks(&core, &id)
}
#[command]
pub async fn get_history(core: S<'_>, id: String, minutes: i64) -> Result<Vec<Sample>> {
    Ok(registry::runtime(&core, &id)?.history.lock().unwrap().range(minutes))
}
#[command]
pub async fn disk_usage(core: S<'_>, id: String) -> Result<u64> {
    blocking(&core, move |c| Ok(crate::filesystem::dir_size(&registry::get(c, &id)?.dir))).await
}
#[command]
pub async fn memory_plan(core: S<'_>, ids: Vec<String>) -> Result<u64> {
    Ok(monitoring::allocated_mb(&core, &ids))
}

#[command]
pub async fn software_versions(core: S<'_>, software: Software) -> Result<Vec<Version>> {
    providers::versions(&core, software).await
}
#[command]
pub async fn software_builds(core: S<'_>, software: Software, version: String) -> Result<Vec<Build>> {
    providers::builds(&core, software, &version).await
}
#[command]
pub async fn required_java(core: S<'_>, software: Software, version: String) -> Result<Option<u32>> {
    providers::required_java(&core, software, &version).await
}

#[command]
pub async fn get_properties(core: S<'_>, id: String) -> Result<BTreeMap<String, String>> {
    Ok(properties::read(&registry::get(&core, &id)?.dir))
}
#[command]
pub async fn set_properties(core: S<'_>, id: String, changes: Vec<(String, String)>) -> Result<()> {
    install::valid_properties(&changes)?;
    let cfg = registry::get(&core, &id)?;
    properties::write(&cfg.dir, &changes)?;
    registry::sync_port(&core, &cfg)?;
    registry::publish(&core, &id);
    Ok(())
}

#[command]
pub async fn list_players(core: S<'_>, id: String) -> Result<Vec<Player>> {
    blocking(&core, move |c| players::list(c, &id)).await
}
#[command]
pub async fn player_action(core: S<'_>, id: String, action: Action, name: String, value: Option<String>) -> Result<()> {
    players::act(&core, &id, action, &name, value.as_deref().unwrap_or("")).await
}
#[command]
pub async fn player_skin(core: S<'_>, uuid: String) -> Result<Option<String>> {
    players::skin(&core, &uuid).await
}

#[command]
pub async fn list_worlds(core: S<'_>, id: String) -> Result<Vec<World>> {
    blocking(&core, move |c| worlds::list(&registry::get(c, &id)?)).await
}
#[command]
pub async fn create_world(core: S<'_>, id: String, name: String, seed: String, level_type: String) -> Result<()> {
    worlds::create(&core, &id, &name, &seed, &level_type)
}
#[command]
pub async fn activate_world(core: S<'_>, id: String, name: String) -> Result<()> {
    worlds::activate(&core, &id, &name)
}
#[command]
pub async fn rename_world(core: S<'_>, id: String, from: String, to: String) -> Result<()> {
    worlds::rename(&core, &id, &from, &to)
}
#[command]
pub async fn import_world(core: S<'_>, id: String, source: String, name: String) -> Result<()> {
    blocking(&core, move |c| worlds::import(c, &id, &source, &name)).await
}
#[command]
pub async fn export_world(core: S<'_>, id: String, name: String, path: String) -> Result<()> {
    blocking(&core, move |c| worlds::export(c, &id, &name, &path)).await
}
#[command]
pub async fn delete_world(core: S<'_>, id: String, name: String) -> Result<()> {
    worlds::remove(&core, &id, &name, None).await
}
#[command]
pub async fn reset_world(core: S<'_>, id: String, name: String, seed: String) -> Result<()> {
    worlds::remove(&core, &id, &name, Some(seed)).await
}

#[command]
pub async fn list_crashes(core: S<'_>, id: Option<String>, open_only: bool) -> Result<Vec<CrashReport>> {
    diagnostics::list(&core, id.as_deref(), open_only)
}
#[command]
pub async fn get_crash(core: S<'_>, id: String) -> Result<CrashReport> {
    diagnostics::get(&core, &id)
}
#[command]
pub async fn dismiss_crash(core: S<'_>, id: String) -> Result<()> {
    diagnostics::dismiss(&core, &id)
}
