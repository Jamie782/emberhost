//! Player lists and moderation.

use super::{lifecycle, model::{ServerConfig, Status}, properties, registry, worlds};
use crate::{
    core::Core,
    downloads,
    error::{AppError, Result},
    filesystem::write_atomic,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, sync::Arc};

#[derive(Debug, Default, Serialize)]
pub struct Player {
    pub name: String,
    pub uuid: Option<String>,
    pub online: bool,
    pub joined_at: Option<i64>,
    pub op: bool,
    pub whitelisted: bool,
    pub banned: bool,
    pub ban_reason: Option<String>,
    pub playtime_secs: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Kick,
    Ban,
    Unban,
    Whitelist,
    Unwhitelist,
    Op,
    Deop,
    Gamemode,
    Teleport,
    Message,
}

fn read_list(dir: &Path, file: &str) -> Vec<Value> {
    std::fs::read(dir.join(file)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Statistics moved between Minecraft versions; look in both places.
fn playtime(dir: &Path, world: &str, uuid: &str) -> Option<u64> {
    let file = format!("{uuid}.json");
    let p = [dir.join(world).join("players/stats").join(&file), dir.join(world).join("stats").join(&file)].into_iter().find(|p| p.is_file())?;
    let v: Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
    let custom = v.get("stats")?.get("minecraft:custom")?;
    let ticks = custom.get("minecraft:play_time").or(custom.get("minecraft:play_one_minute"))?.as_u64()?;
    Some(ticks / 20)
}

pub fn list(core: &Core, id: &str) -> Result<Vec<Player>> {
    let cfg = registry::get(core, id)?;
    let world = worlds::active_name(&cfg.dir);
    let mut map: BTreeMap<String, Player> = BTreeMap::new();
    let mut touch = |name: &str, uuid: Option<&str>, f: &mut dyn FnMut(&mut Player)| {
        let p = map.entry(name.to_lowercase()).or_insert_with(|| Player { name: name.into(), ..Default::default() });
        if p.uuid.is_none() {
            p.uuid = uuid.map(str::to_lowercase);
        }
        f(p);
    };
    for (file, kind) in [("usercache.json", 0), ("ops.json", 1), ("whitelist.json", 2), ("banned-players.json", 3)] {
        for e in read_list(&cfg.dir, file) {
            let Some(name) = e["name"].as_str() else { continue };
            touch(name, e["uuid"].as_str(), &mut |p| match kind {
                1 => p.op = true,
                2 => p.whitelisted = true,
                3 => {
                    p.banned = true;
                    p.ban_reason = e["reason"].as_str().map(String::from);
                }
                _ => {}
            });
        }
    }
    for o in registry::runtime(core, id)?.state.lock().unwrap().players.values() {
        touch(&o.name, o.uuid.as_deref(), &mut |p| {
            p.online = true;
            p.joined_at = Some(o.joined_at);
        });
    }
    let mut out: Vec<Player> = map.into_values().collect();
    for p in &mut out {
        p.playtime_secs = p.uuid.as_deref().filter(|u| uuid::Uuid::parse_str(u).is_ok()).and_then(|u| playtime(&cfg.dir, &world, u));
    }
    out.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// Names go into console commands, so accept only what a name can contain.
fn valid_name(n: &str) -> Result<()> {
    let ok = (1..=32).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || "_.-*".contains(c));
    ok.then_some(()).ok_or_else(|| AppError::invalid("That is not a valid player name."))
}

pub fn command(a: Action, name: &str, value: &str) -> Result<String> {
    valid_name(name)?;
    let v = value.trim();
    if v.chars().any(char::is_control) || v.len() > 256 {
        return Err(AppError::invalid("That text cannot be sent to the console."));
    }
    let with = |c: &str| if v.is_empty() { format!("{c} {name}") } else { format!("{c} {name} {v}") };
    Ok(match a {
        Action::Kick => with("kick"),
        Action::Ban => with("ban"),
        Action::Unban => format!("pardon {name}"),
        Action::Whitelist => format!("whitelist add {name}"),
        Action::Unwhitelist => format!("whitelist remove {name}"),
        Action::Op => format!("op {name}"),
        Action::Deop => format!("deop {name}"),
        Action::Gamemode if ["survival", "creative", "adventure", "spectator"].contains(&v) => format!("gamemode {v} {name}"),
        Action::Gamemode => return Err(AppError::invalid("Choose a game mode.")),
        Action::Teleport => {
            let parts: Vec<&str> = v.split_whitespace().collect();
            let coords = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || "~.-".contains(c)));
            if !coords && !(parts.len() == 1 && valid_name(parts[0]).is_ok()) {
                return Err(AppError::invalid("Teleport to a player name or to three coordinates."));
            }
            format!("tp {name} {}", parts.join(" "))
        }
        Action::Message if v.is_empty() => return Err(AppError::invalid("Write a message first.")),
        Action::Message => format!("tell {name} {v}"),
    })
}

pub async fn act(core: &Arc<Core>, id: &str, action: Action, name: &str, value: &str) -> Result<()> {
    let cmd = command(action, name, value)?;
    if registry::runtime(core, id)?.status() == Status::Running {
        return lifecycle::send(core, id, &cmd);
    }
    let cfg = registry::get(core, id)?;
    if !registry::runtime(core, id)?.status().is_idle() {
        return Err(AppError::new("state", "Wait until the server has finished starting or stopping."));
    }
    let (file, add) = match action {
        Action::Ban => ("banned-players.json", true),
        Action::Unban => ("banned-players.json", false),
        Action::Whitelist => ("whitelist.json", true),
        Action::Unwhitelist => ("whitelist.json", false),
        Action::Op => ("ops.json", true),
        Action::Deop => ("ops.json", false),
        _ => return Err(AppError::new("state", "Start the server to do that.")),
    };
    let mut list = read_list(&cfg.dir, file);
    list.retain(|e| !e["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    if add {
        let (uuid, name) = lookup(core, &cfg, name).await?;
        list.push(match action {
            Action::Op => json!({ "uuid": uuid, "name": name, "level": 4, "bypassesPlayerLimit": false }),
            Action::Ban => json!({
                "uuid": uuid, "name": name, "created": chrono::Local::now().format("%Y-%m-%d %H:%M:%S %z").to_string(),
                "source": "EmberHost", "expires": "forever",
                "reason": if value.trim().is_empty() { "Banned by an operator." } else { value.trim() }
            }),
            _ => json!({ "uuid": uuid, "name": name }),
        });
    }
    write_atomic(&cfg.dir.join(file), &serde_json::to_vec_pretty(&list)?)
}

/// The id the server will know this player by.
async fn lookup(core: &Core, cfg: &ServerConfig, name: &str) -> Result<(String, String)> {
    for e in read_list(&cfg.dir, "usercache.json") {
        if let (Some(n), Some(u)) = (e["name"].as_str(), e["uuid"].as_str()) {
            if n.eq_ignore_ascii_case(name) {
                return Ok((u.into(), n.into()));
            }
        }
    }
    if properties::read(&cfg.dir).get("online-mode").is_some_and(|v| v == "false") {
        return Ok((offline_uuid(name), name.into()));
    }
    #[derive(Deserialize)]
    struct Profile {
        id: uuid::Uuid,
        name: String,
    }
    let p: Profile = downloads::json(core, &format!("https://api.mojang.com/users/profiles/minecraft/{name}"))
        .await
        .map_err(|e| if e.message.contains("404") { AppError::not_found(&format!("A Minecraft account named {name}")) } else { e })?;
    Ok((p.id.to_string(), p.name))
}

/// Same derivation the server uses when authentication is off.
fn offline_uuid(name: &str) -> String {
    use md5::Digest;
    let hash: [u8; 16] = md5::Md5::digest(format!("OfflinePlayer:{name}")).into();
    uuid::Builder::from_md5_bytes(hash).into_uuid().to_string()
}

/// A player's skin as a data URL, straight from Mojang and cached for a day.
pub async fn skin(core: &Core, uuid: &str) -> Result<Option<String>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let id = uuid::Uuid::parse_str(uuid)?;
    // Only authenticated accounts (version 4) have a skin to look up.
    if id.get_version_num() != 4 {
        return Ok(None);
    }
    let file = core.cache_dir().join("skins").join(format!("{}.png", id.simple()));
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < 86_400);
    if !fresh {
        let v: Value = downloads::json(core, &format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", id.simple())).await?;
        let tex = v["properties"].as_array().and_then(|a| a.iter().find(|p| p["name"] == "textures")).and_then(|p| p["value"].as_str());
        let decoded: Value = tex.and_then(|t| STANDARD.decode(t).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let Some(url) = decoded.pointer("/textures/SKIN/url").and_then(Value::as_str) else { return Ok(None) };
        let url = url.replacen("http://", "https://", 1);
        if !url.starts_with("https://textures.minecraft.net/") {
            return Ok(None);
        }
        downloads::fetch(core, &url, &file, None, &Default::default(), &|_, _| {}).await?;
    }
    Ok(Some(format!("data:image/png;base64,{}", STANDARD.encode(std::fs::read(file)?))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_cannot_be_injected() {
        assert_eq!(command(Action::Ban, "Alex", "griefing").unwrap(), "ban Alex griefing");
        assert!(command(Action::Kick, "Alex\nstop", "").is_err());
        assert!(command(Action::Kick, "Alex", "x\nstop").is_err());
        assert!(command(Action::Kick, "@a", "").is_err());
        assert!(command(Action::Gamemode, "Alex", "creative @a").is_err());
        assert_eq!(command(Action::Teleport, "Alex", "0 ~10 -5").unwrap(), "tp Alex 0 ~10 -5");
    }

    #[test]
    fn offline_ids_match_the_server() {
        assert_eq!(offline_uuid("Notch"), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }
}
