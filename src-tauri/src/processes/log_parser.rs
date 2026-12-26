//! Turns server log lines into events. Only the text after the log prefix is
//! considered, so players cannot fake events through chat.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum LogEvent {
    Ready,
    Stopping,
    Joined(String),
    Left(String),
    Uuid { name: String, uuid: String },
    Saved,
    /// The server announced its own crash; what follows is not a clean stop.
    Fault,
    Tps(f32),
    Mspt(f32),
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(ANSI, r"\x1b\[[0-9;?]*[A-Za-z]|§[0-9a-fk-orxA-FK-ORX]");
re!(PREFIX, r"^(?:\[[^\]]*\]\s*)+:?\s*");
re!(JOIN, r"^(\S{1,32}) joined the game$");
re!(LEAVE, r"^(\S{1,32}) left the game$");
re!(DONE, r"^Done \([\d.,]+s\)!");
re!(UUID, r"^UUID of player (\S{1,32}) is ([0-9a-fA-F-]{36})$");
re!(TPS, r"^TPS from last [^:]+: \*?([\d.]+)");
re!(MSPT_PAPER, r"^[◴\s]*([\d.]+)/[\d.]+/[\d.]+,");
re!(MSPT_TICK, r"^Average time per tick: ([\d.]+) ?ms");

pub fn plain(line: &str) -> String {
    ANSI.replace_all(line, "").into_owned()
}

/// The message without its timestamp, thread and logger prefix.
pub fn message(plain: &str) -> &str {
    match PREFIX.find(plain) {
        // Minecraft 26 repeats command replies to the console under this name.
        Some(m) => plain[m.end()..].strip_prefix("System chat: ").unwrap_or(&plain[m.end()..]),
        None => plain,
    }
}

pub fn parse(plain: &str) -> Option<LogEvent> {
    // Real events always carry a log prefix, except tick replies on some builds.
    let msg = message(plain);
    let num = |r: &Regex| r.captures(msg).and_then(|c| c[1].parse::<f32>().ok());
    if let Some(v) = num(&TPS) {
        return Some(LogEvent::Tps(v));
    }
    if let Some(v) = num(&MSPT_PAPER).or_else(|| num(&MSPT_TICK)).filter(|v| *v > 0.0) {
        // Zero is what a new server says before it has measured anything.
        return Some(LogEvent::Mspt(v));
    }
    if msg.len() == plain.len() {
        return None;
    }
    if DONE.is_match(msg) {
        return Some(LogEvent::Ready);
    }
    if matches!(msg, "Stopping server" | "Stopping the server" | "Closing Server") || msg.starts_with("Shutting down the proxy") {
        return Some(LogEvent::Stopping);
    }
    if msg.starts_with("Encountered an unexpected exception")
        || msg.starts_with("This crash report has been saved to")
        || msg.starts_with("Preparing crash report")
        || msg.contains("FAILED TO BIND TO PORT")
    {
        return Some(LogEvent::Fault);
    }
    if msg == "Saved the game" {
        return Some(LogEvent::Saved);
    }
    if let Some(c) = JOIN.captures(msg) {
        return Some(LogEvent::Joined(c[1].into()));
    }
    if let Some(c) = LEAVE.captures(msg) {
        return Some(LogEvent::Left(c[1].into()));
    }
    UUID.captures(msg).map(|c| LogEvent::Uuid { name: c[1].into(), uuid: c[2].to_lowercase() })
}

/// Lines that answer EmberHost's own tick-rate question.
pub fn is_tick_reply(plain: &str) -> bool {
    let m = message(plain);
    ["TPS from last", "Server tick times", "Average time per tick", "Target tick rate", "The game is running", "Percentiles:"].iter().any(|p| m.starts_with(p))
        || MSPT_PAPER.is_match(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_from_each_log_style() {
        let ready = |l| assert_eq!(parse(l), Some(LogEvent::Ready), "{l}");
        ready("[12:00:01] [Server thread/INFO]: Done (3.214s)! For help, type \"help\"");
        ready("[12:00:01 INFO]: Done (3.214s)! For help, type \"help\"");
        ready("[12:00:01] [Server thread/INFO] [minecraft/DedicatedServer]: Done (3,2s)! For help");
        assert_eq!(parse("[12:00:01 INFO]: Alex joined the game"), Some(LogEvent::Joined("Alex".into())));
        assert_eq!(parse("[12:00:01] [Server thread/INFO]: Alex left the game"), Some(LogEvent::Left("Alex".into())));
        assert_eq!(parse("[1 INFO]: TPS from last 1m, 5m, 15m: *20.0, 19.9, 20.0"), Some(LogEvent::Tps(20.0)));
        assert_eq!(parse("[1 INFO]: ◴ 1.5/0.4/9.0, 1.0/0.3/12.0, 0.9/0.3/80.0"), Some(LogEvent::Mspt(1.5)));
        assert_eq!(parse("[1] [Server thread/INFO]: Average time per tick: 2.3ms (Target: 50.0ms)"), Some(LogEvent::Mspt(2.3)));
    }

    #[test]
    fn real_tick_replies() {
        let p = "[11:35:17] [Server thread/INFO]: ";
        assert_eq!(parse(&format!("{p}TPS from last 5s, 1m, 5m, 15m: 19.8, 19.8, 19.8, 19.8")), Some(LogEvent::Tps(19.8)));
        assert_eq!(parse("Average time per tick: 0.0ms (Target: 50.0ms)"), None);
        assert!(is_tick_reply(&format!("{p}System chat: Target tick rate: 20.0 per second.")));
        assert!(!is_tick_reply(&format!("{p}System chat: Stopping the server")));
    }

    #[test]
    fn chat_cannot_fake_events() {
        for l in [
            "[12:00:01] [Server thread/INFO]: <Eve> Bob joined the game",
            "[12:00:01] [Server thread/INFO]: [Not Secure] <Eve> Stopping server",
            "[12:00:01] [Server thread/INFO]: <Eve> Done (1.0s)! For help",
            "Bob joined the game",
        ] {
            assert_eq!(parse(l), None, "{l}");
        }
    }

    #[test]
    fn colours_are_stripped() {
        assert_eq!(plain("\u{1b}[33m§aHi\u{1b}[m"), "Hi");
    }
}
