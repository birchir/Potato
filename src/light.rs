//! Lighter RDPs: what an alt's own Windows login runs besides Roblox. Measured on Windows 10 (2026-12-30): a login
//! with nothing open held 310 MB, half of it OneDrive, Phone Link, Search and background apps an alt never uses.
//! Only accounts in Remote Desktop Users are changed, never the one Potato runs as, and what each value was before
//! is kept in the alt's own registry so turning it off puts exactly that back.

use crate::system;

/// Windows' own programs in an alt's login that sit idle: their RAM is freed every few minutes. By name, so macros and
/// Roblox are never on it. msedgewebview2 also draws some macros' windows: tested, they keep working.
pub const IDLE: [&str; 27] = [
    "SearchApp.exe", "SearchHost.exe", "StartMenuExperienceHost.exe", "ShellExperienceHost.exe", "PhoneExperienceHost.exe",
    "OneDrive.exe", "OneDrive.Sync.Service.exe", "RuntimeBroker.exe", "explorer.exe", "TextInputHost.exe", "backgroundTaskHost.exe",
    "smartscreen.exe", "ctfmon.exe", "sihost.exe", "taskhostw.exe", "SecurityHealthSystray.exe", "Widgets.exe", "WidgetService.exe",
    "msedge.exe", "msedgewebview2.exe", "UserOOBEBroker.exe",
    // Windows 11
    "ShellHost.exe", "CrossDeviceService.exe", "CrossDeviceResume.exe", "AppActions.exe", "Copilot.exe", "ms-teams.exe",
];

/// `key|name|value` in the alt's registry. "startup-off" is how Task Manager's Startup page marks a program off.
/// GlobalUserDisabled and BackgroundAppGlobalToggle are the Settings app's "Let apps run in the background".
const SET: &str = r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications|GlobalUserDisabled|1
Software\Microsoft\Windows\CurrentVersion\Search|BackgroundAppGlobalToggle|0
Software\Microsoft\Windows\CurrentVersion\Search|BingSearchEnabled|0
Software\Policies\Microsoft\Windows\Explorer|DisableSearchBoxSuggestions|1
Software\Microsoft\Windows\CurrentVersion\GameDVR|AppCaptureEnabled|0
System\GameConfigStore|GameDVR_Enabled|0
Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager|SilentInstalledAppsEnabled|0
Software\Microsoft\Windows\CurrentVersion\Themes\Personalize|EnableTransparency|0
Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced|TaskbarAnimations|0
Software\Policies\Microsoft\Edge|StartupBoostEnabled|0
Software\Policies\Microsoft\Edge|BackgroundModeEnabled|0
Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run|OneDrive|startup-off
Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run|com.squirrel.Teams.Teams|startup-off";

/// An old value is kept with its own type; one that didn't exist is kept as the text "none" (nothing in SET is text).
const APPLY: &str = r#"
$ErrorActionPreference = 'Stop'
$users = [Microsoft.Win32.Registry]::Users
$me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$failed = 0
foreach ($m in @(Get-LocalGroupMember -SID S-1-5-32-555 | Where-Object { $_.ObjectClass -ne 'Group' -and $_.SID.Value -ne $me })) {
    $sid = $m.SID.Value; $hive = $sid; $loaded = $false; $changed = $false
    if (-not (Test-Path "Registry::HKEY_USERS\$sid")) {
        if (-not $env:POTATO_SIGNED_OUT) { continue }
        $dir = (Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$sid" -ErrorAction SilentlyContinue).ProfileImagePath
        if (-not $dir) { continue }   # never signed in: done once it has
        $hive = 'PotatoLight'
        cmd /c "reg load HKU\$hive ""$dir\NTUSER.DAT"" >nul 2>&1"
        if ($LASTEXITCODE) { $failed++; continue }
        $loaded = $true
    }
    try {
        $old = $users.CreateSubKey("$hive\Software\Potato\LighterRdps")
        if ($env:POTATO_ON) {
            foreach ($l in $env:POTATO_SET -split "`r?`n") {
                $k, $n, $v = $l -split '\|'
                $key = $users.CreateSubKey("$hive\$k"); $now = $key.GetValue($n, $null)
                $off = $v -eq 'startup-off'
                if ($off) { $done = $now -is [byte[]] -and ($now[0] -band 1) } else { $done = $now -eq [int]$v -and $null -ne $now }
                if (-not $done) {
                    if ($null -eq $old.GetValue("$k|$n", $null)) {
                        if ($null -eq $now) { $old.SetValue("$k|$n", 'none', 'String') } else { $old.SetValue("$k|$n", $now, $key.GetValueKind($n)) }
                    }
                    if ($off) { $key.SetValue($n, [byte[]](3,0,0,0,0,0,0,0,0,0,0,0), 'Binary') } else { $key.SetValue($n, [int]$v, 'DWord') }
                    $changed = $true
                }
                $key.Close()
            }
            $old.Close()
        } else {
            foreach ($p in $old.GetValueNames()) {
                $k, $n = $p -split '\|'
                $key = $users.CreateSubKey("$hive\$k")
                if ($old.GetValueKind($p) -eq 'String') { $key.DeleteValue($n, $false) } else { $key.SetValue($n, $old.GetValue($p), $old.GetValueKind($p)) }
                $key.Close()
            }
            $old.Close()
            $users.DeleteSubKeyTree("$hive\Software\Potato\LighterRdps", $false)
        }
    } catch { $failed++ } finally {
        if ($loaded) { [GC]::Collect(); [GC]::WaitForPendingFinalizers(); cmd /c "reg unload HKU\$hive >nul 2>&1" }
    }
    if ($changed -and -not $loaded) {   # already running in an open alt: closed now, and they don't start again
        Get-Process OneDrive, OneDrive.Sync.Service, PhoneExperienceHost -IncludeUserName -ErrorAction SilentlyContinue |
            Where-Object { $_.UserName -and $_.UserName.Split('\')[-1] -eq $m.Name.Split('\')[-1] } | Stop-Process -Force -ErrorAction SilentlyContinue
    }
}
if ($failed) { throw 'some alts were busy' }
"#;

/// Turn it on or off in the alts. `signed_out` also opens the registry of alts that aren't signed in; the regular
/// check leaves those alone, because an alt signing in at that very moment would get a temporary profile.
pub fn apply(on: bool, signed_out: bool) -> Result<(), String> {
    let flag = |b: bool| if b { "1" } else { "" };
    system::powershell(APPLY, &[("POTATO_SET", SET), ("POTATO_ON", flag(on)), ("POTATO_SIGNED_OUT", flag(signed_out))])
        .map(|_| ()).map_err(|_| "Couldn't Change Every Alt. Try Again With Them Open".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_can_be_undone() {
        for l in SET.lines() {
            let p: Vec<&str> = l.split('|').collect();
            // the undo keeps "none" as text, so a text value here couldn't be told apart from one that wasn't there
            assert!(p.len() == 3 && (p[2] == "startup-off" || p[2].parse::<u32>().is_ok()), "{l}");
            assert!(!p[0].starts_with("HK"), "{l}: only the alt's own registry, never the whole PC's");
        }
    }

    #[test]
    fn never_frees_macros_or_roblox() {
        for name in IDLE {
            let n = name.to_lowercase();
            assert!(!["roblox", "autohotkey", "macro", "natro", "mstsc", "dwm"].iter().any(|x| n.contains(x)), "{name}");
        }
    }
}
