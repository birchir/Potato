//! Performance: everything that makes the PC lighter and what things cost, on one page.
use super::*;

const RECOMMENDED: &str = "Every account: Max Savings (lowest graphics, 30 FPS, no sound)
CPU: 2 logical cores for each RDP, the last 2 for RDPs and macros, and CPU hogs wait
RAM: freed every minute, no Roblox restarts or PC shut down
Windows: High Performance on, Fast Startup off, CPU boost on
RDPs: lighter, Low picture quality, and they keep running when minimized";

impl App {
    /// One button for everything, then every setting it touches on the same page, by category.
    pub(super) fn performance_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        let power = *self.power.lock().unwrap();
        let busy = *self.busy.lock().unwrap();
        enum Fix { Power(Item), Light }
        let rdp_busy = e.rdp.lock().unwrap().busy;
        let (rdp_busy, applying) = (rdp_busy.is_some(), rdp_busy == Some("recommended"));
        let mut recommended = false;
        let p = power.unwrap_or_default();
        // (on, title, note, what its switch does)
        let items = [
            (p.high_performance, Icon::Bolt, "High Performance Power Plan", "Raises Performance: Windows stops slowing your CPU down to save power. Off goes back to Balanced", Fix::Power(Item::HighPerformance)),
            (e.config.light_rdps, Icon::Apps, "Lighter RDPs", "Frees RAM: Turns off OneDrive and background apps in your alts, about 190 MB for each alt. Never changes your own login", Fix::Light),
            (p.fast_startup_off, Icon::Power, "Turn Off Fast Startup", "Shutting down really shuts down, so your PC starts fresh every time", Fix::Power(Item::FastStartupOff)),
        ];
        let mut run: Vec<(&Fix, bool)> = Vec::new();
        page_head(ui, "Performance", "One click sets it all up like the macro guides, with every account on Max Savings", |ui| {
            ui.add_enabled_ui(!rdp_busy && busy.is_none() && power.is_some(), |ui| {
                recommended = button(ui, Some(Icon::Bolt), "Apply Recommended Tweaks", applying, true).on_hover_text(RECOMMENDED).clicked();
            });
        });
        if recommended {
            self.recommend(e);
        }
        card(ui, "Optimize", "", |ui| {
            for (on, kind, title, note, fix) in &items {
                let waiting = match fix { Fix::Power(_) => power.is_none() || busy.is_some() || applying, Fix::Light => rdp_busy };
                ui.add_enabled_ui(!waiting, |ui| {
                    let mut v = *on;
                    if switch_row(ui, *kind, title, note, &mut v) {
                        run.push((fix, v));
                    }
                });
            }
        });
        category(ui, "RAM And Restarts");
        self.ram_part(ui, e);
        category(ui, "CPU");
        self.cpu_part(ui, e);
        category(ui, "RDP Speed");
        self.rdp_speed_part(ui, e);
        category(ui, "Windows");
        self.windows_card(ui, e);
        bios_part(ui);
        category(ui, "What Things Cost");
        costs_part(ui);
        let power_items: Vec<(Item, bool)> = run.iter().filter_map(|(f, on)| if let Fix::Power(it) = f { Some((*it, *on)) } else { None }).collect();
        for (f, on) in &run {
            match f {
                Fix::Light => e.lighten(*on),
                Fix::Power(_) => {}
            }
        }
        if !power_items.is_empty() {
            self.apply_power(ui.ctx(), power_items);
        }
    }

    /// What the four macro guides say, and fixed picks where they leave it open or disagree.
    fn recommend(&mut self, e: &mut Engine) {
        use crate::rdp::{Setting, set};
        let c = &mut e.config;
        (c.cores_per_rdp, c.helper_cores, c.slow_hogs) = (2, 2, true);
        (c.trim_minutes, c.restart_hours, c.light_rdps) = (1, 0, true);
        c.shutdown_at.clear();
        self.shutdown_text = None;
        for p in &e.profiles {
            crate::config::Preset::MaxSavings.apply(c.account_mut(&p.sid));
        }
        let power = self.power.clone();
        engine::refresh_rdp(e.rdp.clone(), Some("recommended"), move || {
            let done = [(Item::HighPerformance, true), (Item::FastStartupOff, true)]
                .into_iter().try_for_each(|(item, on)| crate::power::apply(item, on))
                .and_then(|()| [(Setting::TcpOnly, None), (Setting::Gpu, None), (Setting::OldDriver, None), (Setting::KeepMinimized, Some(2)), (Setting::Quality, Some(4))]
                    .into_iter().try_for_each(|(s, v)| set(s, v, &[])))
                .and_then(|()| crate::light::apply(true, true));
            *power.lock().unwrap() = Some(crate::power::read());
            done
        });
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

    fn cpu_part(&mut self, ui: &mut Ui, e: &mut Engine) {
        let cores = e.cores as u32;
        let threads = format!("This PC has {} cores, {cores} logical cores", e.physical_cores);
        let off_or = |n: u32, f: &dyn Fn(u32) -> String| if n == 0 { "Off".to_string() } else { f(n) };
        let c = &mut e.config;
        card(ui, "Cores And Priority", &threads, |ui| {
            let list: Vec<(u32, String)> = [0, 1, 2, 3, 4, 6, 8].into_iter().filter(|n| *n <= cores).map(|n| (n, off_or(n, &|n| format!("{n} Each")))).collect();
            row(ui, Icon::Chip, "Logical Cores For Each RDP", "All your Robloxes share these, like the guide says: 3 RDPs at 2 each share 6. If Roblox lags, try 3. Does nothing while no RDP has Roblox open.\nWith Logical Cores For RDPs And Macros: Roblox only gets what that one leaves over", |ui, id| { dropdown(ui, "cores", id, &mut c.cores_per_rdp, &list); });
            let list: Vec<(u32, String)> = [0, 2, 3].into_iter().filter(|n| *n < cores).map(|n| (n, off_or(n, &|n| format!("Last {n}")))).collect();
            row(ui, Icon::Desktop, "Logical Cores For RDPs And Macros", "Roblox can't use these. They're kept for Remote Desktop and AutoHotkey, so macros don't lag when Roblox is busy",
                |ui, id| { dropdown(ui, "helper-cores", id, &mut c.helper_cores, &list); });
            let slowed = crate::balance::slowed();
            let now = if slowed.is_empty() { String::new() } else { format!("\nSlowed down right now: {}", slowed.join(", ")) };
            switch_row(ui, Icon::Gauge, "Slow Down CPU Hogs", &format!("Raises Performance: When your CPU is nearly full, programs hogging it wait behind Roblox until it calms down. Never touches RDPs, macros, Windows or the program you're using{now}"), &mut c.slow_hogs);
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
        card(ui, "Graphics", "", |ui| {
            ui.add_enabled_ui(busy.is_none(), |ui| {
                let mut gpu = r.gpu;
                if switch_row(ui, Icon::Gauge, "Use The Graphics Card In RDPs", "Restart The PC: Lets Roblox in your alts draw on your graphics card. Try it with one alt first, and turn it off if alts crash or show glitches", &mut gpu) {
                    change = Some((crate::rdp::Setting::Gpu, gpu.then_some(1)));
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
                row(ui, Icon::Picture, "Picture Quality", "How sharp your RDPs look. Barely changes CPU use", |ui, id| {
                    let mut q = r.quality;
                    let options = [(None, "Windows Default".to_string()), (Some(4), "Low".into()), (Some(3), "Medium".into()), (Some(2), "High".into()), (Some(1), "Lossless".into())];
                    if dropdown(ui, "rdp-quality", id, &mut q, &options) {
                        change = Some((crate::rdp::Setting::Quality, q));
                    }
                });
            });
        });
        if let Some((setting, value)) = change {
            let alts = r.accounts.clone();
            use crate::rdp::Setting::{Gpu, OldDriver};
            let busy = if matches!(setting, Gpu | OldDriver) { "driver" } else { "setting" };
            engine::refresh_rdp(e.rdp.clone(), Some(busy), move || crate::rdp::set(setting, value, &alts));
        }
    }

    /// Stopping updates and Windows' own clean-up tools, in one card.
    fn windows_card(&mut self, ui: &mut Ui, e: &mut Engine) {
        let busy = *self.busy.lock().unwrap();
        let (mut point, mut debloat, mut titus, mut shutup) = (false, false, false, false);
        card(ui, "Updates And Clean-Up", "", |ui| {
            self.updates_row(ui, e);
            row(ui, Icon::Undo, "Make A Restore Point", "Lets you undo the tools below with System Restore", |ui, id| {
                ui.add_enabled_ui(busy.is_none(), |ui| point = action(ui, if busy == Some("point") { "Making" } else { "Make One" }, busy == Some("point")).labelled_by(id).clicked());
            });
            row(ui, Icon::Broom, "Remove Windows Bloat", "Makes a restore point, then opens the Win11Debloat script in its own window, where you pick what goes. Works on Windows 10 and 11", |ui, id| {
                ui.add_enabled_ui(busy.is_none(), |ui| debloat = action(ui, if busy == Some("debloat") { "Opening" } else { "Run" }, busy == Some("debloat")).labelled_by(id).clicked());
            });
            row(ui, Icon::Apps, "Chris Titus Tech's Tool", "Opens its page. It removes more, and picking the wrong things in it can break Windows Update or the Store", |ui, id| {
                titus = action(ui, "Open", false).labelled_by(id).clicked();
            });
            row(ui, Icon::Hide, "Turn Off Windows Tracking", "Opens the O&O ShutUp10++ download. Some of its switches turn off Windows Update or Defender", |ui, id| {
                shutup = action(ui, "Open", false).labelled_by(id).clicked();
            });
        });
        if point {
            self.run_action("point", ui.ctx(), |e| e.restore_point());
        }
        if debloat {
            self.run_action("debloat", ui.ctx(), |e| e.debloat());
        }
        if titus {
            crate::system::launch("https://github.com/ChrisTitusTech/winutil");
        }
        if shutup {
            crate::system::launch("https://www.oo-software.com/en/shutup10");
        }
    }
}

/// The macro guides' BIOS settings that can only help. No program can set these itself: every board has its own BIOS.
fn bios_part(ui: &mut Ui) {
    let amd = std::arch::x86_64::__cpuid(0).ebx == u32::from_le_bytes(*b"Auth");   // "AuthenticAMD"
    let maker = if amd { "AMD" } else { "Intel" };
    card(ui, "BIOS Settings", &format!("For your {maker} CPU. Press Delete or F2 while your PC starts"), |ui| {
        if amd {
            cost_row(ui, Icon::Chip, "CPPC And Preferred Cores", "Windows gives the work to your fastest cores", "On");
        } else {
            cost_row(ui, Icon::Chip, "Hyper-Threading", "Gives you more logical cores to share between RDPs", "On");
            cost_row(ui, Icon::Bolt, "Speed Shift", "Your CPU speeds up sooner", "On");
            cost_row(ui, Icon::Gauge, "Energy Efficient Turbo", "Saves power by holding your CPU back", "Off");
        }
        cost_row(ui, Icon::Ram, "Above 4G Decoding", "Newer graphics cards need it to run at their best", "On");
        cost_row(ui, Icon::Plug, "PCIe Link State Or ASPM", "Saves power by slowing down your graphics card and SSD", "Off");
        cost_row(ui, Icon::Power, "SATA Power Saving", "Saves power by slowing down your drives", "Off");
    });
}

/// What the cards under it are about.
fn category(ui: &mut Ui, name: &str) {
    ui.add_space(22.0);
    ui.label(heading(name, 22.0).color(TEXT));
    ui.add_space(4.0);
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
        cost_row(ui, Icon::Picture, "Picture Quality", "Changes how RDPs look, not how much CPU they use", "Nothing");
        cost_row(ui, Icon::Gauge, "Use The Graphics Card In RDPs", "Should help Roblox in your alts, but we haven't measured it", "Not Measured");
    });
    ui.add_space(4.0);
    ui.label(small("This doesn't count Roblox itself, except for the FPS cap. Our test PC has no graphics card and its picture never stops moving, so your numbers will be different."));
}
