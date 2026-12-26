//! Finding, probing, choosing and installing Java runtimes.

use crate::{
    core::Core,
    downloads::{self, Checksum, Progress},
    error::{AppError, Result},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct JavaRuntime {
    pub path: PathBuf,
    pub major: u32,
    pub version: String,
    pub vendor: String,
    pub arch: String,
    /// Installed by EmberHost.
    pub managed: bool,
}

const EXE: &str = if cfg!(windows) { "java.exe" } else { "java" };

fn candidates(core: &Core) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let mut homes: Vec<PathBuf> = Vec::new();
    if let Some(h) = std::env::var_os("JAVA_HOME") {
        homes.push(h.into());
    }
    let mut parents: Vec<PathBuf> = vec![core.java_dir()];
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(pf) = std::env::var_os(var).map(PathBuf::from) {
                for vendor in ["Java", "Eclipse Adoptium", "Eclipse Foundation", "Microsoft", "Zulu", "BellSoft", "Amazon Corretto", "Semeru", "GraalVM", "AdoptOpenJDK"] {
                    parents.push(pf.join(vendor));
                }
            }
        }
        if let Some(l) = dirs::data_local_dir() {
            parents.push(l.join("Programs").join("Eclipse Adoptium"));
        }
        if let Some(r) = dirs::data_dir() {
            parents.push(r.join("PrismLauncher").join("java"));
        }
        #[cfg(windows)]
        homes.extend(registry_homes());
    } else {
        parents.extend(["/usr/lib/jvm", "/usr/java", "/opt/java", "/Library/Java/JavaVirtualMachines"].map(PathBuf::from));
        if let Some(h) = dirs::home_dir() {
            parents.push(h.join(".sdkman/candidates/java"));
        }
    }
    for p in parents {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            homes.push(e.path().join("Contents/Home"));
            homes.push(e.path());
        }
    }
    out.extend(homes.into_iter().map(|h| h.join("bin").join(EXE)));
    if let Some(path) = std::env::var_os("PATH") {
        out.extend(std::env::split_paths(&path).map(|p| p.join(EXE)));
    }
    let prefs = core.prefs();
    out.extend(prefs.java_paths.iter().chain(&prefs.default_java).map(PathBuf::from));
    out.retain(|p| p.is_file());
    out
}

#[cfg(windows)]
fn registry_homes() -> Vec<PathBuf> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = vec![];
    for base in ["SOFTWARE\\JavaSoft\\JDK", "SOFTWARE\\JavaSoft\\JRE", "SOFTWARE\\JavaSoft\\Java Runtime Environment"] {
        if let Ok(k) = hklm.open_subkey(base) {
            for name in k.enum_keys().flatten() {
                if let Ok(h) = k.open_subkey(name).and_then(|s| s.get_value::<String, _>("JavaHome")) {
                    out.push(h.into());
                }
            }
        }
    }
    out
}

pub fn parse_major(version: &str) -> Option<u32> {
    let v = version.strip_prefix("1.").unwrap_or(version);
    v.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

fn parse_probe(out: &str) -> Option<(String, String, String, PathBuf)> {
    let get = |key: &str| {
        out.lines().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().to_string()))
    };
    Some((get("java.version")?, get("java.vendor").unwrap_or_default(), get("os.arch").unwrap_or_default(), get("java.home")?.into()))
}

/// Run the executable to learn what it is. PATH shims resolve to the real
/// `java.home`, so EmberHost supervises the JVM itself and not a wrapper.
pub async fn probe(core: &Core, exe: &Path) -> Result<JavaRuntime> {
    if let Some(j) = core.java_cache.lock().unwrap().get(exe) {
        if j.path.is_file() {
            return Ok(j.clone());
        }
    }
    let bad = || AppError::new("java_invalid", format!("{} is not a working Java runtime.", exe.display()));
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(["-XshowSettings:properties", "-version"]).stdin(std::process::Stdio::null()).kill_on_drop(true);
    crate::processes::hide_window(&mut cmd);
    let out = tokio::time::timeout(Duration::from_secs(15), cmd.output()).await.map_err(|_| bad())?.map_err(|_| bad())?;
    let text = String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    let (version, vendor, arch, home) = parse_probe(&text).ok_or_else(bad)?;
    let real = home.join("bin").join(EXE);
    let path = if real.is_file() { real } else { exe.to_path_buf() };
    let j = JavaRuntime {
        major: parse_major(&version).ok_or_else(bad)?,
        managed: path.starts_with(core.java_dir()),
        path,
        version,
        vendor,
        arch,
    };
    core.java_cache.lock().unwrap().insert(exe.to_path_buf(), j.clone());
    Ok(j)
}

pub async fn detect(core: &Arc<Core>) -> Vec<JavaRuntime> {
    let list = { let c = core.clone(); tokio::task::spawn_blocking(move || candidates(&c)).await.unwrap_or_default() };
    let probes = futures_util::future::join_all(list.iter().map(|p| probe(core, p))).await;
    let mut out: Vec<JavaRuntime> = Vec::new();
    for j in probes.into_iter().flatten() {
        let key = j.path.canonicalize().unwrap_or_else(|_| j.path.clone());
        if !out.iter().any(|o| o.path.canonicalize().unwrap_or_else(|_| o.path.clone()) == key) {
            out.push(j);
        }
    }
    out.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.path.cmp(&b.path)));
    out
}

/// Whether a runtime suits the version Minecraft asks for. Old releases and
/// their mod loaders break on newer Java, so before 17 the match is exact.
pub fn suits(major: u32, required: Option<u32>) -> bool {
    match required {
        None => true,
        Some(r) if r < 17 => major == r,
        Some(r) => major >= r,
    }
}

fn is_64(j: &JavaRuntime) -> bool {
    j.arch.contains("64")
}

pub fn choose(list: &[JavaRuntime], required: Option<u32>) -> Option<&JavaRuntime> {
    let fit = list.iter().filter(|j| suits(j.major, required));
    // Closest to what was asked for; with no requirement, the newest.
    fit.min_by_key(|j| (!is_64(j), if required.is_some() { j.major } else { u32::MAX - j.major }))
}

/// Explicit server choice, then a suitable default, then the best detected.
pub async fn pick(core: &Arc<Core>, explicit: Option<&str>, required: Option<u32>) -> Result<JavaRuntime> {
    if let Some(p) = explicit.filter(|p| !p.is_empty()) {
        return probe(core, Path::new(p)).await;
    }
    if let Some(d) = core.prefs().default_java {
        if let Ok(j) = probe(core, Path::new(&d)).await {
            if suits(j.major, required) {
                return Ok(j);
            }
        }
    }
    choose(&detect(core).await, required).cloned().ok_or_else(|| {
        let need = required.map(|r| format!("Java {r}")).unwrap_or_else(|| "Java".into());
        AppError::new("java_missing", format!("{need} is not installed. EmberHost can download it for you in Settings, Java."))
    })
}

#[derive(Deserialize)]
struct Asset {
    binary: Binary,
}
#[derive(Deserialize)]
struct Binary {
    package: Package,
}
#[derive(Deserialize)]
struct Package {
    link: String,
    checksum: String,
}

/// Major versions Adoptium currently offers.
pub async fn available(core: &Core) -> Result<Vec<u32>> {
    #[derive(Deserialize)]
    struct R {
        available_releases: Vec<u32>,
    }
    let r: R = downloads::json(core, "https://api.adoptium.net/v3/info/available_releases").await?;
    Ok(r.available_releases)
}

/// Download an Eclipse Temurin runtime from Adoptium into EmberHost's folder.
pub async fn install(core: &Arc<Core>, major: u32, cancel: &CancellationToken, progress: Progress<'_>) -> Result<JavaRuntime> {
    let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" };
    let mut found = None;
    // Some majors have no JRE build for every platform; the JDK works too.
    for image in ["jre", "jdk"] {
        let url = format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type={image}&os={os}&vendor=eclipse");
        let assets: Vec<Asset> = downloads::json(core, &url).await?;
        if let Some(a) = assets.into_iter().next() {
            found = Some(a.binary.package);
            break;
        }
    }
    let pkg = found.ok_or_else(|| AppError::new("java_unavailable", format!("Adoptium has no Java {major} build for this computer.")))?;
    let zip = pkg.link.ends_with(".zip");
    let archive = core.cache_dir().join(format!("temurin-{major}.{}", if zip { "zip" } else { "tar.gz" }));
    downloads::fetch(core, &pkg.link, &archive, Some(&Checksum::Sha256(pkg.checksum)), cancel, progress).await?;

    let staging = core.java_dir().join(format!(".unpack-{}", uuid::Uuid::new_v4().simple()));
    let target = core.java_dir().join(format!("temurin-{major}"));
    let (a, s, t) = (archive.clone(), staging.clone(), target.clone());
    let unpacked = tokio::task::spawn_blocking(move || -> Result<()> {
        if zip {
            crate::filesystem::unzip(&a, &s)?;
        } else {
            std::fs::create_dir_all(&s)?;
            tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(&a)?)).unpack(&s)?;
        }
        let inner = std::fs::read_dir(&s)?.flatten().map(|e| e.path()).find(|p| p.is_dir()).ok_or_else(|| AppError::new("archive", "The Java download was empty."))?;
        if t.exists() {
            std::fs::remove_dir_all(&t).map_err(|e| AppError::from(e).context("This Java runtime is in use. Stop servers that use it first"))?;
        }
        Ok(std::fs::rename(inner, &t)?)
    })
    .await?;
    let _ = tokio::fs::remove_dir_all(&staging).await;
    let _ = tokio::fs::remove_file(&archive).await;
    unpacked?;
    core.java_cache.lock().unwrap().clear();
    let home = if target.join("Contents/Home").exists() { target.join("Contents/Home") } else { target };
    probe(core, &home.join("bin").join(EXE)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(major: u32, arch: &str) -> JavaRuntime {
        JavaRuntime { path: format!("/j{major}{arch}").into(), major, version: String::new(), vendor: String::new(), arch: arch.into(), managed: false }
    }

    #[test]
    fn majors() {
        assert_eq!(parse_major("1.8.0_412"), Some(8));
        assert_eq!(parse_major("21.0.4"), Some(21));
        assert_eq!(parse_major("25-ea"), Some(25));
    }

    #[test]
    fn choice_prefers_closest_64_bit() {
        let l = [j(25, "amd64"), j(21, "amd64"), j(17, "x86"), j(8, "amd64")];
        assert_eq!(choose(&l, Some(17)).unwrap().major, 21);
        assert_eq!(choose(&l, Some(8)).unwrap().major, 8);
        assert_eq!(choose(&l, None).unwrap().major, 25);
        assert!(choose(&l, Some(16)).is_none());
        assert!(choose(&l, Some(26)).is_none());
    }

    #[test]
    fn probe_output() {
        let t = "Property settings:\n    java.home = C:\\Program Files\\Java\\jdk-21\n    java.vendor = Oracle\n    java.version = 21.0.1\n    os.arch = amd64\n";
        let (v, _, a, h) = parse_probe(t).unwrap();
        assert_eq!((v.as_str(), a.as_str()), ("21.0.1", "amd64"));
        assert_eq!(h, PathBuf::from("C:\\Program Files\\Java\\jdk-21"));
    }
}
