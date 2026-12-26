use super::{blocking, S};
use crate::{
    backups::{self, BackupView},
    content::{self, Hit, InstallItem, Installed, Provider, Release, SearchRequest, Update},
    error::{AppError, Result},
    filesystem::{self as fsx, Entry},
    launcher::{self, Launchers},
    networking::{self, domains, tunnel, NetworkInfo, Ping, PublicCheck},
    servers::registry,
};
use serde::Serialize;
use tauri::command;

// Files

#[command]
pub async fn fs_list(core: S<'_>, id: String, path: String) -> Result<Vec<Entry>> {
    blocking(&core, move |c| fsx::list(&registry::get(c, &id)?.dir, &path)).await
}
#[command]
pub async fn fs_search(core: S<'_>, id: String, query: String) -> Result<Vec<Entry>> {
    blocking(&core, move |c| fsx::search(&registry::get(c, &id)?.dir, &query)).await
}
#[command]
pub async fn fs_read(core: S<'_>, id: String, path: String) -> Result<String> {
    blocking(&core, move |c| fsx::read_text(&registry::get(c, &id)?.dir, &path)).await
}
#[command]
pub async fn fs_write(core: S<'_>, id: String, path: String, text: String) -> Result<()> {
    blocking(&core, move |c| {
        let cfg = registry::get(c, &id)?;
        fsx::write_text(&cfg.dir, &path, &text)?;
        // The port may have been edited by hand.
        registry::sync_port(c, &cfg)?;
        registry::publish(c, &id);
        Ok(())
    })
    .await
}
#[command]
pub async fn fs_mkdir(core: S<'_>, id: String, path: String) -> Result<()> {
    fsx::mkdir(&registry::get(&core, &id)?.dir, &path)
}
#[command]
pub async fn fs_create(core: S<'_>, id: String, path: String) -> Result<()> {
    fsx::create_file(&registry::get(&core, &id)?.dir, &path)
}
#[command]
pub async fn fs_rename(core: S<'_>, id: String, from: String, to: String) -> Result<()> {
    fsx::rename(&registry::get(&core, &id)?.dir, &from, &to)
}
#[command]
pub async fn fs_delete(core: S<'_>, id: String, paths: Vec<String>) -> Result<()> {
    blocking(&core, move |c| fsx::delete(&registry::get(c, &id)?.dir, &paths)).await
}
#[command]
pub async fn fs_duplicate(core: S<'_>, id: String, path: String) -> Result<()> {
    blocking(&core, move |c| fsx::duplicate(&registry::get(c, &id)?.dir, &path)).await
}
#[command]
pub async fn fs_upload(core: S<'_>, id: String, path: String, sources: Vec<String>) -> Result<usize> {
    blocking(&core, move |c| fsx::upload(&registry::get(c, &id)?.dir, &path, &sources)).await
}
#[command]
pub async fn fs_download(core: S<'_>, id: String, path: String, dest: String) -> Result<()> {
    blocking(&core, move |c| fsx::download(&registry::get(c, &id)?.dir, &path, dest.as_ref())).await
}
#[command]
pub async fn fs_extract(core: S<'_>, id: String, path: String) -> Result<()> {
    blocking(&core, move |c| fsx::extract_here(&registry::get(c, &id)?.dir, &path)).await
}
#[command]
pub async fn fs_reveal(core: S<'_>, id: String, path: String) -> Result<()> {
    // Opens folders only, so a server's files can never be executed this way.
    let dir = registry::get(&core, &id)?.dir;
    let p = fsx::resolve(&dir, &path)?;
    let p = if p.is_dir() { p } else { p.parent().unwrap_or(&dir).to_path_buf() };
    open_dir(&p)
}

pub fn open_dir(p: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(p)?;
    let text = p.to_string_lossy().replace(r"\\?\", "");
    tauri_plugin_opener::open_path(text, None::<&str>).map_err(|e| AppError::new("open", e.to_string()))
}

// Backups

#[command]
pub async fn list_backups(core: S<'_>, id: Option<String>) -> Result<Vec<BackupView>> {
    blocking(&core, move |c| backups::list(c, id.as_deref())).await
}
#[command]
pub async fn create_backup(core: S<'_>, id: String, world_only: bool) -> Result<()> {
    backups::create(&core, &id, world_only, "manual").await.map(|_| ())
}
#[command]
pub async fn restore_backup(core: S<'_>, id: String) -> Result<()> {
    backups::restore(&core, &id).await
}
#[command]
pub async fn restore_backup_as_new(core: S<'_>, id: String, name: String) -> Result<String> {
    backups::restore_as_new(&core, &id, &name).await
}
#[command]
pub async fn delete_backup(core: S<'_>, id: String) -> Result<()> {
    backups::delete(&core, &id)
}
#[command]
pub async fn verify_backup(core: S<'_>, id: String) -> Result<()> {
    backups::verify(&core, &id).await
}
#[command]
pub async fn export_backup(core: S<'_>, id: String, dest: String) -> Result<()> {
    blocking(&core, move |c| Ok(std::fs::copy(backups::get(c, &id)?.path, dest).map(|_| ())?)).await
}
#[command]
pub async fn open_backup_dir(core: S<'_>, id: Option<String>) -> Result<()> {
    let dir = core.backup_dir();
    open_dir(&match id {
        Some(id) => dir.join(registry::get(&core, &id)?.id),
        None => dir,
    })
}

// Mods and plugins

#[command]
pub async fn list_content(core: S<'_>, id: String) -> Result<Vec<Installed>> {
    blocking(&core, move |c| content::installed(c, &id)).await
}
#[derive(Serialize)]
pub struct Page {
    hits: Vec<Hit>,
    total: u64,
}
#[command]
pub async fn search_content(core: S<'_>, id: String, request: SearchRequest) -> Result<Page> {
    let r = content::search(&core, &id, request).await?;
    Ok(Page { hits: r.hits, total: r.total })
}
#[command]
pub async fn content_categories(core: S<'_>, id: String, provider: Provider) -> Result<Vec<String>> {
    content::categories(&core, &id, provider).await
}
#[command]
pub async fn content_versions(core: S<'_>, id: String, provider: Provider, project: String) -> Result<Vec<Release>> {
    content::versions(&core, &id, provider, &project).await
}
#[command]
pub async fn install_content(core: S<'_>, id: String, items: Vec<InstallItem>) -> Result<()> {
    content::install(&core, &id, items).await
}
#[command]
pub async fn toggle_content(core: S<'_>, id: String, file: String, enabled: bool) -> Result<()> {
    content::set_enabled(&core, &id, &file, enabled)
}
#[command]
pub async fn uninstall_content(core: S<'_>, id: String, file: String) -> Result<()> {
    content::uninstall(&core, &id, &file)
}
#[command]
pub async fn import_content(core: S<'_>, id: String, paths: Vec<String>) -> Result<Vec<Installed>> {
    blocking(&core, move |c| content::import_jars(c, &id, &paths)).await
}
#[command]
pub async fn content_updates(core: S<'_>, id: String) -> Result<Vec<Update>> {
    content::updates(&core, &id).await
}
#[command]
pub async fn install_crossplay(core: S<'_>, id: String) -> Result<()> {
    content::install_crossplay(&core, &id).await
}

// Network

#[command]
pub async fn network_info(core: S<'_>, id: String) -> Result<NetworkInfo> {
    blocking(&core, move |c| networking::info(c, &id)).await
}
#[command]
pub async fn ping_server(core: S<'_>, id: String) -> Result<Ping> {
    let cfg = registry::get(&core, &id)?;
    Ok(networking::ping("127.0.0.1", cfg.port).await)
}
#[command]
pub async fn public_check(core: S<'_>, id: String, address: Option<String>) -> Result<PublicCheck> {
    networking::public_check(&core, &id, address).await
}
#[command]
pub async fn set_public_address(core: S<'_>, id: String, address: String) -> Result<()> {
    networking::set_public_address(&core, &id, &address)
}
#[command]
pub async fn use_public_ip(core: S<'_>, id: String) -> Result<String> {
    networking::use_public_ip(&core, &id).await
}
#[command]
pub async fn add_domain(core: S<'_>, id: String, name: String) -> Result<()> {
    domains::add(&core, &id, &name)
}
#[command]
pub async fn remove_domain(core: S<'_>, id: String, name: String) -> Result<()> {
    domains::remove(&core, &id, &name)
}
#[command]
pub async fn check_domain(core: S<'_>, id: String, name: String) -> Result<domains::Check> {
    domains::check(&core, &id, &name).await
}
#[command]
pub async fn tunnel_status(core: S<'_>, id: String) -> Result<Option<tunnel::TunnelView>> {
    Ok(tunnel::get(&core, &id))
}
#[command]
pub async fn start_tunnel(core: S<'_>, id: String) -> Result<()> {
    tunnel::start(&core, &id)
}
#[command]
pub async fn stop_tunnel(core: S<'_>, id: String) -> Result<()> {
    tunnel::stop(&core, &id);
    Ok(())
}

// Play

#[command]
pub async fn list_launchers(core: S<'_>) -> Result<Launchers> {
    blocking(&core, |c| Ok(launcher::detect(c))).await
}
#[command]
pub async fn open_launcher(core: S<'_>) -> Result<()> {
    launcher::open_official(&core)
}
#[command]
pub async fn launch_instance(core: S<'_>, instance: String, address: String) -> Result<()> {
    launcher::open_prism(&core, &instance, &address)
}
