//! Private Servers: the saved list, and which one each alt joins.
use super::*;

impl App {
    /// The private server one Windows user's Roblox goes back to after a crash.
    pub(super) fn server_row(&mut self, ui: &mut Ui, e: &mut Engine, name: &str, rejoins: bool) {
        let note = match (e.config.servers.is_empty(), rejoins) {
            (true, _) => "Save a private server link first, then pick it here. Until then it goes back to the server it was in",
            (_, true) => "Where Rejoin After A Crash sends it. Last Server is the one it was in when it crashed",
            _ => "Where its Roblox belongs.\nWith Rejoin After A Crash: turn that on to come back here after a crash",
        };
        row(ui, Icon::Link, "Private Server", note, |ui, id| {
            if e.config.servers.is_empty() {
                if action(ui, "Add One", false).labelled_by(id).clicked() {
                    self.page = Page::RemoteDesktop;
                    self.rdp_tab = 1;
                }
            } else {
                server_pick(ui, e, name, id, "Last Server");
            }
        });
    }

    pub(super) fn servers_cards(&mut self, ui: &mut Ui, e: &mut Engine, alts: &[String]) {
        let (mut add, mut drop, mut join) = (false, None, None);
        card(ui, "Saved Servers", "", |ui| {
            stack_row(ui, Icon::Plus, "Save One", "Paste the link Roblox gives you when you share a private server", |ui, _| {
                ui.horizontal_wrapped(|ui| {
                    let id = ui.label(RichText::new("Server Name").size(13.0).color(FAINT)).id;
                    ui.add(egui::TextEdit::singleline(&mut self.server_name).align(egui::Align2::LEFT_CENTER).desired_width(150.0).char_limit(30)).labelled_by(id);
                    ui.add_space(6.0);
                    let id = ui.label(RichText::new("Link").size(13.0).color(FAINT)).id;
                    // the link lets anyone in, so it's hidden like a password
                    ui.add(egui::TextEdit::singleline(&mut self.server_link).align(egui::Align2::LEFT_CENTER).desired_width(230.0).password(true)).labelled_by(id);
                    ui.add_space(6.0);
                    let good = crate::rejoin::from_link(self.server_link.trim()).is_some();
                    ui.add_enabled_ui(good && !self.server_name.trim().is_empty(), |ui| add = primary(ui, "Save Server").clicked());
                    if !good && !self.server_link.trim().is_empty() {
                        ui.label(RichText::new("Not A Private Server Link").size(12.5).color(BAD));
                    }
                });
            });
            for (name, _) in &e.config.servers {
                let used: Vec<&str> = e.config.server_of.iter().filter(|(_, s)| *s == name).map(|(a, _)| a.as_str()).collect();
                let note = if used.is_empty() { "No alt uses it yet".to_string() } else { format!("For {}", used.join(", ")) };
                row(ui, Icon::Link, name, &note, |ui, id| if action(ui, "Forget", false).labelled_by(id).clicked() { drop = Some(name.clone()) });
            }
        });
        card(ui, "Where Each Alt Goes", "", |ui| {
            if alts.is_empty() {
                empty(ui, Icon::Desktop, "No Alts Yet", "Add one on the Alts tab");
            }
            for a in alts {
                row(ui, Icon::Person, a, "Join sends it there now. Rejoin After A Crash on its page sends it back there by itself", |ui, id| {
                    ui.add_enabled_ui(e.config.server(a).is_some(), |ui| if button(ui, None, "Join", false, true).on_hover_text(format!("Sends {a} there")).clicked() { join = Some(a.clone()) });
                    server_pick(ui, e, a, id, "None");
                });
            }
        });
        if add && e.config.save_server(&self.server_name, &self.server_link) {
            self.server_name.clear();
            self.server_link.clear();
        }
        if let Some(name) = drop {
            e.config.drop_server(&name);
        }
        if let Some(a) = join {
            e.join(&a);
            if !self.wins.iter().any(|w| w.kind == Kind::Rdp(a.clone())) {
                self.open_alts(e, vec![a]);   // it joins once it's signed in
            }
        }
    }
}

/// Pick one of the saved private servers for a Windows user; `none` is what no pick is called.
fn server_pick(ui: &mut Ui, e: &mut Engine, name: &str, label: egui::Id, none: &str) {
    let options: Vec<(usize, String)> = std::iter::once((usize::MAX, none.to_string())).chain(e.config.servers.iter().map(|s| s.0.clone()).enumerate()).collect();
    let mut at = e.config.server_of.get(name).and_then(|n| e.config.servers.iter().position(|s| s.0 == *n)).unwrap_or(usize::MAX);
    if dropdown(ui, &format!("server-{name}"), label, &mut at, &options) {
        match e.config.servers.get(at) {
            Some((server, _)) => { e.config.server_of.insert(name.into(), server.clone()); }
            None => { e.config.server_of.remove(name); }
        }
    }
}
