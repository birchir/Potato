//! preview.rs faked for the demo build: two open Remote Desktops and one Roblox window, drawn as placeholders.

pub use crate::preview_shared::*;

/// The first alt is open in Windows' own Remote Desktop (tests/window.rs turns it on).
pub static OUTSIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn windows(accounts: &[String]) -> Vec<Win> {
    let outside = |i| i == 0 && OUTSIDE.load(std::sync::atomic::Ordering::Relaxed);
    let mut out: Vec<Win> = accounts.iter().take(2).enumerate()
        .map(|(i, n)| Win { hwnd: 10 + i as isize, pid: 2000 + i as u32, kind: Kind::Rdp(n.clone()), minimized: false, outside: outside(i), ours: false, link: (!outside(i)).then_some(crate::stage::Link::On) }).collect();
    out.push(Win { hwnd: 99, pid: 1001, kind: Kind::Roblox, minimized: false, outside: false, ours: false, link: None });
    out
}

pub fn name_rdp_windows(_: &[String]) {}

pub fn viewer_pids() -> Vec<u32> {
    Vec::new()
}

pub fn focus(_: isize) {}

pub struct Thumbs;

impl Thumbs {
    pub fn new(_: Option<isize>) -> Thumbs {
        Thumbs
    }

    pub fn show(&mut self, _: isize, _: Px, _: Px) -> bool {
        false
    }

    pub fn end_frame(&mut self) {}
}

/// A picture in place of the live one: `potato-demo/<name>.png` in the temp folder (tests/window.rs puts them there).
pub fn stand_in(ui: &eframe::egui::Ui, name: &str, rect: eframe::egui::Rect) {
    use eframe::egui;
    let id = egui::Id::unique(("stand-in", name));
    let tex = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)).or_else(|| {
        let img = crate::avatars::decode(&std::fs::read(std::env::temp_dir().join("potato-demo").join(format!("{name}.png"))).ok()?)?;
        let t = ui.ctx().load_texture(name, img, egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        Some(t)
    });
    if let Some(t) = tex {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(t.id(), rect, uv, egui::Color32::WHITE);
    }
}
