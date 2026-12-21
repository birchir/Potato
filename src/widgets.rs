//! The look of the window: colors, type, icons and the controls every page is built from. Pages (app.rs) only
//! arrange these, so the look changes here in one place. The house app look (getdoze.net's app window, 2026-12-20):
//! a top tab bar with a light pill for the open page, flat dark cards with a 1px light edge and 14 px corners, a
//! title row with a quiet count on the right over a hairline, DM Sans (Doze's font), thin Phosphor icons, near-square
//! bordered controls, small switches, a side menu for a page's sections and a status bar at the bottom.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Color32, CornerRadius, FontFamily, Frame, Margin, Pos2, RichText, Sense, Stroke, Ui, vec2};

// Doze's black theme, read from its app (Doze.exe's built-in page, data-theme="black", 2026-12-20)
/// the page
pub const CANVAS: Color32 = Color32::from_rgb(13, 13, 13);
/// the top bar
pub const CHROME: Color32 = Color32::from_rgb(17, 17, 17);
/// a card
pub const CARD: Color32 = Color32::from_rgb(23, 23, 23);
/// every card's and box's 1px edge
pub const EDGE: Color32 = Color32::from_rgb(50, 50, 50);
/// a card inside a card, text boxes' inside
pub const WELL: Color32 = Color32::from_rgb(20, 20, 20);
/// hover
pub const CARD_HI: Color32 = Color32::from_rgb(36, 36, 36);
/// buttons, boxes, dropdowns
pub const CONTROL: Color32 = Color32::from_rgb(32, 32, 32);
/// their 1px edge
pub const CONTROL_EDGE: Color32 = Color32::from_rgb(92, 92, 92);
pub const CONTROL_HI: Color32 = Color32::from_rgb(41, 41, 41);
/// the chosen item in a side menu, and its edge
pub const PICKED: Color32 = Color32::from_rgb(41, 41, 41);
pub const PICKED_EDGE: Color32 = Color32::from_rgb(102, 102, 102);
/// lines inside a card
pub const LINE: Color32 = Color32::from_rgb(44, 44, 44);
pub const LINE_HI: Color32 = Color32::from_rgb(70, 70, 70);
/// switch tracks and empty bars
pub const TRACK: Color32 = Color32::from_rgb(51, 51, 51);
pub const TEXT: Color32 = Color32::from_rgb(245, 245, 245);
pub const DIM: Color32 = Color32::from_rgb(214, 214, 214);
pub const FAINT: Color32 = Color32::from_rgb(173, 173, 173);   // Doze's muted, 8.4:1 on CARD
pub const OFF: Color32 = Color32::from_rgb(120, 120, 120);
/// the light pill of the open page, switches that are on, the main button
pub const ACCENT: Color32 = Color32::from_rgb(228, 228, 228);
/// the potato's gold: running, and the CPU bars
pub const LIVE: Color32 = Color32::from_rgb(242, 190, 106);
pub const BAD: Color32 = Color32::from_rgb(249, 181, 196);
/// a card's corners
pub const ROUND: u8 = 12;
/// buttons, boxes and dropdowns: nearly square, like Doze's
pub const SMALL_ROUND: u8 = 5;
/// the space between cards
pub const GAP: f32 = 14.0;

/// Windows' "Animation effects" setting: off turns every animation here off (reduced motion).
pub static MOTION: AtomicBool = AtomicBool::new(true);

/// An animation's length, or none when Windows has animations off. Kept short: under the 400 ms people notice.
pub fn dur(seconds: f32) -> f32 {
    if MOTION.load(Ordering::Relaxed) { seconds } else { 0.0 }
}

pub fn semi(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).family(FontFamily::Name("semi".into()))
}

/// A heading: bold, tracked in tight like Doze's (-5% on page titles, -2% on card titles).
pub fn heading(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).family(FontFamily::Name("bold".into())).extra_letter_spacing(-size * if size >= 22.0 { 0.045 } else { 0.02 })
}

pub fn semi_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("semi".into()))
}

pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).size(12.0).color(FAINT)
}

/// The pixel potato from assets/logo.txt, `px` points per pixel, centered on what's drawn (the map has empty edges).
pub fn logo(p: &egui::Painter, center: Pos2, px: f32) {
    let lines: Vec<&str> = include_str!("../assets/logo.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let colors: HashMap<char, Color32> = lines.iter().filter(|l| l.get(1..2) == Some("="))
        .filter_map(|l| Some((l.chars().next()?, Color32::from_hex(l.get(2..9)?).ok()?))).collect();
    let dots: Vec<(f32, f32, Color32)> = lines.into_iter().filter(|l| l.get(1..2) != Some("=")).enumerate()
        .flat_map(|(y, row)| row.chars().enumerate().filter_map(|(x, k)| Some((x as f32, y as f32, *colors.get(&k)?))).collect::<Vec<_>>()).collect();
    let mut drawn = egui::Rect::NOTHING;
    for (x, y, _) in &dots {
        drawn |= egui::Rect::from_min_size(egui::pos2(*x, *y), vec2(1.0, 1.0));
    }
    // pixel art stays sharp only on whole screen pixels: snap the size and corner to them
    let ppp = p.ctx().pixels_per_point();
    let px = (px * ppp).round().max(1.0) / ppp;
    let origin = ((center.to_vec2() - drawn.center().to_vec2() * px) * ppp).round() / ppp;
    for (x, y, color) in dots {
        p.rect_filled(egui::Rect::from_min_size(origin.to_pos2() + vec2(x, y) * px, vec2(px, px)), 0.0, color);
    }
}

/// Phosphor icons (MIT): the codepoints in assets/fonts/Phosphor.ttf, which holds only these.
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Home = 0xE464,
    People = 0xE68E,
    Desktop = 0xE560,
    Gauge = 0xEE74,
    Gear = 0xE272,
    More = 0xE1FE,
    Restart = 0xE036,
    Broom = 0xEC54,
    Ram = 0xE9C4,
    Mute = 0xE456,
    Picture = 0xE2CA,
    PictureOff = 0xE7A8,
    Leaf = 0xE2DA,
    Maximize = 0xE1D0,
    Chip = 0xE610,
    Undo = 0xE038,
    Warning = 0xE4E0,
    Shield = 0xE410,
    Power = 0xE3DA,
    Bell = 0xE0CE,
    Link = 0xE2E6,
    Camera = 0xE10E,
    Delete = 0xE4A6,
    Copy = 0xE1CA,
    Window = 0xE5DA,
    Windows = 0xEE50,
    Hide = 0xE224,
    Video = 0xE58C,
    Options = 0xE434,
    Upload = 0xE4C0,
    Key = 0xE2D6,
    Wrench = 0xE5D4,
    Person = 0xE4C2,
    Bolt = 0xE2DE,
    Send = 0xE398,
    Trend = 0xE156,
    Exit = 0xE42A,
    Plug = 0xEB5A,
    Zip = 0xE958,
    Open = 0xE5DE,
    Cool = 0xE5AA,
    Brush = 0xE6F0,
    Apps = 0xE2F4,
    Plus = 0xE3D4,
    Update = 0xE20C,
}

/// An icon centered on what's drawn, since the font sets each one on the baseline.
pub fn icon(p: &egui::Painter, kind: Icon, c: Pos2, size: f32, color: Color32) {
    icon_in(p, "icons", kind, c, size, color);
}

fn icon_in(p: &egui::Painter, family: &str, kind: Icon, c: Pos2, size: f32, color: Color32) {
    let text = char::from_u32(kind as u32).unwrap_or(' ').to_string();
    let g = p.layout_no_wrap(text, egui::FontId::new(size, FontFamily::Name(family.into())), color);
    p.galley(c - g.mesh_bounds.center().to_vec2(), g, color);
}

/// A page in the top bar: icon and name; the open one is a light pill with dark text. A dot when something there needs you.
pub fn tab_item(ui: &mut Ui, kind: Icon, name: &str, picked: bool, alert: bool) -> egui::Response {
    let font = semi_font(13.5);
    let w = ui.painter().layout_no_wrap(name.into(), font.clone(), TEXT).size().x + 46.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
    let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), picked, dur(0.16));
    let p = ui.painter();
    p.rect_filled(rect, 9.0, CARD_HI.gamma_multiply(hover * (1.0 - on)));
    p.rect_filled(rect, 9.0, ACCENT.gamma_multiply(on));
    let ink = DIM.lerp_to_gamma(TEXT, hover).lerp_to_gamma(CANVAS, on);
    icon_in(p, if picked { "icons-solid" } else { "icons" }, kind, egui::pos2(rect.left() + 21.0, rect.center().y), 16.0, ink);
    p.text(egui::pos2(rect.left() + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, name, font, ink);
    if alert {
        p.circle_filled(egui::pos2(rect.right() - 5.0, rect.top() + 6.0), 4.0, BAD);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, picked, name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A page's name and a line about it, with its own buttons on the right.
pub fn page_head(ui: &mut Ui, title: &str, note: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(heading(title, 28.0).color(TEXT));
            if !note.is_empty() {
                ui.label(RichText::new(note).size(13.5).color(FAINT));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(14.0);
}

/// The parts of a long page in one round bar; the chosen one is white.
pub fn tabs(ui: &mut Ui, picked: &mut usize, names: &[&str]) {
    let id = ui.scope_id().with("tabs");
    let options: Vec<(usize, &str)> = names.iter().copied().enumerate().collect();
    pills(ui, id, picked, &options, egui::Role::Tab);
}

/// A key on the keyboard, drawn as a small outlined chip (Doze's status bar).
pub fn kbd(ui: &mut Ui, key: &str) {
    let g = ui.painter().layout_no_wrap(key.to_string(), semi_font(11.0), FAINT);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 10.0, 18.0), Sense::hover());
    ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, OFF), egui::StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, FAINT);
}

/// A page's sections as a side menu: icon and name, the chosen one in a box with a light bar on its left (Doze's).
pub fn sections(ui: &mut Ui, picked: &mut usize, items: &[(Icon, &str)]) {
    ui.spacing_mut().item_spacing.y = 4.0;
    for (i, (kind, name)) in items.iter().enumerate() {
        let on = *picked == i;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, *name));
        if resp.clicked() {
            *picked = i;
        }
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
        let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, dur(0.15));
        let p = ui.painter();
        p.rect_filled(rect, 6.0, CARD_HI.gamma_multiply(hover * (1.0 - t)));
        p.rect_filled(rect, 6.0, PICKED.gamma_multiply(t));
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, PICKED_EDGE.gamma_multiply(t)), egui::StrokeKind::Inside);
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left() - 1.0, rect.top() + 9.0), vec2(2.0, rect.height() - 18.0)), 1.0, ACCENT.gamma_multiply(t));
        let ink = DIM.lerp_to_gamma(TEXT, hover.max(t));
        icon(p, *kind, egui::pos2(rect.left() + 18.0, rect.center().y), 16.0, ink);
        p.text(egui::pos2(rect.left() + 36.0, rect.center().y), egui::Align2::LEFT_CENTER, *name, semi_font(13.5), ink);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

/// A few facts in a line, each its name over it, no boxes.
pub fn facts(ui: &mut Ui, items: &[(&str, String)]) {
    // one box, the numbers split by thin lines, like the Overview's
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, items.iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(", ")));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(ROUND), CARD);
    p.rect_stroke(rect, CornerRadius::same(ROUND), Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
    let w = rect.width() / items.len() as f32;
    for (i, (name, value)) in items.iter().enumerate() {
        let left = rect.left() + w * i as f32;
        if i > 0 {
            p.vline(left, (rect.top() + 18.0)..=(rect.bottom() - 18.0), Stroke::new(1.0, LINE));
        }
        line_at(p, egui::pos2(left + 18.0, rect.center().y - 9.0), value, semi_font(16.0), TEXT, w - 30.0);
        line_at(p, egui::pos2(left + 18.0, rect.center().y + 13.0), name, egui::FontId::proportional(12.0), FAINT, w - 30.0);
    }
    ui.add_space(GAP - ui.spacing().item_spacing.y);
}

/// One fact in a list of them: its name, then it.
pub fn fact(ui: &mut Ui, name: &str, value: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name} {value}")));
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(13.0), FAINT);
    line_at(ui.painter(), rect.left_center() + vec2(110.0, 0.0), value, egui::FontId::proportional(13.5), TEXT, rect.width() - 110.0);
}

/// One line of text from `at` (its left middle), cut off with "..." past `most`.
pub fn line_at(p: &egui::Painter, at: Pos2, text: &str, font: egui::FontId, ink: Color32, most: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(most);
    let g = p.layout_job(job);
    p.galley(at - vec2(0.0, g.size().y / 2.0), g, ink);
}

/// The ring around what the keyboard is on, for every control at once: the window draws it last. Shown from the
/// first Tab until the mouse is used.
pub fn focus_ring(ctx: &egui::Context) {
    let key = egui::Id::unique("by-keyboard");
    let (tab, mouse) = ctx.input(|i| (i.key_pressed(egui::Key::Tab), i.pointer.any_pressed()));
    if tab || mouse {
        ctx.data_mut(|d| d.insert_temp(key, tab));
    }
    if ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) && let Some(r) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) {
        let rect = r.rect.expand(3.0);
        let round = (rect.height() / 2.0).min(18.0);
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, key)).with_clip_rect(r.interact_rect.expand(6.0)).rect_stroke(rect, round, Stroke::new(2.0, LIVE), egui::StrokeKind::Inside);
    }
}

/// One number: its name, the number, a line about it, and an icon.
pub struct Stat {
    pub name: &'static str,
    pub value: String,
}

/// One box: what's going on (title and a line) on the left, the numbers on the right split by thin lines.
/// Narrow windows put the numbers on their own row under it.
pub fn stats(ui: &mut Ui, title: &str, note: &str, items: &[Stat]) {
    let full = ui.available_width();
    // each number gets the room it needs, so "19.0 GB / 31.1 GB" never runs into its neighbour
    let cells: Vec<f32> = items.iter().map(|s| {
        let v = ui.painter().layout_no_wrap(s.value.clone(), semi_font(18.0), TEXT).size().x;
        let l = ui.painter().layout_no_wrap(s.name.into(), egui::FontId::proportional(12.0), FAINT).size().x;
        v.max(l).max(84.0) + 40.0
    }).collect();
    let wide = full >= 300.0 + cells.iter().sum::<f32>();
    let h = if wide { 76.0 } else { 136.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(full, h), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, items.iter().map(|s| format!("{} {}", s.name, s.value)).collect::<Vec<_>>().join(", ")));
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, CornerRadius::same(ROUND), CARD);
    p.rect_stroke(rect, CornerRadius::same(ROUND), Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
    let top = egui::Rect::from_min_size(rect.min, vec2(full, 76.0));
    p.text(egui::pos2(rect.left() + 20.0, top.center().y - 10.0), egui::Align2::LEFT_CENTER, title, semi_font(16.0), TEXT);
    p.text(egui::pos2(rect.left() + 20.0, top.center().y + 12.0), egui::Align2::LEFT_CENTER, note, egui::FontId::proportional(12.5), FAINT);
    let row = if wide { top } else { egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + 66.0), rect.max) };
    if !wide {
        p.hline(rect.x_range().shrink(1.0), row.top(), Stroke::new(1.0, LINE));
    }
    let w = full / items.len() as f32;
    for (i, s) in items.iter().enumerate() {
        let left = if wide { rect.right() - cells[i..].iter().sum::<f32>() } else { rect.left() + w * i as f32 };
        if wide || i > 0 {
            p.vline(left, (row.top() + 18.0)..=(row.bottom() - 18.0), Stroke::new(1.0, LINE));
        }
        p.text(egui::pos2(left + 18.0, row.center().y - 9.0), egui::Align2::LEFT_CENTER, &s.value, semi_font(18.0), TEXT);
        p.text(egui::pos2(left + 18.0, row.center().y + 13.0), egui::Align2::LEFT_CENTER, s.name, egui::FontId::proportional(12.0), FAINT);
    }
    ui.add_space(GAP - ui.spacing().item_spacing.y);
}

/// A graph of one share (0 to 1) over the last `span` seconds: its name and value over it, a line with a soft fill,
/// and plain axes. Each value is (seconds ago, share), oldest first.
pub fn graph(ui: &mut Ui, name: &str, value: &str, note: &str, vals: &[(f32, f32)], span: f32, ink: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(semi(name, 16.0).color(TEXT));
        ui.label(RichText::new(note).size(13.0).color(FAINT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(semi(value, 16.0).color(TEXT)));
    });
    ui.add_space(6.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("{name} over the last {span:.0} seconds, now {value}")));
    let p = ui.painter();
    let small = egui::FontId::proportional(11.5);
    let plot = egui::Rect::from_min_max(rect.min + vec2(38.0, 8.0), rect.max - vec2(0.0, 26.0));
    for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let y = plot.bottom() - plot.height() * share;
        p.hline(plot.x_range(), y, Stroke::new(1.0, LINE));
        if share != 0.25 && share != 0.75 {
            p.text(egui::pos2(plot.left() - 8.0, y), egui::Align2::RIGHT_CENTER, format!("{:.0}%", share * 100.0), small.clone(), FAINT);
        }
    }
    for (at, align) in [(1.0, egui::Align2::LEFT_BOTTOM), (0.5, egui::Align2::CENTER_BOTTOM), (0.0, egui::Align2::RIGHT_BOTTOM)] {
        let say = if at == 0.0 { "Now".to_string() } else { format!("{:.0} s ago", span * at) };
        p.text(egui::pos2(plot.right() - plot.width() * at, rect.bottom()), align, say, small.clone(), FAINT);
    }
    let spot = |(ago, share): (f32, f32)| egui::pos2(plot.right() - plot.width() * ago / span, plot.bottom() - plot.height() * share.clamp(0.0, 1.0));
    let mut pts: Vec<Pos2> = vals.iter().map(|v| spot(*v)).collect();
    if let Some(last) = pts.last().copied() {
        pts.push(egui::pos2(plot.right(), last.y));   // up to now, between readings
    }
    if pts.len() > 2 {
        let p = p.with_clip_rect(egui::Rect::from_x_y_ranges(plot.x_range(), rect.top()..=plot.bottom() + 1.0).intersect(ui.clip_rect()));
        let mut mesh = egui::Mesh::default();
        for (j, pt) in pts.iter().enumerate() {
            let up = (plot.bottom() - pt.y) / plot.height();
            mesh.colored_vertex(*pt, ink.gamma_multiply(0.06 + 0.16 * up));   // the higher, the stronger, gone at the axis
            mesh.colored_vertex(egui::pos2(pt.x, plot.bottom()), Color32::TRANSPARENT);
            if j > 0 {
                let b = (j as u32 - 1) * 2;
                mesh.add_triangle(b, b + 1, b + 2);
                mesh.add_triangle(b + 1, b + 2, b + 3);
            }
        }
        p.add(mesh);
        p.add(egui::Shape::line(pts, Stroke::new(2.0, ink)));
    }
    if let Some(at) = resp.hover_pos() && plot.x_range().contains(at.x) {
        let ago = (plot.right() - at.x) / plot.width() * span;
        if let Some(v) = vals.iter().min_by(|a, b| (a.0 - ago).abs().total_cmp(&(b.0 - ago).abs())) && (v.0 - ago).abs() < 2.0 {
            let c = spot(*v);
            p.vline(c.x, plot.y_range(), Stroke::new(1.0, LINE_HI));
            p.circle_filled(c, 6.0, CARD);
            p.circle_filled(c, 4.0, ink);
            resp.on_hover_text_at_pointer(format!("{name} {:.0}%, {}", v.1 * 100.0, if v.0 < 1.5 { "now".to_string() } else { format!("{:.0} s ago", v.0) }));
        }
    }
}

/// One of a few choices, one under the other: a circle, its name, and what it does.
pub fn choice(ui: &mut Ui, title: &str, note: &str, picked: bool) -> egui::Response {
    let g = ui.painter().layout(note.to_string(), egui::FontId::proportional(12.5), FAINT, ui.available_width() - 46.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 38.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), picked, title));
    let ctx = ui.ctx();
    let hover = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
    let on = ctx.animate_bool_with_time(resp.id.with("on"), picked, dur(0.16));
    let p = ui.painter();
    p.rect_filled(rect.expand2(vec2(10.0, 0.0)), 14.0, CARD_HI.gamma_multiply((hover * 0.6).max(on)));
    let c = rect.left_top() + vec2(11.0, 21.0);
    p.circle_stroke(c, 9.0, Stroke::new(1.5, LINE_HI.lerp_to_gamma(TEXT, on)));
    p.circle_filled(c, 5.0 * on, TEXT);
    p.text(egui::pos2(rect.left() + 34.0, c.y), egui::Align2::LEFT_CENTER, title, egui::FontId::new(14.0, FontFamily::Name("medium".into())), TEXT);
    p.galley(rect.min + vec2(34.0, 31.0), g, FAINT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A switch on its own (in a list row that does something else when clicked). Returns true when it flipped.
pub fn switch_at(ui: &Ui, rect: egui::Rect, name: &str, on: &mut bool) -> bool {
    let resp = ui.interact(rect.expand(8.0), ui.scope_id().with(("switch-at", name)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, name));
    if resp.clicked() {
        *on = !*on;
    }
    paint_switch(ui, rect, *on, resp.is_pointer_button_down_on(), resp.id);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(name).clicked()
}

/// A card: a title and a note at its top (when it has them), then whatever it holds.
pub fn card<R>(ui: &mut Ui, title: &str, note: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    card_with(ui, title, note, |_| {}, body)
}

/// `card` with something at the right of its title.
pub fn card_with<R>(ui: &mut Ui, title: &str, note: &str, right: impl FnOnce(&mut Ui), body: impl FnOnce(&mut Ui) -> R) -> R {
    let r = Frame::new().fill(CARD).stroke(Stroke::new(1.0, EDGE)).corner_radius(CornerRadius::same(ROUND)).inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        if !title.is_empty() {
            let row = ui.horizontal(|ui| {
                ui.set_min_height(30.0);
                ui.label(heading(title, 16.0).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    right(ui);
                    if !note.is_empty() {
                        ui.add(egui::Label::new(RichText::new(note).size(12.5).color(FAINT)).truncate());
                    }
                });
            }).response.rect;
            // the hairline runs edge to edge, through the card's padding
            let y = row.bottom() + 9.0;
            ui.painter().hline((row.left() - 18.0)..=(row.right() + 18.0), y, Stroke::new(1.0, LINE));
            ui.add_space(14.0);
        }
        body(ui)
    });
    ui.add_space(GAP - ui.spacing().item_spacing.y);
    r.inner
}

/// An icon at the start of a line.
pub fn lead_icon(ui: &mut Ui, kind: Icon, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size + 4.0, size + 4.0), Sense::hover());
    icon(ui.painter(), kind, r.center(), size, if ui.is_enabled() { FAINT } else { OFF });
}

/// The left of a setting: its icon, then its label over its note. `room` is kept clear for the control, so the note
/// wraps instead of running under it. Returns the label's id.
fn words(ui: &mut Ui, kind: Icon, label: &str, note: &str, room: f32) -> egui::Id {
    lead_icon(ui, kind, 18.0);
    ui.add_space(8.0);
    ui.vertical(|ui| {
        ui.set_max_width((ui.available_width() - room).max(120.0));
        ui.spacing_mut().item_spacing.y = 0.0;
        let id = ui.label(RichText::new(label).size(13.5).family(FontFamily::Name("semi".into())).color(TEXT)).id;
        if !note.is_empty() {
            ui.label(small(note));
        }
        id
    }).inner
}

const ROW: Margin = Margin { left: 0, right: 0, top: 9, bottom: 9 };

/// One setting: icon, label and note on the left, its control on the right.
/// The control gets the label's id for `labelled_by`, so screen readers name it.
pub fn row(ui: &mut Ui, kind: Icon, label: &str, note: &str, control: impl FnOnce(&mut Ui, egui::Id)) {
    Frame::new().inner_margin(ROW).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            let id = words(ui, kind, label, note, 180.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| control(ui, id));
        });
    });
}

/// A setting with more controls than fit beside its text: the controls in a line under it.
pub fn stack_row(ui: &mut Ui, kind: Icon, label: &str, note: &str, controls: impl FnOnce(&mut Ui, egui::Id)) {
    Frame::new().inner_margin(ROW).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let id = ui.horizontal(|ui| words(ui, kind, label, note, 0.0)).inner;
        ui.add_space(6.0);
        controls(ui, id);
    });
}

/// A setting with an on/off switch where the whole row is the button (Fitts's law: a big target). Returns
/// true when it flipped.
pub fn switch_row(ui: &mut Ui, kind: Icon, label: &str, note: &str, on: &mut bool) -> bool {
    let bg = ui.painter().add(egui::Shape::Noop);
    let mut knob = egui::Rect::NOTHING;
    let r = Frame::new().inner_margin(ROW).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            words(ui, kind, label, note, 64.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                knob = ui.allocate_exact_size(SWITCH, Sense::hover()).0;
            });
        });
    });
    switch_under(ui, bg, r.response.rect, r.response.rect.expand2(vec2(10.0, 0.0)), knob, label, on)
}

/// The clicks, hover light and knob of a switch whose whole `rect` is the button.
fn switch_under(ui: &mut Ui, bg: egui::layers::ShapeIdx, rect: egui::Rect, lit: egui::Rect, knob: egui::Rect, label: &str, on: &mut bool) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(("switch", label)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label));
    let flipped = resp.clicked();
    if flipped {
        *on = !*on;
    }
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
    ui.painter().set(bg, egui::Shape::rect_filled(lit, 8.0, CARD_HI.gamma_multiply(hover * 0.6)));
    paint_switch(ui, knob, *on, resp.is_pointer_button_down_on(), resp.id);
    flipped
}

pub const SWITCH: egui::Vec2 = vec2(36.0, 20.0);

/// The switch: the knob shrinks a touch when pressed (anticipation), stretches as it travels (squash and
/// stretch), overshoots and settles (follow through), all eased in and out.
fn paint_switch(ui: &Ui, rect: egui::Rect, on: bool, pressed: bool, id: egui::Id) {
    let ctx = ui.ctx();
    let t = ctx.animate_bool_with_time_and_easing(id.with("knob"), on, dur(0.22), egui::emath::easing::back_out);
    let press = ctx.animate_bool_with_time(id.with("press"), pressed, dur(0.08));
    let fill = ctx.animate_bool_with_time(id.with("fill"), on, dur(0.15));
    let r = rect.height() / 2.0;
    let p = ui.painter();
    let dim = if ui.is_enabled() { 1.0 } else { 0.4 };
    p.rect_filled(rect, r, TRACK.lerp_to_gamma(ACCENT, fill).gamma_multiply(dim));
    p.rect_stroke(rect, r, Stroke::new(1.0, PICKED_EDGE.lerp_to_gamma(ACCENT, fill).gamma_multiply(dim)), egui::StrokeKind::Inside);   // the edge keeps an off switch 3:1
    let travel = (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin();   // biggest mid-way
    let kr = r - 3.0 - press;
    let (w, h) = (kr * (1.0 + 0.35 * travel), kr * (1.0 - 0.1 * travel));
    let x = egui::lerp((rect.left() + r)..=(rect.right() - r), t);
    let knob = egui::Rect::from_center_size(egui::pos2(x, rect.center().y), vec2(w * 2.0, h * 2.0));
    p.rect_filled(knob, h, FAINT.lerp_to_gamma(Color32::from_rgb(18, 18, 18), fill));
}

/// A few choices in one round bar; the white one slides to the new choice. Returns true when the choice changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, label: egui::Id, value: &mut T, options: &[(T, &str)]) -> bool {
    pills(ui, label, value, options, egui::Role::RadioButton)
}

fn pills<T: PartialEq + Copy>(ui: &mut Ui, label: egui::Id, value: &mut T, options: &[(T, &str)], role: egui::Role) -> bool {
    let font = semi_font(12.5);
    let widths: Vec<f32> = options.iter().map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), TEXT).size().x + 22.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 6.0, 32.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, SMALL_ROUND, CONTROL);
    p.rect_stroke(rect, SMALL_ROUND, Stroke::new(1.0, CONTROL_EDGE), egui::StrokeKind::Inside);
    let mut x = rect.left() + 3.0;
    let mut changed = false;
    let mut picked_at = None;
    let mut cells = Vec::new();
    for ((v, l), w) in options.iter().zip(&widths) {
        let cell = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 3.0), vec2(*w, rect.height() - 6.0));
        let resp = ui.interact(cell, label.with(("seg", *l)), Sense::click());
        let on = *value == *v;
        resp.widget_info(|| egui::WidgetInfo::selected(role, ui.is_enabled(), on, *l));
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
        if *value == *v {
            picked_at = Some(cell);
        }
        cells.push((cell, *l, resp.hovered()));
        x += w;
    }
    if let Some(cell) = picked_at {
        let id = label.with("seg-pick");
        let left = ui.ctx().animate_value_with_time(id.with("l"), cell.left(), dur(0.18));
        let width = ui.ctx().animate_value_with_time(id.with("w"), cell.width(), dur(0.18));
        let r = egui::Rect::from_min_size(egui::pos2(left, cell.top()), vec2(width, cell.height()));
        p.rect_filled(r, 3.0, if ui.is_enabled() { ACCENT } else { CONTROL_HI });
    }
    for (cell, l, hovered) in cells {
        let on = picked_at == Some(cell);
        p.text(cell.center(), egui::Align2::CENTER_CENTER, l, font.clone(), if on && ui.is_enabled() { CANVAS } else if on || hovered { TEXT } else { FAINT });
    }
    changed
}

/// A box for a whole number up to `max`, with its unit after it; empty means 0 (off). The number counts once
/// typing is done (Enter or clicking away): while typing 2500 MB the limit would otherwise be 2, 25 and 250 MB
/// for a moment, and clients over those would restart.
pub fn number_box(ui: &mut Ui, label: egui::Id, value: &mut u32, max: u32, unit: &str, empty: &str) {
    ui.label(RichText::new(unit).color(FAINT));
    let draft = label.with("draft");
    let mut text = ui.data(|d| d.get_temp::<String>(draft)).unwrap_or_else(|| if *value == 0 { String::new() } else { value.to_string() });
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(72.0).hint_text(empty).align(egui::Align2::CENTER_CENTER)).labelled_by(label);
    text.retain(|c| c.is_ascii_digit());
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(draft, text));
    } else {
        if r.lost_focus() {
            *value = text.parse::<u32>().unwrap_or(0).min(max);
        }
        ui.data_mut(|d| d.remove::<String>(draft));
    }
}

/// A dropdown's thin down chevron, in place of egui's filled triangle (Doze's).
fn chevron(ui: &Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    let c = rect.center();
    let pts = vec![c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)];
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.4, visuals.fg_stroke.color)));
}

/// A dropdown of fixed choices, for lists too long for `segmented`. Returns true when the choice changed.
pub fn dropdown<T: PartialEq + Copy>(ui: &mut Ui, salt: &str, label: egui::Id, value: &mut T, options: &[(T, String)]) -> bool {
    let shown = options.iter().find(|(v, _)| v == value).map_or(String::new(), |(_, l)| l.clone());
    let mut changed = false;
    let r = egui::ComboBox::from_id_salt(salt).selected_text(shown).width(150.0).icon(chevron).show_ui(ui, |ui| {
        for (v, l) in options {
            changed |= ui.selectable_value(value, *v, l).changed();
        }
    });
    r.response.labelled_by(label);
    changed
}

/// The white button, for the thing to do next.
pub fn primary(ui: &mut Ui, text: &str) -> egui::Response {
    button(ui, None, text, false, true)
}

/// The app's buttons: one size and style, so they line up. They show a spinner while their work runs.
pub fn action(ui: &mut Ui, text: &str, busy: bool) -> egui::Response {
    button(ui, None, text, busy, false)
}

/// A round button with an icon before its words.
pub fn button(ui: &mut Ui, kind: Option<Icon>, text: &str, busy: bool, primary: bool) -> egui::Response {
    paint_button(ui, kind, text, busy, if primary { (ACCENT, Color32::from_rgb(18, 18, 18)) } else { (CONTROL, TEXT) })
}

fn paint_button(ui: &mut Ui, kind: Option<Icon>, text: &str, busy: bool, (fill, ink): (Color32, Color32)) -> egui::Response {
    let enabled = ui.is_enabled();
    let (fill, ink) = if enabled { (fill, ink) } else { (CONTROL, TEXT) };   // egui fades it
    let galley = ui.painter().layout_no_wrap(text.to_string(), semi_font(12.5), ink);
    let lead = if kind.is_some() || busy { 23.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + lead + 26.0).max(64.0), 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let ctx = ui.ctx();
    let press = ctx.animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on(), dur(0.07));
    let hover = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered() && enabled, dur(0.1));
    let body = egui::Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.03 * press));
    ui.painter().rect_filled(body, SMALL_ROUND, fill.lerp_to_gamma(Color32::WHITE, hover * if fill == ACCENT { 0.6 } else { 0.06 }));
    if fill == CONTROL {
        ui.painter().rect_stroke(body, SMALL_ROUND, Stroke::new(1.0, CONTROL_EDGE.lerp_to_gamma(DIM, hover * 0.3)), egui::StrokeKind::Inside);
    }
    let x = rect.center().x - (galley.size().x + lead) / 2.0;
    let mark = egui::pos2(x + 7.0, rect.center().y);
    if busy {
        egui::Spinner::new().size(14.0).color(ink).paint_at(ui, egui::Rect::from_center_size(mark, vec2(14.0, 14.0)));
    } else if let Some(kind) = kind {
        icon(ui.painter(), kind, mark, 15.0, ink);
    }
    ui.painter().galley(egui::pos2(x + lead, rect.center().y - galley.size().y / 2.0), galley, ink);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The "..." button: what's used less, in a menu. `label` is what screen readers call it.
pub fn more_menu(ui: &mut Ui, label: &str, body: impl FnOnce(&mut Ui)) {
    let (rect, resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    ui.painter().circle_filled(rect.center(), 19.0, if resp.hovered() || open { CONTROL_HI } else { CARD_HI });
    icon(ui.painter(), Icon::More, rect.center(), 18.0, TEXT);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.set_width(190.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        body(ui);
    });
}

/// One line of a menu.
pub fn menu_item(ui: &mut Ui, kind: Icon, text: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    if resp.hovered() {
        ui.painter().rect_filled(rect, 12.0, CONTROL_HI);
    }
    icon(ui.painter(), kind, egui::pos2(rect.left() + 18.0, rect.center().y), 18.0, TEXT);
    ui.painter().text(egui::pos2(rect.left() + 38.0, rect.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(14.0), TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A text-only button, for "Later" and "All Accounts" links.
pub fn link(ui: &mut Ui, text: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(RichText::new(text).size(13.0).color(DIM)).sense(Sense::click()));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A round avatar: the Roblox headshot when there is one, else the name's first letter. A green dot at the
/// bottom right while Roblox is running; `ring` is the color behind it, so the dot cuts out cleanly.
pub fn paint_avatar(p: &egui::Painter, pic: Option<&egui::TextureHandle>, name: &str, c: Pos2, size: f32, live: bool, ring: Color32) {
    let rect = egui::Rect::from_center_size(c, vec2(size, size));
    p.circle_filled(c, size / 2.0, CONTROL_HI);
    match pic {
        Some(t) => {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            p.add(egui::epaint::RectShape::filled(rect, size / 2.0, Color32::WHITE).with_texture(t.id(), uv));
        }
        None => {
            let letter: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            p.text(c, egui::Align2::CENTER_CENTER, letter, egui::FontId::new(size * 0.45, FontFamily::Name("semi".into())), DIM);
        }
    }
    if live {
        let d = c + vec2(size * 0.36, size * 0.36);
        p.circle_filled(d, (size * 0.13).clamp(3.0, 9.0) + 2.5, ring);
        p.circle_filled(d, (size * 0.13).clamp(3.0, 9.0), LIVE);
    }
}

pub fn avatar(ui: &mut Ui, pic: Option<&egui::TextureHandle>, name: &str, size: f32, live: bool, ring: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_avatar(ui.painter(), pic, name, rect.center(), size, live, ring);
}

pub fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("dm", &include_bytes!("../assets/fonts/DMSans-Regular.ttf")[..]), ("dm-semi", &include_bytes!("../assets/fonts/DMSans-SemiBold.ttf")[..]),
        ("dm-bold", &include_bytes!("../assets/fonts/DMSans-Bold.ttf")[..]), ("icons", &include_bytes!("../assets/fonts/Phosphor.ttf")[..]),
        ("icons-solid", &include_bytes!("../assets/fonts/PhosphorFill.ttf")[..]),   // the pages, for the chosen one
    ] {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
    }
    let rest = fonts.families.entry(FontFamily::Proportional).or_default();
    rest.insert(0, "dm".into());
    let rest = rest[1..].to_vec();   // egui's own fonts, for letters DM Sans doesn't have
    fonts.families.insert(FontFamily::Name("medium".into()), [vec!["dm-semi".into()], rest.clone()].concat());
    fonts.families.insert(FontFamily::Name("semi".into()), [vec!["dm-semi".into()], rest.clone()].concat());
    fonts.families.insert(FontFamily::Name("bold".into()), [vec!["dm-bold".into()], rest].concat());
    fonts.families.insert(FontFamily::Name("icons".into()), vec!["icons".into()]);
    fonts.families.insert(FontFamily::Name("icons-solid".into()), vec!["icons-solid".into()]);
    ctx.set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
    ctx.set_fonts(fonts);

    // always dark: egui otherwise follows Windows' light mode for its own buttons, boxes and checkboxes
    ctx.set_theme(egui::Theme::Dark);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));   // the title bar too
    let mut v = egui::Visuals::dark();
    // egui's dark-theme edge shading fattens dark text on the white buttons, and hinting snaps letters to whole
    // pixels, which looks jagged at 100% scaling: a middle gamma and no hinting keep every text smooth
    v.text_options.color_transfer_function = egui::epaint::FontColorTransferFunction::Gamma(0.8);
    v.text_options.font_hinting = false;
    v.panel_fill = CANVAS;
    v.disabled_alpha = 0.45;
    v.popup_shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(160) };
    v.window_fill = CONTROL;
    v.window_stroke = Stroke::new(1.0, EDGE);
    v.menu_corner_radius = CornerRadius::same(8);
    v.override_text_color = Some(TEXT);
    v.extreme_bg_color = CONTROL;   // text boxes
    v.selection.bg_fill = Color32::from_rgb(70, 70, 70);
    v.selection.stroke = Stroke::new(1.0, TEXT);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(SMALL_ROUND);
        w.bg_stroke = Stroke::new(1.0, CONTROL_EDGE);
        w.weak_bg_fill = CONTROL;
    }
    v.widgets.inactive.bg_fill = CONTROL;   // checkboxes
    v.widgets.hovered.weak_bg_fill = CONTROL_HI;
    v.widgets.hovered.bg_fill = CONTROL_HI;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
    });
}
