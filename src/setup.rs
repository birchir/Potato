//! Getting Potato onto a PC and off it again: a restore point before the first change, Roblox in a new alt, and
//! Uninstall, which puts Windows back and deletes Potato.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::system;

/// Windows makes one restore point a day unless told otherwise; that limit is lifted for this one only.
const POINT: &str = r#"
$ErrorActionPreference = 'Stop'
Enable-ComputerRestore -Drive "$env:SystemDrive\"
$k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore'
$was = (Get-ItemProperty $k).SystemRestorePointCreationFrequency
Set-ItemProperty $k SystemRestorePointCreationFrequency 0 -Type DWord
$before = @(Get-ComputerRestorePoint).Count
try { Checkpoint-Computer -Description 'Before Potato' -RestorePointType MODIFY_SETTINGS } finally {
    if ($null -eq $was) { Remove-ItemProperty $k SystemRestorePointCreationFrequency } else { Set-ItemProperty $k SystemRestorePointCreationFrequency $was -Type DWord }
}
if (-not (Get-ComputerRestorePoint | Where-Object { $_.Description -eq 'Before Potato' })) { throw 'none made' }
"#;

pub fn restore_point() -> bool {
    system::powershell(POINT, &[]).is_ok()
}

fn point_file() -> PathBuf {
    crate::engine::config_path().with_file_name("restore-point.txt")
}

/// Whether this PC has the restore point from before Potato's first change.
pub fn has_point() -> bool {
    point_file().is_file()
}

/// The restore point from before Potato's first change to Windows. Started when Potato first opens; a change that
/// comes sooner waits for it here. One that fails (System Protection can be off for good) is tried again next time.
pub fn point_first() {
    static TRIED: Mutex<bool> = Mutex::new(false);
    let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
    if *tried || has_point() {
        return;
    }
    *tried = true;
    if restore_point() {
        let file = point_file();
        let _ = std::fs::create_dir_all(file.parent().unwrap());
        let _ = std::fs::write(file, "made");
    }
}

/// Have Roblox open in the alt, installed first if it isn't there (helper.rs, once the alt is signed in).
pub fn ask_roblox(alt: &str) {
    let dir = crate::engine::config_path().with_file_name("roblox");
    let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{}.txt", alt.to_lowercase())), id.to_string());
}

/// Where an alt stands with Roblox: not there yet, waiting for the user to sign in, or signed in as someone.
#[derive(Clone, PartialEq, Debug)]
pub enum Roblox {
    Missing,
    SignIn,
    As(String),
}

pub fn roblox(profiles: &[system::Profile], alt: &str) -> Roblox {
    match profiles.iter().find(|p| p.name.eq_ignore_ascii_case(alt)) {
        None => Roblox::Missing,
        Some(p) => crate::avatars::roblox_user(&p.local).map_or(Roblox::SignIn, |(_, name)| Roblox::As(name)),
    }
}

/// The next free names for new alts: Alt1, Alt2 and so on.
pub fn names(taken: &[String], count: usize) -> Vec<String> {
    (1..).map(|n| format!("Alt{n}")).filter(|n| !taken.iter().any(|t| t.eq_ignore_ascii_case(n))).take(count).collect()
}

/// Every change Potato can make to Windows itself, back to Windows' defaults. Stops at the first that fails, so
/// Potato is still there to try again.
pub fn undo_windows(alts: &[String]) -> Result<(), String> {
    use crate::power::Item::*;
    let now = crate::power::read();
    for item in [HighPerformance, FastStartupOff, UpdatesOff] {
        if item.is_on(&now) {
            crate::power::apply(item, false)?;
        }
    }
    crate::rdp::undo_settings(alts)?;
    if crate::rdp::look().can_undo {
        crate::rdp::undo()?;
    }
    Ok(())
}

/// What Potato up to 1.0.0 could set and no longer offers, because it only slowed things down: 60 FPS in RDPs
/// and compression. True once both are cleared.
pub fn drop_old_limits() -> bool {
    use crate::rdp::{Setting, set};
    [Setting::Fps60, Setting::Compression].into_iter().all(|s| set(s, None, &[]).is_ok())
}

/// Delete Potato itself: its startup entry, its folders and this exe, by a script that waits for Potato to close.
#[cfg(windows)]
pub fn delete_potato() -> ! {
    const DELETE: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Wait-Process -Id $env:POTATO_PID -Timeout 20
Remove-Item 'HKCU:\Software\Classes\AppUserModelId\Potato' -Recurse -Force
Get-Process | Where-Object { $_.Path -and ($_.Path -eq $env:POTATO_EXE -or $_.Path.StartsWith($env:POTATO_FILES + '\')) } | Stop-Process -Force
Start-Sleep 2
Remove-Item $env:POTATO_EXE, ([IO.Path]::ChangeExtension($env:POTATO_EXE, 'old')) -Force
Remove-Item $env:POTATO_FILES, $env:POTATO_DATA -Recurse -Force
"#;
    use std::os::windows::process::CommandExt;
    crate::helper::uninstall();
    let me = std::env::current_exe().unwrap_or_default();
    let _ = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", DELETE])
        .env("POTATO_PID", std::process::id().to_string()).env("POTATO_EXE", me)
        .env("POTATO_FILES", crate::engine::installed_exe().parent().unwrap()).env("POTATO_DATA", crate::engine::config_path().parent().unwrap())
        .current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
    crate::tray::quit()
}

/// Off Windows there's nothing installed to delete.
#[cfg(not(windows))]
pub fn delete_potato() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_alts_get_the_next_free_names() {
        assert_eq!(names(&["alt1".into(), "Main".into(), "Alt3".into()], 3), ["Alt2", "Alt4", "Alt5"]);
    }

    #[test]
    fn knows_who_is_signed_in() {
        let local = std::env::temp_dir().join("potato-setup-test");
        let store = local.join("Roblox").join("LocalStorage");
        std::fs::create_dir_all(&store).unwrap();
        let p = [system::Profile { sid: "S".into(), name: "Alt1".into(), local: local.clone() }];
        assert_eq!(roblox(&p, "Alt2"), Roblox::Missing);
        std::fs::write(store.join("appStorage.json"), "{}").unwrap();
        assert_eq!(roblox(&p, "alt1"), Roblox::SignIn);
        std::fs::write(store.join("appStorage.json"), r#"{"UserId":"5","Username":"bee"}"#).unwrap();
        assert_eq!(roblox(&p, "Alt1"), Roblox::As("bee".into()));
        std::fs::remove_dir_all(&local).unwrap();
    }
}
