//! Performance: everything that makes the PC lighter, a part each in the side menu, and what things cost.
use super::*;

impl App {
    /// Optimize (every PC setting Potato can turn on, one switch each and one button for all), the settings to
    /// fine-tune, and the Windows tools, a tab each.
    pub(super) fn performance_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        let power = *self.power.lock().unwrap();
        let busy = *self.busy.lock().unwrap();
        enum Fix { Power(Item), Trim, Light }
        let rdp_busy = e.rdp.lock().unwrap().busy.is_some();
        let p = power.unwrap_or_default();
        // (on, title, note, what its switch does)
        let items = [
            (e.config.trim_minutes > 0, Icon::Broom, "Free Roblox RAM Every 5 Minutes", "Frees RAM: Keeps every Roblox's RAM low while you play.\nWith Free PC RAM When It's This Full: this one keeps Roblox low, that one steps in when the whole PC fills up", Fix::Trim),
            (p.high_performance, Icon::Bolt, "High Performance Power Plan", "Raises Performance: Windows stops slowing your CPU down to save power. Off goes back to Balanced.\nWith Turn Off CPU Boost: they work against each other, so only use one", Fix::Power(Item::HighPerformance)),
            (p.smooth_rdp, Icon::Desktop, "Smoother RDPs", "Reconnect Alts: Fixes laggy, low FPS RDPs: medium picture quality and a steadier connection.\nWith Picture Quality: both change the same thing, and the last one you change wins", Fix::Power(Item::SmoothRdp)),
            (e.config.light_rdps, Icon::Apps, "Lighter RDPs", "Frees RAM: Turns off OneDrive and background apps in your alts, about 190 MB for each alt. Never changes your own login", Fix::Light),
            (p.fast_startup_off, Icon::Power, "Turn Off Fast Startup", "Shutting down really shuts down, so your PC starts fresh every time", Fix::Power(Item::FastStartupOff)),
        ];
        let done = items.iter().filter(|i| i.0).count();
        let mut run: Vec<(&Fix, bool)> = Vec::new();
        let (title, about) = [
            ("Performance", "One click for everything that helps every PC"),
            ("RAM And Restarts", "Free RAM by itself, and start Roblox fresh before it gets heavy"),
            ("CPU", "Share your CPU between Roblox, your RDPs and the rest of the PC"),
            ("RDP Speed", "For RDPs that lag, freeze or crash"),
            ("Windows", "Things Windows does that you may not want"),
            ("What Things Cost", "What each thing uses and what each setting saves, measured by us"),
        ][self.perf_tab.min(PERF_PARTS.len() - 1)];
        page_head(ui, title, about, |ui| {
            if self.perf_tab != 0 {
                return;
            }
            ui.add_enabled_ui(done < items.len() && !rdp_busy && busy.is_none() && power.is_some(), |ui| {
                if button(ui, Some(Icon::Bolt), "Optimize Now", busy == Some("power"), true).on_hover_text("Turns on everything below").clicked() {
                    run = items.iter().filter(|i| !i.0).map(|i| (&i.4, true)).collect();
                }
            });
        });
        self.parts(ui, &PERF_PARTS);
        match self.perf_tab {
            0 => {
                let note = if done == items.len() { "Your PC is fully optimized".to_string() } else { format!("{done} of {} on", items.len()) };
                card(ui, "Optimize", &note, |ui| {
                    for (on, kind, title, note, fix) in &items {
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
            1 => self.ram_part(ui, e),
            2 => {
                let mut off = p.boost_off;
                self.cpu_part(ui, e, |ui| {
                    ui.add_enabled_ui(power.is_some() && busy.is_none(), |ui| {
                        if switch_row(ui, Icon::Cool, "Turn Off CPU Boost", "Lowers Performance: Your PC can run less, but stays cooler. Only turn it on if your PC overheats.\nWith High Performance Power Plan: they work against each other, so only use one", &mut off) {
                            run.push((&Fix::Power(Item::BoostOff), off));
                        }
                    });
                });
            }
            3 => self.rdp_speed_part(ui, e),
            4 => self.windows_card(ui, e),
            _ => costs_part(ui),
        }
        let power_items: Vec<(Item, bool)> = run.iter().filter_map(|(f, on)| if let Fix::Power(it) = f { Some((*it, *on)) } else { None }).collect();
        for (f, on) in &run {
            match f {
                Fix::Trim => e.config.trim_minutes = if *on { 5 } else { 0 },
                Fix::Light => e.lighten(*on),
                Fix::Power(_) => {}
            }
        }
        if !power_items.is_empty() {
            self.apply_power(ui.ctx(), power_items);
        }
    }

    fn ram_part(&mut self, ui: &mut Ui, e: &mut Engine) {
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
            row(ui, Icon::Broom, "Free Roblox RAM", &format!("Frees RAM: {trim_note}"), |ui, id| { dropdown(ui, "trim", id, &mut c.trim_minutes, &list); });
            row(ui, Icon::Ram, "Free PC RAM When It's This Full", "Frees RAM: Frees what every program isn't using. Empty for never", |ui, id| {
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
            row(ui, Icon::Restart, "Restart Roblox", "Frees RAM: Closes every Roblox and opens each one in the same server", |ui, id| { dropdown(ui, "restart", id, &mut c.restart_hours, &list); });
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

    /// `boost` draws the switch for CPU boost, which is one of Windows' own.
    fn cpu_part(&mut self, ui: &mut Ui, e: &mut Engine, boost: impl FnOnce(&mut Ui)) {
        let cores = e.cores as u32;
        let threads = format!("This PC has {} cores, {cores} threads", e.physical_cores);
        let off_or = |n: u32, f: &dyn Fn(u32) -> String| if n == 0 { "Off".to_string() } else { f(n) };
        let c = &mut e.config;
        card(ui, "CPU", &threads, |ui| {
            let list: Vec<(u32, String)> = [0, 1, 2, 3, 4, 6, 8].into_iter().filter(|n| *n <= cores).map(|n| (n, off_or(n, &|n| format!("{n} Each")))).collect();
            row(ui, Icon::Chip, "Cores For Each Roblox", "Counted in threads: on most PCs 2 are one real core. Each Roblox gets its own. Good with lots of Robloxes open, bad with one.\nWith Cores For RDPs And Macros: Roblox only gets what that one leaves over", |ui, id| { dropdown(ui, "cores", id, &mut c.cores_per_client, &list); });
            let list: Vec<(u32, String)> = [0, 2, 3].into_iter().filter(|n| *n < cores).map(|n| (n, off_or(n, &|n| format!("Last {n} Cores")))).collect();
            row(ui, Icon::Desktop, "Cores For RDPs And Macros", "Roblox can't use these cores. They're kept for RDPs and AutoHotkey, so macros don't lag when Roblox is busy",
                |ui, id| { dropdown(ui, "helper-cores", id, &mut c.helper_cores, &list); });
            row(ui, Icon::Window, "Max CPU For Each RDP", "Frees CPU: Stops one RDP from hogging the CPU. Too low and alts freeze or disconnect. Empty for no limit.\nWith 60 FPS In RDPs: each RDP needs more CPU, so set this higher or leave it empty", |ui, id| {
                number_box(ui, id, &mut c.rdp_cpu_limit, 100, "%", "None");
            });
            boost(ui);
        });
        card(ui, "Internet", "", |ui| {
            row(ui, Icon::Upload, "Limit Roblox's Upload Speed", "Too low makes Roblox lag. Only for slow internet. Empty for no limit", |ui, id| {
                number_box(ui, id, &mut c.upload_kbps, 1_000_000, "kbit/s", "None");
            });
        });
    }

    /// Remote Desktop's own settings, for every RDP on this PC.
    fn rdp_speed_part(&mut self, ui: &mut Ui, e: &mut Engine) {
        let r = e.rdp.lock().unwrap().clone();
        let busy = r.busy;
        let mut change = None;
        card(ui, "Graphics And Macros", "", |ui| {
            ui.add_enabled_ui(busy.is_none(), |ui| {
                let mut gpu = r.gpu;
                if switch_row(ui, Icon::Gauge, "Use The Graphics Card In RDPs", "Restart The PC: Lets Roblox in your alts draw on your graphics card. Try it with one alt first, and turn it off if alts crash or show glitches", &mut gpu) {
                    change = Some((crate::rdp::Setting::Gpu, gpu.then_some(1)));
                }
                let mut keep = r.keep_minimized;
                if switch_row(ui, Icon::Window, "Keep Minimized RDPs Running", "Lowers Performance: Reconnect Alts: Minimized RDPs keep drawing so macros keep working, even though the taskbar preview looks frozen.\nWith Move Into Potato: you don't need this, alts inside Potato always keep running and use less CPU", &mut keep) {
                    change = Some((crate::rdp::Setting::KeepMinimized, keep.then_some(2)));
                }
            });
        });
        card(ui, "Fix Lag And Crashes", "Only turn on what you need", |ui| {
            ui.add_enabled_ui(busy.is_none(), |ui| {
                let mut tcp = r.tcp_only;
                if switch_row(ui, Icon::Plug, "Use TCP Instead Of UDP", "Fixes RDPs that freeze, lag or go black for a few seconds", &mut tcp) {
                    change = Some((crate::rdp::Setting::TcpOnly, tcp.then_some(1)));
                }
                let mut old = r.old_driver;
                if switch_row(ui, Icon::Wrench, "Use The Older RDP Display Driver", "Restart The PC: Can fix RDPs that crash or freeze with 3 or more open. Leave it off if yours are fine", &mut old) {
                    change = Some((crate::rdp::Setting::OldDriver, old.then_some(0)));
                }
            });
        });
        card(ui, "Picture", "", |ui| {
            ui.add_enabled_ui(busy.is_none(), |ui| {
                let mut fps = r.fps60;
                if switch_row(ui, Icon::Video, "60 FPS In RDPs", "Lowers Performance: Restart The PC: Every RDP uses more CPU. Windows caps them at 30 FPS, and 60 looks smoother.\nWith FPS Cap: an alt capped at 30 or less looks the same either way, so leave this off", &mut fps) {
                    change = Some((crate::rdp::Setting::Fps60, fps.then_some(15)));
                }
                row(ui, Icon::Picture, "Picture Quality", "How sharp your RDPs look. Barely changes CPU use.\nWith Smoother RDPs: both change the same thing, and the last one you change wins", |ui, id| {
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
            });
        });
        if let Some((setting, value)) = change {
            let alts = r.accounts.clone();
            use crate::rdp::Setting::{Fps60, Gpu, OldDriver};
            let busy = if matches!(setting, Fps60 | Gpu | OldDriver) { "driver" } else { "setting" };
            engine::refresh_rdp(e.rdp.clone(), Some(busy), move || crate::rdp::set(setting, value, &alts));
        }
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

/// The numbers are from docs/benchmarks.md and our own test PC. Nothing goes here that wasn't measured.
fn costs_part(ui: &mut Ui) {
    card(ui, "What Alts Cost", "CPU for each alt, 100% is one core", |ui| {
        cost_row(ui, Icon::Hide, "Hidden", "You're on another page, Potato is minimized, or you clicked Hide Previews", "About 2%");
        cost_row(ui, Icon::Picture, "Small Preview", "Its live picture is showing on the Overview", "About 4%");
        cost_row(ui, Icon::Desktop, "Playing It", "It fills Potato's window. Click Back when you're done with it", "About 60%");
        cost_row(ui, Icon::Gauge, "Potato Itself", "Minimized, for all your alts together", "About 1%");
    });
    card(ui, "What Settings Save", "", |ui| {
        cost_row(ui, Icon::Video, "A Lower FPS Cap", "Saves the most. Bee Swarm used 60% of a core at 5 FPS and 110% at 10 FPS. Set it for each account under Accounts", "Up To Half");
        cost_row(ui, Icon::Hide, "Hide Previews", "On the Overview. The more alts you have open, the more it saves", "2% Per Alt");
        cost_row(ui, Icon::Apps, "Lighter RDPs", "Less RAM for Windows itself in each alt", "190 MB Per Alt");
        cost_row(ui, Icon::Ram, "Free PC RAM", "One click with Bee Swarm open. Programs take some of it back", "About 1.5 GB");
        cost_row(ui, Icon::Zip, "Picture Quality And Compression", "Change how RDPs look, not how much CPU they use", "Nothing");
        cost_row(ui, Icon::Gauge, "Use The Graphics Card In RDPs", "Should help Roblox in your alts, but we haven't measured it", "Not Measured");
    });
    ui.add_space(4.0);
    ui.label(small("This doesn't count Roblox itself, except for the FPS cap. Our test PC has no graphics card and its picture never stops moving, so your numbers will be different."));
}
