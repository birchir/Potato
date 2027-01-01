//! Playing an alt inside Potato: its screen fills the page, and the others are one click away.
use super::*;
use crate::stage::Link;

impl App {
    /// Show an alt's page. Back goes to where it was opened from.
    pub(super) fn play(&mut self, name: String) {
        if !matches!(self.page, Page::Play(_)) {
            self.back = self.page.clone();
        }
        self.page = Page::Play(name);
    }

    pub(super) fn play_page(&mut self, ui: &mut Ui, e: &mut Engine, name: &str) {
        ui.ctx().request_repaint_after(Duration::from_secs(1));   // keeps the stage told it's still on screen (stage::FORGET)
        let open: Vec<(String, Option<Link>)> = self.wins.iter().filter_map(|w| match &w.kind {
            Kind::Rdp(n) if w.link.is_some() => Some((n.clone(), w.link)),
            _ => None,
        }).collect();
        let mut names: Vec<String> = open.iter().map(|(n, _)| n.clone()).collect();
        if !names.iter().any(|n| n == name) {
            names.push(name.into());   // still opening: already in its own place, so it doesn't jump once it's open
            let accounts = &e.rdp.lock().unwrap().accounts;
            names.sort_by_key(|n| crate::preview::place(n, accounts));
        }
        let link = open.iter().find(|(n, _)| n == name).and_then(|(_, l)| *l);
        let size = e.config.rdp_size(name);
        let full = ui.available_rect_before_wrap();
        let head = egui::Rect::from_min_size(full.min + vec2(14.0, 8.0), vec2(full.width() - 28.0, 36.0));
        let mut go = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(head).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            if action(ui, "Back", false).clicked() {
                self.page = self.back.clone();
            }
            ui.add_space(6.0);
            if names.len() > 1 {
                egui::ScrollArea::horizontal().max_width(ui.available_width() - 340.0).id_salt("alts").show(ui, |ui| {
                    let mut at = names.iter().position(|n| n == name).unwrap_or(usize::MAX);
                    let options: Vec<(usize, &str)> = names.iter().map(String::as_str).enumerate().collect();
                    if segmented(ui, egui::Id::unique("play-alt"), &mut at, &options) {
                        go = names.get(at).cloned();
                    }
                });
            } else {
                ui.label(semi(name, 15.0).color(TEXT));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let sure = self.confirm_disconnect.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
                if link.is_some() && action(ui, if sure { "Click Again" } else { "Disconnect" }, false).on_hover_text("Macros in it stop, and its Roblox can crash. To only hide it, click Back").clicked() {
                    self.confirm_disconnect = (!sure).then(Instant::now);
                    if sure {
                        self.stage.close(name);
                        self.page = self.back.clone();
                    }
                }
                if link.is_some() && action(ui, "Move Out", false).on_hover_text("Gives this alt its own window. It stays connected and its Roblox keeps running, but it uses more CPU than inside Potato").clicked() {
                    self.stage.out(name);
                    self.page = self.back.clone();
                }
                let mine = || e.clients.iter().filter(|c| c.user.eq_ignore_ascii_case(name));
                if mine().next().is_some() {
                    ui.add_space(4.0);
                    let cpu: f32 = mine().filter_map(|c| e.cpu_pct.get(&c.pid)).sum();
                    ui.label(RichText::new(format!("{}  {cpu:.0}%", gb(mine().map(|c| c.ram).sum()))).font(mono(12.0)).color(DIM));
                }
            });
        });
        let room = egui::Rect::from_min_max(egui::pos2(full.left() + 14.0, head.bottom() + 8.0), full.max - vec2(14.0, 14.0));
        ui.painter().rect_filled(room, 8.0, Color32::BLACK);
        let word = match link {
            None => Some("Opening"),
            Some(l) => l.word(),
        };
        if word.is_none() && self.asking.is_empty() {   // the alt's own window would cover the password box
            let ppp = ui.ctx().pixels_per_point();
            let px = [room.left(), room.top(), room.right(), room.bottom()].map(|v| (v * ppp) as i32);
            if let Some((at, _)) = crate::preview::fit(px, px, (size.0 as i32, size.1 as i32)) {
                self.stage.play(name, at);
            }
            crate::preview::stand_in(ui, name, room);
        } else {
            self.stage.leave();
        }
        if let Some(word) = word {
            let closed = link.is_none() && self.opened.as_ref().is_none_or(|(n, t)| n != name || t.elapsed() > Duration::from_secs(15));
            let stopped = closed || matches!(link, Some(Link::Stuck | Link::Refused));
            let note = match link {
                Some(Link::Refused) => "Its saved password is missing or wrong",
                Some(Link::Stuck) => "Potato already tried to fix it. Restarting closes everything open in it",
                _ => "",
            };
            let middle = egui::Rect::from_center_size(room.center(), vec2(room.width().min(460.0), 130.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(middle).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
                ui.label(semi(if closed { "Not Open" } else { word }, 16.0).color(TEXT));
                ui.label(small(note));
                ui.add_space(10.0);
                if !stopped {
                    ui.spinner();
                } else if link == Some(Link::Stuck) {
                    if primary(ui, "Restart Alt").clicked() {
                        self.stage.close(name);
                        self.opened = Some((name.into(), Instant::now()));
                        let n = name.to_string();
                        engine::refresh_rdp(e.rdp.clone(), Some("again"), move || crate::rdp::restart_alt(&n, size));
                    }
                } else if link == Some(Link::Refused) {
                    if primary(ui, "Type Its Password").clicked() {
                        self.ask_password(name, Then::Open);
                    }
                } else if primary(ui, if closed { "Open" } else { "Try Again" }).clicked() {
                    self.stage.close(name);
                    self.open_alts(e, vec![name.to_string()]);
                }
            });
        }
        if let Some(n) = go {
            self.play(n);
        }
    }
}
