//! Set Up: from a PC with nothing on it to alts signed in to Roblox. It reads what's already done from Windows, so it
//! can be left and opened again anywhere in the middle.
use super::*;
use crate::setup::{self, Roblox};

fn done(ui: &mut Ui, text: &str) {
    ui.label(semi(text, 13.0).color(LIVE));
}

impl App {
    pub(super) fn setup_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let r = e.rdp.lock().unwrap().clone();
        let busy = r.busy;
        let ram_gb = e.memory.1 as f64 / (1u64 << 30) as f64;
        let (by_cpu, by_ram) = crate::rdp::capacity(e.physical_cores, e.cores, ram_gb);
        let can = by_cpu.min(by_ram);
        self.how_many = self.how_many.clamp(1, can.clamp(1, 10));
        if self.roblox_at.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.roblox_at = Some(Instant::now());
            for a in &r.accounts {
                let now = setup::roblox(&e.profiles, a);
                if self.roblox.insert(a.clone(), now.clone()).is_some_and(|was| was != now) {
                    self.avatars.forget(a);   // someone just signed in: get their picture
                }
            }
            self.has_point = setup::has_point();
        }
        page_head(ui, "Set Up", "Alts that each run their own Roblox, ready in a few minutes", |ui| {
            if action(ui, "Back", false).clicked() {
                self.page = self.back.clone();
            }
        });
        let (mut patch, mut make) = (false, false);
        card(ui, "1. Get The PC Ready", "", |ui| {
            let limit = if can == 0 { "Not enough for an alt to run well. You can still try one".to_string() } else { format!("Going by its {ram_gb:.0} GB of RAM and {} threads. More than that gets slow", e.cores) };
            row(ui, Icon::Gauge, &format!("This PC Can Run About {}", plural(can, "Alt", "Alts")), &limit, |_, _| {});
            row(ui, Icon::Undo, "Restore Point", "Potato has Windows save one before it changes anything, so you can always go back", |ui, _| {
                if self.has_point { done(ui, "Saved") } else { ui.label(small("Saving, or System Protection is off")); }
            });
            row(ui, Icon::Desktop, "Allow Multiple RDPs", "Windows only lets one be signed in at a time until this is on", |ui, id| match r.patch {
                Patch::Patched => done(ui, "On"),
                Patch::Unpatched => { ui.add_enabled_ui(busy.is_none(), |ui| patch = button(ui, None, if busy == Some("patch") { "Turning On" } else { "Turn On" }, busy == Some("patch"), true).labelled_by(id).clicked()); }
                Patch::Unsupported => { ui.label(small("Not on this CPU")); }
                Patch::Unknown => { ui.spinner(); }
            });
        });
        card(ui, "2. Make Your Alts", &if r.accounts.is_empty() { String::new() } else { format!("You have {}", r.accounts.join(", ")) }, |ui| {
            stack_row(ui, Icon::People, "New Alts", "Each one is a Windows account of its own. Pick any password: Potato saves it in Windows and signs them in for you", |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label(RichText::new("How Many").size(13.0).color(FAINT)).id;
                    let list: Vec<(usize, String)> = (1..=can.clamp(1, 10)).map(|n| (n, n.to_string())).collect();
                    dropdown(ui, "how-many", label, &mut self.how_many, &list);
                    ui.add_space(6.0);
                    let label = ui.label(RichText::new("Password").size(13.0).color(FAINT)).id;
                    ui.add(egui::TextEdit::singleline(&mut self.new_pass).align(egui::Align2::LEFT_CENTER).desired_width(190.0).password(true)).labelled_by(label);
                    ui.add_space(6.0);
                    ui.add_enabled_ui(busy.is_none() && !self.new_pass.is_empty(), |ui| {
                        let text = if busy == Some("alts") { "Making".to_string() } else { format!("Make {}", plural(self.how_many, "Alt", "Alts")) };
                        make = button(ui, None, &text, busy == Some("alts"), true).clicked();
                    });
                });
            });
        });
        let mut open = None;
        card(ui, "3. Sign In To Roblox", "", |ui| {
            if r.accounts.is_empty() {
                empty(ui, Icon::Person, "Make An Alt First", "Then sign each one in to Roblox here, on Roblox's own screen");
            }
            for a in &r.accounts {
                let state = self.roblox.get(a).cloned().unwrap_or(Roblox::Missing);
                let note = match &state {
                    Roblox::Missing => "Opens the alt and installs Roblox in it".to_string(),
                    Roblox::SignIn => "Roblox is there. Sign in on its own screen: Potato never sees your password".into(),
                    Roblox::As(name) => format!("Signed in as {name}"),
                };
                row(ui, Icon::Person, a, &note, |ui, id| match state {
                    Roblox::As(_) => done(ui, "Done"),
                    s => if button(ui, None, if s == Roblox::Missing { "Get Roblox" } else { "Sign In" }, false, true).labelled_by(id).clicked() { open = Some(a.clone()); },
                });
            }
        });
        if patch {
            engine::refresh_rdp(e.rdp.clone(), Some("patch"), crate::rdp::patch);
        }
        if make {
            let (names, pass) = (setup::names(&r.accounts, self.how_many), std::mem::take(&mut self.new_pass));
            engine::refresh_rdp(e.rdp.clone(), Some("alts"), move || names.iter().try_for_each(|n| crate::rdp::add_account(n, &pass)));
        }
        if let Some(a) = open {
            setup::ask_roblox(&a);
            if self.wins.iter().any(|w| w.kind == Kind::Rdp(a.clone()) && w.link.is_some()) {
                self.play(a);
            } else {
                self.open_alts(e, vec![a]);
            }
        }
    }
}
