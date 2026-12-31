//! Live pictures of the Roblox and Remote Desktop windows inside Potato's own window.
//! Windows' compositor (DWM) draws a live thumbnail of each window straight onto ours, the same way the taskbar's
//! hover previews work: no screenshots, next to no CPU. A Roblox client in a Remote Desktop has no window on this
//! desktop, so it shows inside that Remote Desktop's window.

use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE, DWM_TNP_SOURCECLIENTAREAONLY,
    DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, FindWindowExW, GW_OWNER, GWLP_HWNDPARENT, GetClassNameW, GetPropW, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SMTO_ABORTIFHUNG, SW_RESTORE, SendMessageTimeoutW, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WM_COPYDATA,
};
use windows::core::{BOOL, PCWSTR, PWSTR};

pub use crate::preview_shared::*;
use crate::stage::{Link, Want};

/// Every top-level window that's a Roblox client in this login or a Remote Desktop window. Remote Desktop
/// windows are found by their window class, so ones opened by any other program count too.
fn top_windows() -> Vec<(isize, u32, bool, String)> {
    let mut hwnds: Vec<isize> = Vec::new();
    unsafe extern "system" fn add(hwnd: HWND, out: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(hwnd).as_bool() } {
            unsafe { &mut *(out.0 as *mut Vec<isize>) }.push(hwnd.0 as isize);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut hwnds as *mut _ as isize));
    }
    let mut exe_of: HashMap<u32, String> = HashMap::new();
    hwnds.into_iter().filter_map(|h| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(h as *mut _), Some(&mut pid)) };
        let rdp = [RDP_CLASS, "PotatoAlt"].contains(&class(h).as_str());
        let exe = exe_of.entry(pid).or_insert_with(|| exe_name(pid)).clone();
        (rdp || exe == "robloxplayerbeta.exe").then(|| (h, pid, rdp, title(h)))
    }).collect()
}

fn exe_name(pid: u32) -> String {
    let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return String::new() };
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.is_ok();
    let _ = unsafe { CloseHandle(h) };
    if !ok {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
    path.rsplit('\\').next().unwrap_or_default().to_string()
}

/// The window class of every Windows Remote Desktop window (mstsc), whatever opened it.
const RDP_CLASS: &str = "TscShellContainerClass";

fn class(h: isize) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(HWND(h as *mut _), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn title(h: isize) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(HWND(h as *mut _), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The windows to preview: each Remote Desktop window (matched to its account) and each Roblox window on this desktop.
pub fn windows(accounts: &[String]) -> Vec<Win> {
    top_windows().into_iter().map(|(hwnd, pid, rdp, t)| {
        // a Remote Desktop no account matches still shows, under its own title
        let kind = if rdp { Kind::Rdp(rdp_account(&t, accounts).unwrap_or_else(|| rdp_label(&t))) } else { Kind::Roblox };
        let link = Link::from(unsafe { GetPropW(HWND(hwnd as *mut _), crate::viewer::LINK) }.0 as usize);
        let ours = class(hwnd) == "PotatoAlt";
        Win { hwnd, pid, kind, outside: rdp && link.is_none(), ours, minimized: unsafe { IsIconic(HWND(hwnd as *mut _)).as_bool() }, link }
    }).collect()
}

/// The processes Potato shows alts in.
pub fn viewer_pids() -> Vec<u32> {
    viewers().into_iter().map(|(h, _)| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(h as *mut _), Some(&mut pid)) };
        pid
    }).collect()
}

/// Every open viewer (viewer.rs) and the alt in it.
pub fn viewers() -> Vec<(isize, String)> {
    let (mut out, mut last) = (Vec::new(), None);
    while let Ok(h) = unsafe { FindWindowExW(None, last, crate::viewer::CLASS, None) } {
        last = Some(h);
        let t = title(h.0 as isize);
        out.push((h.0 as isize, t.strip_suffix(" - Remote Desktop").unwrap_or(&t).to_string()));
    }
    out
}

/// Tell a viewer what to do. Potato's window becomes its owner while it's played, so Windows keeps it on top of
/// Potato and hides it with Potato.
pub fn tell(hwnd: isize, want: Want) {
    let h = HWND(hwnd as *mut _);
    let owner = if let Want::Play { owner, .. } = want { owner } else { 0 };
    let numbers = want.pack();
    let data = COPYDATASTRUCT { dwData: crate::viewer::WANT, cbData: size_of_val(&numbers) as u32, lpData: numbers.as_ptr() as *mut _ };
    unsafe {
        let changed = GetWindow(h, GW_OWNER).map_or(0, |o| o.0 as isize) != owner;
        if changed && owner != 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            SetWindowLongPtrW(h, GWLP_HWNDPARENT, owner);
        }
        // a viewer that hangs can't hold Potato up
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 200, None);
        if changed && owner == 0 {
            SetWindowLongPtrW(h, GWLP_HWNDPARENT, 0);
        }
    }
}

/// Give each Remote Desktop window its account's name, (Windows' own
/// Remote Desktop shows only the 127.x address). Run every tick: mstsc sets its title again when it reconnects.
pub fn name_rdp_windows(accounts: &[String]) {
    for (hwnd, _, rdp, t) in top_windows() {
        // only Windows' own "<address> - ..." titles: a title someone set stays
        if rdp && let Some(name) = rdp_account(&t, accounts) && t.split(" - ").any(|p| p == crate::rdp::address(&name)) {
            let wide: Vec<u16> = rdp_title(&name).encode_utf16().chain([0]).collect();
            unsafe {
                let _ = SetWindowTextW(HWND(hwnd as *mut _), PCWSTR(wide.as_ptr()));
            }
        }
    }
}

/// Bring a viewer in a window of its own to the front. False: it's inside Potato.
pub fn focus_own(hwnd: isize) -> bool {
    let own = unsafe { GetPropW(HWND(hwnd as *mut _), crate::viewer::LINK) }.0.is_null();
    if own {
        focus(hwnd);
    }
    own
}

/// Bring a window to the front (restoring it if it's minimized).
pub fn focus(hwnd: isize) {
    let h = HWND(hwnd as *mut _);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

/// The live thumbnails drawn on Potato's window this frame. Ones not shown again by `end_frame` are removed.
pub struct Thumbs {
    dest: Option<isize>,
    live: HashMap<isize, (isize, bool)>,
}

impl Thumbs {
    pub fn new(dest: Option<isize>) -> Thumbs {
        Thumbs { dest, live: HashMap::new() }
    }

    /// Draw `src` fitted inside `tile` (physical pixels in Potato's window), cut to `clip` (the part of the page
    /// that's on screen). Returns false when it can't be drawn (no picture to show).
    pub fn show(&mut self, src: isize, tile: Px, clip: Px) -> bool {
        let Some(dest) = self.dest else { return false };
        let id = match self.live.get_mut(&src) {
            Some(t) => {
                t.1 = true;
                t.0
            }
            None => {
                let Ok(id) = (unsafe { DwmRegisterThumbnail(HWND(dest as *mut _), HWND(src as *mut _)) }) else { return false };
                self.live.insert(src, (id, true));
                id
            }
        };
        let Ok(size) = (unsafe { DwmQueryThumbnailSourceSize(id) }) else { return false };
        let (shown, source) = match fit(tile, clip, (size.cx, size.cy)) {
            Some(p) => (true, p),
            None => (false, ([0; 4], [0; 4])),
        };
        let rect = |r: Px| RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] };
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: rect(source.0),
            rcSource: rect(source.1),
            opacity: 255,
            fVisible: BOOL(shown as i32),
            fSourceClientAreaOnly: BOOL(1),
        };
        unsafe { DwmUpdateThumbnailProperties(id, &props) }.is_ok() && size.cx > 0
    }

    /// Hide every thumbnail (a popup or another page is over them).
    pub fn end_frame(&mut self) {
        self.live.retain(|_, (id, used)| {
            let keep = std::mem::take(used);
            if !keep {
                let _ = unsafe { DwmUnregisterThumbnail(*id) };
            }
            keep
        });
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        for (id, _) in self.live.values() {
            let _ = unsafe { DwmUnregisterThumbnail(*id) };
        }
    }
}

/// Only the demo build has a picture to show in place of a live one.
pub fn stand_in(_: &eframe::egui::Ui, _: &str, _: eframe::egui::Rect) {}
