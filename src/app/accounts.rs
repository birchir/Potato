//! Accounts: the list, and the settings of one account.
use super::*;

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
/// Where each column of the Accounts list starts, for its titles and its rows. The Windows name and the Roblox name
/// each have their own, so nobody mixes them up.
struct AccountColumns {
    windows: f32,
    roblox: f32,
    playing: f32,
    /// 0 when the list is too narrow for it
    playing_w: f32,
    /// its right edge
    ram: f32,
}

impl AccountColumns {
    fn of(rect: egui::Rect) -> AccountColumns {
        let windows = rect.left() + 12.0;
        let ram = rect.right() - 12.0 - SWITCH.x - 14.0;
        let end = ram - 66.0;
        let roblox = windows + ((end - windows) * 0.34).clamp(144.0, 210.0);
        let playing_w = if rect.width() > 540.0 { (end - roblox) * 0.42 } else { 0.0 };
        AccountColumns { windows, roblox, playing: end - playing_w, playing_w, ram }
    }
}

/// What a Windows account is, under its name.
fn windows_kind(e: &Engine, sid: &str, name: &str) -> &'static str {
    if sid == e.me {
        "You're on it now"
    } else if e.rdp.lock().unwrap().accounts.iter().any(|a| a.eq_ignore_ascii_case(name)) {
        "RDP"
    } else {
        "On this PC"
    }
}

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

impl App {
    /// Like Linear: every account in a list on the left, grouped by what it's doing, and the chosen one's settings
    /// beside it. An account's Roblox accounts come after it when there are several (Roblox Account Manager).
    pub(super) fn accounts_page(&mut self, ui: &mut Ui, e: &mut Engine) {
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
        page_head(ui, "Accounts", &format!("{} on this PC with Roblox", plural(e.profiles.len(), "Windows account", "Windows accounts")), |_| {});
        let full = egui::Rect::from_min_max(egui::pos2(full.left(), ui.cursor().top()), full.max);
        let side = (full.width() * if full.width() < 900.0 { 0.42 } else { 0.47 }).clamp(330.0, 580.0);
        let list = egui::Rect::from_min_max(full.min, egui::pos2(full.right() - side - GAP, full.bottom()));
        let panel = egui::Rect::from_min_max(egui::pos2(full.right() - side, full.top()), full.max);
        boxed(ui.painter(), list);
        boxed(ui.painter(), panel);
        ui.scope_builder(egui::UiBuilder::new().max_rect(list.shrink(10.0)), |ui| {
            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
            let c = AccountColumns::of(head);
            let titles = [(c.windows + 28.0, "Windows Account"), (c.roblox, "Roblox Account"), (c.playing, if c.playing_w > 0.0 { "Playing" } else { "" })];
            for (x, title) in titles {
                ui.painter().text(egui::pos2(x, head.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(12.0), FAINT);
            }
            ui.painter().text(egui::pos2(c.ram, head.center().y), egui::Align2::RIGHT_CENTER, "RAM", egui::FontId::proportional(12.0), FAINT);
            ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, LINE));
            egui::ScrollArea::vertical().id_salt("accounts").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                self.account_list(ui, e, &rows, &chosen);
            });
        });
        // an inspector pane beside the list, like a file manager's details pane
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
                // the Roblox side of the row: a name, or what's there instead of one
                let (roblox, signed_in) = match row.id {
                    Some(id) => (self.avatars.username(&key).unwrap_or_else(|| format!("Roblox {id}")), true),
                    None if child => ("Not in a game yet".to_string(), false),
                    None if row.pids.len() > 1 => (plural(row.pids.len(), "account", "accounts"), false),
                    None => self.avatars.username(&row.windows).map_or(("Not signed in".to_string(), false), |u| (u, true)),
                };
                let name = if child { roblox.clone() } else { row.windows.clone() };
                let doing = if clients.is_empty() { String::new() } else { self.playing(e, &clients) };
                let pic = self.avatars.texture(ui.ctx(), &key);
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if child { 42.0 } else { 54.0 }), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, me == chosen, &name));
                let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), dur(0.1));
                let p = ui.painter();
                p.rect_filled(rect, 8.0, if me == chosen { CARD_HI } else { PICKED.gamma_multiply(hover) });
                let c = AccountColumns::of(rect);
                let y = rect.center().y;
                if !child {
                    icon(p, Icon::Desktop, egui::pos2(c.windows + 9.0, y), 18.0, DIM);
                    let room = c.roblox - c.windows - 40.0;
                    line_at(p, egui::pos2(c.windows + 28.0, y - 9.0), &row.windows, semi_font(14.0), TEXT, room);
                    line_at(p, egui::pos2(c.windows + 28.0, y + 9.0), windows_kind(e, &row.sid, &row.windows), egui::FontId::proportional(12.5), FAINT, room);
                }
                let mut x = c.roblox;
                if signed_in {
                    paint_avatar(p, pic.as_ref(), &roblox, egui::pos2(x + 14.0, y), 28.0, false, CARD);
                    x += 38.0;
                }
                let room = c.playing - x - 10.0;
                let ink = if signed_in { TEXT } else { FAINT };
                let font = if signed_in { semi_font(14.0) } else { egui::FontId::proportional(13.0) };
                if c.playing_w > 0.0 || doing.is_empty() {
                    line_at(p, egui::pos2(x, y), &roblox, font, ink, room);
                    line_at(p, egui::pos2(c.playing, y), &doing, egui::FontId::proportional(13.0), DIM, c.playing_w);
                } else {   // no column for the game: under the name
                    line_at(p, egui::pos2(x, y - 9.0), &roblox, font, ink, room);
                    line_at(p, egui::pos2(x, y + 9.0), &doing, egui::FontId::proportional(12.5), FAINT, room);
                }
                if !clients.is_empty() {
                    p.text(egui::pos2(c.ram, y), egui::Align2::RIGHT_CENTER, gb(ram), mono(12.0), DIM);
                }
                if !child {   // reads to screen readers
                    ui.interact(egui::Rect::from_min_size(egui::pos2(x, y - 8.0), vec2(room.max(1.0), 16.0)), resp.id.with("roblox"), Sense::hover())
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Roblox Account: {roblox}")));
                }
                let mut on = e.config.account(&row.sid).on;
                let knob = egui::Rect::from_center_size(egui::pos2(rect.right() - 12.0 - SWITCH.x / 2.0, y), SWITCH);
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
        let who = match self.avatars.username(&profile.name) {
            _ if running > 1 => plural(running, "account open", "accounts open"),
            Some(u) => u,
            None => "Not signed in".into(),
        };
        let kind = match windows_kind(e, sid, &profile.name) { "RDP" => "Windows account (RDP)", _ => "Windows account" };
        account_head(ui, None, &profile.name, kind, running > 0, |ui| {
            if e.profiles.len() > 1 {
                copy = button(ui, Some(Icon::Copy), match ui.available_width() { w if w < 135.0 => "Copy", w if w < 260.0 => "Copy To All", _ => "Copy To Every Account" }, false, false).on_hover_text("Gives every account these settings").clicked();
            }
        });
        ui.spacing_mut().item_spacing.y = 4.0;
        fact(ui, "Roblox Account", &who);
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
            ui.label(semi("Makes Roblox Lighter", 15.0).color(TEXT));
            switch_row(ui, Icon::Picture, "Lowest Graphics", "Roblox's graphics slider all the way down", &mut a.plan.lowest_graphics);
            switch_row(ui, Icon::PictureOff, "Even Lower Graphics", "Blurry textures, no grass, no shadows, a plain grey sky", &mut a.plan.ultra_low);
            split(ui);
            ui.label(semi("Window And Sound", 15.0).color(TEXT));
            switch_row(ui, Icon::Maximize, "Open Maximized", "Roblox fills the screen but keeps its title bar", &mut a.plan.maximized);
            switch_row(ui, Icon::Mute, "Mute", "No sound from this account's Roblox", &mut a.mute);
            split(ui);
            ui.label(semi("If Roblox Closes Or Fills Up", 15.0).color(TEXT));
            switch_row(ui, Icon::Restart, "Rejoin After A Crash", "Opens Roblox again in the same server if it closes by itself. Leave off if a macro does this", &mut a.rejoin_crashed);
            row(ui, Icon::Ram, "Restart If It Uses Too Much RAM", "Restarts Roblox into the same server past this much. Empty for never", |ui, id| {
                number_box(ui, id, &mut a.ram_limit_mb, 99_999, "MB", "Never");
            });
            split(ui);
            ui.label(semi("How Many Roblox", 15.0).color(TEXT));
            let mut one = a.max_clients > 0;
            if switch_row(ui, Icon::Window, "Only One Roblox At A Time", "If a second Roblox opens on this account, the older one closes", &mut one) {
                a.max_clients = one as u32;
                a.multi_roblox &= !one;
            }
            if switch_row(ui, Icon::Windows, "Multiple Roblox At Once", "Open as many Roblox as you want on this account. Close every Roblox before turning it on", &mut a.multi_roblox) && a.multi_roblox {
                a.max_clients = 0;
            }
            split(ui);
            slower_title(ui);
            row(ui, Icon::Video, "FPS Cap", "The most FPS Roblox can reach. Empty for no cap", |ui, id| {
                let text = self.fps_text.entry(sid.to_string()).or_insert_with(|| a.plan.fps_cap.map_or(String::new(), |f| f.to_string()));
                ui.label(RichText::new("FPS").color(FAINT));
                let r = ui.add(egui::TextEdit::singleline(text).desired_width(64.0).hint_text("No Cap").align(egui::Align2::CENTER_CENTER)).labelled_by(id);
                if r.changed() {
                    text.retain(|c| c.is_ascii_digit());   // "60fps", "60 FPS" and "60" all work
                    text.truncate(3);
                    a.plan.fps_cap = text.parse::<u32>().ok().filter(|f| *f > 0);
                }
            });
            cpu_rows(ui, &mut a);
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
        account_head(ui, pic.as_ref(), &name, "Roblox account", !clients.is_empty(), |_| {});
        ui.spacing_mut().item_spacing.y = 4.0;
        fact(ui, "Windows Account", &windows);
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
            slower_title(ui);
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
}
