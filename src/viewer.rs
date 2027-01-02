//! `Potato.exe --view <alt> <width> <height>`: one alt's picture in a window of its own, drawn by Windows' own Remote
//! Desktop control. Each alt is its own process, so one that hangs can't take Potato or the others with it, and alts
//! stay signed in while Potato updates itself. Potato tells it what to do (stage.rs): stay out of sight, sit inside
//! Potato's window to be played, or close. When Potato is gone it's a normal window.

use std::cell::Cell;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, ClientToScreen, GetStockObject, HBRUSH};
use windows::Win32::System::Com::{DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, IDispatch};
use windows::Win32::System::DataExchange::{COPYDATASTRUCT, GetClipboardOwner};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Ole::{DISPID_PROPERTYPUT, OleInitialize};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, Result, s, w};

use crate::relay::{self, Relay};
use crate::stage::{Link, Want};
use crate::watch::{Do, Watch};

/// MsRdpClient9NotSafeForScripting: Windows 8 and later, what its own Remote Desktop app hosts
const CONTROL: PCWSTR = w!("{8B918B82-7985-4C24-89DF-C33AD2BBFBCD}");

/// The control's properties by name, so none of its hundred interfaces need declaring.
struct Control(IDispatch);

impl Control {
    fn call(&self, name: &str, how: DISPATCH_FLAGS, arg: Option<VARIANT>) -> Result<VARIANT> {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let (mut id, mut out) = (0, VARIANT::default());
        let mut args: Vec<VARIANT> = arg.into_iter().collect();
        let mut put = DISPID_PROPERTYPUT;
        let setting = how == DISPATCH_PROPERTYPUT;
        let params = DISPPARAMS {
            rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32,
            rgdispidNamedArgs: if setting { &mut put } else { std::ptr::null_mut() }, cNamedArgs: setting as u32,
        };
        unsafe {
            self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(wide.as_ptr()), 1, 0, &mut id)?;
            self.0.Invoke(id, &GUID::zeroed(), 0, how, &params, Some(&mut out), None, None)?;
        }
        Ok(out)
    }
    fn put(&self, name: &str, v: impl Into<VARIANT>) -> Result<()> {
        self.call(name, DISPATCH_PROPERTYPUT, Some(v.into())).map(|_| ())
    }
    fn get(&self, name: &str) -> i32 {
        self.call(name, DISPATCH_PROPERTYGET, None).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0)
    }
    fn part(&self, name: &str) -> Result<Control> {
        Ok(Control(IDispatch::try_from(&self.call(name, DISPATCH_PROPERTYGET, None)?)?))
    }
    fn run(&self, name: &str) -> Result<()> {
        self.call(name, DISPATCH_METHOD, None).map(|_| ())
    }
}

/// Its windows' class: how Potato finds them.
pub const CLASS: PCWSTR = w!("PotatoAlt");
/// The window property its Link is in, for Potato to read.
pub const LINK: PCWSTR = w!("PotatoLink");
/// Marks the message that carries a Want.
pub const WANT: usize = 0x506F_7461;
/// Not a word from Potato for this long: it was closed (an update is back sooner), so the alt gets its own window.
const ALONE: Duration = Duration::from_secs(20);
/// Wrong passwords are only tried this often in a row: Windows locks an account out after ten.
const TRIES: u32 = 3;

thread_local! {
    static TOLD: Cell<Option<(Want, Instant)>> = const { Cell::new(None) };
    static HOST: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// its own window was minimized: only moved out of sight, since a really minimized alt stops drawing for macros
    static TUCKED: Cell<bool> = const { Cell::new(false) };
    /// opened by a desktop shortcut or moved out: its own window, even while Potato is open, until it's moved in
    static OWN: Cell<bool> = const { Cell::new(false) };
    /// connected: closing it now would stop what runs in it
    static UP: Cell<bool> = const { Cell::new(false) };
}

/// The answer to `ask_to_close`.
const CLOSE_NOW: u32 = WM_APP + 1;

/// With Potato closed, its taskbar button holds only the alts, so "Close all windows" there means every one of them.
/// Asked on a thread of its own: the alt goes on being looked after while nobody answers.
fn ask_to_close(h: HWND) {
    static ASKING: AtomicBool = AtomicBool::new(false);
    if ASKING.swap(true, Ordering::Relaxed) {
        return;
    }
    let h = h.0 as isize;
    std::thread::spawn(move || unsafe {
        let h = HWND(h as *mut _);
        let mut title = [0u16; 128];
        let n = GetWindowTextW(h, &mut title) as usize;
        let name = String::from_utf16_lossy(&title[..n]);
        let text: Vec<u16> = format!("Disconnect {}?\n\nIts macro stops and its Roblox can crash. To only get it out of the way, choose No and minimize it.\0", name.trim_end_matches(" - Remote Desktop")).encode_utf16().collect();
        if MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Potato"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND) == IDYES {
            let _ = PostMessageW(Some(h), CLOSE_NOW, WPARAM(0), LPARAM(0));
        }
        ASKING.store(false, Ordering::Relaxed);
    });
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COPYDATA => {
                let d = &*(lp.0 as *const COPYDATASTRUCT);
                if d.dwData == WANT && d.cbData as usize == size_of::<[i64; 6]>()
                    && let Some(want) = Want::unpack(std::ptr::read_unaligned(d.lpData as *const [i64; 6])) {
                    if matches!(want, Want::Join | Want::Out) {
                        OWN.set(want == Want::Out);
                        TUCKED.set(false);
                    }
                    let new = TOLD.get().is_none_or(|(w, _)| w != want);
                    TOLD.set(Some((want, Instant::now())));
                    if new {
                        let _ = PostMessageW(Some(h), WM_TIMER, WPARAM(1), LPARAM(0));
                    }
                }
                return LRESULT(1);
            }
            WM_SIZE => {
                let _ = MoveWindow(HOST.get(), 0, 0, (lp.0 & 0xFFFF) as i32, (lp.0 >> 16 & 0xFFFF) as i32, true);
            }
            WM_SETFOCUS => {
                let _ = SetFocus(Some(HOST.get()));
            }
            WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_MINIMIZE as usize => {
                TUCKED.set(true);
                return LRESULT(0);
            }
            WM_ACTIVATE if wp.0 & 0xFFFF != 0 => TUCKED.set(false),
            WM_CLOSE => {
                if UP.get() {
                    ask_to_close(h);
                } else {
                    let _ = DestroyWindow(h);
                }
                return LRESULT(0);
            }
            CLOSE_NOW => {
                let _ = DestroyWindow(h);
                return LRESULT(0);
            }
            // nothing here needs saving, and Windows' control can keep a closed viewer running for good
            WM_DESTROY => {
                let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0);
            }
            _ => {}
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

/// What's on the clipboard was copied in this alt: another program pasting it asks this process for it.
fn copied_here() -> bool {
    let mut owner = 0;
    unsafe {
        if let Ok(h) = GetClipboardOwner() {
            GetWindowThreadProcessId(h, Some(&mut owner));
        }
    }
    owner == std::process::id()
}

/// Where the window is right now.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// on screen but cloaked: nobody sees it or can click it, and Windows still draws it, so the Overview can show it live
    /// (a window off every screen stops being drawn)
    Away,
    Inside,
    Alone,
    /// its own window, minimized by hand
    Tucked,
}

struct View {
    name: String,
    size: (i32, i32),
    win: HWND,
    control: Control,
    relay: Option<Arc<Relay>>,
    link: Link,
    place: Option<Place>,
    at: Px,
    watch: Watch,
    asked: String,
    tries: u32,
    was_on: bool,
    retry_at: Option<Instant>,
    /// signing the alt out, before it opens fresh
    signing_out: Option<std::thread::JoinHandle<()>>,
    looked: Instant,
}

type Px = crate::preview_shared::Px;

/// Where a viewer asks an alt's helper to draw its dot, and where the helper answers (helper.rs).
pub fn ask_file(name: &str) -> PathBuf {
    helper_dir().join(format!("{}.ask", name.to_lowercase()))
}
pub fn answer_file(name: &str) -> PathBuf {
    helper_dir().join(format!("{}.txt", name.to_lowercase()))
}
fn helper_dir() -> PathBuf {
    crate::engine::config_path().with_file_name("alive")
}

impl View {
    fn say(&mut self, link: Link) {
        self.link = link;
        UP.set(link == Link::On);
        self.flag();
    }

    /// Potato reads this to know the alt is one it can show inside itself; in its own window it's like any other.
    fn flag(&self) {
        unsafe {
            if matches!(self.place, Some(Place::Away | Place::Inside)) {
                let _ = SetPropW(self.win, LINK, Some(HANDLE(self.link as usize as *mut _)));
            } else {
                let _ = RemovePropW(self.win, LINK);
            }
        }
    }

    fn connect(&mut self) -> Result<()> {
        let c = &self.control;
        let host = crate::rdp::address(&self.name);
        let ip: IpAddr = host.parse().unwrap();
        let Some((user, pass)) = crate::system::read_rdp_login(&host).filter(|(_, pass)| !pass.is_empty()) else {
            self.say(Link::Refused);   // never saved, or saved by another Windows user: its page says to type it again
            return Ok(());
        };
        let relay = Relay::start(SocketAddr::new(ip, 0), SocketAddr::new(ip, crate::system::rdp_port()))?;
        c.put("Server", host.as_str())?;
        c.put("UserName", user.as_str())?;
        c.put("DesktopWidth", self.size.0)?;
        c.put("DesktopHeight", self.size.1)?;
        c.put("ColorDepth", 32)?;
        // the same light settings as rdp::rdp_file
        let a = c.part("AdvancedSettings9")?;
        a.put("RDPPort", relay.port as i32)?;
        a.put("ClearTextPassword", pass.as_str())?;
        a.put("EnableCredSspSupport", true)?;
        a.put("AuthenticationLevel", 0)?;
        a.put("SmartSizing", true)?;
        a.put("RedirectDrives", false)?;
        a.put("RedirectPrinters", false)?;
        a.put("RedirectClipboard", true)?;
        a.put("AudioRedirectionMode", 2)?;
        a.put("EnableAutoReconnect", false)?;   // done here, where a taken over or signed out alt is left alone
        a.put("PerformanceFlags", 0x01 | 0x02 | 0x04 | 0x08)?;   // no wallpaper, window drag, menu animations or themes
        a.put("NetworkConnectionType", 6)?;
        a.put("BandwidthDetection", false)?;
        c.part("SecuredSettings3")?.put("KeyboardHookMode", 0)?;
        self.relay = Some(relay);
        self.pace();
        c.run("Connect")
    }

    /// How often the picture is taken, by where it is.
    fn pace(&self) {
        let Some(r) = &self.relay else { return };
        r.lend(copied_here());
        r.set(match (self.place, TOLD.get()) {
            (Some(Place::Away), Some((Want::Preview, _))) => relay::PREVIEW,
            (Some(Place::Away | Place::Tucked), _) => relay::HIDDEN,
            _ => Duration::ZERO,
        });
    }

    fn arrange(&mut self) {
        let told = TOLD.get().filter(|(_, at)| at.elapsed() < ALONE);
        let (place, at) = unsafe {
            match told {
                Some((Want::Close, _)) => {
                    let _ = DestroyWindow(self.win);
                    return;
                }
                _ if TUCKED.get() && (OWN.get() || !matches!(told, Some((Want::Hidden | Want::Preview | Want::Play { .. }, _)))) => (Place::Tucked, self.away()),
                Some(_) if OWN.get() => (Place::Alone, [0; 4]),
                Some((Want::Play { owner, at }, _)) if !IsIconic(HWND(owner as *mut _)).as_bool() => {
                    let at = crate::preview_shared::no_bigger(at, self.size);
                    let mut p = POINT { x: at[0], y: at[1] };
                    let _ = ClientToScreen(HWND(owner as *mut _), &mut p);
                    (Place::Inside, [p.x, p.y, at[2] - at[0], at[3] - at[1]])
                }
                Some(_) => (Place::Away, self.away()),
                None => (Place::Alone, [0; 4]),
            }
        };
        if self.place == Some(place) && (self.at == at || place == Place::Alone) {
            return;
        }
        let from = self.place.replace(place);
        self.at = at;
        unsafe {
            let hide = matches!(place, Place::Away | Place::Tucked);
            if hide {
                self.cloak(true);
            }
            if from != Some(place) {
                let own = matches!(place, Place::Alone | Place::Tucked);
                if from.is_none_or(|f| matches!(f, Place::Alone | Place::Tucked) != own) {
                    let _ = ShowWindow(self.win, SW_HIDE);   // the taskbar only notices a change while it's hidden
                    SetWindowLongPtrW(self.win, GWL_STYLE, (if own { WS_OVERLAPPEDWINDOW } else { WS_POPUP } | WS_CLIPCHILDREN).0 as isize);
                    SetWindowLongPtrW(self.win, GWL_EXSTYLE, if own { WS_EX_APPWINDOW } else { WS_EX_TOOLWINDOW }.0 as isize);
                }
                SetTimer(Some(self.win), 1, if place == Place::Inside { 15 } else { 500 }, None);   // follows Potato's window as it's dragged
            }
            let quiet = SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | if hide { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOZORDER };
            if place == Place::Alone {
                let mut r = RECT { left: 0, top: 0, right: self.size.0, bottom: self.size.1 };
                let _ = AdjustWindowRect(&mut r, WS_OVERLAPPEDWINDOW, false);
                let _ = SetWindowPos(self.win, None, 40, 20, r.right - r.left, r.bottom - r.top, quiet);
            } else {
                let _ = SetWindowPos(self.win, hide.then_some(HWND_BOTTOM), at[0], at[1], at[2], at[3], quiet);
            }
            if !hide {
                self.cloak(false);
            }
            if place == Place::Inside && from != Some(place) {
                let _ = SetForegroundWindow(self.win);
                let _ = SetFocus(Some(HOST.get()));
            }
        }
        self.flag();
    }

    fn cloak(&self, on: bool) {
        use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
        let on = windows::core::BOOL::from(on);
        let _ = unsafe { DwmSetWindowAttribute(self.win, DWMWA_CLOAK, &on as *const _ as *const _, 4) };
    }

    /// As big as fits the screen: a part that hangs off it isn't drawn.
    fn away(&self) -> Px {
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        crate::preview_shared::fit([0, 0, sw, sh], [0, 0, sw, sh], self.size).map_or([0, 0, sw, sh], |(d, _)| [0, 0, (d[2] - d[0]).min(self.size.0), (d[3] - d[1]).min(self.size.1)])
    }

    /// Connected, lost, stuck: what to do about it. Once a second.
    fn check(&mut self) {
        let now = Instant::now();
        if now - self.looked < Duration::from_millis(900) {
            return;
        }
        self.looked = now;
        if let Some(out) = &self.signing_out {
            if out.is_finished() {   // sooner would connect to the old login just as it ends
                self.signing_out = None;
                self.retry_at = Some(now + Duration::from_secs(2));
            }
            return;
        }
        if let Some(at) = self.retry_at {
            if now >= at {
                self.retry_at = None;
                let _ = self.connect();
            }
            return;
        }
        match self.control.get("Connected") {
            0 if self.link != Link::Refused => {
                // 2 and 12: signed out. 5: opened somewhere else (its own Remote Desktop window). Either way it's over.
                if matches!(self.control.get("ExtendedDisconnectReason"), 2 | 5 | 12) {
                    let _ = unsafe { DestroyWindow(self.win) };
                    return;
                }
                self.tries += 1;
                if !self.was_on && self.tries >= TRIES {
                    return self.say(Link::Refused);
                }
                self.say(if self.was_on { Link::Retrying } else { Link::Connecting });
                self.retry_at = Some(now + Duration::from_secs((2 << self.tries.min(5)).min(60)));
            }
            1 => {
                if self.link != Link::On && self.link != Link::Stuck {
                    self.say(Link::On);
                }
                self.was_on = true;
                self.watch(now);
            }
            _ => {}
        }
    }

    fn watch(&mut self, now: Instant) {
        let Some(relay) = &self.relay else { return };
        let quiet = relay.quiet();
        // the helper leaves its process id and the last question it answered. A question is only worth asking while that
        // process is there: one the user closed says nothing about the alt
        let said = std::fs::read_to_string(answer_file(&self.name)).unwrap_or_default();
        let (pid, last) = said.trim().split_once(' ').unwrap_or((said.trim(), ""));
        // listing every program is too much to do each second for an alt that's fine
        let helper = quiet > Duration::from_secs(10) && pid.parse().is_ok_and(|p| crate::system::pids_starting("potato").contains(&p));
        let answered = !self.asked.is_empty() && last == self.asked;
        if quiet < Duration::from_secs(2) {
            self.tries = 0;
            if self.link == Link::Stuck {
                self.say(Link::On);
            }
        }
        let fix = || std::fs::read_to_string(crate::engine::config_path()).map(|t| crate::config::Config::from_json(&t)).unwrap_or_default().fix_frozen;
        match self.watch.look(now, quiet, helper, answered) {
            Do::Nothing => {}
            Do::Ask => {
                let id = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
                let _ = std::fs::create_dir_all(helper_dir());
                self.asked = id.to_string();
                if std::fs::write(ask_file(&self.name), &self.asked).is_err() {
                    self.watch = Watch::default();   // never asked, so no answer means nothing
                }
            }
            Do::Reconnect if fix() => {
                let _ = self.control.run("Disconnect");
                self.say(Link::Retrying);
                self.retry_at = Some(now + Duration::from_secs(3));
            }
            Do::Restart if fix() => {
                let _ = self.control.run("Disconnect");
                self.say(Link::Retrying);
                let name = self.name.clone();
                self.signing_out = Some(std::thread::spawn(move || crate::rdp::sign_out(&name)));
            }
            _ => {
                if self.link != Link::Stuck {
                    crate::system::notify(&format!("{} stopped responding. Open Potato to restart it.", self.name));
                }
                self.say(Link::Stuck);
            }
        }
    }
}

pub fn run(name: &str, size: (i32, i32), own: bool) -> Result<()> {
    if !crate::rdp::valid_name(name) {
        return Ok(());
    }
    // open already: a second one would take the alt from the first, and Roblox can crash when its alt is disconnected
    if let Some((open, _)) = crate::preview::viewers().into_iter().find(|(_, n)| n.eq_ignore_ascii_case(name)) {
        if own && !crate::preview::focus_own(open) {
            crate::system::notify(&format!("{name} is already open in Potato."));
        }
        return Ok(());
    }
    OWN.set(own);
    unsafe {
        OleInitialize(None)?;
        // atl.dll (part of Windows) puts the control in a window, so none of that has to be written here
        let atl = LoadLibraryW(w!("atl.dll"))?;
        let (Some(init), Some(get)) = (GetProcAddress(atl, s!("AtlAxWinInit")), GetProcAddress(atl, s!("AtlAxGetControl"))) else { return Err(windows::core::Error::from_thread()) };
        let init: unsafe extern "system" fn() -> i32 = std::mem::transmute(init);
        let get: unsafe extern "system" fn(HWND, *mut Option<IUnknown>) -> HRESULT = std::mem::transmute(get);
        init();
        let me = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: CLASS, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(me.into()), PCWSTR(1 as *const u16)).unwrap_or_default(), ..Default::default()
        };
        RegisterClassW(&class);
        let title: Vec<u16> = crate::preview_shared::rdp_title(name).encode_utf16().chain([0]).collect();
        let win = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, PCWSTR(title.as_ptr()), WS_POPUP | WS_CLIPCHILDREN, 0, 0, size.0, size.1, None, None, Some(me.into()), None)?;
        let host = CreateWindowExW(Default::default(), w!("AtlAxWin"), CONTROL, WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN, 0, 0, size.0, size.1, Some(win), None, Some(me.into()), None)?;
        HOST.set(host);
        let mut unknown = None;
        get(host, &mut unknown).ok()?;
        let Some(control) = unknown else { return Err(windows::core::Error::from_thread()) };
        TOLD.set(Some((Want::Hidden, Instant::now())));   // until Potato says otherwise
        let mut v = View {
            name: name.into(), size, win, control: Control(control.cast()?), relay: None, link: Link::Connecting, place: None, at: [0; 4], watch: Watch::default(),
            asked: String::new(), tries: 0, was_on: false, retry_at: None, signing_out: None, looked: Instant::now(),
        };
        v.arrange();
        v.say(Link::Connecting);
        v.connect()?;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && msg.hwnd == win {
                v.arrange();
                v.pace();
                v.check();
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
