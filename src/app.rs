//! The window: a side menu on the left (the pages, every account and the PC's numbers) and the page. The look lives in
//! widgets.rs; all the work happens in engine.rs. Closing the window minimizes it.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, vec2};

use crate::config::{Preset, Priority};
use crate::engine::{self, Engine, State, UpdateState, gb};
use crate::power::Item;
use crate::preview::Kind;
use crate::rdp::Patch;
use crate::widgets::*;

mod accounts;
mod overview;
mod performance;
mod play;
mod rdps;
mod servers;
mod settings;
mod setup;

pub fn run() -> eframe::Result {
    crate::system::enable_privileges();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Potato")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default())
            .with_inner_size([1180.0, 800.0]).with_min_inner_size([900.0, 600.0]),
        centered: true,   // Windows otherwise opens it wherever it last cascaded windows, often off to the side
        ..Default::default()
    };
    eframe::run_native("Potato", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[derive(Clone, PartialEq)]
enum Page {
    Overview,
    Accounts,
    Account(String),
    RemoteDesktop,
    Performance,
    Settings,
    /// an alt, played inside Potato
    Play(String),
    Setup,
}

/// The smallest each live picture on the Overview may be at each size, in points: as many fit across as can,
/// then they stretch to fill the row.
const SMALL: u32 = 190;
const MEDIUM: u32 = 290;
const LARGE: u32 = 480;

/// the side menu's width, and on a small window, where it's icons only
const SIDE: f32 = 224.0;
const SLIM: f32 = 64.0;

/// The parts of the two big pages. All of them are in the side menu, under their page.
const RDP_PARTS: [&str; 3] = ["Alts", "Private Servers", "Multiple RDPs"];
const PERF_PARTS: [&str; 6] = ["Optimize", "RAM And Restarts", "CPU", "RDP Speed", "Windows", "What Things Cost"];

pub struct App {
    engine: Arc<Mutex<Engine>>,
    page: Page,
    /// Restart Roblox was clicked once and asks for a second click until then
    confirm_restart: Option<Instant>,
    /// the alt Remove was clicked on once, and when
    confirm_remove: Option<(String, Instant)>,
    update_dismissed: bool,
    /// Uninstall was clicked once, and when
    confirm_uninstall: Option<Instant>,
    /// where Back goes from an alt or Set Up
    back: Page,
    /// which alt is played and which previews show, told to each alt's window
    stage: crate::stage::Stage,
    /// the last alt opened, and when: its page waits for it instead of saying it's closed
    opened: Option<(String, Instant)>,
    /// Set Up: each alt's Roblox, the restore point (both looked at every 2 seconds) and how many alts to make
    roblox: HashMap<String, crate::setup::Roblox>,
    roblox_at: Option<Instant>,
    has_point: bool,
    how_many: usize,
    /// the boxes for a new private server
    server_name: String,
    server_link: String,
    /// what's typed in each account's FPS box
    fps_text: HashMap<String, String>,
    /// what's typed in the boxes whose value only counts once it's complete (a time, a link)
    shutdown_text: Option<String>,
    webhook_text: Option<String>,
    /// the Remote Desktop page's new alt boxes
    new_name: String,
    new_pass: String,
    /// alts waiting for you to type their password, and what happens once it's right
    asking: Vec<(String, Then)>,
    /// alts on their way into Potato, one at a time, and the one connecting now
    moving: Vec<(String, u32)>,
    moved: Option<(String, Instant)>,
    /// the Disconnect button waiting for its second click
    confirm_disconnect: Option<Instant>,
    ask_pass: String,
    ask_problem: &'static str,
    /// the action running in the background, if any (so the window never waits on it)
    busy: Arc<Mutex<Option<&'static str>>>,
    /// the last result shown as a toast, and when it appeared (the window's own clock, so animation stays in step)
    toast: Option<(String, f64)>,
    /// Windows' power and update settings as last read (None until the first read is back)
    power: Arc<Mutex<Option<crate::power::State>>>,
    /// the live pictures' size on the Overview (SMALL, MEDIUM or LARGE), once picked
    tile_w: Option<u32>,
    avatars: crate::avatars::Avatars,
    /// the potato powering a PC behind every page's title (scripts/field.py draws it)
    field: Option<egui::TextureHandle>,
    /// the PC parts in the Overview's boxes: RAM, processor, PC case, brush (scripts/parts.py)
    parts: [Option<egui::TextureHandle>; 4],
    /// the graph on the Overview shows RAM instead of CPU
    graph_ram: bool,
    /// the part of the RDPs and Performance pages showing
    rdp_tab: usize,
    perf_tab: usize,
    /// the boxes for a new alt are open
    adding: bool,
    /// when the page last changed (the window's own clock), so the new one fades in
    page_at: f64,
    /// the PC's CPU and RAM for the Overview's graphs
    live: crate::live::Live,
    /// the window was made to fit the screen
    fitted: bool,
    /// the window, so the tray can show it again (None off Windows: closing then really closes)
    #[cfg_attr(not(windows), allow(dead_code))]
    hwnd: Option<isize>,
    /// the live pictures on the Overview, and the windows they show (looked up once a second)
    thumbs: crate::preview::Thumbs,
    wins: Vec<crate::preview::Win>,
    wins_at: Option<Instant>,
    #[cfg(windows)]
    _tray: Option<tray_icon::TrayIcon>,
}

/// What typing an alt's password was for.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Save,
    Open,
    /// bring the Remote Desktop window of this program into Potato
    MoveIn(u32),
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        MOTION.store(crate::system::animations_on(), Ordering::Relaxed);
        style(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let engine = Engine::start(move || ctx.request_repaint());
        let hwnd = window_handle(cc);
        #[cfg(windows)]
        if let Some(h) = hwnd {
            crate::tray::name_taskbar(h);
        }
        let share = engine.lock().unwrap().share.clone();
        let app = App {
            #[cfg(windows)]
            _tray: hwnd.and_then(|h| crate::tray::create(h, cc.egui_ctx.clone(), engine.clone())),
            engine,
            page: Page::Overview,
            confirm_restart: None,
            confirm_remove: None,
            update_dismissed: false,
            confirm_uninstall: None,
            back: Page::Overview,
            stage: crate::stage::Stage::start(hwnd),
            opened: None,
            roblox: HashMap::new(),
            roblox_at: None,
            has_point: false,
            how_many: 2,
            server_name: String::new(),
            server_link: String::new(),
            fps_text: HashMap::new(),
            shutdown_text: None,
            webhook_text: None,
            new_name: String::new(),
            new_pass: String::new(),
            asking: Vec::new(),
            moving: Vec::new(),
            moved: None,
            confirm_disconnect: None,
            ask_pass: String::new(),
            ask_problem: "",
            busy: Arc::default(),
            toast: None,
            power: Arc::default(),
            tile_w: None,
            avatars: Default::default(),
            field: art(&cc.egui_ctx, "field", include_bytes!("../assets/field.png")),
            parts: [
                art(&cc.egui_ctx, "ram", include_bytes!("../assets/ram.png")),
                art(&cc.egui_ctx, "cpu", include_bytes!("../assets/cpu.png")),
                art(&cc.egui_ctx, "case", include_bytes!("../assets/case.png")),
                art(&cc.egui_ctx, "brush", include_bytes!("../assets/brush.png")),
            ],
            graph_ram: false,
            rdp_tab: 0,
            perf_tab: 0,
            adding: false,
            page_at: 0.0,
            live: crate::live::start(share),
            fitted: false,
            thumbs: crate::preview::Thumbs::new(hwnd),
            wins: Vec::new(),
            wins_at: None,
            hwnd,
        };
        app.read_power(&cc.egui_ctx);
        app
    }

    /// Read Windows' power and update settings on a thread (powercfg takes a moment).
    fn read_power(&self, ctx: &egui::Context) {
        let (power, ctx) = (self.power.clone(), ctx.clone());
        std::thread::spawn(move || {
            *power.lock().unwrap() = Some(crate::power::read());
            ctx.request_repaint();
        });
    }

    /// Change Windows settings in the background, then read them back so the page shows what Windows has.
    fn apply_power(&self, ctx: &egui::Context, items: Vec<(Item, bool)>) {
        let power = self.power.clone();
        self.run_action("power", ctx, move |e| {
            for (item, on) in items {
                match crate::power::apply(item, on) {
                    Err(m) => e.note = m,
                    Ok(()) if item == Item::UpdatesOff => {
                        e.note = if on { "Windows Updates Stopped. Undo It Before Using The Microsoft Store" } else { "Windows Updates Are Back On" }.into();
                    }
                    Ok(()) => {}
                }
            }
            *power.lock().unwrap() = Some(crate::power::read());
        });
    }
}

#[cfg(windows)]
fn window_handle(cc: &eframe::CreationContext) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
fn window_handle(_: &eframe::CreationContext) -> Option<isize> {
    None
}

impl eframe::App for App {
    /// Closing the window minimizes it to the taskbar and Potato keeps working; Quit Potato really closes it. This
    /// can't be in `ui`: a minimized window only gets `logic`, so closing one from the taskbar quit Potato.
    #[cfg(windows)]
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(h) = self.hwnd && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            crate::tray::minimize(h);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let engine = self.engine.clone();
        let mut e = engine.lock().unwrap();
        let before = e.config.clone();
        let accounts = e.rdp.lock().unwrap().accounts.clone();
        if self.wins_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.wins = crate::preview::windows(&accounts);
            self.wins_at = Some(Instant::now());
        }
        self.avatars.load(ui.ctx(), e.profiles.iter().map(|p| (p.name.clone(), p.local.clone())));
        self.avatars.load_ids(ui.ctx(), e.roblox_ids.values().copied());
        self.avatars.load_games(ui.ctx(), e.games.values().copied());
        if !self.fitted && let Some(screen) = ui.input(|i| i.viewport().monitor_size) {
            self.fitted = true;   // a small screen would hide the window's bottom
            let (now, most) = (ui.ctx().content_rect().size(), screen - vec2(16.0, 88.0));   // the taskbar and the title bar
            if now.y > most.y || now.x > most.x {
                let size = now.min(most).max(vec2(900.0, 600.0));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(((screen.x - size.x) / 2.0).max(0.0), 0.0)));
            }
        }
        self.stage.own_windows(e.config.own_windows);
        let page_before = (self.page.clone(), self.rdp_tab, self.perf_tab);
        ui.input(|i| {   // Ctrl+1 to Ctrl+5: the pages, in the side menu's order
            use egui::Key::*;
            let pages = [(Num1, Page::Overview), (Num2, Page::Accounts), (Num3, Page::RemoteDesktop), (Num4, Page::Performance), (Num5, Page::Settings)];
            if let Some((_, page)) = pages.into_iter().find(|(k, _)| i.modifiers.command && i.key_pressed(*k)) {
                self.page = page;
            }
        });
        ui.painter().rect_filled(ui.ctx().content_rect(), 0.0, CANVAS);   // shows between the panels
        egui::Panel::left("side").exact_size(if ui.ctx().content_rect().width() < 1060.0 { SLIM } else { SIDE }).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(CHROME)).show(ui, |ui| self.side_menu(ui, &e));
        egui::CentralPanel::default().frame(Frame::new().fill(CANVAS)).show(ui, |ui| {
            if let Page::Play(name) = self.page.clone() {
                self.play_page(ui, &mut e, &name);
                return;
            }
            self.stage.leave();
            if matches!(self.page, Page::Accounts | Page::Account(_)) {
                let full = ui.available_rect_before_wrap();
                self.paint_field(ui, full);
                let side = page_margin(full.width());
                let inner = egui::Rect::from_min_max(full.min + vec2(side, 22.0), full.max - vec2(side, 20.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    self.banner(ui, &e);
                    self.accounts_page(ui, &mut e);
                });
                return;
            }
            egui::ScrollArea::vertical().id_salt(("page", std::mem::discriminant(&self.page), self.rdp_tab, self.perf_tab)).auto_shrink(false).show(ui, |ui| {
                self.paint_field(ui, ui.available_rect_before_wrap());
                // the new page fades and rises in
                let t = ((ui.input(|i| i.time) - self.page_at) as f32 / dur(0.18).max(0.001)).clamp(0.0, 1.0);
                if t < 1.0 {
                    ui.ctx().request_repaint();
                }
                let ease = egui::emath::easing::cubic_out(t);
                ui.set_opacity(0.2 + 0.8 * ease);
                // settings don't stretch across a wide screen, they sit in its middle; the live pictures may
                let most = if matches!(self.page, Page::Overview | Page::RemoteDesktop) { 1800.0 } else { 1120.0 };
                let side = page_margin(ui.available_width());
                let over = (ui.available_width() - side * 2.0 - most).max(0.0);   // every page starts at the side menu
                let full = ui.available_rect_before_wrap();
                let inner = egui::Rect::from_min_max(egui::pos2(full.left() + side, full.top() + 22.0 + (1.0 - ease) * 10.0), egui::pos2(full.right() - over - side, full.bottom()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    self.banner(ui, &e);
                    match self.page.clone() {
                        Page::Overview => self.overview_page(ui, &mut e),
                        Page::Accounts | Page::Account(_) | Page::Play(_) => {}
                        Page::Setup => self.setup_page(ui, &mut e),
                        Page::RemoteDesktop => self.rdp_page(ui, &mut e),
                        Page::Performance => self.performance_page(ui, &mut e),
                        Page::Settings => self.settings_page(ui, &mut e),
                    }
                    ui.add_space(24.0);
                });
            });
        });
        self.password_window(ui, &mut e);
        self.keep_moving(ui.ctx(), &mut e);
        if (self.page.clone(), self.rdp_tab, self.perf_tab) != page_before {
            self.page_at = ui.input(|i| i.time);
        }
        let rdp_msg = e.rdp.lock().unwrap().msg.take();
        if let Some(msg) = rdp_msg {
            e.note = msg;
        }
        if !e.note.is_empty() {
            self.toast = Some((std::mem::take(&mut e.note), ui.ctx().input(|i| i.time)));
        }
        self.thumbs.end_frame();   // pictures not drawn this frame (another page, scrolled away) go
        self.draw_toast(ui.ctx());
        focus_ring(ui.ctx());
        if e.config != before {
            e.changed();
        }
    }
}

/// A picture that ships in the app, smooth at any size.
fn art(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let smooth = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    crate::avatars::decode(bytes).map(|i| ctx.load_texture(name, i, smooth))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl App {
    /// The side menu: the logo, the pages, every account with its RAM, and your own with the PC's numbers.
    fn side_menu(&mut self, ui: &mut Ui, e: &Engine) {
        let full = ui.max_rect();
        let slim = full.width() < SIDE;
        ui.painter().vline(full.right() - 0.5, full.y_range(), Stroke::new(1.0, LINE));
        let line = |ui: &mut Ui| {
            ui.add_space(12.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().hline(full.x_range(), r.center().y, Stroke::new(1.0, LINE));
            ui.add_space(8.0);
        };
        let inner = egui::Rect::from_min_max(full.min + vec2(12.0, 14.0), full.max - vec2(13.0, 12.0));
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(inner));
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_space(if slim { 0.0 } else { 4.0 });
            let (spot, _) = ui.allocate_exact_size(vec2(if slim { ui.available_width() } else { 30.0 }, 34.0), Sense::hover());
            logo(ui.painter(), spot.center(), 1.6);
            if !slim {
                ui.label(semi("Potato", 17.0).color(TEXT));
            }
        });
        line(ui);
        if !slim {
            side_title(ui, "Pages");
        }
        let rdp_warn = e.rdp.lock().unwrap().reverted(e.config.rdp_patched);
        let here = match &self.page {
            Page::Account(_) => Page::Accounts,
            Page::Play(_) | Page::Setup => self.back.clone(),
            p => p.clone(),
        };
        let pages = [
            (Icon::Home, "Overview", Page::Overview, false),
            (Icon::People, "Accounts", Page::Accounts, false),
            (Icon::Desktop, "RDPs", Page::RemoteDesktop, rdp_warn),
            (Icon::Gauge, "Performance", Page::Performance, false),
            (Icon::Gear, "Settings", Page::Settings, false),
        ];
        // every part of every page, or only the open page's when the window is too short for all of them
        let parts = RDP_PARTS.len() + PERF_PARTS.len();
        let all = inner.bottom() - 70.0 - ui.cursor().top() > pages.len() as f32 * 40.0 + parts as f32 * (NAV_PART + 2.0);
        for (i, (kind, name, page, alert)) in pages.into_iter().enumerate() {
            let parts: &[&str] = match page {
                Page::RemoteDesktop => &RDP_PARTS,
                Page::Performance => &PERF_PARTS,
                _ => &[],
            };
            let open = here == page;
            let clicked = nav_item(ui, kind, name, open && (slim || parts.is_empty()), alert).on_hover_text(if slim { format!("{name} (Ctrl+{})", i + 1) } else { format!("Ctrl+{}", i + 1) }).clicked();
            if clicked {
                self.page = page.clone();
            }
            if slim || !(all || open) {
                continue;
            }
            for (n, part) in parts.iter().enumerate() {
                let at = if page == Page::RemoteDesktop { &mut self.rdp_tab } else { &mut self.perf_tab };
                if clicked {
                    *at = 0;
                }
                if nav_part(ui, part, open && *at == n).clicked() {
                    *at = n;
                    self.page = page.clone();
                }
            }
        }
        if !slim && !e.profiles.is_empty() {
            line(ui);
            side_title(ui, "Windows Users");
            let fits = ((inner.bottom() - 64.0 - ui.cursor().top()) / 34.0).max(0.0) as usize;
            for p in e.profiles.iter().take(fits) {
                let mine = e.clients.iter().filter(|c| c.sid == p.sid);
                let (open, ram) = mine.fold((0, 0), |(n, r), c| (n + 1, r + c.ram));
                let value = if open > 0 { gb(ram) } else { "Closed".into() };
                let pic = self.avatars.texture(ui.ctx(), &p.name);
                if side_account(ui, pic.as_ref(), &p.name, &value, open > 0, self.page == Page::Account(p.sid.clone())).clicked() {
                    self.page = Page::Account(p.sid.clone());
                }
            }
        }
        let Some(me) = e.profiles.iter().find(|p| p.sid == e.me) else { return };
        let foot = egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - 44.0), inner.max);
        ui.painter().hline(full.x_range(), foot.top() - 10.0, Stroke::new(1.0, LINE));
        let resp = ui.interact(foot, ui.scope_id().with("me"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Your Account"));
        let pic = self.avatars.texture(ui.ctx(), &me.name);
        if resp.hovered() {
            ui.painter().rect_filled(foot, 10.0, CARD);
        }
        let mid = foot.center().y;
        paint_avatar(ui.painter(), pic.as_ref(), egui::pos2(if slim { foot.center().x } else { foot.left() + 24.0 }, mid), 30.0, e.clients.iter().any(|c| c.sid == me.sid), CHROME);
        if !slim {
            let (used, total) = e.memory;
            let cpu = self.live.lock().unwrap().last().map_or(0.0, |p| p.cpu) * 100.0;
            line_at(ui.painter(), egui::pos2(foot.left() + 50.0, mid - 8.0), &me.name, egui::FontId::proportional(14.0), TEXT, foot.width() - 60.0);
            let pc = format!("CPU {cpu:.0}%  RAM {:.0}%", used as f64 / total.max(1) as f64 * 100.0);
            line_at(ui.painter(), egui::pos2(foot.left() + 50.0, mid + 10.0), &pc, mono(11.0), FAINT, foot.width() - 54.0);
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.page = Page::Account(me.sid.clone());
        }
    }

    /// The open page's parts, over its cards, in a window too narrow for the side menu to name them.
    fn parts(&mut self, ui: &mut Ui, names: &[&str]) {
        if ui.ctx().content_rect().width() < 1060.0 {
            tabs(ui, if self.page == Page::RemoteDesktop { &mut self.rdp_tab } else { &mut self.perf_tab }, names);
        }
    }

    /// The potato powering a PC at the top right of `page`. It fades into the page, so it needs no edge.
    fn paint_field(&self, ui: &Ui, page: egui::Rect) {
        let Some(t) = &self.field else { return };
        let w = head_height(ui) * 4.6;   // what matters in it ends where the first box starts
        let at = egui::Rect::from_min_size(egui::pos2(page.right() - w, page.top()), vec2(w, w * t.size_vec2().y / t.size_vec2().x));
        ui.painter().image(t.id(), at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    }

    /// What these clients are doing, in a few words: the game, how many are open, or closed.
    fn playing(&self, e: &Engine, clients: &[&crate::system::Client]) -> String {
        match clients {
            [] => "Closed".into(),
            [c] => e.games.get(&c.pid).and_then(|g| self.avatars.username(&crate::avatars::game_key(*g))).unwrap_or_else(|| "Playing".into()),
            many => format!("{} Roblox Open", many.len()),
        }
    }

    /// Results float up at the bottom and fade away (staging, exaggerated feedback).
    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = &self.toast else { return };
        let age = (ctx.input(|i| i.time) - at) as f32;
        let (show, life) = (4.0, dur(0.22).max(0.001));
        if age > show + life {
            self.toast = None;
            return;
        }
        let come = egui::emath::easing::back_out((age / life).min(1.0));
        let go = 1.0 - ((age - show) / life).clamp(0.0, 1.0);
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -28.0 + (1.0 - come) * 18.0))
            .interactable(false).show(ctx, |ui| {
                ui.set_opacity(come.min(1.0) * go);
                Frame::new().fill(TEXT).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(18, 4))
                    .shadow(egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(140) }).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(semi(text, 13.5).color(CANVAS)).extend());   // one line, never squeezed by the window edge
                        });
                    });
            });
        ctx.request_repaint();
    }

    /// Run an action on its own thread, so the window answers at once (Doherty threshold).
    fn run_action(&self, name: &'static str, ctx: &egui::Context, work: impl FnOnce(&mut Engine) + Send + 'static) {
        let mut busy = self.busy.lock().unwrap();
        if busy.is_some() {
            return;
        }
        *busy = Some(name);
        let (engine, flag, ctx) = (self.engine.clone(), self.busy.clone(), ctx.clone());
        std::thread::spawn(move || {
            if name == "power" {
                crate::setup::point_first();
            }
            work(&mut engine.lock().unwrap());
            *flag.lock().unwrap() = None;
            ctx.request_repaint();
        });
    }

    /// A message across the top of the page, with what to do about it.
    fn notice(ui: &mut Ui, warn: bool, title: &str, note: &str, buttons: impl FnOnce(&mut Ui)) {
        Frame::new().fill(if warn { Color32::from_rgb(58, 26, 25) } else { CARD_HI })
            .corner_radius(CornerRadius::same(ROUND)).inner_margin(Margin::symmetric(22, 14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    icon(ui.painter(), if warn { Icon::Warning } else { Icon::Update }, r.center(), 20.0, if warn { BAD } else { TEXT });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 240.0).max(200.0));
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(semi(title, 14.0).color(TEXT));
                        ui.label(small(note));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons);
                });
            });
        ui.add_space(18.0);
    }

    fn banner(&mut self, ui: &mut Ui, e: &Engine) {
        self.rdp_banner(ui, e);
        let state = e.update.lock().unwrap().clone();
        let (title, note) = match &state {
            UpdateState::None => return,
            UpdateState::Available(_) if self.update_dismissed => return,
            UpdateState::Available(r) => (format!("Potato {} Is Out", r.tag), "Takes a few seconds and restarts by itself.".to_string()),
            UpdateState::Installing(tag) => (format!("Installing Potato {tag}"), "Downloading and checking it.".to_string()),
            UpdateState::Failed(m) => ("The Update Didn't Install".to_string(), m.clone()),
        };
        Self::notice(ui, false, &title, &note, |ui| match state {
            UpdateState::Available(r) => {
                if primary(ui, "Update Now").clicked() {
                    engine::install_update(r, e.update.clone());
                }
                if link(ui, "Later").clicked() {
                    self.update_dismissed = true;
                }
            }
            UpdateState::Installing(_) => { ui.spinner(); }
            UpdateState::Failed(_) => {
                if action(ui, "Close", false).clicked() {
                    *e.update.lock().unwrap() = UpdateState::None;
                }
            }
            UpdateState::None => {}
        });
    }

}

/// Who the details are about: avatar, name and what's under it, with the switch or button on the right.
fn account_head(ui: &mut Ui, pic: Option<&egui::TextureHandle>, name: &str, who: &str, live: bool, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        avatar(ui, pic, 52.0, live, CARD);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(3.0);
            ui.label(semi(name, 20.0).color(TEXT));
            ui.label(RichText::new(who).size(13.0).color(FAINT));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(12.0);
}

/// The space left and right of a page: less when the window is small.
fn page_margin(width: f32) -> f32 {
    if width < 760.0 { 20.0 } else { 34.0 }
}

/// A line across the details, with room around it.
fn split(ui: &mut Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.expand2(vec2(22.0, 0.0)).x_range(), r.center().y, Stroke::new(1.0, LINE));
    ui.add_space(10.0);
}

/// Over the settings that hold Roblox back so the PC can run more, always last, so nobody turns one on by accident.
fn limits_title(ui: &mut Ui) {
    ui.label(semi("Limit This Roblox", 15.0).color(TEXT));
    ui.label(small("These slow this Roblox down to leave more for the rest of your PC"));
}

/// The CPU settings of a Windows account or of one Roblox account.
fn cpu_rows(ui: &mut Ui, a: &mut crate::config::Account) {
    row(ui, Icon::Trend, "Priority", "Lower and Low make Roblox wait for the rest of your PC.\nWith Max CPU: Priority only matters when the CPU is full, Max CPU always holds", |ui, id| {
        segmented(ui, id, &mut a.priority, &Priority::ALL.map(|p| (p, p.label())));
    });
    row(ui, Icon::Chip, "Max CPU", "Frees CPU: The most of your PC's CPU Roblox can use. Empty for no limit.\nWith FPS Cap: lower the FPS cap first. It saves CPU without making Roblox stutter", |ui, id| number_box(ui, id, &mut a.cpu_limit, 100, "%", "None"));
    switch_row(ui, Icon::Leaf, "Efficiency Mode", "Frees CPU: Windows 11 runs Roblox slower to save CPU. Best for alts", &mut a.efficiency);
    if crate::system::windows_11() {
        switch_row(ui, Icon::Gauge, "Fewer Wake-Ups", "Frees CPU: Stops Roblox waking your CPU hundreds of times a second. Can make its FPS uneven, so try it on one macro alt first", &mut a.fewer_wakeups);
    }
}

/// What a page says when it has nothing to list.
fn empty(ui: &mut Ui, kind: Icon, title: &str, note: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(20.0);
        lead_icon(ui, kind, 24.0);
        ui.add_space(4.0);
        ui.label(semi(title, 14.5).color(TEXT));
        ui.label(small(note));
        ui.add_space(20.0);
    });
}

