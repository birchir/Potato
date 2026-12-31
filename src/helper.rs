//! Open Maximized. Windows only lets a program move windows in its own login session, so the main app does
//! its own session and a hidden copy of Potato (`Potato.exe --helper`) runs in every other one, RDP logins
//! included. It's one of Windows' startup programs, so Windows starts it whenever any user logs on.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM};
use windows::Win32::System::Threading::{
    CreateMutexW, OpenMutexW, OpenProcess, PROCESS_NAME_WIN32, SYNCHRONIZATION_SYNCHRONIZE, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindowVisible, IsZoomed, SW_MAXIMIZE, ShowWindow,
};
use windows::core::{BOOL, PWSTR, w};

/// a new Roblox window is kept maximized this long (Roblox resizes itself while it loads), then left alone
const SETTLE: Duration = Duration::from_secs(30);

/// Remembers when each Roblox window was first seen.
#[derive(Default)]
pub struct Maximizer {
    seen: HashMap<isize, Instant>,
}

impl Maximizer {
    /// Maximize Roblox windows in this session that opened in the last few seconds and aren't maximized.
    /// Minimized windows are skipped, and older windows are never touched, so people can still resize them.
    pub fn tick(&mut self) {
        let mut windows: Vec<isize> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
        }
        let now = Instant::now();
        self.seen.retain(|h, _| windows.contains(h));
        for h in windows {
            let first = *self.seen.entry(h).or_insert(now);
            let hwnd = HWND(h as *mut _);
            if now - first < SETTLE && unsafe { !IsZoomed(hwnd).as_bool() && !IsIconic(hwnd).as_bool() } {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
            }
        }
    }
}

unsafe extern "system" fn collect(hwnd: HWND, out: LPARAM) -> BOOL {
    let out = unsafe { &mut *(out.0 as *mut Vec<isize>) };
    if unsafe { IsWindowVisible(hwnd).as_bool() } && is_roblox(hwnd) {
        out.push(hwnd.0 as isize);
    }
    BOOL(1)
}

fn is_roblox(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return false };
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.is_ok();
    let _ = unsafe { CloseHandle(h) };
    ok && String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase().ends_with("\\robloxplayerbeta.exe")
}

/// `Potato.exe --helper`: no window; maximizes new Roblox windows in this session while this account has
/// Open Maximized on. Reads the settings every second, so changes in the app reach it without a restart.
pub fn run() {
    // one helper per session ("Local\\" names are per session)
    let mutex = unsafe { CreateMutexW(None, true, w!("Local\\PotatoHelper")) };
    if mutex.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }
    let me = crate::system::current_sid();
    let mut m = Maximizer::default();
    let mut jobs = SessionJobs::default();
    std::thread::spawn(answer);
    crate::rdp::open_startup(&me);   // this login just started: open the alts picked for it
    while !crate::system::app_open_here() {   // the app does all of this for its own login, so there's only one Potato in it
        let config = std::fs::read_to_string(crate::engine::config_path()).map(|t| crate::config::Config::from_json(&t)).unwrap_or_default();
        let a = config.account(&me);
        if a.on && a.plan.maximized {
            m.tick();
        }
        session_tick(&me, &mut jobs);
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// What only code inside a login can do for that login's Roblox: rejoins, muting, spotting freezes and
/// taking screenshots for the Discord report. Run every second by the helper (or by the app for its own login).
#[derive(Default)]
pub struct SessionJobs {
    rejoined: u64,
    /// Roblox clients in this login with no window yet, and since when (see config::stuck_clients)
    windowless: HashMap<u32, Instant>,
    muted: HashSet<u32>,
    hung: HashSet<isize>,
    freezes: u32,
    shot_done: u64,
    /// seconds this has run: what needs a list of every program isn't done each second, since every alt does it
    seconds: u64,
    /// Roblox's one-client lock, held while Multiple Roblox At Once is on
    multi: Vec<isize>,
}

/// Multiple Roblox At Once: a new Roblox closes the others in its login when it finds
/// its lock free, so this login keeps the lock's names for as long as the setting is on. Both are taken as mutexes:
/// holding ROBLOX_singletonEvent as an event stopped working with Roblox's October 2026 builds (Roblox just opens it),
/// while a mutex by that name makes Roblox's own CreateEvent fail, so every client runs side by side. A name Roblox
/// already holds (a Roblox was open) can't be taken: then nothing is kept and it tries again next second.
fn hold_multi(on: bool, held: &mut Vec<isize>) {
    if (on && held.len() == 2) || (!on && held.is_empty()) {
        return;
    }
    for h in held.drain(..) {
        let _ = unsafe { CloseHandle(HANDLE(h as *mut _)) };
    }
    if on {
        for name in [w!("ROBLOX_singletonMutex"), w!("ROBLOX_singletonEvent")] {
            // an existing Roblox event by that name makes this fail (one object per name, whatever its kind)
            held.extend(unsafe { CreateMutexW(None, true, name) }.ok().map(|h| h.0 as isize));
        }
        if held.len() < 2 {
            for h in held.drain(..) {
                let _ = unsafe { CloseHandle(HANDLE(h as *mut _)) };
            }
        }
    }
}

/// Tells Potato this alt is awake (viewer.rs): when asked, draw a dot in the corner so Windows has a picture to send.
/// On its own thread, since rejoining can keep the rest of the helper busy for a minute.
fn answer() {
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WINDOW_STYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE};
    let user = std::env::var("USERNAME").unwrap_or_default();
    let (ask, tell) = (crate::viewer::ask_file(&user), crate::viewer::answer_file(&user));
    let mut last = String::new();
    loop {
        let asked = std::fs::read_to_string(&ask).unwrap_or_default().trim().to_string();
        if asked != last {
            const WHITE: WINDOW_STYLE = WINDOW_STYLE(6);   // SS_WHITERECT
            if let Ok(dot) = unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP | WS_VISIBLE | WHITE, 0, 0, 2, 2, None, None, None, None) } {
                for _ in 0..10 {
                    let mut msg = MSG::default();
                    while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                        unsafe { DispatchMessageW(&msg) };
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
                let _ = unsafe { DestroyWindow(dot) };
            }
        }
        let now = format!("{} {asked}", std::process::id());
        if std::fs::read_to_string(&tell).ok().as_deref() != Some(&now) {
            let _ = std::fs::create_dir_all(tell.parent().unwrap());
            let _ = std::fs::write(&tell, now);
        }
        last = asked;
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Tidy Desktop, asked for on the Remote Desktop page: run once per request in this login, as this user.
fn serve_tidy() {
    if asked_once("desktop") {
        let _ = crate::system::powershell(TIDY, &[]);
    }
}

/// Roblox, asked for by Set Up: open it, or install it with Roblox's own installer (which opens it when it's done).
/// Signing in is up to the user, on Roblox's own screen.
fn serve_roblox() {
    if asked_once("roblox") {
        std::thread::spawn(|| {
            let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
            let has = std::fs::read_dir(local.join("Roblox").join("Versions")).into_iter().flatten().flatten().any(|v| v.path().join("RobloxPlayerBeta.exe").is_file());
            if has && crate::system::launch("roblox://navigation/home") {
                return;
            }
            let Some(exe) = crate::engine::fetch("https://www.roblox.com/download/client?os=win", 300) else { return };
            let file = std::env::temp_dir().join("RobloxPlayerInstaller.exe");
            if std::fs::write(&file, exe).is_ok() {
                let _ = std::process::Command::new(&file).status();
                let _ = std::fs::remove_file(&file);
            }
        });
    }
}

/// Whether `<folder>/<user>.txt` in Potato's shared folder holds a request this login hasn't done yet. An alt can't delete
/// it there, so what's done is remembered in the alt's own profile, first, so one that fails can't run every second.
fn asked_once(folder: &str) -> bool {
    let user = std::env::var("USERNAME").unwrap_or_default().to_lowercase();
    let Ok(id) = std::fs::read_to_string(crate::engine::config_path().with_file_name(folder).join(format!("{user}.txt"))) else { return false };
    let done = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Potato").join(format!("{folder}-done.txt"));
    if std::fs::read_to_string(&done).is_ok_and(|d| d.trim() == id.trim()) {
        return false;
    }
    let _ = std::fs::create_dir_all(done.parent().unwrap());
    std::fs::write(&done, id.trim()).is_ok()
}

/// Dark mode, no transparency, a black background, a bare taskbar (no search, Task View, news, People or chat).
/// Restarting Explorer also brings in the pins `rdp::request_tidy` set (File Explorer and the browser).
const TIDY: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Set-Dword($key, $name, $value) { New-Item $key -Force:$false -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty $key $name $value -Type DWord }
$adv = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
$theme = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
Set-Dword $theme AppsUseLightTheme 0
Set-Dword $theme SystemUsesLightTheme 0
Set-Dword $theme EnableTransparency 0
Set-Dword 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' SearchboxTaskbarMode 0
Set-Dword $adv ShowTaskViewButton 0
Set-Dword $adv ShowCortanaButton 0
Set-Dword $adv TaskbarMn 0
Set-Dword $adv TaskbarDa 0
Set-Dword "$adv\People" PeopleBand 0
Set-Dword 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Feeds' ShellFeedsTaskbarViewMode 2
Set-ItemProperty 'HKCU:\Control Panel\Colors' Background '0 0 0'
Set-ItemProperty 'HKCU:\Control Panel\Desktop' Wallpaper ''
Add-Type -Namespace Potato -Name W -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool SystemParametersInfo(int a, int b, string c, int d); [DllImport("user32.dll")] public static extern bool SetSysColors(int n, int[] e, int[] c);'
[Potato.W]::SystemParametersInfo(20, 0, '', 3) | Out-Null
[Potato.W]::SetSysColors(1, @(1), @(0)) | Out-Null

# clear the pins while Explorer is closed (it saves its own list when it exits), then let it start again
$session = (Get-Process -Id $PID).SessionId
Get-Process explorer | Where-Object SessionId -eq $session | Stop-Process -Force
Start-Sleep 2
Remove-Item "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\*" -Force
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband' -Recurse -Force
Start-Sleep 3
if (-not (Get-Process explorer | Where-Object SessionId -eq $session)) { Start-Process explorer.exe }

"#;

/// The folder where the helpers leave freeze counts and screenshots for the report (see engine.rs).
pub fn report_dir() -> PathBuf {
    crate::engine::config_path().with_file_name("report")
}

pub fn session_tick(me: &str, jobs: &mut SessionJobs) {
    serve_rejoins(me, &mut jobs.rejoined);
    let config = std::fs::read_to_string(crate::engine::config_path()).map(|t| crate::config::Config::from_json(&t)).unwrap_or_default();
    let a = config.account(me);
    jobs.seconds += 1;
    if jobs.seconds % 3 == 0 {
        mute(a.on && a.mute, &mut jobs.muted);
    }
    hold_multi(a.on && a.multi_roblox, &mut jobs.multi);
    serve_tidy();
    serve_roblox();

    let mut windows: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
    }
    // Roblox that never opened a window (it started without internet) piles up in the tray and makes new
    // launches quit at once: close it once it's been stuck for a while
    if a.on && jobs.seconds % 10 == 0 {
        let shown: HashSet<u32> = windows.iter().map(|h| {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(HWND(*h as *mut _), Some(&mut pid)) };
            pid
        }).collect();
        let session = crate::system::current_session();
        let hidden: Vec<u32> = crate::system::clients().iter().filter(|c| c.session == session && !shown.contains(&c.pid)).map(|c| c.pid).collect();
        for pid in crate::config::stuck_clients(&mut jobs.windowless, &hidden, Instant::now()) {
            crate::system::close(pid);
        }
    }
    let hung: HashSet<isize> = windows.iter().copied().filter(|h| unsafe { IsHungAppWindow(HWND(*h as *mut _)).as_bool() }).collect();
    let before = jobs.freezes;
    jobs.freezes += hung.difference(&jobs.hung).count() as u32;   // each window counts once per freeze
    jobs.hung = hung;

    let dir = report_dir();
    let asked = std::fs::read_to_string(dir.join("request.txt")).ok().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0);
    let mut shots = None;
    if asked > jobs.shot_done {
        jobs.shot_done = asked;
        let _ = std::fs::create_dir_all(&dir);
        shots = Some(windows.iter().enumerate().filter(|(i, h)| capture(**h, &dir.join(format!("{me}-{i}.png")))).count());
    }
    if shots.is_some() || jobs.freezes != before {
        let _ = std::fs::create_dir_all(&dir);
        let json = serde_json::json!({ "id": jobs.shot_done, "freezes": jobs.freezes, "frozenNow": jobs.hung.len(), "shots": shots });
        let _ = std::fs::write(dir.join(format!("{me}.json")), json.to_string());
    }
}

/// Mute (or unmute what Potato muted) every Roblox audio session in this login.
fn mute(on: bool, muted: &mut HashSet<u32>) {
    use windows::Win32::Media::Audio::{
        IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::core::Interface;
    if !on && muted.is_empty() {
        return;
    }
    let roblox: HashSet<u32> = crate::system::clients().iter().filter(|c| c.session == crate::system::current_session()).map(|c| c.pid).collect();
    let _ = (|| -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let manager: IAudioSessionManager2 = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for i in 0..sessions.GetCount()? {
                let session = sessions.GetSession(i)?;
                let pid = session.cast::<IAudioSessionControl2>()?.GetProcessId()?;
                let volume = session.cast::<ISimpleAudioVolume>()?;
                if on && roblox.contains(&pid) && !muted.contains(&pid) {
                    volume.SetMute(true, std::ptr::null())?;
                    muted.insert(pid);
                } else if !on && muted.remove(&pid) {
                    volume.SetMute(false, std::ptr::null())?;
                }
            }
        }
        Ok(())
    })();
    muted.retain(|pid| roblox.contains(pid));
}

/// Save a Roblox window as a PNG, at most 960 px wide. Works while it's covered; a minimized window, or one in
/// a disconnected RDP login, has nothing drawn and is skipped.
fn capture(hwnd: isize, path: &std::path::Path) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
        GetDC, GetDIBits, ReleaseDC, SelectObject,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    let h = HWND(hwnd as *mut _);
    let mut r = RECT::default();
    if unsafe { IsIconic(h).as_bool() || GetClientRect(h, &mut r).is_err() } {
        return false;
    }
    let (w, ht) = (r.right - r.left, r.bottom - r.top);
    if w < 50 || ht < 50 {
        return false;
    }
    let mut pixels = vec![0u8; (w * ht * 4) as usize];
    let ok = unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, ht);
        let old = SelectObject(dc, bmp.into());
        let drawn = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(3)).as_bool();   // client area, full content (works for DirectX)
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -ht, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let got = GetDIBits(dc, bmp, 0, ht as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        drawn && got == ht
    };
    if !ok || pixels.chunks(4).all(|p| p[..3] == [0, 0, 0]) {
        return false;   // nothing drawn
    }
    let step = (w as usize).div_ceil(960).max(1);
    let (ow, oh) = ((w as usize).div_ceil(step), (ht as usize).div_ceil(step));
    let mut out = Vec::with_capacity(ow * oh * 3);
    for y in (0..ht as usize).step_by(step) {
        for x in (0..w as usize).step_by(step) {
            let p = (y * w as usize + x) * 4;
            out.extend_from_slice(&[pixels[p + 2], pixels[p + 1], pixels[p]]);   // BGRA -> RGB
        }
    }
    let Ok(file) = std::fs::File::create(path) else { return false };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), ow as u32, oh as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(&out)).is_ok()
}

/// The folder where the app leaves rejoin requests, one file per account (see rejoin.rs).
pub fn rejoin_dir() -> PathBuf {
    crate::engine::config_path().with_file_name("rejoin")
}

/// If the app asked this account's clients to rejoin: wait for them to close, then open each join link, a few
/// seconds apart so Roblox isn't starting two at once. `done` is the last request handled, so each runs once.
pub fn serve_rejoins(me: &str, done: &mut u64) {
    let Ok(text) = std::fs::read_to_string(rejoin_dir().join(format!("{me}.txt"))) else { return };
    let Some((id, links)) = crate::rejoin::read_request(&text) else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    if id == *done || now.saturating_sub(id) > 10 * 60 * 1000 {
        return;   // already handled, or left over from long ago
    }
    *done = id;
    let session = crate::system::current_session();
    let start = Instant::now();
    while crate::system::clients().iter().any(|c| c.session == session) && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(500));
    }
    for (i, link) in links.iter().enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_secs(10));
        }
        crate::system::launch(link);
    }
}

/// Whether a helper is already running in this session (it then handles this account's rejoins).
pub fn running_here() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\PotatoHelper")) }.is_ok_and(|h| {
        let _ = unsafe { CloseHandle(h) };
        true
    })
}

/// Copy Potato into Program Files (only an admin can change it there) and add it to Windows' startup programs, so
/// Windows itself opens `--helper` in every login, RDPs included, and anyone can see or turn it off in Task Manager's
/// Startup tab. Alts already signed in get it the next time they sign in. Returns false if Windows refused (needs
/// admin). Older Potatos used a hidden scheduled task running a copy in ProgramData, which Defender took for malware.
pub fn install() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let exe = crate::engine::installed_exe();
    if me != exe && std::fs::read(&me).ok() != std::fs::read(&exe).ok() {
        let _ = std::fs::create_dir_all(exe.parent().unwrap());
        let _ = std::fs::rename(&exe, exe.with_extension("old"));   // a running helper's exe can be renamed, not overwritten
        if std::fs::copy(&me, &exe).is_err() {
            return false;
        }
        let _ = std::fs::remove_file(exe.with_extension("old"));
        crate::system::refresh_icon(&exe);   // the alts' desktop shortcuts show this copy's icon
    }
    remove_old();
    crate::system::set_startup(Some(&format!("\"{}\" --helper", exe.display())))
}

/// Take the helper out of Windows' startup programs. Running helpers stay idle until their user logs off.
pub fn uninstall() {
    remove_old();
    crate::system::set_startup(None);
}

/// An older Potato's hidden task and its copy of the exe. Deleting a task closes what it started, so a helper still
/// running from it (the copy can't be deleted then) is left until that login ends; the next start finishes the job.
fn remove_old() {
    const OLD_TASK: &str = "Potato Helper";
    let old = crate::engine::config_path().with_file_name("Potato.exe");
    if std::env::current_exe().is_ok_and(|me| me == old) {
        return;
    }
    let gone = !old.exists() || std::fs::remove_file(&old).is_ok();
    if crate::system::task_exists(OLD_TASK) {
        crate::system::run("schtasks", if gone { &["/Delete", "/TN", OLD_TASK, "/F"] } else { &["/Change", "/TN", OLD_TASK, "/DISABLE"] });
    }
    crate::system::delete_task("Potato Open Remote Desktops");   // the helper opens them now
}
