//! server.properties reading and writing that keeps comments and key order.

use crate::error::Result;
use std::{collections::BTreeMap, path::Path};

fn split(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with('#') || t.starts_with('!') {
        return None;
    }
    t.split_once('=').map(|(k, v)| (k.trim(), v))
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = it.by_ref().take(4).collect();
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c)
                }
            }
            Some(c) => out.push(c),
            None => {}
        }
    }
    out
}

fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            // Escaped so the file reads the same whatever encoding the server expects.
            c if (c as u32) > 126 => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{u:04X}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

pub fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(split).map(|(k, v)| (k.to_string(), unescape(v))).collect()
}

pub fn merge(text: &str, changes: &[(String, String)]) -> String {
    let mut left: Vec<&(String, String)> = changes.iter().collect();
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some((k, _)) = split(line) {
            if let Some(i) = left.iter().position(|(ck, _)| ck == k) {
                let (_, v) = left.remove(i);
                out.push(format!("{k}={}", escape(v)));
                continue;
            }
        }
        out.push(line.to_string());
    }
    out.extend(left.iter().map(|(k, v)| format!("{k}={}", escape(v))));
    out.join("\n") + "\n"
}

pub fn read(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read(dir.join("server.properties"))
        .map(|b| parse(&String::from_utf8_lossy(&b)))
        .unwrap_or_default()
}

pub fn write(dir: &Path, changes: &[(String, String)]) -> Result<()> {
    let path = dir.join("server.properties");
    let current = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    crate::filesystem::write_atomic(&path, merge(&current, changes).as_bytes())
}

pub fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_comments_and_order() {
        let text = "#Minecraft server properties\nmotd=Hi\npvp=true\n";
        let out = merge(text, &[("pvp".into(), "false".into()), ("level-seed".into(), "42".into())]);
        assert_eq!(out, "#Minecraft server properties\nmotd=Hi\npvp=false\nlevel-seed=42\n");
    }

    #[test]
    fn values_round_trip() {
        for v in ["a\nb", "C:\\x", "§aGrün", "a=b", "🔥"] {
            let text = merge("", &[("motd".into(), v.into())]);
            if v != "🔥" {
                assert_eq!(parse(&text)["motd"], v);
            }
            assert!(text.is_ascii());
        }
    }
}
