//! Performance: Optimize, Fine Tune and the Windows switches.
use super::*;

impl App {
    /// Optimize (every PC setting Potato can turn on, one switch each and one button for all), the settings to
    /// fine-tune, and the Windows tools, a tab each.
    pub(super) fn performance_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        let power = *self.power.lock().unwrap();
        let busy = *self.busy.lock().unwrap();
        let cores = e.cores as u32;
        enum Fix { Power(Item), Trim, HelperCores, Light }
        let rdp_busy = e.rdp.lock().unwrap().busy.is_some();
        let p = power.unwrap_or_default();
        // (on, title, note, what its switch does)
        let items = [
            (e.config.trim_minutes > 0, Icon::Broom, "Free Roblox RAM Every 5 Minutes", "Keeps every Roblox's RAM low while you play", Fix::Trim),
            (p.high_performance, Icon::Bolt, "High Performance Power Plan", "Windows stops slowing your CPU down to save power. Off goes back to Balanced", Fix::Power(Item::HighPerformance)),
            (p.smooth_rdp, Icon::Desktop, "Smoother RDPs", "Fixes laggy, low FPS RDPs: medium picture quality and a steadier connection. Open RDPs need to reconnect", Fix::Power(Item::SmoothRdp)),
            (e.config.light_rdps, Icon::Apps, "Lighter RDPs", "Turns off OneDrive and background apps in your alts and frees their RAM. Never changes your own login", Fix::Light),
            (p.fast_startup_off, Icon::Power, "Turn Off Fast Startup", "Shutting down really shuts down, so your PC starts fresh every time", Fix::Power(Item::FastStartupOff)),
        ];
        // not part of Optimize Now: they only help some PCs
        let optional = [
            (e.config.helper_cores > 0, Icon::Chip, "Separate CPU Cores For RDPs", "RDPs and macros get the last 2 cores, so Roblox has 2 fewer. Good with lots of alts open", Fix::HelperCores),
            (p.boost_off, Icon::Cool, "Turn Off CPU Boost", "Lowers Performance: Your PC can run less, but stays cooler. Only turn it on if your PC overheats", Fix::Power(Item::BoostOff)),
        ];
        let done = items.iter().filter(|i| i.0).count();
        let mut run: Vec<(&Fix, bool)> = Vec::new();
        page_head(ui, "Performance", "Make the whole PC lighter", |ui| {
            ui.add_enabled_ui(done < items.len() && !rdp_busy && busy.is_none() && power.is_some(), |ui| {
                if button(ui, Some(Icon::Bolt), "Optimize Now", busy == Some("power"), true).on_hover_text("Turns on everything under Optimize, but nothing under Optional").clicked() {
                    run = items.iter().filter(|i| !i.0).map(|i| (&i.4, true)).collect();
                }
            });
        });
        let mut section = self.perf_tab;
        tabs(ui, &mut section, &["Optimize", "Fine Tune", "Windows"]);
        match section {
            0 => {
                let note = if done == items.len() { "Your PC is fully optimized".to_string() } else { format!("{done} of {} on", items.len()) };
                for (title, note, list) in [("Optimize", note.as_str(), &items[..]), ("Optional", "Optimize Now leaves these alone", &optional[..])] {
                    card(ui, title, note, |ui| {
                        for (on, kind, title, note, fix) in list {
                            let waiting = match fix { Fix::Power(_) => power.is_none() || busy.is_some(), Fix::Light => rdp_busy, _ => false };
                            ui.add_enabled_ui(!waiting, |ui| {
                                let mut v = *on;
                                if switch_row(ui, *kind, title, note, &mut v) {
                                    run.push((fix, v));
                                }
                            });
                        }
                    });
                }
            }
            1 => self.fine_tune(ui, e),
            _ => self.windows_card(ui, e),
        }
        self.perf_tab = section;
        let power_items: Vec<(Item, bool)> = run.iter().filter_map(|(f, on)| if let Fix::Power(it) = f { Some((*it, *on)) } else { None }).collect();
        for (f, on) in &run {
            match f {
                Fix::Trim => e.config.trim_minutes = if *on { 5 } else { 0 },
                Fix::HelperCores => e.config.helper_cores = if *on { 2.min(cores.saturating_sub(2)) } else { 0 },
                Fix::Light => e.lighten(*on),
                Fix::Power(_) => {}
            }
        }
        if !power_items.is_empty() {
            self.apply_power(ui.ctx(), power_items);
        }
    }

    /// The settings to fine-tune: RAM and restarts, then what Roblox may use.
    fn fine_tune(&mut self, ui: &mut Ui, e: &mut Engine) {
        let cores = e.cores as u32;
        let trim_note = match e.last_trim_freed {
            Some(f) => {
                let ago = match e.last_trim.elapsed().as_secs() / 60 { 0 => "just now".to_string(), 1 => "a minute ago".into(), m => format!("{m} min ago") };
                if f == 0 { format!("Last ran {ago}: Roblox had nothing to free") } else { format!("Last ran {ago} and freed {}. Roblox takes some back as it plays", gb(f)) }
            }
            None => "Frees the RAM Roblox isn't using right now".into(),
        };
        let trim_note = trim_note + &match (e.config.trim_minutes as u64 * 60).checked_sub(e.last_trim.elapsed().as_secs()) {
            _ if e.config.trim_minutes == 0 => String::new(),
            _ if e.trim_left > 0 => format!(". Windows blocked {} Roblox, trying again", e.trim_left),
            _ if e.clients.is_empty() => ". Starts when Roblox is open".into(),
            Some(s) if s >= 60 => format!(". Next in {} min", s.div_ceil(60)),
            _ => ". Next in under a minute".into(),
        };
        let off_or = |n: u32, f: &dyn Fn(u32) -> String| if n == 0 { "Off".to_string() } else { f(n) };
        let c = &mut e.config;
        let shutdown_text = &mut self.shutdown_text;
        card(ui, "RAM", "", |ui| {
            let list = [0, 1, 2, 5, 10, 15, 30].map(|n| (n, off_or(n, &|n| format!("Every {n} Min"))));
            row(ui, Icon::Broom, "Free Roblox RAM", &trim_note, |ui, id| { dropdown(ui, "trim", id, &mut c.trim_minutes, &list); });
            row(ui, Icon::Ram, "Free PC RAM When It's This Full", "Frees RAM every program isn't using. Empty for never", |ui, id| {
                ui.label(RichText::new("%").color(FAINT));
                let mut text = if c.clean_above == 0 { String::new() } else { c.clean_above.to_string() };
                if ui.add(egui::TextEdit::singleline(&mut text).desired_width(72.0).hint_text("Never").align(egui::Align2::CENTER_CENTER)).labelled_by(id).changed() {
                    text.retain(|ch| ch.is_ascii_digit());
                    c.clean_above = text.parse::<u32>().unwrap_or(0).min(99);
                }
            });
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
        card(ui, "Limit Roblox", &format!("Leaves more for the rest of your PC. This PC has {} cores, {cores} threads", e.physical_cores), |ui| {
            let list: Vec<(u32, String)> = [0, 1, 2, 3, 4, 6, 8].into_iter().filter(|n| *n <= cores).map(|n| (n, off_or(n, &|n| format!("{n} Each")))).collect();
            row(ui, Icon::Chip, "Cores For Each Roblox", "Counted in threads: on most PCs 2 are one real core. Each Roblox gets its own. Good with lots of Robloxes open, bad with one", |ui, id| { dropdown(ui, "cores", id, &mut c.cores_per_client, &list); });
            let list: Vec<(u32, String)> = [0, 2, 3].into_iter().filter(|n| *n < cores).map(|n| (n, off_or(n, &|n| format!("Last {n} Cores")))).collect();
            row(ui, Icon::Desktop, "Cores For RDPs And Macros", "Roblox can't use these cores. They're kept for RDPs and AutoHotkey",
                |ui, id| { dropdown(ui, "helper-cores", id, &mut c.helper_cores, &list); });
            row(ui, Icon::Upload, "Limit Roblox's Upload Speed", "Too low makes Roblox lag. Only for slow internet. Empty for no limit", |ui, id| {
                number_box(ui, id, &mut c.upload_kbps, 1_000_000, "kbit/s", "None");
            });
        });
    }

    /// Stopping updates and Windows' own clean-up tools, in one card.
    fn windows_card(&mut self, ui: &mut Ui, e: &mut Engine) {
        let busy = *self.busy.lock().unwrap();
        let (mut point, mut debloat, mut shutup) = (false, false, false);
        card(ui, "Windows", "", |ui| {
            self.updates_row(ui, e);
            row(ui, Icon::Undo, "Make A Restore Point", "Lets you undo the two tools below with System Restore", |ui, id| {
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
}
