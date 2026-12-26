//! Local crash analysis. Nothing leaves the computer.

use crate::{core::Core, error::{AppError, Result}, processes::log_parser, servers::model::ServerConfig};
use regex::RegexSet;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitKind {
    FailedStart,
    Crash,
    Forced,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Finding {
    pub id: String,
    pub cause: String,
    pub fix: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashReport {
    pub id: String,
    pub server_id: String,
    pub server_name: String,
    pub created_at: String,
    pub kind: ExitKind,
    pub exit_code: Option<i32>,
    pub uptime_secs: Option<i64>,
    pub software: String,
    pub version: String,
    pub java: Option<String>,
    pub findings: Vec<Finding>,
    pub tail: Vec<String>,
    /// Minecraft's own report, when it wrote one.
    pub crash_file: Option<String>,
}

struct Rule {
    id: &'static str,
    patterns: &'static [&'static str],
    cause: &'static str,
    fix: &'static str,
}

/// Ordered from most to least specific; the first match leads the report.
const RULES: &[Rule] = &[
    Rule { id: "eula", patterns: &[r"(?i)you need to agree to the eula"], cause: "The Minecraft EULA has not been accepted for this server.", fix: "Read the agreement and accept it when EmberHost asks on the next start." },
    Rule { id: "java", patterns: &[r"UnsupportedClassVersionError", r"has been compiled by a more recent version of the Java Runtime", r"(?i)requires (?:running the server with )?java \d+", r"(?i)unsupported java detected", r"(?i)unrecognized (?:vm )?option"], cause: "This server does not work with the Java version, or a Java option, it was started with.", fix: "Set Java to Automatic in the server's settings, and remove custom JVM arguments you do not need." },
    Rule { id: "port", patterns: &[r"(?i)FAILED TO BIND TO PORT", r"(?i)address already in use", r"java\.net\.BindException"], cause: "Another application is already using this server's port.", fix: "Choose another port in the server's settings, or stop the application using it." },
    Rule { id: "memory", patterns: &[r"java\.lang\.OutOfMemoryError", r"(?i)could not reserve enough space", r"(?i)insufficient memory for the java runtime", r"(?i)initial heap size set to a larger value"], cause: "The server ran out of memory, or the computer could not provide the amount it asked for.", fix: "Raise the server's maximum memory if there is room, or lower it and close other programs if the computer itself is short." },
    Rule { id: "disk", patterns: &[r"(?i)no space left on device", r"(?i)not enough space on the disk"], cause: "The disk is full.", fix: "Free some space, for example by deleting old backups, then start the server again." },
    Rule { id: "dependency", patterns: &[r"(?i)requires .*(?:which is missing|any version of|version .* or later of)", r"(?i)missing or unsupported mandatory dependencies", r"(?i)unknown/missing dependency plugins", r"(?i)UnknownDependencyException", r"(?i)mod .* requires .* or above"], cause: "A mod or plugin needs another one that is not installed.", fix: "Install the missing item named in the log lines below, or remove the one that needs it." },
    Rule { id: "incompatible", patterns: &[r"(?i)incompatible mods? (?:found|set)", r"(?i)mod resolution (?:failed|encountered)", r"(?i)Mixin apply .*failed", r"(?i)MixinApplyError", r"(?i)LoadingFailedException", r"(?i)duplicate mods? found", r"(?i)Some of your mods are incompatible"], cause: "Two mods conflict, or a mod does not support this Minecraft version.", fix: "Disable the mods named below one at a time, or install versions made for this Minecraft version." },
    Rule { id: "jar", patterns: &[r"(?i)invalid or corrupt jarfile", r"(?i)error: unable to access jarfile", r"java\.util\.zip\.ZipException", r"(?i)zip END header not found"], cause: "The server file, a mod or a plugin is damaged or missing.", fix: "Use Change version to download the server software again. If the lines below name a mod or plugin, reinstall that one." },
    Rule { id: "world_lock", patterns: &[r"session\.lock", r"(?i)already locked \(possibly by other"], cause: "The world is already open in another server process.", fix: "End the other process that uses this world, then start the server again." },
    Rule { id: "world_newer", patterns: &[r"(?i)trying to load.*(?:newer|downgrad)", r"(?i)world was saved with .*newer version", r"(?i)this world was .*newer version"], cause: "This world was last opened with a newer Minecraft version.", fix: "Change the server back to the newer version, or restore a backup made with this version." },
    Rule { id: "config", patterns: &[r"(?i)failed to load properties", r"(?i)InvalidConfigurationException", r"(?i)MalformedJsonException", r"org\.yaml\.snakeyaml", r"(?i)Exception (?:parsing|loading) config", r"(?i)ParsingException"], cause: "A configuration file contains a mistake.", fix: "Open the file named below in the Files tab and correct it, or delete it so the server creates a new one." },
    Rule { id: "permission", patterns: &[r"java\.nio\.file\.AccessDeniedException", r"(?i)permission denied", r"(?i)access is denied"], cause: "The server was not allowed to read or write one of its files.", fix: "Close programs that may have the file open, and check that your security software and the folder's permissions allow access." },
    Rule { id: "missing", patterns: &[r"java\.lang\.ClassNotFoundException", r"(?i)could not find or load main class", r"java\.nio\.file\.NoSuchFileException", r"(?i)could not open [`'\x22].*args\.txt"], cause: "Files the server needs are missing.", fix: "Use Change version to install the server software again." },
    Rule { id: "watchdog", patterns: &[r"(?i)a single server tick took", r"(?i)considering it to be crashed, server will forcibly shutdown"], cause: "The server froze for so long that it shut itself down.", fix: "Look for a slow mod or plugin in the lines below. Lowering the view distance also reduces the load." },
];

static SETS: LazyLock<Vec<RegexSet>> = LazyLock::new(|| RULES.iter().map(|r| RegexSet::new(r.patterns).unwrap()).collect());

pub fn finding(id: &str, lines: Vec<String>) -> Option<Finding> {
    RULES.iter().find(|r| r.id == id).map(|r| Finding { id: r.id.into(), cause: r.cause.into(), fix: r.fix.into(), lines })
}

pub fn analyse(lines: &[String]) -> Vec<Finding> {
    // Chat could quote an error; it never explains a crash.
    let usable: Vec<&String> = lines.iter().filter(|l| !log_parser::message(l).starts_with('<')).collect();
    RULES
        .iter()
        .zip(SETS.iter())
        .filter_map(|(r, set)| {
            let hits: Vec<String> = usable.iter().filter(|l| set.is_match(l)).take(6).map(|l| l.to_string()).collect();
            (!hits.is_empty()).then(|| Finding { id: r.id.into(), cause: r.cause.into(), fix: r.fix.into(), lines: hits })
        })
        .collect()
}

pub fn newest_crash_file(cfg: &ServerConfig, since: i64) -> Option<String> {
    std::fs::read_dir(cfg.dir.join("crash-reports"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let t = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
            (t >= since).then(|| (t, e.file_name().to_string_lossy().into_owned()))
        })
        .max()
        .map(|(_, n)| format!("crash-reports/{n}"))
}

pub fn save(core: &Core, r: &CrashReport) -> Result<()> {
    let raw = serde_json::to_string(r)?;
    core.db.with(|c| {
        c.execute("INSERT INTO crashes(id,server_id,created_at,data) VALUES(?1,?2,?3,?4)", params![r.id, r.server_id, r.created_at, raw])?;
        // Keep the history useful rather than endless.
        c.execute("DELETE FROM crashes WHERE server_id=?1 AND id NOT IN (SELECT id FROM crashes WHERE server_id=?1 ORDER BY created_at DESC LIMIT 30)", [&r.server_id])
    })?;
    core.emit("crash", r);
    Ok(())
}

pub fn list(core: &Core, server: Option<&str>, only_open: bool) -> Result<Vec<CrashReport>> {
    core.db.docs(
        "SELECT data FROM crashes WHERE (?1 IS NULL OR server_id=?1) AND (?2=0 OR dismissed=0) ORDER BY created_at DESC LIMIT 100",
        params![server, only_open],
    )
}

pub fn dismiss(core: &Core, server: &str) -> Result<()> {
    core.db.with(|c| c.execute("UPDATE crashes SET dismissed=1 WHERE server_id=?1", [server]))?;
    core.emit("crash-dismissed", &server);
    Ok(())
}

pub fn get(core: &Core, id: &str) -> Result<CrashReport> {
    core.db.docs("SELECT data FROM crashes WHERE id=?1", [id])?.into_iter().next().ok_or_else(|| AppError::not_found("That crash report"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(l: &str) -> Option<String> {
        analyse(&[l.to_string()]).first().map(|f| f.id.clone())
    }

    #[test]
    fn recognises_common_failures() {
        for (line, id) in [
            ("[1] [main/WARN]: Failed to load eula.txt\nYou need to agree to the EULA in order to run the server.", "eula"),
            ("Exception: java.lang.UnsupportedClassVersionError: net/minecraft/bundler/Main has been compiled by a more recent version", "java"),
            ("[1] [Server thread/WARN]: **** FAILED TO BIND TO PORT!", "port"),
            ("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space", "memory"),
            ("Error occurred during initialization of VM\nCould not reserve enough space for 16777216KB object heap", "memory"),
            ("Error: Invalid or corrupt jarfile server.jar", "jar"),
            ("java.io.IOException: No space left on device", "disk"),
            (" - Mod 'Foo' (foo) 1.0 requires any version of fabric-api, which is missing!", "dependency"),
            ("java.nio.file.AccessDeniedException: world/level.dat", "permission"),
        ] {
            assert_eq!(first(line).as_deref(), Some(id), "{line}");
        }
        assert_eq!(first("[1] [Server thread/INFO]: Saved the game"), None);
        assert_eq!(first("[1] [Server thread/INFO]: <Eve> java.lang.OutOfMemoryError"), None);
    }
}
