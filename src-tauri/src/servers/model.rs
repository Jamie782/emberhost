//! Persistent server configuration and the lifecycle state machine.

use crate::preferences::BackupPolicy;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Software {
    Vanilla,
    Paper,
    Purpur,
    Fabric,
    Quilt,
    Forge,
    Neoforge,
    Velocity,
    Custom,
}

impl Software {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Paper => "Paper",
            Self::Purpur => "Purpur",
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::Forge => "Forge",
            Self::Neoforge => "NeoForge",
            Self::Velocity => "Velocity",
            Self::Custom => "Custom",
        }
    }
    pub fn is_proxy(self) -> bool {
        self == Self::Velocity
    }
    pub fn is_bukkit(self) -> bool {
        matches!(self, Self::Paper | Self::Purpur)
    }
    /// Folder that holds add-ons, for software that supports them.
    pub fn content_dir(self) -> Option<&'static str> {
        match self {
            Self::Paper | Self::Purpur | Self::Velocity => Some("plugins"),
            Self::Fabric | Self::Quilt | Self::Forge | Self::Neoforge => Some("mods"),
            _ => None,
        }
    }
    pub fn stop_command(self) -> &'static str {
        if self.is_proxy() { "shutdown" } else { "stop" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Installing,
    Stopped,
    Starting,
    Running,
    Stopping,
    Restarting,
    Crashed,
    Updating,
    Failed,
}

impl Status {
    /// The allowed edges of the lifecycle. Anything else is a bug or a race.
    pub fn can_become(self, next: Status) -> bool {
        use Status::*;
        matches!(
            (self, next),
            (Installing, Stopped | Failed)
                | (Failed, Installing | Starting | Updating | Stopped)
                | (Stopped, Starting | Updating | Installing)
                | (Crashed, Starting | Updating | Stopped)
                | (Starting, Running | Stopping | Restarting | Failed | Stopped | Crashed)
                | (Running, Stopping | Restarting | Crashed | Stopped)
                | (Stopping, Stopped)
                | (Restarting, Starting | Stopped | Failed)
                | (Updating, Stopped | Failed)
        )
    }
    /// A server process may exist in these states.
    pub fn is_live(self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Stopping | Self::Restarting)
    }
    pub fn is_idle(self) -> bool {
        matches!(self, Self::Stopped | Self::Crashed | Self::Failed)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Installing => "installing",
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Restarting => "restarting",
            Self::Crashed => "crashed",
            Self::Updating => "updating",
            Self::Failed => "failed",
        }
    }
}

/// What to hand to Java, relative to the server directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Launch {
    Jar { path: String },
    /// Modern Forge and NeoForge start from an arguments file.
    ArgsFile { path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub software: Software,
    pub version: String,
    #[serde(default)]
    pub build: Option<String>,
    pub dir: PathBuf,
    /// EmberHost created this folder, so it may offer to delete it.
    #[serde(default)]
    pub owns_dir: bool,
    #[serde(default)]
    pub launch: Option<Launch>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub required_java: Option<u32>,
    pub min_ram_mb: u32,
    pub max_ram_mb: u32,
    #[serde(default)]
    pub jvm_args: String,
    pub port: u16,
    #[serde(default)]
    pub auto_restart: bool,
    #[serde(default)]
    pub start_with_app: bool,
    #[serde(default)]
    pub backup_policy: BackupPolicy,
    pub created_at: String,
    #[serde(default)]
    pub last_started_at: Option<String>,
    /// Properties still to be written by an unfinished installation.
    #[serde(default)]
    pub pending: Option<PendingInstall>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PendingInstall {
    pub eula_accepted: bool,
    #[serde(default)]
    pub properties: Vec<(String, String)>,
    #[serde(default)]
    pub custom_jar: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::Status::*;

    #[test]
    fn lifecycle_edges() {
        assert!(Stopped.can_become(Starting));
        assert!(Starting.can_become(Running));
        assert!(Running.can_become(Crashed));
        assert!(!Running.can_become(Starting), "a running server must not start twice");
        assert!(!Stopping.can_become(Starting));
        assert!(!Installing.can_become(Starting));
        assert!(!Updating.can_become(Starting));
    }
}
