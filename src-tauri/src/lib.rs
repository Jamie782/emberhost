//! EmberHost: a local-first Minecraft server manager.

pub mod backups;
mod commands;
pub mod content;
pub mod core;
mod credentials;
pub mod database;
pub mod diagnostics;
pub mod downloads;
pub mod error;
pub mod events;
pub mod filesystem;
pub mod java;
pub mod launcher;
mod logging;
pub mod monitoring;
pub mod networking;
pub mod preferences;
pub mod processes;
pub mod providers;
pub mod servers;

use crate::{core::Core, preferences::CloseBehaviour, servers::{lifecycle, registry}};
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

struct TauriSink(AppHandle);

impl events::EventSink for TauriSink {
    fn emit(&self, name: &str, payload: serde_json::Value) {
        if let Err(e) = self.0.emit(name, payload) {
            log::warn!("event {name} was not delivered: {e}");
        }
    }
    fn notify(&self, title: &str, body: &str) {
        if let Err(e) = self.0.notification().builder().title(title).body(body).show() {
            log::warn!("notification failed: {e}");
        }
    }
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Closing never ends a server silently: ask, hide, or stop them first.
fn request_close(app: &AppHandle) {
    let core = app.state::<Arc<Core>>().inner().clone();
    let live = lifecycle::live_count(&core);
    match core.prefs().close_behaviour {
        CloseBehaviour::Tray => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
        }
        _ if live == 0 => app.exit(0),
        behaviour => {
            show(app);
            let _ = app.emit("close-request", serde_json::json!({ "live": live, "stop": behaviour == CloseBehaviour::StopAndQuit }));
        }
    }
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open EmberHost", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("EmberHost")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show(app),
            "quit" => {
                let core = app.state::<Arc<Core>>().inner().clone();
                if lifecycle::live_count(&core) == 0 {
                    app.exit(0);
                } else {
                    show(app);
                    let _ = app.emit("close-request", serde_json::json!({ "live": lifecycle::live_count(&core), "stop": false }));
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show(t.app_handle());
            }
        });
    if let Some(i) = app.default_window_icon() {
        b = b.icon(i.clone());
    }
    b.build(app)?;
    Ok(())
}

async fn start_marked(core: Arc<Core>) {
    for c in registry::all(&core).unwrap_or_default().into_iter().filter(|c| c.start_with_app) {
        if let Err(e) = lifecycle::start(&core, &c.id).await {
            log::warn!("{} did not start with EmberHost: {e}", c.name);
        }
    }
}

pub fn run() {
    let result = tauri::Builder::default()
        // First, so a second launch focuses this window instead of racing for the servers.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE - tauri_plugin_window_state::StateFlags::DECORATIONS).build())
        .setup(|app| {
            let dir = core::default_data_dir();
            std::fs::create_dir_all(&dir)?;
            logging::init(&dir);
            let core = Core::new(&dir, Arc::new(TauriSink(app.handle().clone()))).map_err(|e| {
                log::error!("could not start: {e}");
                e
            })?;
            logging::detailed(core.prefs().developer_mode);
            app.manage(core.clone());
            if let Err(e) = tray(app) {
                // Some Linux desktops have no tray; the app still works.
                log::warn!("no tray icon: {e}");
            }
            tauri::async_runtime::spawn(monitoring::run(core.clone()));
            tauri::async_runtime::spawn(backups::scheduler(core.clone()));
            tauri::async_runtime::spawn(start_marked(core));
            Ok(())
        })
        .on_window_event(|w, e| match e {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                request_close(w.app_handle());
            }
            WindowEvent::Resized(_) => {
                let hide = w.app_handle().try_state::<Arc<Core>>().is_some_and(|c| c.prefs().minimise_to_tray);
                if hide && w.is_minimized().unwrap_or(false) {
                    let _ = w.hide();
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::servers::list_servers,
            commands::servers::create_server,
            commands::servers::retry_install,
            commands::servers::cancel_job,
            commands::servers::change_version,
            commands::servers::update_server,
            commands::servers::set_server_icon,
            commands::servers::delete_server,
            commands::servers::duplicate_server,
            commands::servers::inspect_import,
            commands::servers::import_server,
            commands::servers::accept_eula,
            commands::servers::next_port,
            commands::servers::port_status,
            commands::servers::start_server,
            commands::servers::stop_server,
            commands::servers::restart_server,
            commands::servers::kill_server,
            commands::servers::send_command,
            commands::servers::get_console,
            commands::servers::export_console,
            commands::servers::query_ticks,
            commands::servers::get_history,
            commands::servers::disk_usage,
            commands::servers::memory_plan,
            commands::servers::software_versions,
            commands::servers::software_builds,
            commands::servers::required_java,
            commands::servers::get_properties,
            commands::servers::set_properties,
            commands::servers::list_players,
            commands::servers::player_action,
            commands::servers::player_skin,
            commands::servers::list_worlds,
            commands::servers::create_world,
            commands::servers::activate_world,
            commands::servers::rename_world,
            commands::servers::import_world,
            commands::servers::export_world,
            commands::servers::delete_world,
            commands::servers::reset_world,
            commands::servers::list_crashes,
            commands::servers::get_crash,
            commands::servers::dismiss_crash,
            commands::manage::fs_list,
            commands::manage::fs_search,
            commands::manage::fs_read,
            commands::manage::fs_write,
            commands::manage::fs_mkdir,
            commands::manage::fs_create,
            commands::manage::fs_rename,
            commands::manage::fs_delete,
            commands::manage::fs_duplicate,
            commands::manage::fs_upload,
            commands::manage::fs_download,
            commands::manage::fs_extract,
            commands::manage::fs_reveal,
            commands::manage::list_backups,
            commands::manage::create_backup,
            commands::manage::restore_backup,
            commands::manage::restore_backup_as_new,
            commands::manage::delete_backup,
            commands::manage::verify_backup,
            commands::manage::export_backup,
            commands::manage::open_backup_dir,
            commands::manage::list_content,
            commands::manage::search_content,
            commands::manage::content_categories,
            commands::manage::content_versions,
            commands::manage::install_content,
            commands::manage::toggle_content,
            commands::manage::uninstall_content,
            commands::manage::import_content,
            commands::manage::content_updates,
            commands::manage::install_crossplay,
            commands::manage::network_info,
            commands::manage::ping_server,
            commands::manage::public_check,
            commands::manage::set_public_address,
            commands::manage::use_public_ip,
            commands::manage::add_domain,
            commands::manage::remove_domain,
            commands::manage::check_domain,
            commands::manage::tunnel_status,
            commands::manage::start_tunnel,
            commands::manage::stop_tunnel,
            commands::manage::list_launchers,
            commands::manage::open_launcher,
            commands::manage::launch_instance,
            commands::app::app_info,
            commands::app::get_preferences,
            commands::app::set_preferences,
            commands::app::reset_preferences,
            commands::app::export_preferences,
            commands::app::read_preferences_file,
            commands::app::list_java,
            commands::app::add_java,
            commands::app::available_java,
            commands::app::install_java,
            commands::app::has_credential,
            commands::app::set_credential,
            commands::app::check_updates,
            commands::app::read_app_log,
            commands::app::open_data_dir,
            commands::app::hide_to_tray,
            commands::app::stop_all_and_quit,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        log::error!("{e}");
        eprintln!("EmberHost could not start: {e}");
        std::process::exit(1);
    }
}
