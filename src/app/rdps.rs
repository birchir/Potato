//! RDPs: alts, their private servers and Remote Desktop repairs.
use super::*;

impl App {
    /// Windows undid Multiple RDPs (an update put its own file back): say so on
    /// every page, with the fix.
    pub(super) fn rdp_banner(&mut self, ui: &mut Ui, e: &Engine) {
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

    /// Open alts, inside Potato unless the setting says otherwise. One alone is shown right away.
    pub(super) fn open_alts(&mut self, e: &mut Engine, names: Vec<String>) {
        for name in &names {
            if let Err(m) = crate::rdp::open(name, e.config.rdp_size(name)) {
                e.note = m;
                return;
            }
        }
        if let [name] = &names[..] {
            self.opened = Some((name.clone(), Instant::now()));
            if !e.config.own_windows {
                self.play(name.clone());
            }
        }
    }

    /// Bring alts open in Windows' own Remote Desktop into Potato. They stay signed in with everything running.
    pub(super) fn move_in(&mut self, e: &mut Engine, alts: Vec<(String, u32)>) {
        for (name, pid) in alts {
            // without a saved password Potato couldn't open it again, so its window is left alone
            if crate::system::read_rdp_login(&crate::rdp::address(&name)).is_none_or(|(_, pass)| pass.is_empty()) {
                e.note = format!("Potato doesn't have {name}'s password. Type it under New Alt on the RDPs page first");
                continue;
            }
            if crate::system::close(pid) && let Err(m) = crate::rdp::open(&name, e.config.rdp_size(&name)) {
                e.note = m;
            }
        }
    }

    /// RDP alts: how many this PC can run, Multiple RDPs, each alt, and adding new ones.
    pub(super) fn rdp_page(&mut self, ui: &mut Ui, e: &mut Engine) {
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
                if button(ui, Some(Icon::Wrench), "Set Up", false, false).on_hover_text("Step by step: the PC, the alts, and signing each one in to Roblox").clicked() {
                    self.back = self.page.clone();
                    self.page = Page::Setup;
                }
                let closed = r.accounts.iter().filter(|a| !self.wins.iter().any(|w| w.kind == Kind::Rdp((*a).clone()))).count();
                if r.accounts.len() > 1 && closed > 0 {
                    open_all = button(ui, Some(Icon::Windows), &format!("Open The Other {closed}"), false, false).clicked();
                }
            }
        });
        tabs(ui, &mut self.rdp_tab, &["Alts", "Private Servers", "Multiple RDPs", "Lag And Picture"]);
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
                let (size_w, start_w, end_w) = if full < 760.0 { (300.0, 104.0, 136.0) } else { (336.0, 130.0, 160.0) };
                let name_w = full - size_w - start_w - end_w;
                let (head, _) = ui.allocate_exact_size(vec2(full, 26.0), Sense::hover());
                for (x, t) in [(0.0, "Alt"), (name_w, "Size"), (name_w + size_w, "Opens By Itself")] {
                    ui.painter().text(egui::pos2(head.left() + x, head.center().y), egui::Align2::LEFT_CENTER, t, mono(11.0), FAINT);
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                for name in &r.accounts {
                    let win = self.wins.iter().find(|w| w.kind == Kind::Rdp(name.clone())).map(|w| (w.hwnd, w.link.is_some()));
                    let pic = self.avatars.texture(ui.ctx(), name);
                    let (rect, _) = ui.allocate_exact_size(vec2(full, 72.0), Sense::hover());
                    let mid = rect.center().y;
                    let p = ui.painter().clone();
                    p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, LINE));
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
                            Some((h, inside)) => if action(ui, "Show", false).on_hover_text("Shows this alt").clicked() { show = Some((h, inside, name.clone())); },
                            None => if primary(ui, "Open").clicked() { open = Some(name.clone()); },
                        }
                    }
                }
                if r.accounts.is_empty() {
                    empty(ui, Icon::Desktop, "No Alts Yet", "Add one above");
                }
            });
        }
        if self.rdp_tab == 0 {
            card(ui, "Alt Windows", "", |ui| {
                switch_row(ui, Icon::Restart, "Fix Frozen Alts", "Connects an alt again when it stops responding, and restarts it if that doesn't help. Turn on Rejoin After A Crash too and its Roblox comes back by itself", &mut e.config.fix_frozen);
                switch_row(ui, Icon::Window, "Open Alts In Their Own Windows", "Lowers Performance: A normal window for each alt instead of playing them inside Potato. Every picture is drawn all the time", &mut e.config.own_windows);
            });
        }
        if self.rdp_tab == 1 {
            self.servers_cards(ui, e, &r.accounts);
        }
        if self.rdp_tab == 2 {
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
        if self.rdp_tab == 3 {
        card(ui, "", "", |ui| {
            ui.add_enabled_ui(busy.is_none(), |ui| {
                let mut tcp = r.tcp_only;
                if switch_row(ui, Icon::Plug, "Use TCP Instead Of UDP", "Fixes RDPs that freeze, lag or go black for a few seconds", &mut tcp) {
                    change = Some((crate::rdp::Setting::TcpOnly, tcp.then_some(1)));
                }
                let mut fps = r.fps60;
                if switch_row(ui, Icon::Video, "60 FPS In RDPs", "Lowers Performance: Every RDP uses more CPU. Windows caps them at 30 FPS, and 60 looks smoother. Restart the PC to use it", &mut fps) {
                    change = Some((crate::rdp::Setting::Fps60, fps.then_some(15)));
                }
                let mut gpu = r.gpu;
                if switch_row(ui, Icon::Gauge, "Use The Graphics Card In RDPs", "Lets Roblox in your alts draw on your graphics card. Try it with one alt first, and turn it off if alts crash or show glitches. Restart the PC to use it", &mut gpu) {
                    change = Some((crate::rdp::Setting::Gpu, gpu.then_some(1)));
                }
                let mut old = r.old_driver;
                if switch_row(ui, Icon::Wrench, "Use The Older RDP Display Driver", "Can fix RDPs that crash or freeze with 3 or more open. Leave it off if yours are fine. Restart the PC to use it", &mut old) {
                    change = Some((crate::rdp::Setting::OldDriver, old.then_some(0)));
                }
                let mut keep = r.keep_minimized;
                if switch_row(ui, Icon::Window, "Keep Minimized RDPs Running", "Only for RDPs opened outside Potato: macros keep working while minimized, even though the taskbar preview looks frozen. Open them again to use it", &mut keep) {
                    change = Some((crate::rdp::Setting::KeepMinimized, keep.then_some(2)));
                }
                row(ui, Icon::Picture, "Picture Quality", "How sharp your RDPs look. Barely changes CPU use", |ui, id| {
                    let mut q = r.quality;
                    let options = [(None, "Windows Default".to_string()), (Some(4), "Low".into()), (Some(3), "Medium".into()), (Some(2), "High".into()), (Some(1), "Lossless".into())];
                    if dropdown(ui, "rdp-quality", id, &mut q, &options) {
                        change = Some((crate::rdp::Setting::Quality, q));
                    }
                });
                row(ui, Icon::Zip, "Compression", "Barely matters: your RDPs never leave this PC", |ui, id| {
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
            use crate::rdp::Setting::{Fps60, Gpu, OldDriver};
            let busy = if matches!(setting, Fps60 | Gpu | OldDriver) { "driver" } else { "setting" };
            engine::refresh_rdp(e.rdp.clone(), Some(busy), move || crate::rdp::set(setting, value, &alts));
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
            let _ = crate::rdp::write_file(&name, w);
            let _ = crate::rdp::desktop_shortcut(&name, w);   // opens at the new size
        }
        if let Some(name) = tidy {
            e.note = match crate::rdp::request_tidy(&name) {
                Ok(()) => format!("Tidying {name}'s Desktop. Its Taskbar Flickers Once"),
                Err(_) => "Couldn't Tidy The Desktop".into(),
            };
        }
        if let Some(name) = shortcut {
            e.note = match crate::rdp::desktop_shortcut(&name, e.config.rdp_size(&name)) {
                Ok(()) => format!("Put {name} On Your Desktop"),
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
                e.config.server_of.remove(&name);
                self.stage.close(&name);
                e.config.set_rdp_size(&name, (1366, 768));
                engine::refresh_rdp(e.rdp.clone(), Some("remove"), move || crate::rdp::remove_account(&name));
            } else {
                self.confirm_remove = Some((name, Instant::now()));
            }
        }
        if let Some((h, inside, name)) = show {
            if inside { self.play(name) } else { crate::preview::focus(h) }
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
