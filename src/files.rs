//! Where a Windows user's Roblox files are, and writing them with a backup Potato can restore.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::tweaks::{self, Plan};

const BACKUP: &str = "potato-backup";

/// The in-game settings file under a user's `AppData\Local` (Studio has its own; skip it).
pub fn basic_settings(local: &Path) -> Option<PathBuf> {
    fs::read_dir(local.join("Roblox")).ok()?.flatten().map(|e| e.path()).find(|p| {
        let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        n.starts_with("GlobalBasicSettings_") && n.ends_with(".xml") && !n.contains("Studio")
    })
}

/// Every Fast Flag file Roblox could read for this user: one per installed Roblox version, plus the ones
/// some launchers copy into each launch.
pub fn flag_files(local: &Path) -> Vec<PathBuf> {
    let mut out = version_flag_files(&local.join("Roblox").join("Versions"));
    for launcher in ["Bloxstrap", "Fishstrap"] {
        let dir = local.join(launcher);
        if dir.is_dir() {
            out.push(dir.join("Modifications").join("ClientSettings").join("ClientAppSettings.json"));
        }
    }
    out
}

/// The Fast Flag file of each player version in a `Roblox\Versions` folder.
fn version_flag_files(versions: &Path) -> Vec<PathBuf> {
    let Ok(dirs) = fs::read_dir(versions) else { return Vec::new() };
    dirs.flatten().map(|e| e.path()).filter(|v| v.join("RobloxPlayerBeta.exe").is_file())
        .map(|v| v.join("ClientSettings").join("ClientAppSettings.json")).collect()
}

/// Fast Flag files of a Roblox installed for every user (its installer run as admin puts it in Program Files).
pub fn shared_flag_files() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os)
        .flat_map(|base| version_flag_files(&PathBuf::from(base).join("Roblox").join("Versions"))).collect();
    out.dedup();
    out
}

/// Apply the plan's flags to these files (see `apply` for when to call it). Returns how many changed.
pub fn apply_flags(paths: &[PathBuf], plan: &Plan) -> io::Result<usize> {
    let todo = flag_changes(paths, plan);
    for (path, text) in &todo {
        write(path, text)?;
    }
    Ok(todo.len())
}

/// Take Potato's flags out of these files (the account is off). `just_off`: it was turned off right now, so they come
/// out of every file. After that only files with a backup, which then goes, so flags the user adds later are never
/// touched. Returns how many files it cleaned.
pub fn remove_flags(paths: &[PathBuf], just_off: bool) -> io::Result<usize> {
    let mut n = 0;
    for path in paths {
        let backup = backup_of(path);
        let old = fs::read_to_string(&backup).ok();
        if old.is_none() && !just_off {
            continue;
        }
        if path.exists() {
            let json = fs::read_to_string(path)?;
            let before = old.as_deref().unwrap_or("");
            let Some(text) = tweaks::remove_flags(&json, before) else { continue };
            if old.is_none() && serde_json::from_str::<serde_json::Value>(&json).ok() == serde_json::from_str(&text).ok() {
                continue;   // nothing of Potato's in it
            }
            set_readonly(path, false);
            if before.is_empty() && text == "{}" {
                fs::remove_file(path)?;   // only Potato's flags were in it
            } else {
                fs::write(path, text)?;
            }
        }
        if old.is_some() {
            fs::remove_file(&backup)?;
        }
        n += 1;
    }
    Ok(n)
}

fn flag_changes(paths: &[PathBuf], plan: &Plan) -> Vec<(PathBuf, String)> {
    paths.iter().filter_map(|path| {
        let json = fs::read_to_string(path).unwrap_or_default();
        if json.is_empty() && !plan.ultra_low {
            return None;   // nothing to add and nothing to take out
        }
        tweaks::apply_flags(&json, plan).filter(|n| *n != json).map(|n| (path.clone(), n))
    }).collect()
}

fn backup_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{BACKUP}"));
    path.with_file_name(name)
}

/// Write `text` if the file says something else. The first time Potato touches a file it keeps the original
/// next to it (a file that didn't exist gets an empty backup, so Restore deletes it). Returns whether it wrote.
pub fn write(path: &Path, text: &str) -> io::Result<bool> {
    let old = fs::read_to_string(path).ok();
    if old.as_deref() == Some(text) {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let backup = backup_of(path);
    if !backup.exists() {
        fs::write(&backup, old.as_deref().unwrap_or(""))?;
    }
    set_readonly(path, false);
    fs::write(path, text)?;
    Ok(true)
}

fn set_readonly(path: &Path, on: bool) {
    if let Ok(meta) = fs::metadata(path) {
        let mut p = meta.permissions();
        if p.readonly() != on {
            #[allow(clippy::permissions_set_readonly_false)]   // Windows: clears the read-only attribute, nothing more
            p.set_readonly(on);
            let _ = fs::set_permissions(path, p);
        }
    }
}

/// Let Roblox save its settings menu again (the account is off or put back).
pub fn unlock(local: &Path) {
    if let Some(p) = basic_settings(local) {
        set_readonly(&p, false);
    }
}

/// Put back what was there before Potato. Returns how many files it restored.
pub fn restore(paths: &[PathBuf]) -> io::Result<usize> {
    let mut n = 0;
    for path in paths {
        let backup = backup_of(path);
        let Ok(old) = fs::read_to_string(&backup) else { continue };
        set_readonly(path, false);
        if old.is_empty() {
            let _ = fs::remove_file(path);
        } else {
            fs::write(path, old)?;
        }
        fs::remove_file(&backup)?;
        n += 1;
    }
    Ok(n)
}

/// Every file Potato may have changed for this user.
pub fn all_files(local: &Path) -> Vec<PathBuf> {
    basic_settings(local).into_iter().chain(flag_files(local)).collect()
}

/// Each of this user's files that the plan would change, with its new text.
fn changes(local: &Path, plan: &Plan) -> io::Result<Vec<(PathBuf, String)>> {
    let mut out = Vec::new();
    if let Some(xml_path) = basic_settings(local) {
        let xml = fs::read_to_string(&xml_path)?;
        let next = tweaks::apply_basic_settings(&xml, plan);
        if next != xml {
            out.push((xml_path, next));
        }
    }
    out.extend(flag_changes(&flag_files(local), plan));
    Ok(out)
}

/// Whether this user's files already match the plan (nothing left to write).
pub fn is_applied(local: &Path, plan: &Plan) -> io::Result<bool> {
    Ok(changes(local, plan)?.is_empty())
}

/// Apply the plan to one user's files, even while Roblox runs (it reads them when it starts). The settings file is
/// left read-only: Roblox saves its settings when it closes, which would put the old FPS cap back before a quick
/// rejoin. Returns how many files changed.
pub fn apply(local: &Path, plan: &Plan) -> io::Result<usize> {
    let todo = changes(local, plan)?;
    for (path, text) in &todo {
        write(path, text)?;
    }
    if let Some(p) = basic_settings(local) {
        set_readonly(&p, true);
    }
    Ok(todo.len())
}

/// Windows file time (100 ns steps since 1601) for a moment.
pub fn file_time(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 100 + 116_444_736_000_000_000)
}

/// The log of the client that started at `started` (a Windows file time): Roblox opens a new
/// `logs\*Player*.log` as each client starts, so it's the one created closest after the start.
pub fn client_log(local: &Path, started: u64) -> Option<String> {
    let logs = fs::read_dir(local.join("Roblox").join("logs")).ok()?;
    let slack = 60 * 10_000_000;   // a minute either way
    let best = logs.flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("Player"))
        .filter_map(|e| Some((file_time(e.metadata().ok()?.created().ok()?), e.path())))
        .filter(|(t, _)| *t + slack >= started)
        .min_by_key(|(t, _)| t.abs_diff(started))?;
    Some(String::from_utf8_lossy(&fs::read(best.1).ok()?).into_owned())
}

/// Who last joined a game on this Windows user, from Roblox's newest logs.
pub fn last_player(local: &Path) -> Option<u64> {
    let mut logs: Vec<_> = fs::read_dir(local.join("Roblox").join("logs")).ok()?.flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("Player"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    logs.sort_by(|a, b| b.cmp(a));
    logs.iter().take(5).find_map(|(_, p)| log_join(&String::from_utf8_lossy(&fs::read(p).ok()?)).map(|(id, _)| id))
}

/// The Roblox user id a client plays as and the game it's in (its universe), from its log (the line launchers read
/// too: `[FLog::GameJoinLoadTime] Report game_join_loadtime: ... universeid:N, ... userid:N`). It's there once the
/// client has joined a game; several Roblox accounts under one Windows user each have their own log.
pub fn log_join(log: &str) -> Option<(u64, Option<u64>)> {
    let number = |l: &str, name: &str| -> Option<u64> {
        let rest = &l[l.find(name)? + name.len()..];
        rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse().ok().filter(|n| *n > 0)
    };
    log.lines().rev().filter(|l| l.contains("game_join_loadtime")).find_map(|l| Some((number(l, " userid:")?, number(l, "universeid:"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_who_last_played() {
        let dir = std::env::temp_dir().join(format!("potato-last-player-{}", std::process::id()));
        let logs = dir.join("Roblox").join("logs");
        fs::create_dir_all(&logs).unwrap();
        assert_eq!(last_player(&dir), None);
        for (i, line) in ["game_join_loadtime: universeid:7, userid:11, x", "game_join_loadtime: universeid:7, userid:22, x", "never joined"].iter().enumerate() {
            let p = logs.join(format!("{i}_Player.log"));
            fs::write(&p, line).unwrap();
            fs::File::options().write(true).open(&p).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64)).unwrap();
        }
        assert_eq!(last_player(&dir), Some(22), "the newest log that joined a game");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_user_id_from_log() {
        let log = "2026-11-26T10:00:01Z,1,2,0 [FLog::Output] ! Joining game 'aaaaaaaa-1111-2222-3333-444444444444' place 1537690962 at 1.2.3.4\n\
                   2026-11-26T10:00:09Z,1,2,0 [FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:1537690962, gameid:x, universeid:601130232, ugcgame:1, userid:4321, joinid:y\n";
        assert_eq!(log_join(log), Some((4321, Some(601130232))));
        assert_eq!(log_join("[FLog::Output] ! Joining game 'x' place 1 at 1.2.3.4"), None, "not in a game yet");
        assert_eq!(log_join("[FLog::GameJoinLoadTime] Report game_join_loadtime: userid:0"), None);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("potato-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn user(name: &str) -> PathBuf {
        let local = temp(name);
        let r = local.join("Roblox");
        fs::create_dir_all(r.join("Versions/version-abc")).unwrap();
        fs::write(r.join("Versions/version-abc/RobloxPlayerBeta.exe"), "").unwrap();
        fs::create_dir_all(r.join("Versions/version-studio")).unwrap();   // no player exe: not a player version
        fs::write(r.join("GlobalBasicSettings_13_Studio.xml"), "<int name=\"FramerateCap\">-1</int>").unwrap();
        fs::write(r.join("GlobalBasicSettings_13.xml"), "<int name=\"FramerateCap\">-1</int>").unwrap();
        fs::create_dir_all(local.join("Bloxstrap")).unwrap();
        local
    }

    fn plan(ultra_low: bool) -> Plan {
        Plan { lowest_graphics: true, fps_cap: Some(40), ultra_low, maximized: false }
    }

    #[test]
    fn finds_the_player_files_not_studio() {
        let local = user("find");
        assert!(basic_settings(&local).unwrap().ends_with("GlobalBasicSettings_13.xml"));
        let flags = flag_files(&local);
        assert_eq!(flags.len(), 2);
        assert!(flags.iter().any(|p| p.to_string_lossy().contains("version-abc")));
        assert!(flags.iter().any(|p| p.to_string_lossy().contains("Bloxstrap")));
    }

    #[test]
    fn apply_then_restore_gets_the_originals_back() {
        let local = user("restore");
        let xml = basic_settings(&local).unwrap();
        assert!(!is_applied(&local, &plan(true)).unwrap());
        assert_eq!(apply(&local, &plan(true)).unwrap(), 3);
        assert!(is_applied(&local, &plan(true)).unwrap());
        assert!(fs::read_to_string(&xml).unwrap().contains(">40<"));
        assert!(fs::metadata(&xml).unwrap().permissions().readonly(), "locked so Roblox's save on close can't undo it");
        assert_eq!(apply(&local, &plan(true)).unwrap(), 0);   // already applied: nothing to write
        assert_eq!(apply(&local, &plan(false)).unwrap(), 2);  // a locked file can still be changed by Potato
        assert_eq!(restore(&all_files(&local)).unwrap(), 3);
        assert!(!fs::metadata(&xml).unwrap().permissions().readonly());
        assert_eq!(fs::read_to_string(&xml).unwrap(), "<int name=\"FramerateCap\">-1</int>");
        assert!(flag_files(&local).iter().all(|p| !p.exists()));   // flag files Potato created are gone again
    }

    #[test]
    fn shared_install_flags_go_on_and_off() {
        let versions = temp("shared").join("Versions");
        fs::create_dir_all(versions.join("version-x")).unwrap();
        fs::write(versions.join("version-x/RobloxPlayerBeta.exe"), "").unwrap();
        let files = version_flag_files(&versions);
        assert_eq!(files.len(), 1);
        assert_eq!(apply_flags(&files, &plan(true)).unwrap(), 1);
        assert!(fs::read_to_string(&files[0]).unwrap().contains(tweaks::ULTRA_LOW_FLAGS[0].0));
        assert_eq!(apply_flags(&files, &plan(true)).unwrap(), 0);
        assert_eq!(apply_flags(&files, &plan(false)).unwrap(), 1);   // Potato's flags come back out
        assert_eq!(restore(&files).unwrap(), 1);
        assert!(!files[0].exists());
    }

    #[test]
    fn turning_an_account_off_takes_only_potatos_flags_out() {
        let local = user("off");
        let files = flag_files(&local);
        let mine = files.iter().find(|p| p.to_string_lossy().contains("Bloxstrap")).unwrap();
        fs::create_dir_all(mine.parent().unwrap()).unwrap();
        fs::write(mine, r#"{"FIntDebugForceMSAASamples": "4", "FFlagMine": "True"}"#).unwrap();
        apply(&local, &plan(true)).unwrap();
        assert_eq!(remove_flags(&files, false).unwrap(), 2);
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(mine).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"FIntDebugForceMSAASamples": "4", "FFlagMine": "True"}));
        assert!(files.iter().all(|p| p == mine || !p.exists()), "a file Potato made is gone");
        fs::write(mine, r#"{"FFlagDebugSkyGray": "True"}"#).unwrap();
        assert_eq!(remove_flags(&files, false).unwrap(), 0, "flags the user adds later are theirs");
        assert!(fs::read_to_string(mine).unwrap().contains("FFlagDebugSkyGray"));
    }

    #[test]
    fn turning_off_works_without_a_clean_backup() {
        let local = user("off-no-backup");
        let files = flag_files(&local);
        let grey = r#"{"FFlagDebugSkyGray": "True", "FFlagMine": "True"}"#;
        for f in &files {
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, grey).unwrap();
        }
        fs::write(backup_of(&files[0]), grey).unwrap();   // Potato's flag got into one backup; the other file has none
        assert_eq!(remove_flags(&files, true).unwrap(), 2);
        for f in &files {
            let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(f).unwrap()).unwrap();
            assert_eq!(v, serde_json::json!({"FFlagMine": "True"}));
        }
        assert_eq!(remove_flags(&files, true).unwrap(), 0, "nothing left to take out");
    }

    #[test]
    fn without_ultra_low_missing_flag_files_stay_missing() {
        let local = user("safe");
        assert_eq!(apply(&local, &plan(false)).unwrap(), 1);
        assert!(flag_files(&local).iter().all(|p| !p.exists()));
    }
}
