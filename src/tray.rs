//! The tray icon next to the clock. Closing the window only minimizes it; Potato keeps working (engine.rs) until
//! Quit Potato in the tray menu.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow};

use crate::engine::Engine;

/// The hidden window that owns Potato's tray icon, so any thread can take the icon away before Potato exits.
static ICON_OWNER: AtomicIsize = AtomicIsize::new(0);
// tray-icon's own "show or hide the icon" message to its window (WM_USER_SHOW_TRAYICON in tray-icon 0.26). Hiding
// alone isn't enough: a dead program's hidden icon can come back under the ^ arrow (VM test).
const HIDE_ICON: u32 = 6005;

/// Take Potato's icon off the tray. Windows keeps a dead program's icon (under the ^ arrow) until the mouse passes
/// over it, and the user found six dead potatoes there: every quit was a hard exit, which skips the crate's own
/// removal. It has to happen while the owner window is alive: Windows refuses to delete a dead window's icon.
fn delete_icon(owner: isize) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Shell::{NIF_ICON, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
    use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW};
    if owner == 0 {
        return;
    }
    unsafe {
        let _ = SendMessageTimeoutW(HWND(owner as *mut _), HIDE_ICON, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None);
        // the crate doesn't say which number its icon has: try the first 64 on Potato's own window, which owns no other icon
        for id in 1..=64 {
            let nid = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, uFlags: NIF_ICON, hWnd: HWND(owner as *mut _), uID: id, ..Default::default() };
            if Shell_NotifyIconW(NIM_DELETE, &nid).as_bool() {
                break;
            }
        }
    }
}

/// Quit Potato with its tray icon taken away first. Settings are saved the moment they change.
pub fn quit() -> ! {
    crate::fps::stop();
    crate::balance::stop();
    delete_icon(ICON_OWNER.load(Ordering::Relaxed));
    std::process::exit(0)
}

/// Keep the returned icon alive for as long as Potato runs; dropping it removes it from the tray.
pub fn create(hwnd: isize, ctx: egui::Context, engine: Arc<Mutex<Engine>>) -> Option<TrayIcon> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()?;
    let (open, trim, quit) = (MenuItem::new("Open Potato", true, None), MenuItem::new("Free Roblox RAM", true, None), MenuItem::new("Quit Potato", true, None));
    let menu = Menu::new();
    menu.append_items(&[&open, &trim, &quit]).ok()?;
    let tray = TrayIconBuilder::new().with_tooltip("Potato").with_menu(Box::new(menu)).with_menu_on_left_click(false)
        .with_icon(Icon::from_rgba(icon.rgba, icon.width, icon.height).ok()?).build().ok()?;
    let owner = tray.window_handle() as isize;
    ICON_OWNER.store(owner, Ordering::Relaxed);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {   // a crash takes the icon with it too
        delete_icon(ICON_OWNER.load(Ordering::Relaxed));
        before(p);
    }));
    let (open, trim, quit) = (open.id().clone(), trim.id().clone(), quit.id().clone());
    std::thread::spawn(move || loop {
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == open {
                show(hwnd, &ctx);
            } else if e.id == trim {
                engine.lock().unwrap().trim_all(true);
            } else if e.id == quit {
                self::quit();
            }
        }
        while let Ok(e) = TrayIconEvent::receiver().try_recv() {
            if matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) {
                show(hwnd, &ctx);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    });
    Some(tray)
}

pub fn show(hwnd: isize, ctx: &egui::Context) {
    unsafe {
        let h = HWND(hwnd as *mut _);
        let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(h);
    }
    ctx.request_repaint();
}

pub fn minimize(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_MINIMIZE);
    }
}

/// The name on the taskbar's right-click menu. Windows otherwise takes it from a cache of the exe's name made on first
/// run, so anyone who ran 0.1.0 (named "potato") kept seeing lowercase. Setting it on the window skips that cache.
pub fn name_taskbar(hwnd: isize) {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    use windows::Win32::UI::Shell::SHStrDupW;
    use windows::core::{GUID, HSTRING};

    let Ok(exe) = std::env::current_exe() else { return };
    // that menu goes on showing an older Potato.exe's icon after an update, whatever Windows is told, so it gets a file of
    // its own: a new logo needs a new file name
    let icon = crate::engine::config_path().with_file_name("logo-grey.ico");
    let _ = std::fs::write(&icon, include_bytes!("../assets/icon.ico"));
    // System.AppUserModel.RelaunchCommand (2), .RelaunchIconResource (3), .RelaunchDisplayNameResource (4), .ID (5); Windows wants the ID last
    let props = [(2, format!("\"{}\"", exe.display())), (3, format!("{},0", icon.display())), (4, "Potato".to_string()), (5, "birchir.Potato".to_string())];
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(HWND(hwnd as *mut _)) else { return };
        for (pid, val) in props {
            let Ok(text) = SHStrDupW(&HSTRING::from(val)) else { return };
            let mut pv = PROPVARIANT::default();   // dropping it frees the string (PropVariantClear)
            let inner = &mut *pv.Anonymous.Anonymous;
            inner.vt = VT_LPWSTR;
            inner.Anonymous.pwszVal = text;
            let _ = store.SetValue(&PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid }, &pv);
        }
        let _ = store.Commit();
    }
}
