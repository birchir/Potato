//! Overview: PC numbers, the live preview, the graph and who is playing.
use super::*;

/// How far apart the rows of Playing Now are; the graph beside it is as tall as five.
const PLAYING_ROW: f32 = 50.0;

/// Measured with a picture that never stops moving (docs/benchmarks.md): about 2% of one core more than hidden.
const PREVIEW_COST: &str = "Previews use about 2% of a CPU core per alt";

/// Every Roblox's CPU use together, in percent of the whole PC.
fn roblox_cpu(e: &Engine) -> f32 {
    (e.cpu_pct.values().sum::<f32>().clamp(0.0, 100.0) + 0.0).round()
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
    /// A dashboard: the actions under the title, the numbers, every window live, the PC's graph, and who's playing.
    pub(super) fn overview_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let mut users: Vec<&str> = e.clients.iter().map(|c| c.sid.as_str()).collect();
        users.sort();
        users.dedup();
        let say = if e.clients.is_empty() { "Potato starts working when Roblox opens".to_string() } else { format!("{} open on {}", plural(e.clients.len(), "Roblox", "Roblox"), plural(users.len(), "account", "accounts")) };
        page_head(ui, "Overview", &say, |ui| {
            let busy = *self.busy.lock().unwrap();
            if button(ui, Some(Icon::Broom), "Free Roblox RAM", busy == Some("trim"), true).on_hover_text("Frees the RAM every Roblox isn't using right now").clicked() {
                self.run_action("trim", ui.ctx(), |e| e.trim_all(true));
            }
            if button(ui, Some(Icon::Ram), "Free PC RAM", busy == Some("clean"), false).on_hover_text("Frees the RAM every program on this PC isn't using right now").clicked() {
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
            self.graph_card(ui, e);
            self.playing_card(ui, e, usize::MAX);
        } else {
            let side = (avail * 0.36).clamp(320.0, 460.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(avail - side - GAP);
                    self.graph_card(ui, e);
                });
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.playing_card(ui, e, 5);
                });
            });
        }
        self.live_card(ui, e);
    }

    /// The numbers under the title: Roblox's RAM and CPU, the PC's RAM and what Potato freed.
    fn numbers(&self, ui: &mut Ui, e: &Engine) {
        let ram: u64 = e.clients.iter().map(|c| c.ram).sum();
        let (used, total) = e.memory;
        // counts to the new value instead of jumping (follow through)
        let shown = ui.ctx().animate_value_with_time(egui::Id::unique("ram-used"), used as f32, dur(0.6)) as u64;
        let each = if e.clients.is_empty() { "Nothing open".into() } else { format!("{} each", gb(ram / e.clients.len() as u64)) };
        let [ram_art, cpu_art, case_art, brush_art] = self.parts.each_ref().map(Option::as_ref);
        stats(ui, &[
            Stat { name: "Roblox RAM", value: gb(ram), note: each, good: false, art: ram_art },
            Stat { name: "Roblox CPU", value: format!("{:.0}%", roblox_cpu(e)), note: "Of the whole PC".into(), good: false, art: cpu_art },
            Stat { name: "PC RAM In Use", value: gb(shown), note: format!("Of {}", gb(total)), good: false, art: case_art },
            Stat { name: "Freed By Potato", value: gb(e.freed), note: if e.freed > 0 { "Since it opened".into() } else { "Nothing yet".into() }, good: e.freed > 0, art: brush_art },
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
        let (mut open, mut set_up, mut move_in, mut show) = (None, false, false, None);
        let outside: Vec<(String, crate::preview::Win)> = if e.config.own_windows { Vec::new() } else {
            self.wins.iter().filter(|w| w.outside).filter_map(|w| match &w.kind {
                Kind::Rdp(n) if accounts.contains(n) => Some((n.clone(), w.clone())),
                _ => None,
            }).collect()
        };
        let mut hide = e.config.hide_previews;
        // pictures fill the row; each size has fewer across than the one below it, so all three always differ
        let (gap, avail) = (16.0, ui.available_width() - PAD * 2.0);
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
            if hide {
                if action(ui, "Show Previews", false).clicked() {
                    hide = false;
                }
                ui.label(crate::widgets::small(PREVIEW_COST));
                return;
            }
            if action(ui, "Hide Previews", false).on_hover_text(format!("{PREVIEW_COST}. Your alts keep running")).clicked() {
                hide = true;
            }
            ui.add_space(6.0);
            picked = segmented(ui, id, &mut size, &[(SMALL, "Small"), (MEDIUM, "Medium"), (LARGE, "Large")]);
        }, |ui| {
            if tiles.is_empty() && closed.is_empty() {
                empty(ui, Icon::Desktop, "Nothing Open Yet", "Open Roblox, or add an alt on the RDPs page, and it shows up here live");
                ui.vertical_centered(|ui| set_up = primary(ui, "Set Up My Alts").clicked());
            }
            if !outside.is_empty() {
                ui.horizontal(|ui| {
                    let what = if let [(n, _)] = &outside[..] { n.clone() } else { format!("{} Alts", outside.len()) };
                    let moving = self.moving.len() + self.moved.is_some() as usize;
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.add_enabled_ui(moving == 0, |ui| move_in = button(ui, None, &if moving > 0 { format!("Moving, {moving} Left") } else { format!("Move {what} Into Potato") }, moving > 0, true).clicked());
                    ui.label(crate::widgets::small("Makes your whole PC faster: alts used less than half the CPU in our tests. Each one reconnects for about a second"));
                });
                ui.add_space(8.0);
            }
            if e.config.hide_previews {
                ui.horizontal_wrapped(|ui| {
                    for t in &tiles {
                        if button(ui, None, &format!("Show {}", t.name), false, false).clicked() {
                            show = t.win.clone().map(|w| (w, t.name.clone()));
                        }
                    }
                });
            }
            let w = ((avail - gap * (cols - 1) as f32) / cols as f32).floor();
            for (i, row) in tiles.chunks(cols).enumerate().filter(|_| !e.config.hide_previews) {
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
        e.config.hide_previews = hide;
        if move_in {
            self.move_in(outside);
        }
        if let Some((win, name)) = show {
            self.show_window(&win, name);
        }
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
        if set_up {
            self.back = self.page.clone();
            self.page = Page::Setup;
        }
    }

    /// What Roblox uses of the whole PC over the last minute, its CPU or its RAM. As tall as the list beside it.
    fn graph_card(&mut self, ui: &mut Ui, e: &Engine) {
        let (used, total) = e.memory;
        let points = self.live.lock().unwrap().clone();
        let now = Instant::now();
        let of = |f: fn(&crate::live::Point) -> f32| -> Vec<(f32, f32)> { points.iter().map(|p| ((now - p.at).as_secs_f32(), f(p))).collect() };
        let mine = |f: fn(&crate::live::Roblox) -> f32| -> Vec<(f32, f32)> { points.iter().filter_map(|p| Some(((now - p.at).as_secs_f32(), f(p.roblox.as_ref()?)))).collect() };
        let mut ram = self.graph_ram;
        let lines = if ram {
            let roblox: u64 = e.clients.iter().map(|c| c.ram).sum();
            [("Roblox", gb(roblox), mine(|r| r.ram)), ("Whole PC", gb(used), of(|p| p.ram))]
        } else {
            let pc = points.last().map_or(0.0, |p| p.cpu) * 100.0;
            [("Roblox", format!("{:.0}%", roblox_cpu(e)), mine(|r| r.cpu)), ("Whole PC", format!("{pc:.0}%"), of(|p| p.cpu))]
        };
        let [a, b] = lines.map(|(name, now, vals)| Line { name, now, vals, ink: if name == "Roblox" { TEXT } else { FAINT } });
        let note = if ram { format!("Of {}", gb(total)) } else { "Last minute".into() };
        let name = if ram { "RAM" } else { "CPU" };
        card_with(ui, "Usage", &note, |ui| {
            let id = ui.scope_id().with("graph");
            segmented(ui, id, &mut ram, &[(false, "CPU"), (true, "RAM")]);
        }, |ui| graph(ui, name, &[a, b], crate::live::SPAN.as_secs_f32(), PLAYING_ROW * 5.0 - 26.0));
        self.graph_ram = ram;
    }

    /// Everyone playing, the heaviest first: avatar, name, game and RAM, and their CPU. A click opens its settings.
    /// Shows the first `most`; See All opens the Accounts page.
    fn playing_card(&mut self, ui: &mut Ui, e: &Engine, most: usize) {
        let mut clients: Vec<&crate::system::Client> = e.clients.iter().collect();
        clients.sort_by_key(|c| std::cmp::Reverse(c.ram));
        let note = if clients.is_empty() { String::new() } else { format!("{} playing", clients.len()) };
        let more = clients.len().saturating_sub(most);
        let mut all = false;
        card_with(ui, "Playing Now", &note, |ui| {
            if more > 0 {
                all = link(ui, "See All").clicked();
                ui.add_space(6.0);
            }
        }, |ui| {
            if clients.is_empty() {
                empty(ui, Icon::People, "Nobody Is Playing", "Each Roblox shows its game, RAM and CPU here");
                return;
            }
            // a table, like Task Manager: the columns named once at the top, the numbers lined up under them
            let (fps_x, ram_x, cpu_x) = (ui.available_width() - 128.0, ui.available_width() - 56.0, ui.available_width());
            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
            let small = mono(11.0);
            ui.painter().text(head.left_center(), egui::Align2::LEFT_CENTER, "Account", small.clone(), FAINT);
            ui.painter().text(egui::pos2(head.left() + ram_x, head.center().y), egui::Align2::RIGHT_CENTER, "RAM", small.clone(), FAINT);
            ui.painter().text(egui::pos2(head.left() + fps_x, head.center().y), egui::Align2::RIGHT_CENTER, "FPS", small.clone(), FAINT);
            ui.painter().text(egui::pos2(head.left() + cpu_x, head.center().y), egui::Align2::RIGHT_CENTER, "CPU", small, FAINT);
            for c in clients.into_iter().take(most) {
                let (name, key) = self.client_name(e, c);
                let doing = self.playing(e, &[c]);
                let pic = self.avatars.texture(ui.ctx(), &key);
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PLAYING_ROW - 4.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} Settings")));
                let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
                let p = ui.painter();
                p.hline(rect.x_range(), rect.top() - 3.0, Stroke::new(1.0, LINE));
                p.rect_filled(rect.expand2(vec2(6.0, -1.0)), 4.0, CARD_HI.gamma_multiply(hover));
                paint_avatar(p, pic.as_ref(), egui::pos2(rect.left() + 14.0, rect.center().y), 28.0, false, CANVAS);
                let words = fps_x - 74.0;
                let game = if doing == "Playing" { "Open".to_string() } else { doing };
                let on = if name == c.user { String::new() } else { format!(", on {}", c.user) };
                line_at(p, egui::pos2(rect.left() + 38.0, rect.center().y - 8.0), &name, semi_font(13.5), TEXT, words);
                line_at(p, egui::pos2(rect.left() + 38.0, rect.center().y + 9.0), &format!("{game}{on}"), egui::FontId::proportional(12.0), FAINT, words);
                let cpu = e.cpu_pct.get(&c.pid).copied().unwrap_or(0.0).max(0.0);
                let fps = e.fps.get(&c.pid).map_or("-".into(), |f| format!("{f:.0}"));
                p.text(egui::pos2(rect.left() + fps_x, rect.center().y), egui::Align2::RIGHT_CENTER, fps, mono(12.0), TEXT);
                p.text(egui::pos2(rect.left() + ram_x, rect.center().y), egui::Align2::RIGHT_CENTER, gb(c.ram), mono(12.0), DIM);
                p.text(egui::pos2(rect.left() + cpu_x, rect.center().y), egui::Align2::RIGHT_CENTER, format!("{cpu:.0}%"), mono(12.0), DIM);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.page = Page::Account(c.sid.clone());
                }
            }
        });
        if all {
            self.page = Page::Accounts;
        }
    }

    /// A client's name and avatar key: its Roblox account once known (several can share a Windows user),
    /// otherwise its Windows user.
    fn client_name(&self, e: &Engine, c: &crate::system::Client) -> (String, String) {
        e.roblox_ids.get(&c.pid)
            .and_then(|id| self.avatars.username(&crate::avatars::user_key(*id)).map(|u| (u, crate::avatars::user_key(*id))))
            .unwrap_or_else(|| (c.user.clone(), c.user.clone()))
    }

    fn show_window(&mut self, win: &crate::preview::Win, name: String) {
        if win.link.is_some() { self.play(name) } else { crate::preview::focus(win.hwnd) }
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
        let (rect, _) = ui.allocate_exact_size(vec2(w, (w * 9.0 / 16.0).floor() + 36.0), Sense::hover());
        let pic = egui::Rect::from_min_size(rect.min, vec2(w, rect.height() - 36.0));
        let bar = egui::Rect::from_min_max(egui::pos2(rect.left(), pic.bottom()), rect.max);
        let resp = ui.interact(pic, ui.scope_id().with(("tile", &t.name, t.pid)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("Picture Of {}", t.name)));
        ui.painter().rect_filled(pic, 8.0, Color32::BLACK);
        let word = match &t.win {
            Some(win) if !win.minimized => {
                let ppp = ui.ctx().pixels_per_point();
                let px = |r: egui::Rect| [(r.left() * ppp) as i32, (r.top() * ppp) as i32, (r.right() * ppp) as i32, (r.bottom() * ppp) as i32];
                if !self.asking.is_empty() || !self.thumbs.show(win.hwnd, px(pic), px(ui.clip_rect())) {
                    crate::preview::stand_in(ui, &t.name, pic);
                }
                if win.link.is_some() && ui.is_rect_visible(pic) {
                    self.stage.seen(&t.name);   // its picture only has to be fresh while someone can see it
                }
                win.link.and_then(crate::stage::Link::word)
            }
            _ => Some("Minimized"),
        };
        if let Some(word) = word {
            let stuck = t.win.as_ref().and_then(|w| w.link).is_some_and(|l| matches!(l, crate::stage::Link::Stuck | crate::stage::Link::Refused));
            ui.painter().text(pic.center(), egui::Align2::CENTER_CENTER, word, egui::FontId::proportional(13.0), if stuck { BAD_TEXT } else { FAINT });
        }
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
        ui.painter().rect_stroke(pic, 8.0, Stroke::new(1.0, TEXT.gamma_multiply(hover)), egui::StrokeKind::Inside);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && let Some(win) = &t.win {
            self.show_window(win, t.name.clone());
        }
        {
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(2.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            ui.spacing_mut().item_spacing.x = 12.0;
            if let Some(u) = &t.user && !pids.is_empty() {
                if w > 180.0 && link(ui, "Free RAM").on_hover_text("Frees the RAM this Roblox isn't using right now").clicked() {
                    act = Some(match t.pid {
                        Some(pid) => ("trim-pid", format!("{pid} {}", t.name)),
                        None => ("trim", u.clone()),
                    });
                }
                ui.label(RichText::new(gb(ram)).font(mono(12.0)).color(DIM));
                let fps: f32 = pids.iter().filter_map(|p| e.fps.get(p)).sum();
                if fps > 0.0 {
                    ui.label(RichText::new(format!("{fps:.0} FPS")).font(mono(12.0)).color(TEXT)).on_hover_text("Frames Roblox really shows each second");
                }
                if w > 300.0 {
                    ui.label(RichText::new(format!("{cpu:.0}%")).font(mono(12.0)).color(DIM));
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(semi(&t.name, 13.5).color(TEXT)).truncate());
            });
        }
        act
    }
}
