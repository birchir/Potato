//! The window: a rail of round buttons on the left (the pages, and your own account) and the page. The look lives in
//! widgets.rs; all the work happens in engine.rs. Closing the window hides it to the tray.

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
}

/// The smallest each live picture on the Overview may be at each size, in points: as many fit across as can,
/// then they stretch to fill the row.
const SMALL: u32 = 190;
const MEDIUM: u32 = 290;
const LARGE: u32 = 480;

/// the rail's width, with the space around it
/// the top bar with the pages
const BAR: f32 = 62.0;

pub struct App {
    engine: Arc<Mutex<Engine>>,
    page: Page,
    /// Restart Roblox was clicked once and asks for a second click until then
    confirm_restart: Option<Instant>,
    /// the alt Remove was clicked on once, and when
    confirm_remove: Option<(String, Instant)>,
    update_dismissed: bool,
    /// alts the user clicked Open on while RDP Plus is missing, with their sizes: the banner asks to download it first
    ask_plus: Option<Vec<(String, (u32, u32))>>,
    /// said Not Now: open alts the old way for the rest of this run, without asking again
    plus_declined: bool,
    /// what's typed in each account's FPS box
    fps_text: HashMap<String, String>,
    /// what's typed in the boxes whose value only counts once it's complete (a time, a link)
    shutdown_text: Option<String>,
    webhook_text: Option<String>,
    /// the Remote Desktop page's new alt boxes
    new_name: String,
    new_pass: String,
    /// the action running in the background, if any (so the window never waits on it)
    busy: Arc<Mutex<Option<&'static str>>>,
    /// the last result shown as a toast, and when it appeared (the window's own clock, so animation stays in step)
    toast: Option<(String, f64)>,
    /// Windows' power and update settings as last read (None until the first read is back)
    power: Arc<Mutex<Option<crate::power::State>>>,
    /// the live pictures' size on the Overview (SMALL, MEDIUM or LARGE), once picked
    tile_w: Option<u32>,
    avatars: crate::avatars::Avatars,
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
        let app = App {
            #[cfg(windows)]
            _tray: hwnd.and_then(|h| crate::tray::create(h, cc.egui_ctx.clone(), engine.clone())),
            engine,
            page: Page::Overview,
            confirm_restart: None,
            confirm_remove: None,
            update_dismissed: false,
            ask_plus: None,
            plus_declined: false,
            fps_text: HashMap::new(),
            shutdown_text: None,
            webhook_text: None,
            new_name: String::new(),
            new_pass: String::new(),
            busy: Arc::default(),
            toast: None,
            power: Arc::default(),
            tile_w: None,
            avatars: Default::default(),
            rdp_tab: 0,
            perf_tab: 0,
            adding: false,
            page_at: 0.0,
            live: crate::live::start(),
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
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if let Some(h) = self.hwnd && ui.ctx().input(|i| i.viewport().close_requested()) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            crate::tray::hide(h);   // keeps working in the tray; Quit Potato is in the tray menu
        }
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
        let page_before = self.page.clone();
        ui.input(|i| {   // Ctrl+1 to Ctrl+5: the pages, in the top bar's order
            use egui::Key::*;
            let pages = [(Num1, Page::Overview), (Num2, Page::Accounts), (Num3, Page::RemoteDesktop), (Num4, Page::Performance), (Num5, Page::Settings)];
            if let Some((_, page)) = pages.into_iter().find(|(k, _)| i.modifiers.command && i.key_pressed(*k)) {
                self.page = page;
            }
        });
        ui.painter().rect_filled(ui.ctx().content_rect(), 0.0, CANVAS);   // shows between the panels
        egui::Panel::top("bar").exact_size(BAR).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(CHROME)).show(ui, |ui| self.top_bar(ui, &e));
        egui::Panel::bottom("status").exact_size(58.0).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(CANVAS)).show(ui, |ui| status_bar(ui, &e));
        egui::CentralPanel::default().frame(Frame::new().fill(CANVAS)).show(ui, |ui| {
            if matches!(self.page, Page::Accounts | Page::Account(_)) {
                let full = ui.available_rect_before_wrap();
                let inner = egui::Rect::from_min_max(full.min + vec2(8.0, 22.0), full.max - vec2(12.0, 12.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    self.banner(ui, &e);
                    self.accounts_page(ui, &mut e);
                });
                return;
            }
            egui::ScrollArea::vertical().id_salt(("page", std::mem::discriminant(&self.page))).auto_shrink(false).show(ui, |ui| {
                // the new page fades and rises in
                let t = ((ui.input(|i| i.time) - self.page_at) as f32 / dur(0.18).max(0.001)).clamp(0.0, 1.0);
                if t < 1.0 {
                    ui.ctx().request_repaint();
                }
                let ease = egui::emath::easing::cubic_out(t);
                ui.set_opacity(0.2 + 0.8 * ease);
                // settings don't stretch across a wide screen, they sit in its middle; the live pictures may
                let most = if matches!(self.page, Page::Overview | Page::RemoteDesktop) { 1800.0 } else { 1120.0 };
                let over = (ui.available_width() - most).max(0.0);   // every page starts at the rail
                let full = ui.available_rect_before_wrap();
                let inner = egui::Rect::from_min_max(egui::pos2(full.left() + 8.0, full.top() + 22.0 + (1.0 - ease) * 10.0), egui::pos2(full.right() - over - 22.0, full.bottom()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    self.banner(ui, &e);
                    match self.page.clone() {
                        Page::Overview => self.overview_page(ui, &mut e),
                        Page::Accounts | Page::Account(_) => {}
                        Page::RemoteDesktop => self.rdp_page(ui, &mut e),
                        Page::Performance => self.performance_page(ui, &mut e),
                        Page::Settings => self.settings_page(ui, &mut e),
                    }
                    ui.add_space(24.0);
                });
            });
        });
        if self.page != page_before {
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

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl App {
    /// The top bar: the logo, the pages as tabs, and on the right what's running and your own account.
    fn top_bar(&mut self, ui: &mut Ui, e: &Engine) {
        let full = ui.max_rect();
        ui.painter().hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0, LINE));
        let inner = egui::Rect::from_min_max(full.min + vec2(18.0, 0.0), full.max - vec2(18.0, 1.0));
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
        ui.spacing_mut().item_spacing.x = 4.0;
        let (spot, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
        logo(ui.painter(), spot.center(), 1.5);
        ui.add_space(4.0);
        ui.label(semi("Potato", 18.0).color(TEXT));
        ui.add_space(12.0);
        let (bar, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
        ui.painter().vline(bar.center().x, bar.y_range(), Stroke::new(1.0, EDGE));
        ui.add_space(10.0);
        let rdp_warn = e.rdp.lock().unwrap().reverted(e.config.rdp_patched);
        let here = if matches!(self.page, Page::Account(_)) { Page::Accounts } else { self.page.clone() };
        let pages = [
            (Icon::Home, "Overview", Page::Overview, false),
            (Icon::People, "Accounts", Page::Accounts, false),
            (Icon::Desktop, "RDPs", Page::RemoteDesktop, rdp_warn),
            (Icon::Gauge, "Performance", Page::Performance, false),
            (Icon::Gear, "Settings", Page::Settings, false),
        ];
        for (kind, name, page, alert) in pages {
            if tab_item(ui, kind, name, here == page, alert).clicked() {
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if let Some(me) = e.profiles.iter().find(|p| p.sid == e.me) {
                let pic = self.avatars.texture(ui.ctx(), &me.name);
                let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Your Account"));
                paint_avatar(ui.painter(), pic.as_ref(), &me.name, r.center(), 30.0, false, CANVAS);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&me.name).clicked() {
                    self.page = Page::Account(me.sid.clone());
                }
                let (bar, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
                ui.painter().vline(bar.center().x, bar.y_range(), Stroke::new(1.0, EDGE));
            }
            let n = e.clients.len();
            ui.label(RichText::new(if n == 0 { "Nothing Open".into() } else { format!("{n} Running") }).size(13.0).color(if n == 0 { FAINT } else { DIM }));
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, if n == 0 { OFF } else { LIVE });
        });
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
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -76.0 + (1.0 - come) * 18.0))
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
        self.plus_banner(ui, e);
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

    /// Open alts: through RDP Plus, or when it's missing, ask to download it first (the banner below) instead of
    /// quietly opening Windows' plain Remote Desktop.
    fn open_alts(&mut self, e: &mut Engine, names: Vec<String>) {
        let want: Vec<_> = names.into_iter().map(|n| { let s = e.config.rdp_size(&n); (n, s) }).collect();
        if want.is_empty() {
            return;
        }
        if !e.rdp.lock().unwrap().plus && !self.plus_declined {
            self.ask_plus = Some(want);
            return;
        }
        for (name, size) in want {
            if let Err(m) = crate::rdp::open(&name, size) {
                e.note = m;
            }
        }
    }

    /// The ask from `open_alts`: download RDP Plus (then open the alts with it), or open them the old way.
    fn plus_banner(&mut self, ui: &mut Ui, e: &Engine) {
        let Some(want) = self.ask_plus.clone() else { return };
        let (busy, plus) = { let r = e.rdp.lock().unwrap(); (r.busy == Some("plus"), r.plus) };
        if plus && !busy {
            self.ask_plus = None;   // downloaded (and the alts opened): a failed download keeps the ask up to try again
            return;
        }
        let mut answered = false;
        Self::notice(ui, false, "Download RDP Plus?",
            "Potato opens alts with Remote Desktop Plus: signed in by itself, each window named after its alt. It's free and small (260 KB).", |ui| {
            if button(ui, None, if busy { "Downloading" } else { "Download RDP Plus" }, busy, true).clicked() {
                let open = want.clone();
                engine::refresh_rdp(e.rdp.clone(), Some("plus"), move || {
                    crate::rdp::download_rdp_plus()?;
                    open.iter().try_for_each(|(n, s)| crate::rdp::open(n, *s))
                });
            }
            if !busy && link(ui, "Not Now").clicked() {
                self.plus_declined = true;
                for (n, s) in &want {
                    let _ = crate::rdp::open(n, *s);
                }
                answered = true;
            }
        });
        if answered {
            self.ask_plus = None;
        }
    }

    /// Windows undid Multiple RDPs (an update put its own file back): say so on
    /// every page, with the fix.
    fn rdp_banner(&mut self, ui: &mut Ui, e: &Engine) {
        let r = e.rdp.lock().unwrap().clone();
        if !r.reverted(e.config.rdp_patched) {
            return;
        }
        let fits = r.patch == Patch::Unpatched;
        let note = if fits {
            "Only one RDP can be signed in until you turn it back on. Stop Windows Updates so it doesn't happen again."
        } else {
            "Potato can't turn it back on for this Windows version yet, so only one RDP can be signed in."
        };
        let page = self.page.clone();
        let mut go = false;
        Self::notice(ui, true, "A Windows Update Turned Off Multiple RDPs", note, |ui| {
            if fits {
                if button(ui, None, if r.busy == Some("patch") { "Turning On" } else { "Turn It Back On" }, r.busy == Some("patch"), true).clicked() {
                    engine::refresh_rdp(e.rdp.clone(), Some("patch"), crate::rdp::patch);
                }
            } else if page != Page::RemoteDesktop && action(ui, "Go To RDPs", false).clicked() {
                go = true;
            }
        });
        if go {
            self.page = Page::RemoteDesktop;
        }
    }
}

/// Who the details are about: avatar, name and what's under it, with the switch or button on the right.
fn account_head(ui: &mut Ui, pic: Option<&egui::TextureHandle>, name: &str, who: &str, live: bool, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        avatar(ui, pic, name, 52.0, live, CARD);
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

/// The bar along the bottom, like Doze's: what Potato is doing now on the left, the page keys on the right.
fn status_bar(ui: &mut Ui, e: &Engine) {
    let full = ui.max_rect();
    ui.painter().hline(full.x_range(), full.top(), Stroke::new(1.0, EDGE));
    let bar = egui::Rect::from_min_max(full.min + vec2(14.0, 9.0), full.max - vec2(14.0, 9.0));
    ui.painter().rect_filled(bar, 9.0, CARD);
    ui.painter().rect_stroke(bar, 9.0, Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(14.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let n = e.clients.len();
        let ram: u64 = e.clients.iter().map(|c| c.ram).sum();
        ui.label(semi(&if n == 0 { "No Roblox Open".to_string() } else { format!("{} Open", plural(n, "Roblox", "Roblox")) }, 13.0).color(TEXT));
        ui.label(RichText::new(if n == 0 { "Waiting for Roblox to start".to_string() } else { format!("{} RAM, {} freed so far", gb(ram), gb(e.freed)) }).size(13.0).color(FAINT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(RichText::new("Switch Pages").size(12.5).color(FAINT));
            kbd(ui, "1-5");
            kbd(ui, "Ctrl");
        });
    });
}

/// A line across the details, with room around it.
fn split(ui: &mut Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.expand2(vec2(22.0, 0.0)).x_range(), r.center().y, Stroke::new(1.0, LINE));
    ui.add_space(10.0);
}

/// A page with its sections down the left and the chosen one's settings beside them.
/// Like Doze: the side menu sits under the page's name, a line between it and the settings.
fn split_page(ui: &mut Ui, section: &mut usize, names: &[(Icon, &str)], body: impl FnOnce(&mut Ui, usize)) {
    let avail = ui.available_width();
    let side = (avail * 0.2).clamp(150.0, 200.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let col = ui.vertical(|ui| {
            ui.set_width(side);
            sections(ui, section, names);
        });
        let r = col.response.rect;
        ui.painter().vline(r.right() + GAP / 2.0, r.top()..=ui.clip_rect().bottom(), Stroke::new(1.0, EDGE));
        ui.vertical(|ui| {
            ui.set_width(avail - side - GAP);
            body(ui, *section);
        });
    });
}

/// The CPU settings of a Windows account or of one Roblox account.
fn cpu_rows(ui: &mut Ui, a: &mut crate::config::Account) {
    row(ui, Icon::Trend, "Priority", "Low keeps the rest of your PC smooth", |ui, id| {
        segmented(ui, id, &mut a.priority, &Priority::ALL.map(|p| (p, p.label())));
    });
    row(ui, Icon::Chip, "Max CPU", "Of the whole PC. Empty for no limit", |ui, id| number_box(ui, id, &mut a.cpu_limit, 100, "%", "None"));
    switch_row(ui, Icon::Leaf, "Efficiency Mode", "Windows 11 runs Roblox slower to save CPU. Can lower FPS, so it's best for alts", &mut a.efficiency);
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

/// Every Roblox's CPU use together, in percent of the whole PC.
fn roblox_cpu(e: &Engine) -> f32 {
    (e.cpu_pct.values().sum::<f32>().clamp(0.0, 100.0) + 0.0).round()
}

/// A row on the Accounts page: a Windows account (`account`), or a Roblox account playing under one (`id`, or no id
/// until it joins a game).
struct AccountRow {
    sid: String,
    windows: String,
    account: bool,
    id: Option<u64>,
    pids: Vec<u32>,
}

/// Each Windows account, then its Roblox accounts when it plays more than one at once or one has its own settings.
fn account_rows(e: &Engine) -> Vec<AccountRow> {
    let mut rows = Vec::new();
    // session 0 is Windows' services session: a Roblox there is a leftover that never closed, not a player
    let playing: Vec<&crate::system::Client> = e.clients.iter().filter(|c| c.session != 0).collect();
    let known: Vec<&str> = e.profiles.iter().map(|p| p.sid.as_str()).collect();
    let strangers = playing.iter().filter(|c| !known.contains(&c.sid.as_str())).map(|c| (c.sid.clone(), c.user.clone(), false));
    let owners = e.profiles.iter().map(|p| (p.sid.clone(), p.name.clone(), true)).chain(strangers);
    for (sid, windows, account) in owners {
        if rows.iter().any(|r: &AccountRow| r.sid == sid) {
            continue;
        }
        let mine: Vec<&crate::system::Client> = playing.iter().copied().filter(|c| c.sid == sid).collect();
        rows.push(AccountRow { sid: sid.clone(), windows: windows.clone(), account, id: None, pids: mine.iter().map(|c| c.pid).collect() });
        let mut kids: Vec<AccountRow> = Vec::new();
        for c in &mine {
            let id = e.roblox_ids.get(&c.pid).copied();
            match kids.iter_mut().find(|k| id.is_some() && k.id == id) {
                Some(k) => k.pids.push(c.pid),
                None => kids.push(AccountRow { sid: sid.clone(), windows: windows.clone(), account: false, id, pids: vec![c.pid] }),
            }
        }
        let own = kids.iter().any(|k| k.id.is_some_and(|id| e.config.accounts.contains_key(&crate::config::roblox_key(id))));
        if kids.len() > 1 || own {
            kids.sort_by_key(|k| k.id.is_none());
            rows.append(&mut kids);
        }
    }
    rows
}

/// One live tile: who it is, the window to picture (None: a Remote Desktop that isn't open), and its Roblox.
struct Tile {
    name: String,
    win: Option<crate::preview::Win>,
    /// the Windows user whose Roblox it is (for its RAM, CPU and Free RAM)
    user: Option<String>,
    /// one Roblox window on this desktop: its own RAM, CPU and Free RAM (several can share a Windows user)
    pid: Option<u32>,
}

impl App {
    /// A dashboard: the actions by the title, one box of numbers, every window live, the PC's graph, and who's playing.
    fn overview_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        page_head(ui, "Overview", "", |ui| {
            let busy = *self.busy.lock().unwrap();
            if button(ui, Some(Icon::Broom), "Free Roblox RAM", busy == Some("trim"), true).on_hover_text("Frees the RAM every Roblox isn't using right now").clicked() {
                self.run_action("trim", ui.ctx(), |e| e.trim_all(true));
            }
            if button(ui, Some(Icon::Ram), "Free PC RAM", busy == Some("clean"), false).on_hover_text("Clears files Windows keeps in RAM just in case").clicked() {
                self.run_action("clean", ui.ctx(), |e| e.clean(true));
            }
            let armed = self.confirm_restart.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
            if button(ui, Some(Icon::Restart), if armed { "Click Again To Restart" } else { "Restart Roblox" }, busy == Some("restart"), false)
                .on_hover_text("Closes every Roblox and opens each one again in the same server").clicked() {
                if armed {
                    self.confirm_restart = None;
                    self.run_action("restart", ui.ctx(), |e| e.restart_clients());
                } else {
                    self.confirm_restart = Some(Instant::now());
                }
            }
            if armed {
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            }
        });
        self.numbers(ui, e);
        let avail = ui.available_width();
        if avail < 840.0 {
            self.live_card(ui, e);
            self.playing_card(ui, e);
            self.graph_card(ui, e);
            return;
        }
        let side = (avail * 0.36).clamp(340.0, 460.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.vertical(|ui| {
                ui.set_width(avail - side - GAP);
                self.live_card(ui, e);
                self.graph_card(ui, e);
            });
            ui.vertical(|ui| {
                ui.set_width(side);
                self.playing_card(ui, e);
            });
        });
    }

    /// The one box of numbers under the title: what's open, then Roblox's RAM and CPU, the PC's RAM and what Potato freed.
    fn numbers(&self, ui: &mut Ui, e: &Engine) {
        let ram: u64 = e.clients.iter().map(|c| c.ram).sum();
        let (used, total) = e.memory;
        // counts to the new value instead of jumping (follow through)
        let shown = ui.ctx().animate_value_with_time(egui::Id::unique("ram-used"), used as f32, dur(0.6)) as u64;
        let mut users: Vec<&str> = e.clients.iter().map(|c| c.sid.as_str()).collect();
        users.sort();
        users.dedup();
        let title = if e.clients.is_empty() { "No Roblox Open".to_string() } else { format!("{} Open", plural(e.clients.len(), "Roblox", "Roblox")) };
        let note = if e.clients.is_empty() { "Potato starts working when one opens".to_string() } else { format!("On {}", plural(users.len(), "account", "accounts")) };
        stats(ui, &title, &note, &[
            Stat { name: "Roblox RAM", value: gb(ram) },
            Stat { name: "Roblox CPU", value: format!("{:.0}%", roblox_cpu(e)) },
            Stat { name: "PC RAM In Use", value: format!("{} / {}", gb(shown), gb(total)) },
            Stat { name: "Freed By Potato", value: gb(e.freed) },
        ]);
    }

    /// Every window live, and a button for each closed alt.
    fn live_card(&mut self, ui: &mut Ui, e: &mut Engine) {
        let accounts = e.rdp.lock().unwrap().accounts.clone();
        // a tile per Remote Desktop alt (open or not), each other Remote Desktop window, then each Roblox window here
        let mut tiles: Vec<Tile> = accounts.iter().map(|n| Tile {
            name: n.clone(),
            win: self.wins.iter().find(|w| w.kind == Kind::Rdp(n.clone())).cloned(),
            user: Some(n.clone()), pid: None,
        }).collect();
        for w in &self.wins {
            if let Kind::Rdp(label) = &w.kind && !accounts.contains(label) {
                tiles.push(Tile { name: label.clone(), win: Some(w.clone()), user: Some(label.clone()), pid: None });
            }
        }
        for w in self.wins.iter().filter(|w| w.kind == Kind::Roblox) {
            let c = e.clients.iter().find(|c| c.pid == w.pid);
            let name = c.map_or("Roblox".into(), |c| self.client_name(e, c).0);
            tiles.push(Tile { name, win: Some(w.clone()), user: c.map(|c| c.user.clone()), pid: Some(w.pid) });
        }
        // a closed alt is a button, not an empty box
        let (tiles, closed): (Vec<Tile>, Vec<Tile>) = tiles.into_iter().partition(|t| t.win.is_some());
        let mut act: Option<(&'static str, String)> = None;
        let mut open = None;
        // pictures fill the row; each size has fewer across than the one below it, so all three always differ
        let (gap, avail) = (12.0, ui.available_width() - 44.0);
        let fit = |min: u32| (((avail + gap) / (min as f32 + gap)) as usize).max(1);
        let small = fit(SMALL).max(3);
        let mut medium = fit(MEDIUM).min(small - 1).max(1);
        let large = fit(LARGE).min(medium - 1).max(1);
        if tiles.len() < medium {
            medium = tiles.len().max(large + 1).min(medium);   // a few windows share the whole width
        }
        // until one is picked: the biggest that keeps every window in one row
        let mut size = self.tile_w.unwrap_or(if tiles.len() > medium { SMALL } else { MEDIUM });
        let cols = match size { SMALL => small, MEDIUM => medium, _ => large };
        let mut picked = false;
        let note = if tiles.is_empty() { "Nothing open right now".into() } else { format!("{} open", tiles.len()) };
        card_with(ui, "Live Windows", &note, |ui| {
            let id = ui.scope_id().with("tile-size");
            picked = segmented(ui, id, &mut size, &[(SMALL, "Small"), (MEDIUM, "Medium"), (LARGE, "Large")]);
        }, |ui| {
            if tiles.is_empty() && closed.is_empty() {
                empty(ui, Icon::Desktop, "Nothing Open Yet", "Open Roblox, or add an alt on the RDPs page, and it shows up here live");
            }
            let w = ((avail - gap * (cols - 1) as f32) / cols as f32).floor();
            for (i, row) in tiles.chunks(cols).enumerate() {
                if i > 0 {
                    ui.add_space(gap - 4.0);   // the rows' own spacing makes up the rest
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for t in row {
                        if let Some(a) = self.tile(ui, e, t, w) {
                            act = Some(a);
                        }
                    }
                });
            }
            if !closed.is_empty() {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for t in &closed {
                        if button(ui, Some(Icon::Plus), &format!("Open {}", t.name), false, false).clicked() {
                            open = Some(t.name.clone());
                        }
                    }
                });
            }
        });
        if picked {
            self.tile_w = Some(size);
        }
        match act {
            Some(("trim", user)) => self.run_action("trim", ui.ctx(), move |e| e.trim_user(&user)),
            Some(("trim-pid", who)) => if let Some((pid, name)) = who.split_once(' ') && let Ok(pid) = pid.parse() {
                let name = name.to_string();
                self.run_action("trim", ui.ctx(), move |e| e.trim_pid(pid, &name));
            },
            _ => {}
        }
        if let Some(n) = open {
            self.open_alts(e, vec![n]);
        }
    }

    /// The whole PC's CPU and RAM over the last minute, a graph each.
    fn graph_card(&self, ui: &mut Ui, e: &Engine) {
        let (used, total) = e.memory;
        let points = self.live.lock().unwrap().clone();
        let now = Instant::now();
        let of = |f: fn(&crate::live::Point) -> f32| -> Vec<(f32, f32)> { points.iter().map(|p| ((now - p.at).as_secs_f32(), f(p))).collect() };
        let (cpu, ram) = (of(|p| p.cpu), of(|p| p.ram));
        let last = cpu.last().map_or(0.0, |p| p.1) * 100.0;
        let roblox: u64 = e.clients.iter().map(|c| c.ram).sum();
        let body = |ui: &mut Ui, at: usize| if at == 0 {
            graph(ui, "CPU", &format!("{last:.0}%"), &format!("Roblox {:.0}%", roblox_cpu(e)), &cpu, crate::live::SPAN.as_secs_f32(), LIVE);
        } else {
            graph(ui, "RAM", &format!("{} / {}", gb(used), gb(total)), &format!("Roblox {}", gb(roblox)), &ram, crate::live::SPAN.as_secs_f32(), TEXT);
        };
        let w = ui.available_width();
        if w < 620.0 {
            card(ui, "", "", |ui| body(ui, 0));
            card(ui, "", "", |ui| body(ui, 1));
            return;
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for at in 0..2 {
                ui.vertical(|ui| {
                    ui.set_width((w - GAP) / 2.0);
                    card(ui, "", "", |ui| body(ui, at));
                });
            }
        });
    }

    /// Everyone playing, the heaviest first: avatar, name, game and RAM, and a thin gold bar of their CPU. A click opens its settings.
    fn playing_card(&mut self, ui: &mut Ui, e: &Engine) {
        let mut clients: Vec<&crate::system::Client> = e.clients.iter().collect();
        clients.sort_by_key(|c| std::cmp::Reverse(c.ram));
        let note = if clients.is_empty() { String::new() } else { format!("{} playing", clients.len()) };
        card(ui, "Playing Now", &note, |ui| {
            if clients.is_empty() {
                empty(ui, Icon::People, "Nobody Is Playing", "Each Roblox shows its game, RAM and CPU here");
            }
            for (i, c) in clients.into_iter().enumerate() {
                let (name, key) = self.client_name(e, c);
                let doing = self.playing(e, &[c]);
                let pic = self.avatars.texture(ui.ctx(), &key);
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} Settings")));
                let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
                let p = ui.painter();
                if i > 0 {
                    p.hline((rect.left() - 18.0)..=(rect.right() + 18.0), rect.top() - 2.0, Stroke::new(1.0, LINE));
                }
                p.rect_filled(rect.expand2(vec2(8.0, -1.0)), 8.0, CARD_HI.gamma_multiply(hover));
                paint_avatar(p, pic.as_ref(), &name, egui::pos2(rect.left() + 15.0, rect.center().y), 30.0, true, CARD);
                let bar_w = (rect.width() * 0.3).clamp(84.0, 140.0);
                let words = rect.width() - 40.0 - bar_w - 16.0;
                let game = if doing == "Playing" { "Open".to_string() } else { doing };
                let on = if name == c.user { String::new() } else { format!(" · {}", c.user) };
                line_at(p, egui::pos2(rect.left() + 40.0, rect.center().y - 9.0), &name, semi_font(13.5), TEXT, words);
                line_at(p, egui::pos2(rect.left() + 40.0, rect.center().y + 10.0), &format!("{game}{on}"), egui::FontId::proportional(12.0), FAINT, words);
                let cpu = e.cpu_pct.get(&c.pid).copied().unwrap_or(0.0).max(0.0);
                let bar = egui::Rect::from_min_size(egui::pos2(rect.right() - bar_w, rect.center().y + 7.0), vec2(bar_w, 3.0));
                p.text(egui::pos2(bar.left(), rect.center().y - 6.0), egui::Align2::LEFT_CENTER, gb(c.ram), egui::FontId::proportional(12.0), DIM);
                p.text(egui::pos2(bar.right(), rect.center().y - 6.0), egui::Align2::RIGHT_CENTER, format!("{cpu:.0}% CPU"), semi_font(12.0), TEXT);
                p.rect_filled(bar, 1.5, LINE);
                p.rect_filled(egui::Rect::from_min_size(bar.min, vec2(bar_w * (cpu / 100.0).clamp(0.02, 1.0), 3.0)), 1.5, LIVE);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.page = Page::Account(e.roblox_ids.get(&c.pid).map_or_else(|| c.sid.clone(), |id| crate::config::roblox_key(*id)));
                }
            }
        });
    }

    /// A client's name and avatar key: its Roblox account once known (several can share a Windows user),
    /// otherwise its Windows user.
    fn client_name(&self, e: &Engine, c: &crate::system::Client) -> (String, String) {
        e.roblox_ids.get(&c.pid)
            .and_then(|id| self.avatars.username(&crate::avatars::user_key(*id)).map(|u| (u, crate::avatars::user_key(*id))))
            .unwrap_or_else(|| (c.user.clone(), c.user.clone()))
    }

    /// One live tile. Returns what was clicked: ("trim", user) or ("trim-pid", "pid name").
    fn tile(&mut self, ui: &mut Ui, e: &Engine, t: &Tile, w: f32) -> Option<(&'static str, String)> {
        let mut act = None;
        let pids: Vec<u32> = match (t.pid, &t.user) {
            (Some(pid), _) => e.clients.iter().filter(|c| c.pid == pid).map(|c| c.pid).collect(),
            (None, Some(u)) => e.clients.iter().filter(|c| c.user.eq_ignore_ascii_case(u)).map(|c| c.pid).collect(),
            _ => Vec::new(),
        };
        let ram: u64 = e.clients.iter().filter(|c| pids.contains(&c.pid)).map(|c| c.ram).sum();
        let cpu: f32 = pids.iter().filter_map(|p| e.cpu_pct.get(p)).sum::<f32>().max(0.0) + 0.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, ((w - 16.0) * 9.0 / 16.0).floor() + 52.0), Sense::hover());
        let pic = egui::Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(w - 16.0, rect.height() - 52.0));
        let bar = egui::Rect::from_min_max(egui::pos2(rect.left(), pic.bottom()), rect.max);
        let resp = ui.interact(pic, ui.scope_id().with(("tile", &t.name, t.pid)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("Picture Of {}", t.name)));
        ui.painter().rect_filled(rect, 18.0, WELL);
        ui.painter().rect_filled(pic, 4.0, Color32::BLACK);
        let word = match &t.win {
            Some(win) if !win.minimized => {
                let ppp = ui.ctx().pixels_per_point();
                let px = |r: egui::Rect| [(r.left() * ppp) as i32, (r.top() * ppp) as i32, (r.right() * ppp) as i32, (r.bottom() * ppp) as i32];
                if !self.thumbs.show(win.hwnd, px(pic), px(ui.clip_rect())) {
                    crate::preview::stand_in(ui, &t.name, pic);
                }
                None
            }
            _ => Some("Minimized"),
        };
        if let Some(word) = word {
            ui.painter().text(pic.center(), egui::Align2::CENTER_CENTER, word, egui::FontId::proportional(13.0), FAINT);
        }
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
        ui.painter().rect_stroke(rect, 18.0, Stroke::new(1.5, TEXT.gamma_multiply(hover)), egui::StrokeKind::Inside);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && let Some(win) = &t.win {
            crate::preview::focus(win.hwnd);
        }
        {
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(16.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            ui.spacing_mut().item_spacing.x = 12.0;
            if let Some(u) = &t.user && !pids.is_empty() {
                if w > 180.0 && link(ui, "Free RAM").on_hover_text("Frees the RAM this Roblox isn't using right now").clicked() {
                    act = Some(match t.pid {
                        Some(pid) => ("trim-pid", format!("{pid} {}", t.name)),
                        None => ("trim", u.clone()),
                    });
                }
                ui.label(RichText::new(gb(ram)).size(13.0).color(TEXT));
                if w > 250.0 {
                    ui.label(RichText::new(format!("{cpu:.0}%")).size(13.0).color(DIM));
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, if pids.is_empty() { OFF } else { LIVE });
                ui.add(egui::Label::new(semi(&t.name, 13.5).color(TEXT)).truncate());
            });
        }
        act
    }

    /// Like Linear: every account in a list on the left, grouped by what it's doing, and the chosen one's settings
    /// beside it. An account's Roblox accounts come after it when there are several (Roblox Account Manager).
    fn accounts_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        let rows = account_rows(e);
        if rows.is_empty() {
            page_head(ui, "Accounts", "Every Windows account on this PC with Roblox", |_| {});
            card(ui, "", "", |ui| empty(ui, Icon::People, "No Account With Roblox Yet", "Install Roblox on a Windows account and it shows up here"));
            return;
        }
        let key = |r: &AccountRow| r.id.map_or_else(|| r.sid.clone(), crate::config::roblox_key);
        let chosen = match &self.page {
            Page::Account(sid) if rows.iter().any(|r| key(r) == *sid) => sid.clone(),
            _ => key(&rows[0]),
        };
        let full = ui.available_rect_before_wrap();
        let side = (full.width() * 0.48).clamp(400.0, 580.0);
        let list = egui::Rect::from_min_max(full.min, egui::pos2(full.right() - side - GAP, full.bottom()));
        let panel = egui::Rect::from_min_max(egui::pos2(full.right() - side, full.top()), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            page_head(ui, "Accounts", &format!("{} on this PC with Roblox", plural(e.profiles.len(), "Windows account", "Windows accounts")), |_| {});
            egui::ScrollArea::vertical().id_salt("accounts").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                self.account_list(ui, e, &rows, &chosen);
            });
        });
        ui.painter().rect_filled(panel, CornerRadius::same(ROUND), CARD);
        ui.painter().rect_stroke(panel, CornerRadius::same(ROUND), Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
        ui.scope_builder(egui::UiBuilder::new().max_rect(panel.shrink2(vec2(0.0, 2.0))), |ui| {
            egui::ScrollArea::vertical().id_salt(("account", &chosen)).auto_shrink(false).show(ui, |ui| {
                Frame::new().inner_margin(Margin::same(22)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.account_page(ui, e, &chosen);
                });
            });
        });
    }

    fn account_list(&mut self, ui: &mut Ui, e: &mut Engine, rows: &[AccountRow], chosen: &str) {
        // a Roblox account goes wherever its Windows account goes
        let group = |r: &AccountRow| {
            if !e.config.account(&r.sid).on { 2 } else if e.clients.iter().any(|c| c.sid == r.sid) { 0 } else { 1 }
        };
        let mut flip = None;
        for (g, title) in ["Playing", "Closed", "Potato Is Off"].into_iter().enumerate() {
            let mine: Vec<&AccountRow> = rows.iter().filter(|r| group(r) == g).collect();
            if mine.is_empty() {
                continue;
            }
            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
            let p = ui.painter();
            let y = head.center().y + 2.0;
            p.circle_filled(egui::pos2(head.left() + 10.0, y), 4.0, if g == 0 { LIVE } else { OFF });
            let t = p.text(egui::pos2(head.left() + 24.0, y), egui::Align2::LEFT_CENTER, title, semi_font(13.0), TEXT);
            p.text(egui::pos2(t.right() + 8.0, y), egui::Align2::LEFT_CENTER, mine.iter().filter(|r| r.account).count(), egui::FontId::proportional(13.0), FAINT);
            for row in mine {
                let clients: Vec<&crate::system::Client> = e.clients.iter().filter(|c| row.pids.contains(&c.pid)).collect();
                let ram: u64 = clients.iter().map(|c| c.ram).sum();
                let child = !row.account;
                let me = row.id.map_or_else(|| row.sid.clone(), crate::config::roblox_key);
                let key = row.id.map_or_else(|| row.windows.clone(), crate::avatars::user_key);
                let name = match (row.id, child) {
                    (Some(id), _) => self.avatars.username(&key).unwrap_or_else(|| format!("Roblox {id}")),
                    (None, true) => "Roblox".to_string(),
                    _ => row.windows.clone(),
                };
                let sub = match (row.id, child) {
                    (Some(_), _) => String::new(),
                    (None, true) => "Not in a game yet".to_string(),
                    _ => match self.avatars.username(&row.windows) {
                        Some(u) => format!("@{u}"),
                        None if row.pids.len() > 1 => format!("{} Roblox accounts", row.pids.len()),
                        None => "Not signed in to Roblox".into(),
                    },
                };
                let doing = if clients.is_empty() { String::new() } else { self.playing(e, &clients) };
                let pic = self.avatars.texture(ui.ctx(), &key);
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if child { 44.0 } else { 58.0 }), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, me == chosen, &name));
                let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
                let p = ui.painter();
                let fill = if me == chosen { CARD_HI } else { CARD.gamma_multiply(hover) };
                p.rect_filled(rect, 14.0, fill);
                let (size, left) = if child { (28.0, rect.left() + 44.0) } else { (38.0, rect.left() + 10.0) };
                paint_avatar(p, pic.as_ref(), &name, egui::pos2(left + size / 2.0, rect.center().y), size, !clients.is_empty() && !child, if me == chosen { CARD_HI } else { CANVAS });
                let x = left + size + 12.0;
                let mut right = rect.right() - 12.0;
                let mut on = e.config.account(&row.sid).on;
                let knob = egui::Rect::from_center_size(egui::pos2(right - SWITCH.x / 2.0, rect.center().y), SWITCH);
                right -= SWITCH.x + 14.0;
                let used = p.layout_no_wrap(if clients.is_empty() { String::new() } else { gb(ram) }, egui::FontId::new(13.0, egui::FontFamily::Name("medium".into())), TEXT);
                p.galley(egui::pos2(right - used.size().x, rect.center().y - used.size().y / 2.0), used, TEXT);
                right -= 70.0;
                let game_w = if rect.width() > 480.0 && !child { (rect.width() * 0.28).min(190.0) } else { 0.0 };
                if game_w > 0.0 {
                    line_at(p, egui::pos2(right - game_w, rect.center().y), &doing, egui::FontId::proportional(13.0), FAINT, game_w - 8.0);
                }
                let room = right - game_w - x - 10.0;
                // without a column for it, the game goes under the name
                let under = if game_w == 0.0 && !doing.is_empty() { doing } else { sub.clone() };
                if under.is_empty() {
                    line_at(p, egui::pos2(x, rect.center().y), &name, semi_font(14.0), TEXT, room);
                } else {
                    let up = if child { 8.0 } else { 10.0 };
                    line_at(p, egui::pos2(x, rect.center().y - up), &name, semi_font(14.0), TEXT, room);
                    line_at(p, egui::pos2(x, rect.center().y + up), &under, egui::FontId::proportional(12.5), FAINT, room);
                }
                if !sub.is_empty() {   // reads to screen readers, wherever the name went
                    ui.interact(egui::Rect::from_min_size(egui::pos2(x, rect.center().y), vec2(room.max(1.0), 16.0)), resp.id.with("sub"), Sense::hover())
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &sub));
                }
                if !child && switch_at(ui, knob, &format!("Potato Runs {name}"), &mut on) {
                    flip = Some((row.sid.clone(), on));
                } else if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.page = Page::Account(me);
                }
            }
            ui.add_space(10.0);
        }
        if let Some((sid, on)) = flip {
            e.config.account_mut(&sid).on = on;
        }
    }

    fn account_page(&mut self, ui: &mut Ui, e: &mut Engine, sid: &str) {
        if let Some(id) = sid.strip_prefix("roblox:").and_then(|id| id.parse().ok()) {
            return self.roblox_account_page(ui, e, id);
        }
        let Some(profile) = e.profiles.iter().find(|p| p.sid == sid).cloned() else {
            self.page = Page::Accounts;
            return;
        };
        let mut a = e.config.account(sid);
        let running = e.clients.iter().filter(|c| c.sid == sid).count();
        let pic = self.avatars.texture(ui.ctx(), &profile.name);
        let mut copy = false;
        let mine: Vec<&crate::system::Client> = e.clients.iter().filter(|c| c.sid == sid).collect();
        let ram: u64 = mine.iter().map(|c| c.ram).sum();
        let cpu: f32 = mine.iter().filter_map(|c| e.cpu_pct.get(&c.pid)).sum::<f32>().max(0.0) + 0.0;
        let state = match e.states.get(sid) {
            Some(State::Applied) => "Settings in use",
            Some(State::Waiting) => "Settings start next time Roblox opens",
            Some(State::Failed) => "Couldn't change Roblox's settings",
            None => "Potato is off",
        };
        let who = self.avatars.username(&profile.name).map_or("Not signed in to Roblox".into(), |u| format!("@{u}"));
        account_head(ui, pic.as_ref(), &profile.name, &who, running > 0, |ui| {
            if e.profiles.len() > 1 {
                copy = button(ui, Some(Icon::Copy), "Copy To Every Account", false, false).on_hover_text("Gives every account these settings").clicked();
            }
        });
        ui.spacing_mut().item_spacing.y = 4.0;
        fact(ui, "Playing", &self.playing(e, &mine));
        fact(ui, "Using", &if mine.is_empty() { "Nothing".to_string() } else { format!("{} RAM, {cpu:.0}% CPU", gb(ram)) });
        fact(ui, "Settings", state);
        split(ui);
        switch_row(ui, Icon::Power, "Let Potato Run This Account", "Off leaves this account's Roblox alone", &mut a.on);
        split(ui);
        ui.add_enabled_ui(a.on, |ui| {
            let preset = Preset::of(&a);
            ui.horizontal(|ui| {
                ui.label(semi("Quick Setup", 15.0).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(small(preset.map_or("Custom", Preset::label))));
            });
            for p in Preset::ALL {
                if choice(ui, p.label(), p.note(), preset == Some(p)).clicked() {
                    p.apply(&mut a);
                    self.fps_text.remove(sid);
                }
            }
            split(ui);
            ui.label(semi("Graphics And Sound", 15.0).color(TEXT));
            row(ui, Icon::Video, "FPS Cap", "Empty for no cap", |ui, id| {
                let text = self.fps_text.entry(sid.to_string()).or_insert_with(|| a.plan.fps_cap.map_or(String::new(), |f| f.to_string()));
                ui.label(RichText::new("FPS").color(FAINT));
                let r = ui.add(egui::TextEdit::singleline(text).desired_width(64.0).hint_text("No Cap").align(egui::Align2::CENTER_CENTER)).labelled_by(id);
                if r.changed() {
                    text.retain(|c| c.is_ascii_digit());   // "60fps", "60 FPS" and "60" all work
                    text.truncate(3);
                    a.plan.fps_cap = text.parse::<u32>().ok().filter(|f| *f > 0);
                }
            });
            switch_row(ui, Icon::Picture, "Lowest Graphics", "Roblox's graphics slider all the way down", &mut a.plan.lowest_graphics);
            switch_row(ui, Icon::PictureOff, "Even Lower Graphics", "Blurry textures, no grass, no shadows, a plain grey sky", &mut a.plan.ultra_low);
            switch_row(ui, Icon::Maximize, "Open Maximized", "Roblox fills the screen but keeps its title bar", &mut a.plan.maximized);
            switch_row(ui, Icon::Mute, "Mute", "No sound from this account's Roblox", &mut a.mute);
            split(ui);
            ui.label(semi("CPU", 15.0).color(TEXT));
            cpu_rows(ui, &mut a);
            split(ui);
            ui.label(semi("When Things Go Wrong", 15.0).color(TEXT));
            let mut one = a.max_clients > 0;
            if switch_row(ui, Icon::Window, "Only One Roblox At A Time", "If a second Roblox opens on this account, the older one closes", &mut one) {
                a.max_clients = one as u32;
                a.multi_roblox &= !one;
            }
            if switch_row(ui, Icon::Windows, "Multiple Roblox At Once", "Open as many Roblox as you want on this account. Close every Roblox before turning it on", &mut a.multi_roblox) && a.multi_roblox {
                a.max_clients = 0;
            }
            row(ui, Icon::Ram, "Restart If It Uses Too Much RAM", "Restarts Roblox into the same server past this much. Empty for never", |ui, id| {
                number_box(ui, id, &mut a.ram_limit_mb, 99_999, "MB", "Never");
            });
            switch_row(ui, Icon::Restart, "Rejoin After A Crash", "Opens Roblox again in the same server if it closes by itself. Leave off if a macro does this", &mut a.rejoin_crashed);
        });
        if copy {
            for p in e.profiles.clone() {
                *e.config.account_mut(&p.sid) = a.clone();
                self.fps_text.remove(&p.sid);
            }
            e.note = "Copied To Every Account".into();
        }
        if a != e.config.account(sid) {
            *e.config.account_mut(sid) = a;
        }
    }

    /// One Roblox account's own page: its CPU settings, separate from the other Roblox accounts on the same Windows
    /// user. FPS cap, graphics, mute and rejoins stay with the Windows account (Roblox keeps FPS cap and graphics
    /// in one file per Windows user, and a rejoin opens whoever is signed in there).
    fn roblox_account_page(&mut self, ui: &mut Ui, e: &mut Engine, id: u64) {
        let key = crate::config::roblox_key(id);
        let pic_key = crate::avatars::user_key(id);
        let clients: Vec<crate::system::Client> = e.clients.iter().filter(|c| e.roblox_ids.get(&c.pid) == Some(&id)).cloned().collect();
        let sid = clients.first().map(|c| c.sid.clone()).unwrap_or_default();
        let windows = e.profiles.iter().find(|p| p.sid == sid).map_or_else(|| clients.first().map(|c| c.user.clone()).unwrap_or_default(), |p| p.name.clone());
        let name = self.avatars.username(&pic_key).unwrap_or_else(|| format!("Roblox {id}"));
        let mut own = e.config.accounts.contains_key(&key);
        let mut a = if own { e.config.account(&key) } else { e.config.account(&sid) };
        let pic = self.avatars.texture(ui.ctx(), &pic_key);
        let ram: u64 = clients.iter().map(|c| c.ram).sum();
        let doing = self.playing(e, &clients.iter().collect::<Vec<_>>());
        account_head(ui, pic.as_ref(), &name, &format!("On Windows account {windows}"), !clients.is_empty(), |_| {});
        ui.spacing_mut().item_spacing.y = 4.0;
        fact(ui, "Playing", &doing);
        fact(ui, "Using", &gb(ram));
        split(ui);
        let note = format!("Off uses {windows}'s CPU settings, like every other Roblox on {windows}");
        if switch_row(ui, Icon::Person, "Its Own CPU Settings", &note, &mut own) && own {
            a = e.config.account(&sid);   // start from what it runs with now
        }
        ui.add_enabled_ui(own, |ui| {
            switch_row(ui, Icon::Chip, "Let Potato Change Its CPU", "Off leaves this Roblox's priority and CPU alone", &mut a.on);
        });
        split(ui);
        ui.add_enabled_ui(own && a.on, |ui| {
            ui.label(semi("CPU", 15.0).color(TEXT));
            cpu_rows(ui, &mut a);
        });
        split(ui);
        let mut go = false;
        row(ui, Icon::Options, "FPS Cap, Graphics, Mute And Rejoins", &format!("Every Roblox on {windows} shares them, since Roblox keeps them in one file per Windows account"), |ui, _| {
            go = action(ui, &format!("Open {windows}"), false).clicked();
        });
        if go && !sid.is_empty() {
            self.page = Page::Account(sid.clone());
        }
        if !own {
            e.config.accounts.remove(&key);
        } else if e.config.accounts.get(&key) != Some(&a) {
            e.config.accounts.insert(key, a);
        }
    }

    /// Stop Windows Update: one row, used on Performance and RDPs (an update can turn off Multiple RDPs). Potato keeps it stopped while it's on, since Windows turns its update service back on by itself.
    fn updates_row(&mut self, ui: &mut Ui, e: &mut Engine) {
        let power = *self.power.lock().unwrap();
        let busy = *self.busy.lock().unwrap();
        let off = power.is_some_and(|p| p.updates_off);
        let note = if off {
            "On. Windows won't update or restart for updates. The Microsoft Store (and Roblox from the Store) can't install or update apps until you undo this"
        } else {
            "Windows stops updating and restarting by itself. The Microsoft Store can't install or update apps while it's on"
        };
        let mut click = false;
        row(ui, Icon::Shield, "Stop Windows Updates", note, |ui, id| {
            ui.add_enabled_ui(busy.is_none() && power.is_some(), |ui| {
                click = action(ui, if off { "Undo" } else { "Stop Updates" }, busy == Some("power")).labelled_by(id).clicked();
            });
        });
        if click {
            e.config.block_updates = !off;
            self.apply_power(ui.ctx(), vec![(Item::UpdatesOff, !off)]);
        }
    }

    /// Optimize (every PC setting Potato can turn on, one switch each and one button for all), the settings to
    /// fine-tune, and the Windows tools, a tab each.
    fn performance_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        let power = *self.power.lock().unwrap();
        let busy = *self.busy.lock().unwrap();
        let cores = e.cores as u32;
        enum Fix { Power(Item), Trim, HelperCores }
        let p = power.unwrap_or_default();
        // (on, title, note, what its switch does)
        let items = [
            (p.high_performance, Icon::Bolt, "High Performance Power Plan", "Windows stops slowing your CPU down to save power. Off goes back to Balanced", Fix::Power(Item::HighPerformance)),
            (p.boost_off, Icon::Cool, "Turn Off CPU Boost", "Your CPU stays at its normal speed, so it runs cooler with fewer lag spikes", Fix::Power(Item::BoostOff)),
            (p.fast_startup_off, Icon::Power, "Turn Off Fast Startup", "Shutting down really shuts down, so your PC starts fresh every time", Fix::Power(Item::FastStartupOff)),
            (e.config.trim_minutes > 0, Icon::Broom, "Free Roblox RAM Every 5 Minutes", "Keeps every Roblox's RAM low while you play", Fix::Trim),
            (e.config.helper_cores > 0, Icon::Chip, "Separate CPU Cores For RDPs", "RDPs and macros get the last 2 cores, so they never slow Roblox down", Fix::HelperCores),
            (p.smooth_rdp, Icon::Desktop, "Smoother RDPs", "Fixes laggy, low FPS RDPs: medium picture quality and a steadier connection. Open RDPs need to reconnect", Fix::Power(Item::SmoothRdp)),
        ];
        let done = items.iter().filter(|i| i.0).count();
        let mut run: Vec<(&Fix, bool)> = Vec::new();
        page_head(ui, "Performance", "Make the whole PC lighter", |ui| {
            ui.add_enabled_ui(done < items.len() && busy.is_none() && power.is_some(), |ui| {
                if button(ui, Some(Icon::Bolt), "Optimize Now", busy == Some("power"), true).on_hover_text("Turns on everything under Optimize. You can turn any of them off again").clicked() {
                    run = items.iter().filter(|i| !i.0).map(|i| (&i.4, true)).collect();
                }
            });
        });
        let mut section = self.perf_tab;
        split_page(ui, &mut section, &[(Icon::Bolt, "Optimize"), (Icon::Options, "Fine Tune"), (Icon::Windows, "Windows")], |ui, at| match at {
            0 => {
                let note = if done == items.len() { "Your PC is fully optimized".to_string() } else { format!("{done} of {} on", items.len()) };
                card(ui, "Optimize", &note, |ui| {
                    for (on, kind, title, note, fix) in &items {
                        let waiting = matches!(fix, Fix::Power(_)) && (power.is_none() || busy.is_some());
                        ui.add_enabled_ui(!waiting, |ui| {
                            let mut v = *on;
                            if switch_row(ui, *kind, title, note, &mut v) {
                                run.push((fix, v));
                            }
                        });
                    }
                });
            }
            1 => self.fine_tune(ui, e),
            _ => self.windows_card(ui, e),
        });
        self.perf_tab = section;
        let power_items: Vec<(Item, bool)> = run.iter().filter_map(|(f, on)| if let Fix::Power(it) = f { Some((*it, *on)) } else { None }).collect();
        for (f, on) in &run {
            match f {
                Fix::Trim => e.config.trim_minutes = if *on { 5 } else { 0 },
                Fix::HelperCores => e.config.helper_cores = if *on { 2.min(cores.saturating_sub(2)) } else { 0 },
                Fix::Power(_) => {}
            }
        }
        if !power_items.is_empty() {
            self.apply_power(ui.ctx(), power_items);
        }
    }

    /// The settings to fine-tune: RAM, internet, cores and restarts.
    fn fine_tune(&mut self, ui: &mut Ui, e: &mut Engine) {
        let cores = e.cores as u32;
        let trim_note = match e.last_trim_freed {
            Some(f) => {
                let ago = match e.last_trim.elapsed().as_secs() / 60 { 0 => "just now".to_string(), 1 => "a minute ago".into(), m => format!("{m} min ago") };
                if f == 0 { format!("Last ran {ago}: Roblox had nothing to free") } else { format!("Last ran {ago} and freed {}. Roblox takes some back as it plays", gb(f)) }
            }
            None => "Frees the RAM Roblox isn't using right now".into(),
        };
        let off_or = |n: u32, f: &dyn Fn(u32) -> String| if n == 0 { "Off".to_string() } else { f(n) };
        let c = &mut e.config;
        let shutdown_text = &mut self.shutdown_text;
        card(ui, "RAM", "", |ui| {
            let list = [0, 1, 2, 5, 10, 15, 30].map(|n| (n, off_or(n, &|n| format!("Every {n} Min"))));
            row(ui, Icon::Broom, "Free Roblox RAM", &trim_note, |ui, id| { dropdown(ui, "trim", id, &mut c.trim_minutes, &list); });
            row(ui, Icon::Ram, "Free PC RAM When It's This Full", "Clears files Windows keeps in RAM just in case. Empty for never", |ui, id| {
                ui.label(RichText::new("%").color(FAINT));
                let mut text = if c.clean_above == 0 { String::new() } else { c.clean_above.to_string() };
                if ui.add(egui::TextEdit::singleline(&mut text).desired_width(72.0).hint_text("Never").align(egui::Align2::CENTER_CENTER)).labelled_by(id).changed() {
                    text.retain(|ch| ch.is_ascii_digit());
                    c.clean_above = text.parse::<u32>().unwrap_or(0).min(99);
                }
            });
        });
        card(ui, "Internet", "", |ui| {
            row(ui, Icon::Upload, "Limit Roblox's Upload Speed", "For slow internet, so Roblox doesn't use it all. Empty for no limit", |ui, id| {
                number_box(ui, id, &mut c.upload_kbps, 1_000_000, "kbit/s", "None");
            });
        });
        card(ui, "CPU Cores", &format!("{cores} on this PC"), |ui| {
            let list: Vec<(u32, String)> = [0, 1, 2, 3, 4, 6, 8].into_iter().filter(|n| *n <= cores).map(|n| (n, off_or(n, &|n| format!("{n} Each")))).collect();
            row(ui, Icon::Chip, "Cores For Each Roblox", "Each Roblox gets cores of its own, so they don't fight over them", |ui, id| { dropdown(ui, "cores", id, &mut c.cores_per_client, &list); });
            let list: Vec<(u32, String)> = [0, 2, 3].into_iter().filter(|n| *n < cores).map(|n| (n, off_or(n, &|n| format!("Last {n} Cores")))).collect();
            row(ui, Icon::Desktop, "Cores For RDPs And Macros", "RDPs and AutoHotkey run here, and Roblox stays off them",
                |ui, id| { dropdown(ui, "helper-cores", id, &mut c.helper_cores, &list); });
        });
        card(ui, "Restarts", "", |ui| {
            let list = [0, 1, 2, 4, 6, 12, 24].map(|n| (n, off_or(n, &|n| format!("Every {n} {}", if n == 1 { "Hour" } else { "Hours" }))));
            row(ui, Icon::Restart, "Restart Roblox", "Closes every Roblox and opens each one in the same server", |ui, id| { dropdown(ui, "restart", id, &mut c.restart_hours, &list); });
            row(ui, Icon::Power, "Shut Down The PC At", "Every day at this time, like 6:30 or 6pm. Empty for never", |ui, id| {
                let text = shutdown_text.get_or_insert_with(|| c.shutdown_at.clone());
                let r = ui.add(egui::TextEdit::singleline(text).desired_width(84.0).hint_text("Never").align(egui::Align2::CENTER_CENTER)).labelled_by(id);
                let parsed = crate::config::parse_time(text);
                if r.changed() {
                    text.truncate(8);
                    if text.trim().is_empty() {
                        c.shutdown_at.clear();
                    } else if let Some(t) = parsed {
                        c.shutdown_at = crate::config::format_time(t);
                    }
                }
                if r.lost_focus() && let Some(t) = parsed {
                    *text = crate::config::format_time(t);   // show how it was understood
                }
                if !r.has_focus() && !text.trim().is_empty() && parsed.is_none() {   // not while still typing
                    ui.label(RichText::new("Like 6:30 or 6pm").size(12.5).color(BAD));
                }
            });
        });
    }

    /// Stopping updates and Windows' own clean-up tools, in one card.
    fn windows_card(&mut self, ui: &mut Ui, e: &mut Engine) {
        let busy = *self.busy.lock().unwrap();
        let (mut point, mut debloat, mut shutup) = (false, false, false);
        card(ui, "Windows", "", |ui| {
            self.updates_row(ui, e);
            row(ui, Icon::Undo, "Make A Restore Point", "Lets you undo the two tools below with System Restore. Windows makes one a day at most", |ui, id| {
                ui.add_enabled_ui(busy.is_none(), |ui| point = action(ui, if busy == Some("point") { "Making" } else { "Make One" }, busy == Some("point")).labelled_by(id).clicked());
            });
            row(ui, Icon::Apps, "Remove Windows Bloat", "Opens the page for Chris Titus Tech's tool. Picking the wrong things in it can break Windows Update or the Store", |ui, id| {
                debloat = action(ui, "Open", false).labelled_by(id).clicked();
            });
            row(ui, Icon::Hide, "Turn Off Windows Tracking", "Opens the O&O ShutUp10++ download. Some of its switches turn off Windows Update or Defender", |ui, id| {
                shutup = action(ui, "Open", false).labelled_by(id).clicked();
            });
        });
        if point {
            self.run_action("point", ui.ctx(), |e| e.restore_point());
        }
        if debloat {
            crate::system::launch("https://github.com/ChrisTitusTech/winutil");
        }
        if shutup {
            crate::system::launch("https://www.oo-software.com/en/shutup10");
        }
    }

    /// Notifications, the Discord report and Potato itself.
    fn settings_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        page_head(ui, "Settings", &format!("Potato {}", env!("CARGO_PKG_VERSION")), |_| {});
        let (mut test, mut restore) = (false, false);
        let c = &mut e.config;
        let webhook_text = &mut self.webhook_text;
        card(ui, "Discord", "", |ui| {
            stack_row(ui, Icon::Link, "Webhook", "Sends an update with a picture of every alt each hour. Get the link in Discord: channel settings, Integrations, Webhooks, Copy Webhook URL", |ui, id| {
                let text = webhook_text.get_or_insert_with(|| c.discord.webhook.clone());
                let hide = !text.is_empty();   // the link is a password for the channel
                let r = ui.add(egui::TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER).desired_width(ui.available_width()).hint_text("https://discord.com/api/webhooks/...").password(hide)).labelled_by(id);
                if r.changed() {
                    *text = text.trim().to_string();
                    if text.is_empty() || crate::config::Discord::valid_webhook(text) {
                        c.discord.webhook = text.clone();
                    }
                }
                if !text.is_empty() && !crate::config::Discord::valid_webhook(text) {
                    ui.add(egui::Label::new(RichText::new("Not A Discord Webhook").size(12.5).color(BAD)).extend());
                }
            });
            switch_row(ui, Icon::Camera, "Include Screenshots", "A picture of each alt's Roblox. Minimized or disconnected alts can't be pictured", &mut c.discord.screenshots);
            row(ui, Icon::Send, "Send One Now", "To check it works", |ui, id| {
                ui.add_enabled_ui(!c.discord.webhook.is_empty(), |ui| test = action(ui, "Send", false).labelled_by(id).clicked());
            });
        });
        card(ui, "Notifications", "", |ui| {
            switch_row(ui, Icon::Bell, "Tell Me When RAM Is Freed", "A Windows notification each time Potato frees RAM", &mut c.notify);
        });
        card(ui, "Potato", "", |ui| {
            row(ui, Icon::Undo, "Undo Everything Potato Changed", "Puts every Roblox file back the way it was and turns Potato off on every account", |ui, id| {
                restore = action(ui, "Undo All", false).labelled_by(id).clicked();
            });
            row(ui, Icon::Exit, "Quit Potato", "Closing the window keeps Potato running in the tray", |ui, id| {
                if action(ui, "Quit", false).labelled_by(id).clicked() {
                    #[cfg(windows)]
                    crate::tray::quit();
                    #[cfg(not(windows))]
                    std::process::exit(0);
                }
            });
        });
        if test {
            e.send_report_now();
            e.note = "Sending An Update To Discord".into();
        }
        if restore {
            e.restore();
            self.fps_text.clear();
        }
    }

    /// RDP alts: how many this PC can run, Multiple RDPs, each alt, and adding new ones.
    fn rdp_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        let r = e.rdp.lock().unwrap().clone();
        let busy = r.busy;
        let (mut patch, mut undo, mut add, mut open, mut show, mut open_all, mut restart) = (false, false, false, None, None, false, false);
        let (mut startup, mut shortcut, mut wide, mut remove, mut tidy) = (None, None, None, None, None);
        let (mut change, mut expire, mut repair) = (None, false, false);
        let armed = self.confirm_remove.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_secs(4)).map(|(n, _)| n.clone());
        let ram_gb = (e.memory.1 as f64 / (1u64 << 30) as f64 * 10.0).round() / 10.0;   // what Task Manager shows: 7.99 is 8.0 GB
        let (by_cpu, by_ram) = crate::rdp::capacity(e.physical_cores, e.cores, ram_gb);
        let can = by_cpu.min(by_ram);
        let open_now = self.wins.iter().filter(|w| matches!(w.kind, Kind::Rdp(_))).count();
        page_head(ui, "RDPs", "Every alt in its own Windows login, all at once", |ui| {
            if self.rdp_tab == 0 {
                if button(ui, Some(Icon::Plus), "New Alt", false, true).on_hover_text("Makes a Windows account for an alt, or adds one you already have").clicked() {
                    self.adding = !self.adding;
                }
                let closed = r.accounts.iter().filter(|a| !self.wins.iter().any(|w| w.kind == Kind::Rdp((*a).clone()))).count();
                if r.accounts.len() > 1 && closed > 0 {
                    open_all = button(ui, Some(Icon::Windows), &format!("Open The Other {closed}"), false, false).clicked();
                }
            }
        });
        tabs(ui, &mut self.rdp_tab, &["Alts", "Multiple RDPs", "Lag And Picture"]);
        ui.add_space(10.0);
        if self.rdp_tab == 0 {
            let limit = if by_ram <= by_cpu { format!("RAM, {ram_gb:.0} GB") } else { format!("CPU, {} threads", e.cores) };
            let mut items = vec![("This PC Can Run", format!("About {can} at once")), ("Open Now", format!("{open_now} of {}", r.accounts.len())), ("Limited By", limit)];
            if e.base_mhz > 0 {
                let ghz = e.base_mhz as f32 / 1000.0;
                items.push(("CPU Speed", format!("{ghz:.1} GHz{}", if ghz >= 2.5 { "" } else { ", slow" })));
            }
            facts(ui, &items);
            let ok_name = crate::rdp::valid_name(&self.new_name);
            if self.adding || r.accounts.is_empty() {
                card(ui, "New Alt", "Makes a Windows account for an alt, or type an existing one's name and password", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let name_id = ui.label(RichText::new("Name").size(13.0).color(FAINT)).id;
                        let b = ui.add(egui::TextEdit::singleline(&mut self.new_name).align(egui::Align2::LEFT_CENTER).desired_width(190.0).hint_text("Alt3").char_limit(20)).labelled_by(name_id);
                        ui.add_space(6.0);
                        let pass_id = ui.label(RichText::new("Password").size(13.0).color(FAINT)).id;
                        ui.add(egui::TextEdit::singleline(&mut self.new_pass).align(egui::Align2::LEFT_CENTER).desired_width(190.0).password(true)).labelled_by(pass_id);
                        ui.add_space(6.0);
                        let ready = ok_name && !self.new_pass.is_empty() && busy.is_none();
                        ui.add_enabled_ui(ready, |ui| add = primary(ui, if busy == Some("add") { "Adding" } else { "Add Alt" }).clicked());
                        if !self.new_name.is_empty() && !ok_name && !b.has_focus() {
                            ui.label(RichText::new("Names can't have / \\ [ ] : ; | = , + * ? < > @").size(12.5).color(BAD));
                        }
                    });
                });
            }
            // a table in a card: the alt, its size, whether it opens by itself, and its buttons
            let note = plural(r.accounts.len(), "alt", "alts");
            card(ui, "Your Alts", &note, |ui| {
                let full = ui.available_width();
                let (size_w, start_w, end_w) = (336.0, 130.0, 160.0);
                let name_w = full - size_w - start_w - end_w;
                let (head, _) = ui.allocate_exact_size(vec2(full, 26.0), Sense::hover());
                for (x, t) in [(0.0, "Alt"), (name_w, "Size"), (name_w + size_w, "Opens By Itself")] {
                    ui.painter().text(egui::pos2(head.left() + x, head.center().y), egui::Align2::LEFT_CENTER, t, egui::FontId::new(12.5, egui::FontFamily::Name("medium".into())), FAINT);
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                for name in &r.accounts {
                    let win = self.wins.iter().find(|w| w.kind == Kind::Rdp(name.clone())).map(|w| w.hwnd);
                    let pic = self.avatars.texture(ui.ctx(), name);
                    let (rect, _) = ui.allocate_exact_size(vec2(full, 72.0), Sense::hover());
                    let mid = rect.center().y;
                    let p = ui.painter().clone();
                    p.hline((rect.left() - 18.0)..=(rect.right() + 18.0), rect.top(), Stroke::new(1.0, LINE));
                    paint_avatar(&p, pic.as_ref(), name, egui::pos2(rect.left() + 18.0, mid), 36.0, win.is_some(), CARD);
                    line_at(&p, egui::pos2(rect.left() + 48.0, mid - 10.0), name, semi_font(14.5), TEXT, name_w - 58.0);
                    line_at(&p, egui::pos2(rect.left() + 48.0, mid + 11.0), &format!("{} at {}", if win.is_some() { "Open" } else { "Closed" }, crate::rdp::address(name)), egui::FontId::proportional(12.5), FAINT, name_w - 76.0);
                    let spot = |x: f32, w: f32| egui::Rect::from_min_size(egui::pos2(rect.left() + x, rect.top()), vec2(w, rect.height()));
                    let left = egui::Layout::left_to_right(egui::Align::Center);
                    let mut wd = e.config.rdp_size(name);
                    let cell = &mut ui.new_child(egui::UiBuilder::new().id_salt(("size", name)).max_rect(spot(name_w, size_w)).layout(left));
                    if segmented(cell, egui::Id::unique(("rdp-size", name)), &mut wd, &[((1366, 768), "1366x768"), ((1800, 768), "1800x768"), ((1920, 1080), "1920x1080")]) {
                        wide = Some((name.clone(), wd));
                    }
                    let mut on = e.config.rdp_startup.contains(name);
                    let knob = egui::Rect::from_min_size(egui::pos2(rect.left() + name_w + size_w, mid - SWITCH.y / 2.0), SWITCH);
                    if switch_at(ui, knob, &format!("Open {name} When I Sign In To Windows"), &mut on) {
                        startup = Some((name.clone(), on));
                    }
                    let cell = &mut ui.new_child(egui::UiBuilder::new().id_salt(("end", name)).max_rect(spot(name_w + size_w + start_w, end_w)).layout(egui::Layout::right_to_left(egui::Align::Center)));
                    let sure = armed.as_deref() == Some(name.as_str());
                    let ui = cell;
                    more_menu(ui, &format!("More For {name}"), |ui| {
                        if menu_item(ui, Icon::Open, "Desktop Shortcut").on_hover_text("Puts a shortcut on your desktop that opens this alt with these settings, even without Potato").clicked() {
                            shortcut = Some(name.clone());
                        }
                        if menu_item(ui, Icon::Brush, "Tidy Desktop").on_hover_text("Dark mode, a black background, no see-through windows, and a bare taskbar with only File Explorer and your browser. Done in the alt the next time it's open. Hides the taskbar news for the whole PC").clicked() {
                            tidy = Some(name.clone());
                        }
                        ui.add_enabled_ui(busy.is_none(), |ui| {
                            if menu_item(ui, Icon::Delete, "Remove").on_hover_text("Signs the alt out and deletes its Windows account and files, Roblox in it too").clicked() {
                                remove = Some(name.clone());
                            }
                        });
                    });
                    if sure || busy == Some("remove") {
                        ui.add_enabled_ui(busy.is_none(), |ui| {
                            if button(ui, None, if sure { "Click Again" } else { "Removing" }, !sure, false).on_hover_text("Click again to remove it").clicked() {
                                remove = Some(name.clone());
                            }
                        });
                    } else {
                        match win {
                            Some(h) => if action(ui, "Show", false).on_hover_text("Goes to this alt's window").clicked() { show = Some(h); },
                            None => if primary(ui, "Open").clicked() { open = Some(name.clone()); },
                        }
                    }
                }
                if r.accounts.is_empty() {
                    empty(ui, Icon::Desktop, "No Alts Yet", "Add one above");
                }
            });
        }
        if self.rdp_tab == 1 {
            let service = if r.service.is_empty() { "Missing".to_string() } else { r.service.clone() };
            let multiple = match r.patch { Patch::Patched => "On", Patch::Unknown => "Checking", _ => "Off" };
            facts(ui, &[("Multiple RDPs", multiple.to_string()), ("RDP Service", service), ("Listening", if r.listening { format!("Port {}", r.port) } else { "No".into() }), ("Windows", r.windows.replace(", ", " "))]);
        card(ui, "", "", |ui| {
            let (note, can_patch) = match r.patch {
                Patch::Patched => ("On. All your RDPs can be signed in at once. Potato warns you if a Windows update turns it off", false),
                Patch::Unpatched => ("Windows only lets one RDP be signed in at a time. This lets all of them, and keeps working after Windows updates. Open RDPs disconnect for a second, and Roblox keeps running", true),
                Patch::Unsupported => ("This only works on PCs with an Intel or AMD CPU, so only one RDP can be signed in at a time", false),
                Patch::Unknown => ("Checking Windows", false),
            };
            row(ui, Icon::Desktop, "Allow Multiple RDPs", note, |ui, id| {
                if can_patch {
                    ui.add_enabled_ui(busy.is_none(), |ui| patch = button(ui, None, if busy == Some("patch") { "Turning On" } else { "Turn On" }, busy == Some("patch"), true).labelled_by(id).clicked());
                } else if r.patch == Patch::Patched && r.can_undo {
                    ui.add_enabled_ui(busy.is_none(), |ui| undo = action(ui, if busy == Some("undo") { "Turning Off" } else { "Turn Off" }, busy == Some("undo")).labelled_by(id).clicked());
                }
            });
            self.updates_row(ui, e);
            row(ui, Icon::Restart, "Restart The RDP Service", "Fixes alts that won't connect or are stuck on a black screen. Open RDPs disconnect for a moment, and Roblox keeps running", |ui, id| {
                ui.add_enabled_ui(busy.is_none(), |ui| restart = action(ui, if busy == Some("restart") { "Restarting" } else { "Restart" }, busy == Some("restart")).labelled_by(id).clicked());
            });
            row(ui, Icon::Key, "Make Every Account Never Expire", "Windows locks local accounts out after 42 days unless they're set to never expire. Potato does this for alts already", |ui, id| {
                ui.add_enabled_ui(busy.is_none(), |ui| expire = action(ui, if busy == Some("expire") { "Fixing" } else { "Fix" }, busy == Some("expire")).labelled_by(id).clicked());
            });
            if r.patch != Patch::Unknown && r.service.is_empty() {
                row(ui, Icon::Wrench, "Repair The RDP Service", "Windows' Remote Desktop service is missing, so no alt can connect. This puts it back", |ui, id| {
                    ui.add_enabled_ui(busy.is_none(), |ui| repair = primary(ui, if busy == Some("repair") { "Repairing" } else { "Repair" }).labelled_by(id).clicked());
                });
            }
            row(ui, Icon::Chip, "Max CPU For Each RDP", "Stops one RDP from hogging the CPU. Too low and alts freeze or disconnect. Empty for no limit", |ui, id| {
                number_box(ui, id, &mut e.config.rdp_cpu_limit, 100, "%", "None");
            });
        });
        }
        if self.rdp_tab == 2 {
        card(ui, "", "", |ui| {
            ui.add_enabled_ui(busy.is_none(), |ui| {
                let mut tcp = r.tcp_only;
                if switch_row(ui, Icon::Plug, "Use TCP Instead Of UDP", "Fixes RDPs that freeze, lag or go black for a few seconds", &mut tcp) {
                    change = Some((crate::rdp::Setting::TcpOnly, tcp.then_some(1)));
                }
                let mut fps = r.fps60;
                if switch_row(ui, Icon::Video, "60 FPS In RDPs", "Windows caps RDPs at 30 FPS. 60 looks smoother but uses more CPU. Restart the PC to use it", &mut fps) {
                    change = Some((crate::rdp::Setting::Fps60, fps.then_some(15)));
                }
                row(ui, Icon::Picture, "Picture Quality", "Lower uses less CPU for every RDP", |ui, id| {
                    let mut q = r.quality;
                    let options = [(None, "Windows Default".to_string()), (Some(4), "Low".into()), (Some(3), "Medium".into()), (Some(2), "High".into()), (Some(1), "Lossless".into())];
                    if dropdown(ui, "rdp-quality", id, &mut q, &options) {
                        change = Some((crate::rdp::Setting::Quality, q));
                    }
                });
                row(ui, Icon::Zip, "Compression", "Your RDPs never leave this PC, so Off saves CPU and loses nothing", |ui, id| {
                    let mut c = r.compression;
                    let options = [(None, "Windows Default".to_string()), (Some(0), "Off".into()), (Some(1), "Less Memory".into()), (Some(2), "Balanced".into()), (Some(3), "Less Bandwidth".into())];
                    if dropdown(ui, "rdp-compression", id, &mut c, &options) {
                        change = Some((crate::rdp::Setting::Compression, c));
                    }
                });
                let mut hide = r.hide_alts;
                if switch_row(ui, Icon::Hide, "Hide Alts On The Sign-In Screen", "Your alts stop showing when Windows starts. They still open in RDP, and you're never hidden", &mut hide) {
                    change = Some((crate::rdp::Setting::HideAlts, hide.then_some(0)));
                }
            });
        });
        }
        if patch {
            engine::refresh_rdp(e.rdp.clone(), Some("patch"), crate::rdp::patch);
        }
        if restart {
            engine::refresh_rdp(e.rdp.clone(), Some("restart"), crate::rdp::restart_service);
        }
        if let Some((setting, value)) = change {
            let alts = r.accounts.clone();
            engine::refresh_rdp(e.rdp.clone(), Some("setting"), move || crate::rdp::set(setting, value, &alts));
        }
        if expire {
            engine::refresh_rdp(e.rdp.clone(), Some("expire"), crate::rdp::never_expire);
        }
        if repair {
            engine::refresh_rdp(e.rdp.clone(), Some("repair"), crate::rdp::repair_service);
        }
        if undo {
            e.config.rdp_patched = false;   // you turned it off, not Windows: no warning
            engine::refresh_rdp(e.rdp.clone(), Some("undo"), crate::rdp::undo);
        }
        if add {
            let (name, pass) = (self.new_name.trim().to_string(), std::mem::take(&mut self.new_pass));
            self.new_name.clear();
            engine::refresh_rdp(e.rdp.clone(), Some("add"), move || crate::rdp::add_account(&name, &pass));
        }
        if let Some((name, w)) = wide {
            e.config.set_rdp_size(&name, w);
            let _ = crate::rdp::desktop_shortcut(&name, w);   // writes the .rdp file too: the shortcut opens at the new size   // a desktop shortcut opens the file: keep it in step
        }
        if let Some(name) = tidy {
            e.note = match crate::rdp::request_tidy(&name) {
                Ok(()) => format!("Tidying {name}'s Desktop. Its Taskbar Flickers Once"),
                Err(_) => "Couldn't Tidy The Desktop".into(),
            };
        }
        if let Some(name) = shortcut {
            e.note = match crate::rdp::desktop_shortcut(&name, e.config.rdp_size(&name)) {
                Ok(true) => format!("Put {name} On Your Desktop (RDP Plus)"),
                Ok(false) => format!("Put {name} On Your Desktop (No rdp.exe In Downloads, So It Uses Windows' Remote Desktop)"),
                Err(m) => m,
            };
        }
        if let Some((name, on)) = startup {
            e.config.rdp_startup.retain(|n| *n != name);
            if on {
                e.config.rdp_startup.push(name);
                e.config.rdp_startup_user = e.me.clone();
            }
        }
        if armed.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        if let Some(name) = remove {
            if armed.as_deref() == Some(name.as_str()) {
                self.confirm_remove = None;
                e.config.rdp_startup.retain(|n| *n != name);
                e.config.set_rdp_size(&name, (1366, 768));
                engine::refresh_rdp(e.rdp.clone(), Some("remove"), move || crate::rdp::remove_account(&name));
            } else {
                self.confirm_remove = Some((name, Instant::now()));
            }
        }
        if let Some(h) = show {
            crate::preview::focus(h);
        }
        if open_all {
            let closed = r.accounts.iter().filter(|a| !self.wins.iter().any(|w| w.kind == Kind::Rdp((*a).clone()))).cloned().collect();
            self.open_alts(e, closed);
        }
        if let Some(name) = open {
            self.open_alts(e, vec![name]);
        }
    }
}
