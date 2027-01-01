//! Each account's Roblox avatar: the Roblox account signed in on that Windows account (Roblox keeps it in
//! `AppData\Local\Roblox\LocalStorage\appStorage.json`), its headshot from Roblox's thumbnail API, kept in
//! ProgramData\Potato\avatars for a day so a restart doesn't ask again.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use serde_json::Value;

/// The Roblox user id and username signed in on a Windows account.
pub fn roblox_user(local: &Path) -> Option<(u64, String)> {
    parse_app_storage(&std::fs::read_to_string(local.join("Roblox").join("LocalStorage").join("appStorage.json")).ok()?)
}

fn parse_app_storage(text: &str) -> Option<(u64, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let id = match &v["UserId"] {
        Value::Number(n) => n.as_u64()?,
        Value::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    (id > 0).then(|| (id, v["Username"].as_str().unwrap_or_default().to_string()))
}

/// The picture's address from thumbnails.roblox.com (None while Roblox is still drawing it).
fn image_url(json: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(json).ok()?;
    let d = &v["data"][0];
    (d["state"] == "Completed").then(|| d["imageUrl"].as_str().map(String::from)).flatten()
}

pub fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return None,
    };
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

fn headshot(id: u64) -> Option<Vec<u8>> {
    picture(&format!("{id}.png"), &format!("https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={id}&size=150x150&format=Png&isCircular=false"))
}

/// How soon to ask again for a picture that didn't come: no internet, or Roblox is still drawing it.
const AGAIN: Duration = Duration::from_secs(10);

fn username_of(id: u64) -> Option<String> {
    let v: Value = serde_json::from_slice(&crate::engine::fetch(&format!("https://users.roblox.com/v1/users/{id}"), 15)?).ok()?;
    v["name"].as_str().map(String::from)
}

/// A picture from Roblox's thumbnail API, kept for a day.
fn picture(file: &str, api: &str) -> Option<Vec<u8>> {
    let cache = crate::engine::config_path().with_file_name("avatars").join(file);
    let fresh = std::fs::metadata(&cache).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(24 * 3600));
    if !fresh && let Some(png) = crate::engine::fetch(api, 15).and_then(|j| image_url(&j)).and_then(|u| crate::engine::fetch(&u, 15)) {
        let _ = std::fs::create_dir_all(cache.parent().unwrap_or(Path::new(".")));
        let _ = std::fs::write(&cache, &png);
        return Some(png);
    }
    std::fs::read(&cache).ok()   // offline: yesterday's picture beats none
}

/// The `Avatars` key of a game (its name is the `username`, its icon the `texture`).
pub fn game_key(universe: u64) -> String {
    format!("game:{universe}")
}

/// The `Avatars` key of a Roblox account looked up by user id (Windows account names are the other keys).
pub fn user_key(id: u64) -> String {
    format!("#{id}")
}

/// A game's name without the emoji and [UPDATE] tags games put in it ("🎃 [SQUISHY] Pet Simulator 99! 🎃" is
/// "Pet Simulator 99!"), or as it is when nothing else is left.
fn plain_name(name: &str) -> String {
    let mut depth = 0;
    let text: String = name.chars().filter(|c| {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => { depth -= 1; return false; }
            _ => {}
        }
        depth == 0 && (*c as u32) < 0x2100
    }).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() { name.to_string() } else { text }
}

#[derive(Default)]
struct Found {
    username: String,
    image: Option<egui::ColorImage>,
}

/// Avatars by Windows account name (lowercase), loaded in the background as accounts show up.
#[derive(Default)]
pub struct Avatars {
    found: Arc<Mutex<HashMap<String, Found>>>,
    asked: HashSet<String>,
    textures: HashMap<String, egui::TextureHandle>,
}

impl Avatars {
    /// Keep every Windows user's Roblox picture: `(Windows name, its AppData\\Local)`. Looks every few seconds until there
    /// is one, then once a minute in case someone else signs in there.
    pub fn load(&mut self, ctx: &egui::Context, accounts: impl IntoIterator<Item = (String, PathBuf)>) {
        for (name, local) in accounts {
            let key = name.to_lowercase();
            if !self.asked.insert(key.clone()) {
                continue;
            }
            let (found, ctx) = (self.found.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut shown = None;
                loop {
                    // signed in nowhere, or in a file Roblox changed: whoever last played there
                    let who = roblox_user(&local).or_else(|| shown.is_none().then(|| crate::files::last_player(&local)).flatten().map(|id| (id, String::new())));
                    if let Some((id, name)) = who.filter(|(id, _)| shown != Some(*id)) {
                        let username = if name.is_empty() { username_of(id).unwrap_or_default() } else { name };
                        let image = headshot(id).and_then(|b| decode(&b));
                        if image.is_some() {
                            shown = Some(id);
                        }
                        found.lock().unwrap().insert(key.clone(), Found { username, image });
                        ctx.request_repaint();
                    }
                    std::thread::sleep(if shown.is_some() { Duration::from_secs(60) } else { AGAIN });
                }
            });
        }
    }

    /// Look up games: their name and icon, under `game_key(id)`.
    pub fn load_games(&mut self, ctx: &egui::Context, ids: impl IntoIterator<Item = u64>) {
        for id in ids {
            let key = game_key(id);
            if !self.asked.insert(key.clone()) {
                continue;
            }
            let (found, ctx) = (self.found.clone(), ctx.clone());
            std::thread::spawn(move || {
                let name = crate::engine::fetch(&format!("https://games.roblox.com/v1/games?universeIds={id}"), 15)
                    .and_then(|j| serde_json::from_slice::<Value>(&j).ok()).and_then(|v| v["data"][0]["name"].as_str().map(plain_name));
                let Some(username) = name else { return };
                let image = picture(&format!("game-{id}.png"), &format!("https://thumbnails.roblox.com/v1/games/icons?universeIds={id}&size=150x150&format=Png&isCircular=false"))
                    .and_then(|b| decode(&b));
                found.lock().unwrap().insert(key, Found { username, image });
                ctx.request_repaint();
            });
        }
    }

    /// Look up Roblox accounts by user id (several clients can run under one Windows user). Their
    /// key for `username`/`texture` is `user_key(id)`.
    pub fn load_ids(&mut self, ctx: &egui::Context, ids: impl IntoIterator<Item = u64>) {
        for id in ids {
            let key = user_key(id);
            if !self.asked.insert(key.clone()) {
                continue;
            }
            let (found, ctx) = (self.found.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    let username = username_of(id).unwrap_or_default();
                    let image = headshot(id).and_then(|b| decode(&b));
                    let done = image.is_some() && !username.is_empty();
                    found.lock().unwrap().insert(key.clone(), Found { username, image });
                    ctx.request_repaint();
                    if done {
                        return;
                    }
                    std::thread::sleep(AGAIN);
                }
            });
        }
    }

    /// The Roblox username signed in on this Windows account, once known.
    pub fn username(&self, name: &str) -> Option<String> {
        self.found.lock().unwrap().get(&name.to_lowercase()).map(|f| f.username.clone()).filter(|u| !u.is_empty())
    }

    pub fn texture(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        let key = name.to_lowercase();
        // a new picture first: someone else may have signed in there
        let Some(image) = self.found.lock().unwrap().get_mut(&key).and_then(|f| f.image.take()) else {
            return self.textures.get(&key).cloned();
        };
        let t = ctx.load_texture(format!("avatar-{key}"), image, egui::TextureOptions::LINEAR);
        self.textures.insert(key, t.clone());
        Some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_names() {
        assert_eq!(plain_name("🎃 [SQUISHY] Pet Simulator 99! 🎃"), "Pet Simulator 99!");
        assert_eq!(plain_name("Bee Swarm Simulator"), "Bee Swarm Simulator");
        assert_eq!(plain_name("[ALPHA]"), "[ALPHA]", "never empty");
    }

    #[test]
    fn reads_roblox_files() {
        assert_eq!(parse_app_storage(r#"{"UserId":"156","Username":"builderman","DisplayName":"x"}"#), Some((156, "builderman".into())));
        assert_eq!(parse_app_storage(r#"{"UserId":42,"Username":"a"}"#), Some((42, "a".into())));
        assert_eq!(parse_app_storage(r#"{"UserId":"","Username":""}"#), None, "signed out");
        assert_eq!(parse_app_storage("not json"), None);
        let done = br#"{"data":[{"targetId":1,"state":"Completed","imageUrl":"https://tr.rbxcdn.com/x/150/150/AvatarHeadshot/Png"}]}"#;
        assert_eq!(image_url(done).as_deref(), Some("https://tr.rbxcdn.com/x/150/150/AvatarHeadshot/Png"));
        assert_eq!(image_url(br#"{"data":[{"targetId":1,"state":"Pending","imageUrl":null}]}"#), None);
    }
}
