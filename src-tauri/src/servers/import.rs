//! Bringing in servers that already exist, from a folder or a ZIP.

use super::{
    install::{find_forge_launch, jar_version},
    model::{Launch, ServerConfig, Software, Status},
    properties, registry,
};
use crate::{
    core::Core,
    error::{AppError, Result},
};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug, Clone, Serialize)]
pub struct Detected {
    pub software: Software,
    pub version: Option<String>,
    pub launch: Launch,
    pub required_java: Option<u32>,
    pub port: u16,
    pub jars: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ImportRequest {
    pub path: String,
    pub name: String,
    /// Use the folder where it is instead of copying it.
    pub in_place: bool,
    pub max_ram_mb: u32,
}

fn main_class(jar: &Path) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
    let mut s = String::new();
    z.by_name("META-INF/MANIFEST.MF").ok()?.take(64 * 1024).read_to_string(&mut s).ok()?;
    s.lines().find_map(|l| l.strip_prefix("Main-Class:")).map(|v| v.trim().to_string())
}

pub fn detect(dir: &Path) -> Result<Detected> {
    let mut jars: Vec<String> = std::fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_lowercase().ends_with(".jar") && !n.contains("installer"))
        .collect();
    jars.sort();
    let props = properties::read(dir);
    let port = props.get("server-port").and_then(|p| p.trim().parse().ok()).unwrap_or(25565);
    let inner = jars.iter().find_map(|j| jar_version(&dir.join(j)));
    let done = |software, version: Option<String>, launch, java: Option<u32>| Detected {
        software,
        version: version.or(inner.as_ref().map(|i| i.0.clone())),
        launch,
        required_java: java.or(inner.as_ref().and_then(|i| i.1)),
        port,
        jars: jars.clone(),
    };
    if let Some(l) = find_forge_launch(dir, "") {
        let neo = matches!(&l, Launch::ArgsFile { path } if path.contains("neoforged"));
        let sub = |p: &str| std::fs::read_dir(dir.join(p)).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).max_by(|a, b| crate::providers::cmp(a, b));
        let version = sub("libraries/net/minecraft/server").map(|v| v.split('-').next().unwrap_or("").to_string());
        return Ok(done(if neo { Software::Neoforge } else { Software::Forge }, version, l, None));
    }
    let jar = |n: &str| Launch::Jar { path: n.to_string() };
    for (name, sw) in [("fabric-server-launch.jar", Software::Fabric), ("quilt-server-launch.jar", Software::Quilt)] {
        if jars.iter().any(|j| j == name) {
            return Ok(done(sw, None, jar(name), None));
        }
    }
    let mut fallback = None;
    for j in &jars {
        let main = main_class(&dir.join(j)).unwrap_or_default();
        let lower = j.to_lowercase();
        if main.contains("velocity") {
            return Ok(done(Software::Velocity, version_in(j), jar(j), None));
        }
        if main.contains("paperclip") {
            return Ok(done(if lower.contains("purpur") { Software::Purpur } else { Software::Paper }, None, jar(j), None));
        }
        if main.starts_with("net.fabricmc") {
            return Ok(done(Software::Fabric, None, jar(j), None));
        }
        if main.starts_with("net.minecraft") {
            return Ok(done(Software::Vanilla, None, jar(j), None));
        }
        if !main.is_empty() {
            fallback.get_or_insert_with(|| j.clone());
        }
    }
    let j = fallback.ok_or_else(|| AppError::new("not_a_server", "No Minecraft server was found in that folder."))?;
    Ok(done(Software::Custom, None, jar(&j), None))
}

fn version_in(name: &str) -> Option<String> {
    let r = regex::Regex::new(r"\d+\.\d+(?:\.\d+)?(?:-SNAPSHOT)?").unwrap();
    r.find(name).map(|m| m.as_str().to_string())
}

/// ZIPs often wrap everything in one folder; look inside it.
fn unwrap_single(dir: PathBuf) -> PathBuf {
    let items: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    match items.as_slice() {
        [one] if one.is_dir() => unwrap_single(one.clone()),
        _ => dir,
    }
}

pub fn run(core: &Arc<Core>, req: ImportRequest) -> Result<String> {
    let name = registry::valid_server_name(&req.name)?;
    registry::valid_memory(req.max_ram_mb.min(1024), req.max_ram_mb)?;
    let src = PathBuf::from(&req.path);
    let zip = src.is_file();
    if !zip {
        detect(&src)?; // fail before copying anything
    }
    if req.in_place && registry::all(core)?.iter().any(|c| c.dir == src) {
        return Err(AppError::new("exists", "This folder already belongs to one of your servers."));
    }
    let owns_dir = zip || !req.in_place;
    let dir = if owns_dir {
        let parent = core.server_dir();
        std::fs::create_dir_all(&parent)?;
        let to = registry::new_dir(&parent, &name);
        let staging = parent.join(format!(".import-{}", uuid::Uuid::new_v4().simple()));
        let r = (|| {
            if zip {
                crate::filesystem::unzip(&src, &staging)?;
                let root = unwrap_single(staging.clone());
                detect(&root)?;
                Ok(std::fs::rename(root, &to)?)
            } else {
                crate::filesystem::copy_dir(&src, &to, &|r| !r.ends_with("session.lock"))
            }
        })();
        let _ = std::fs::remove_dir_all(&staging);
        if let Err(e) = r {
            let _ = std::fs::remove_dir_all(&to);
            return Err(e);
        }
        to
    } else {
        src
    };
    let d = detect(&dir)?;
    let prefs = core.prefs();
    let cfg = ServerConfig {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        description: String::new(),
        software: d.software,
        version: d.version.unwrap_or_else(|| "Unknown".into()),
        build: None,
        dir,
        owns_dir,
        launch: Some(d.launch),
        java_path: None,
        required_java: d.required_java,
        min_ram_mb: req.max_ram_mb.min(1024),
        max_ram_mb: req.max_ram_mb,
        jvm_args: String::new(),
        port: d.port,
        auto_restart: prefs.auto_restart,
        start_with_app: false,
        backup_policy: prefs.backup_policy,
        created_at: chrono::Utc::now().to_rfc3339(),
        last_started_at: None,
        pending: None,
    };
    registry::insert(core, &cfg, Status::Stopped)?;
    Ok(cfg.id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    pub fn fake_jar(path: &Path, main: &str, version: Option<&str>) {
        let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        w.start_file("META-INF/MANIFEST.MF", o).unwrap();
        write!(w, "Manifest-Version: 1.0\r\nMain-Class: {main}\r\n").unwrap();
        if let Some(v) = version {
            w.start_file("version.json", o).unwrap();
            write!(w, r#"{{"id":"{v}","java_version":21}}"#).unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn detects_software() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(detect(d.path()).unwrap_err().code, "not_a_server");
        fake_jar(&d.path().join("server.jar"), "net.minecraft.bundler.Main", Some("1.21.4"));
        let r = detect(d.path()).unwrap();
        assert_eq!((r.software, r.version.as_deref(), r.required_java), (Software::Vanilla, Some("1.21.4"), Some(21)));
        fake_jar(&d.path().join("fabric-server-launch.jar"), "net.fabricmc.installer.ServerLauncher", None);
        assert_eq!(detect(d.path()).unwrap().software, Software::Fabric);
    }
}
