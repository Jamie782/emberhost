//! Application preferences. Every field has a default, so old settings files
//! keep working when fields are added.

use crate::{database::Db, error::Result};
use serde::{Deserialize, Serialize};

const KEY: &str = "preferences";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloseBehaviour {
    #[default]
    Ask,
    Tray,
    StopAndQuit,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BackupPolicy {
    pub enabled: bool,
    pub every_hours: u32,
    pub max_count: u32,
    /// 0 means no size limit.
    pub max_total_gb: u32,
    pub world_only: bool,
}
impl Default for BackupPolicy {
    fn default() -> Self {
        Self { enabled: false, every_hours: 24, max_count: 10, max_total_gb: 0, world_only: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    // General
    pub launch_on_startup: bool,
    pub minimise_to_tray: bool,
    pub close_behaviour: CloseBehaviour,
    pub server_dir: Option<String>,
    pub notifications: bool,
    pub auto_update_check: bool,
    // Appearance
    pub theme: String,
    pub accent: String,
    pub sidebar_width: u32,
    pub sidebar_collapsed: bool,
    pub compact: bool,
    pub reduce_motion: bool,
    pub ui_scale: u32,
    pub ambient_glow: bool,
    // Java
    pub java_paths: Vec<String>,
    pub default_java: Option<String>,
    pub default_jvm_args: String,
    // Servers
    pub default_min_ram_mb: u32,
    pub default_max_ram_mb: u32,
    /// 0 means "work it out from installed memory".
    pub memory_budget_mb: u32,
    pub default_port: u16,
    pub auto_restart: bool,
    pub stop_timeout_secs: u32,
    // Backups
    pub backup_dir: Option<String>,
    pub compression_level: u32,
    pub backup_policy: BackupPolicy,
    // Launcher
    pub launcher_path: Option<String>,
    pub prism_path: Option<String>,
    // Tunnels
    pub ngrok_path: Option<String>,
    // Advanced
    pub developer_mode: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            launch_on_startup: false,
            minimise_to_tray: false,
            close_behaviour: CloseBehaviour::Ask,
            server_dir: None,
            notifications: true,
            auto_update_check: true,
            theme: "dark".into(),
            accent: "#BC414C".into(),
            sidebar_width: 300,
            sidebar_collapsed: false,
            compact: false,
            reduce_motion: false,
            ui_scale: 100,
            ambient_glow: true,
            java_paths: vec![],
            default_java: None,
            default_jvm_args: String::new(),
            default_min_ram_mb: 1024,
            default_max_ram_mb: 3072,
            memory_budget_mb: 0,
            default_port: 25565,
            auto_restart: false,
            stop_timeout_secs: 60,
            backup_dir: None,
            compression_level: 6,
            backup_policy: BackupPolicy::default(),
            launcher_path: None,
            prism_path: None,
            ngrok_path: None,
            developer_mode: false,
        }
    }
}

impl Preferences {
    /// Clamp values that would break the interface or the server lifecycle.
    pub fn sanitised(mut self) -> Self {
        self.sidebar_width = self.sidebar_width.clamp(240, 380);
        self.ui_scale = self.ui_scale.clamp(80, 150);
        self.compression_level = self.compression_level.min(9);
        self.stop_timeout_secs = self.stop_timeout_secs.clamp(10, 600);
        self.default_max_ram_mb = self.default_max_ram_mb.max(512);
        self.default_min_ram_mb = self.default_min_ram_mb.clamp(256, self.default_max_ram_mb);
        self.default_port = self.default_port.max(1024);
        self.backup_policy.every_hours = self.backup_policy.every_hours.clamp(1, 24 * 30);
        self.backup_policy.max_count = self.backup_policy.max_count.clamp(1, 500);
        let hex = self.accent.strip_prefix('#').unwrap_or("");
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            self.accent = Self::default().accent;
        }
        if !["dark", "light", "system"].contains(&self.theme.as_str()) {
            self.theme = "dark".into();
        }
        self
    }
}

pub fn load(db: &Db) -> Preferences {
    match db.get_setting::<Preferences>(KEY) {
        Ok(p) => p.unwrap_or_default().sanitised(),
        Err(e) => {
            log::warn!("preferences unreadable, using defaults: {e}");
            Preferences::default()
        }
    }
}

pub fn save(db: &Db, prefs: Preferences) -> Result<Preferences> {
    let prefs = prefs.sanitised();
    db.set_setting(KEY, &prefs)?;
    Ok(prefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let p: Preferences = serde_json::from_str(r#"{"theme":"light","gone":1}"#).unwrap();
        assert_eq!(p.theme, "light");
        assert_eq!(p.default_port, 25565);
    }

    #[test]
    fn bad_values_are_clamped() {
        let p = Preferences { ui_scale: 9000, accent: "url(x)".into(), ..Default::default() }.sanitised();
        assert_eq!(p.ui_scale, 150);
        assert_eq!(p.accent, "#BC414C");
    }
}
