//! Opening the user's own Minecraft launcher. EmberHost never handles
//! accounts: the launcher keeps its existing session.

use crate::{core::Core, error::{AppError, Result}};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct Launchers {
    pub official: Option<PathBuf>,
    pub prism: Option<PathBuf>,
    pub instances: Vec<Instance>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
}

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn first(custom: Option<String>, list: Vec<Option<PathBuf>>) -> Option<PathBuf> {
    custom.map(PathBuf::from).into_iter().chain(list.into_iter().flatten()).find(|p| p.exists())
}

pub fn detect(core: &Core) -> Launchers {
    let p = core.prefs();
    let (official, prism) = if cfg!(windows) {
        (
            vec![
                env("SystemDrive").map(|d| PathBuf::from(format!("{}\\", d.display())).join("XboxGames/Minecraft Launcher/Content/Minecraft.exe")),
                env("ProgramFiles(x86)").map(|d| d.join("Minecraft Launcher/MinecraftLauncher.exe")),
                env("ProgramFiles").map(|d| d.join("Minecraft Launcher/MinecraftLauncher.exe")),
            ],
            vec![env("LOCALAPPDATA").map(|d| d.join("Programs/PrismLauncher/prismlauncher.exe")), env("ProgramFiles").map(|d| d.join("PrismLauncher/prismlauncher.exe"))],
        )
    } else if cfg!(target_os = "macos") {
        (vec![Some("/Applications/Minecraft.app/Contents/MacOS/launcher".into())], vec![Some("/Applications/Prism Launcher.app/Contents/MacOS/prismlauncher".into())])
    } else {
        (vec![Some("/usr/bin/minecraft-launcher".into())], vec![Some("/usr/bin/prismlauncher".into())])
    };
    let prism = first(p.prism_path, prism);
    Launchers { official: first(p.launcher_path, official), instances: if prism.is_some() { instances() } else { vec![] }, prism }
}

fn instances() -> Vec<Instance> {
    dirs::data_dir().map(|d| read_instances(&d.join("PrismLauncher").join("instances"))).unwrap_or_default()
}

fn read_instances(dir: &Path) -> Vec<Instance> {
    let mut out: Vec<Instance> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let cfg = std::fs::read_to_string(e.path().join("instance.cfg")).ok()?;
            let id = e.file_name().to_string_lossy().into_owned();
            let version = std::fs::read(e.path().join("mmc-pack.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| {
                v["components"].as_array()?.iter().find(|c| c["uid"] == "net.minecraft")?["version"].as_str().map(String::from)
            });
            Some(Instance { name: cfg.lines().find_map(|l| l.strip_prefix("name=")).unwrap_or(&id).to_string(), id, version })
        })
        .collect();
    out.sort_by_key(|i| i.name.to_lowercase());
    out
}

fn spawn(exe: &Path, args: &[&str]) -> Result<()> {
    std::process::Command::new(exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::from(e).context("The launcher could not be opened"))
}

pub fn open_official(core: &Core) -> Result<()> {
    spawn(&detect(core).official.ok_or_else(|| AppError::not_found("The Minecraft Launcher"))?, &[])
}

/// Uses Prism's documented `--launch` and `--server` options.
pub fn open_prism(core: &Core, instance: &str, address: &str) -> Result<()> {
    let l = detect(core);
    if !l.instances.iter().any(|i| i.id == instance) {
        return Err(AppError::not_found("That instance"));
    }
    crate::networking::split_address(address)?;
    spawn(&l.prism.ok_or_else(|| AppError::not_found("Prism Launcher"))?, &["--launch", instance, "--server", address])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prism_instances() {
        let d = tempfile::tempdir().unwrap();
        let i = d.path().join("one");
        std::fs::create_dir(&i).unwrap();
        std::fs::write(i.join("instance.cfg"), "[General]\nname=My Pack\n").unwrap();
        std::fs::write(i.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.21.4"}]}"#).unwrap();
        assert_eq!(read_instances(d.path()), [Instance { id: "one".into(), name: "My Pack".into(), version: Some("1.21.4".into()) }]);
    }
}
