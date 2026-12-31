//! Settings and updates.
use super::*;

impl App {
    /// Stop Windows Update: one row, used on Performance and RDPs (an update can turn off Multiple RDPs). Potato keeps it stopped while it's on, since Windows turns its update service back on by itself.
    pub(super) fn updates_row(&mut self, ui: &mut Ui, e: &mut Engine) {
        let power = *self.power.lock().unwrap();
        let busy = *self.busy.lock().unwrap();
        let off = power.is_some_and(|p| p.updates_off);
        let note = if off {
            "On. Windows won't update or restart for updates. The Microsoft Store (and Roblox from the Store) can't install or update apps until you undo this"
        } else {
            "Windows stops updating and restarting by itself. The Microsoft Store can't install or update apps while it's on.\nWith Allow Multiple RDPs: Windows updates can turn that off, and this stops them"
        };
        let mut click = false;
        row(ui, Icon::Shield, "Stop Windows Updates", note, |ui, id| {
            ui.add_enabled_ui(busy.is_none() && power.is_some(), |ui| {
                click = action(ui, if off { "Undo" } else { "Stop Updates" }, busy == Some("power")).labelled_by(id).clicked();
            });
        });
        if click {
            e.config.block_updates = !off;
            self.apply_power(ui.ctx(), vec![(Item::UpdatesOff, !off)]);
        }
    }

    /// Notifications, the Discord report and Potato itself.
    pub(super) fn settings_page(&mut self, ui: &mut Ui, e: &mut Engine) {
        page_head(ui, "Settings", &format!("Potato {}", env!("CARGO_PKG_VERSION")), |_| {});
        let (mut test, mut restore, mut uninstall) = (false, false, false);
        let sure = self.confirm_uninstall.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
        let busy = *self.busy.lock().unwrap();
        let c = &mut e.config;
        let webhook_text = &mut self.webhook_text;
        card(ui, "Discord", "", |ui| {
            stack_row(ui, Icon::Link, "Webhook", "Sends an update with a picture of every alt each hour. Get the link in Discord: channel settings, Integrations, Webhooks, Copy Webhook URL", |ui, id| {
                let text = webhook_text.get_or_insert_with(|| c.discord.webhook.clone());
                let hide = !text.is_empty();   // the link is a password for the channel
                let r = ui.add(egui::TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER).desired_width(ui.available_width()).hint_text("https://discord.com/api/webhooks/...").password(hide)).labelled_by(id);
                if r.changed() {
                    *text = text.trim().to_string();
                    if text.is_empty() || crate::config::Discord::valid_webhook(text) {
                        c.discord.webhook = text.clone();
                    }
                }
                if !text.is_empty() && !crate::config::Discord::valid_webhook(text) {
                    ui.add(egui::Label::new(RichText::new("Not A Discord Webhook").size(12.5).color(BAD)).extend());
                }
            });
            switch_row(ui, Icon::Camera, "Include Screenshots", "A picture of each alt's Roblox. Minimized or disconnected alts can't be pictured", &mut c.discord.screenshots);
            row(ui, Icon::Send, "Send One Now", "To check it works", |ui, id| {
                ui.add_enabled_ui(!c.discord.webhook.is_empty(), |ui| test = action(ui, "Send", false).labelled_by(id).clicked());
            });
        });
        card(ui, "Notifications", "", |ui| {
            switch_row(ui, Icon::Bell, "Tell Me When RAM Is Freed", "A Windows notification each time Potato frees RAM", &mut c.notify);
        });
        card(ui, "Potato", "", |ui| {
            row(ui, Icon::Undo, "Undo Everything Potato Changed", "Puts every Roblox file back the way it was and turns Potato off on every account", |ui, id| {
                restore = action(ui, "Undo All", false).labelled_by(id).clicked();
            });
            row(ui, Icon::Delete, "Uninstall Potato", "Puts Roblox and Windows back to how they come, then deletes Potato. Your alts stay as Windows accounts: remove them on the RDPs page first if you don't want them", |ui, id| {
                ui.add_enabled_ui(busy.is_none(), |ui| {
                    uninstall = action(ui, if busy == Some("uninstall") { "Uninstalling" } else if sure { "Click Again" } else { "Uninstall" }, busy == Some("uninstall")).labelled_by(id).clicked();
                });
            });
            row(ui, Icon::Exit, "Quit Potato", "Closing the window only minimizes it, so Potato keeps working. After Quit your alts stay connected, each in its own window", |ui, id| {
                if action(ui, "Quit", false).labelled_by(id).clicked() {
                    #[cfg(windows)]
                    crate::tray::quit();
                    #[cfg(not(windows))]
                    std::process::exit(0);
                }
            });
        });
        if test {
            e.send_report_now();
            e.note = "Sending An Update To Discord".into();
        }
        if uninstall && !sure {
            self.confirm_uninstall = Some(Instant::now());
            ui.ctx().request_repaint_after(Duration::from_secs(4));
        } else if uninstall {
            self.confirm_uninstall = None;
            *self.busy.lock().unwrap() = Some("uninstall");
            let (engine, flag, ctx) = (self.engine.clone(), self.busy.clone(), ui.ctx().clone());
            std::thread::spawn(move || {
                Engine::uninstall(&engine);
                *flag.lock().unwrap() = None;
                ctx.request_repaint();
            });
        }
        if restore {
            e.restore();
            self.fps_text.clear();
        }
    }
}
