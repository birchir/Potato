//! Draws the real window with fake accounts (src/system_demo.rs) and saves target/window-*.png, so the layout
//! can be checked without Windows: an account page at the default size (and its Trim All result) and maximized
//! on a 1080p screen, and the Whole PC page. Needs a GPU or a software Vulkan driver (lavapipe): cargo test --test window -- --ignored
#![cfg(not(windows))]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

/// Both tests save to the same settings file, so they take turns.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Every test run gets its own empty settings folder (the demo's ProgramData), so what the clicks save can be checked.
fn data_dir() -> std::path::PathBuf {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let d = std::env::temp_dir().join("potato-test-programdata");   // a TMPDIR of its own lets the two tests run at the same time
        let _ = std::fs::remove_dir_all(&d);
        unsafe { std::env::set_var("ProgramData", &d) };   // before any engine starts: the tests share it
        // each demo account signed in to one of Roblox's own accounts, so real avatars load
        for (name, id, user) in [("Roblox", 1, "Roblox"), ("Main", 156, "builderman"), ("Alt1", 2, "John Doe"), ("Alt2", 3, "Jane Doe")] {
            let dir = std::env::temp_dir().join("potato-demo").join(name).join("Roblox").join("LocalStorage");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("appStorage.json"), format!(r#"{{"UserId":"{id}","Username":"{user}"}}"#)).unwrap();
        }
        // Jay's desktop: three Roblox accounts at once, a log each (made a second apart, like
        // clients opened one after another)
        let logs = std::env::temp_dir().join("potato-demo").join("Jay").join("Roblox").join("logs");
        let _ = std::fs::remove_dir_all(&logs);
        std::fs::create_dir_all(&logs).unwrap();
        for (i, id) in [261u64, 16, 1311].iter().enumerate() {
            std::fs::write(logs.join(format!("0.1_2026112{i}T100000Z_Player_ABC{i}_last.log")),
                format!("[FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:1537690962, universeid:601130232, userid:{id}, joinid:x\n")).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1100));
        }
        // pictures of real Remote Desktop windows in place of the live ones, which only Windows has (if someone put
        // some in target/stand-ins)
        if let Ok(dir) = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("stand-ins")) {
            for f in dir.flatten() {
                let _ = std::fs::copy(f.path(), std::env::temp_dir().join("potato-demo").join(f.file_name()));
            }
        }
        for (name, id, universe) in [("Roblox", 1u64, 994732206u64), ("Main", 156, 3317771874), ("Alt1", 2, 601130232), ("Alt2", 3, 601130232)] {
            let logs = std::env::temp_dir().join("potato-demo").join(name).join("Roblox").join("logs");
            let _ = std::fs::remove_dir_all(&logs);
            std::fs::create_dir_all(&logs).unwrap();
            std::fs::write(logs.join("0.1_20261126T100000Z_Player_X_last.log"),
                format!("[FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:1, universeid:{universe}, userid:{id}, joinid:x\n")).unwrap();
        }
        d
    }).clone()
}

fn harness(size: [f32; 2]) -> Harness<'static, potato::app::App> {
    data_dir();
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(2.0).with_step_dt(1.0 / 60.0).build_eframe(|cc| potato::app::App::new(cc));
    h.ctx.set_missing_glyph_policy(egui::epaint::text::MissingGlyphPolicy::Tofu);
    h.run_steps(6);
    for _ in 0..60 {   // the avatars download in the background
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run_steps(1);
    }
    h
}

fn save(h: &mut Harness<'static, potato::app::App>, name: &str) {
    h.run_steps(20);   // every animation settled
    let image = h.render().expect("render");
    image.save(format!("{}/target/window-{name}.png", env!("CARGO_MANIFEST_DIR"))).expect("save");
}

#[test]
#[ignore]
fn draw_the_window() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = harness([1180.0, 800.0]);   // the window's own size when it opens
    steps(&mut h, 2100);   // the graphs fill in
    save(&mut h, "overview");
    h.get_by_label("Live Windows").scroll_to_me();
    h.run_steps(20);
    for size in ["Small", "Medium", "Large"] {
        h.get_by_role_and_label(egui::accesskit::Role::RadioButton, size).click();
        h.run_steps(4);
        save(&mut h, &format!("tiles-{}", size.to_lowercase()));
    }
}

#[test]
#[ignore]
fn draw_the_other_sizes_and_pages() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = harness([1000.0, 760.0]);
    save(&mut h, "default");
    h.get_by_label("Free Roblox RAM").click();
    for _ in 0..40 {   // the trim runs on its own thread, then its result floats up
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run_steps(1);
    }
    save(&mut h, "toast");
    let mut h = harness([1920.0, 1000.0]);
    steps(&mut h, 2100);
    save(&mut h, "maximized");
    let mut h = harness([900.0, 600.0]);   // as small as it goes
    save(&mut h, "smallest");
    for _ in 0..7 {   // the keyboard's ring
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
    }
    save(&mut h, "keyboard");
    let mut h = harness([1180.0, 860.0]);
    h.get_by_role_and_label(egui::accesskit::Role::Tab, "Accounts").click();
    h.run_steps(4);
    save(&mut h, "accounts");
    h.get_by_label("Shedletsky, on Jay").click();
    h.run_steps(6);
    assert!(h.query_by_label("Its Own CPU Settings").is_none() && h.query_all_by_label("Lowest Graphics").count() > 0, "a Roblox opens its Windows user's settings");
    h.get_by_role_and_label(egui::accesskit::Role::Switch, "Rejoin After A Crash").scroll_to_me();
    h.run_steps(30);
    assert!(h.query_by_label("Private Server").is_some(), "the private server sits under Rejoin After A Crash");
    save(&mut h, "roblox-account");
    let mut h = harness([1180.0, 800.0]);
    h.get_by_role_and_label(egui::accesskit::Role::Tab, "Performance").click();
    h.run_steps(4);
    steps(&mut h, 14);
    save(&mut h, "whole-pc");
    let mut h = harness([1180.0, 860.0]);
    h.get_by_role_and_label(egui::accesskit::Role::Tab, "RDPs").click();
    h.run_steps(4);
    save(&mut h, "rdp");
}

fn steps(h: &mut Harness<'static, potato::app::App>, n: usize) {
    for _ in 0..n {
        std::thread::sleep(std::time::Duration::from_millis(30));
        h.run_steps(1);
    }
}

/// Bring a setting further down a long page into view.
fn scroll_to(h: &mut Harness<'static, potato::app::App>, label: &str) {
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    steps(h, 20);
}

fn saved() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(data_dir().join("Potato").join("settings.json")).expect("settings saved")).unwrap()
}

/// The pages for alts: playing one, the setup steps, and saved private servers.
#[test]
#[ignore]
fn play_set_up_and_private_servers() {
    use egui::accesskit::Role;
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = harness([1180.0, 800.0]);
    h.get_by_label("Picture Of Alt1").scroll_to_me();
    steps(&mut h, 20);
    h.get_by_label("Picture Of Alt1").click();
    steps(&mut h, 6);
    save(&mut h, "play");
    let on = |h: &Harness<'static, potato::app::App>, name: &str| h.get_by_role_and_label(Role::RadioButton, name).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    assert!(on(&h, "Alt1"), "the picture opens the alt inside Potato");
    h.get_by_role_and_label(Role::RadioButton, "Alt2").click();
    steps(&mut h, 4);
    assert!(on(&h, "Alt2"), "one click switches alts");
    h.get_by_role_and_label(Role::Button, "Back").click();
    steps(&mut h, 4);
    assert!(h.query_by_label("Live Windows").is_some(), "Back goes to the Overview");
    h.get_by_label("Picture Of Alt1").click();
    steps(&mut h, 6);
    h.get_by_role_and_label(Role::Button, "Move Out").click();
    steps(&mut h, 4);
    assert!(h.query_by_label("Live Windows").is_some(), "a moved out alt has its own window, so its page closes");

    h.get_by_role_and_label(Role::Tab, "RDPs").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Switch, "Fix Frozen Alts").scroll_to_me();
    steps(&mut h, 20);
    save(&mut h, "rdp-alt-windows");
    h.get_by_role_and_label(Role::Switch, "Fix Frozen Alts").click();
    steps(&mut h, 4);
    assert_eq!(saved()["fixFrozen"], false);
    h.get_by_role_and_label(Role::Tab, "Private Servers").click();
    steps(&mut h, 4);
    for (label, role, text) in [("Server Name", Role::TextInput, "Farm"), ("Link", Role::PasswordInput, "https://www.roblox.com/share?code=abc123&type=Server")] {
        h.get_by_role_and_label(role, label).focus();
        steps(&mut h, 2);
        h.get_by_role_and_label(role, label).type_text(text);
        steps(&mut h, 2);
    }
    h.get_by_role_and_label(Role::Button, "Save Server").click();
    steps(&mut h, 4);
    assert_eq!(saved()["servers"][0]["name"], "Farm");
    h.get_by_role_and_label(Role::ComboBox, "Alt1").click();
    steps(&mut h, 4);
    h.get_all_by_role_and_label(Role::Button, "Farm").last().unwrap().click();   // the first is its Forget button
    steps(&mut h, 4);
    assert_eq!(saved()["serverOf"]["Alt1"], "Farm", "each alt has its own server");
    save(&mut h, "private-servers");
    h.get_all_by_role_and_label(Role::Button, "Join").next().unwrap();
    // the desktop user picks one next to Rejoin After A Crash
    h.get_by_role_and_label(Role::Tab, "Accounts").click();
    steps(&mut h, 4);
    h.get_by_label("Main").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Switch, "Rejoin After A Crash").scroll_to_me();
    steps(&mut h, 20);
    h.get_by_role_and_label(Role::Switch, "Rejoin After A Crash").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::ComboBox, "Private Server").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Farm").click();
    steps(&mut h, 4);
    assert_eq!(saved()["serverOf"]["Main"], "Farm", "a crash sends it to the picked server");
    save(&mut h, "rejoin-server");
    h.get_by_role_and_label(Role::Tab, "RDPs").click();
    steps(&mut h, 4);

    h.get_by_role_and_label(Role::Tab, "Alts").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Set Up").click();
    steps(&mut h, 80);
    save(&mut h, "set-up");
    assert!(h.query_by_label_contains("Signed in as John Doe").is_some(), "it knows who is signed in");
    h.get_by_role_and_label(Role::PasswordInput, "Password").focus();
    steps(&mut h, 2);
    h.get_by_role_and_label(Role::PasswordInput, "Password").type_text("Potato123!");
    steps(&mut h, 2);
    h.get_by_role_and_label(Role::Button, "Make 2 Alts").click();
    steps(&mut h, 30);
    assert!(h.query_by_label_contains("Your Alts Are Ready").is_some());

    h.get_by_role_and_label(Role::Tab, "Settings").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Uninstall Potato").click();
    steps(&mut h, 2);
    assert!(h.query_by_label("Click Again").is_some() || h.query_by_label_contains("Uninstall Potato").is_some());
    save(&mut h, "uninstall");
}

/// Clicks and types through every control like a person would, then checks what was saved.
#[test]
#[ignore]
fn click_and_type_everywhere() {
    use egui::accesskit::Role;
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = harness([1400.0, 900.0]);
    // Overview: free one tile's RAM, then every picture size really changes the pictures
    h.get_all_by_label("Free RAM").next().expect("a tile with Free RAM").scroll_to_me();   // the pictures are under the graph
    steps(&mut h, 20);
    h.get_all_by_label("Free RAM").next().expect("a tile with Free RAM").click();
    let mut said = false;
    for _ in 0..160 {   // it runs on its own thread: wait up to ~5 s for its result
        steps(&mut h, 1);
        if h.query_by_label_contains("From Alt1").is_some() {
            said = true;
            break;
        }
    }
    assert!(said, "the tile says what it freed");
    let width = |h: &Harness<'static, potato::app::App>| h.get_by_label("Picture Of Alt1").rect().width();
    let mut widths = Vec::new();
    for size in ["Small", "Medium", "Large"] {
        h.get_by_role_and_label(Role::RadioButton, size).click();
        steps(&mut h, 4);
        widths.push(width(&h));
    }
    assert!(widths[0] < widths[1] && widths[1] < widths[2], "Small, Medium and Large each change the pictures: {widths:?}");
    h.get_by_role_and_label(Role::Button, "Hide Previews").click();
    steps(&mut h, 4);
    assert!(h.query_by_label("Picture Of Alt1").is_none(), "no pictures while hidden");
    assert!(h.query_by_label_contains("of a CPU core per alt").is_some(), "it says what showing them costs");
    save(&mut h, "previews-hidden");
    h.get_by_role_and_label(Role::Button, "Show Alt1").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Back").click();
    potato::preview::OUTSIDE.store(true, std::sync::atomic::Ordering::Relaxed);
    steps(&mut h, 20);
    h.get_by_role_and_label(Role::Button, "Show Previews").click();
    steps(&mut h, 20);
    save(&mut h, "move-in");
    // no saved password: it asks, checks it with Windows, and only then moves the alt
    let missing = || potato::system::NO_LOGIN.load(std::sync::atomic::Ordering::Relaxed);
    potato::system::NO_LOGIN.store(true, std::sync::atomic::Ordering::Relaxed);
    h.get_by_role_and_label(Role::Button, "Move Alt1 Into Potato").click();
    steps(&mut h, 6);
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    steps(&mut h, 4);
    assert!(h.query_by_label("Windows Password").is_none() && missing(), "Cancel changes nothing");
    h.get_by_role_and_label(Role::Button, "Move Alt1 Into Potato").click();
    steps(&mut h, 6);
    h.get_by_role_and_label(Role::PasswordInput, "Windows Password").type_text("wrong");
    steps(&mut h, 2);
    h.get_by_role_and_label(Role::Button, "Save And Move In").click();
    steps(&mut h, 4);
    assert!(h.query_by_label("That Password Is Wrong").is_some() && missing(), "a wrong password is never saved");
    save(&mut h, "alt-password");
    h.get_by_role_and_label(Role::PasswordInput, "Windows Password").focus();
    steps(&mut h, 2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    steps(&mut h, 1);
    h.get_by_role_and_label(Role::PasswordInput, "Windows Password").type_text("right");
    steps(&mut h, 2);
    h.key_press(egui::Key::Enter);
    steps(&mut h, 4);
    assert!(h.query_by_label("Windows Password").is_none() && !missing(), "the right one is saved and the alt moves in");
    potato::preview::OUTSIDE.store(false, std::sync::atomic::Ordering::Relaxed);
    assert!(h.query_by_label("Picture Of Alt1").is_some());
    // the command bar's buttons each do something
    h.get_by_label("Free PC RAM").scroll_to_me();
    steps(&mut h, 20);
    h.get_by_label("Free PC RAM").click();
    let mut said = false;
    for _ in 0..160 {
        steps(&mut h, 1);
        if h.query_by_label_contains("Of PC RAM").is_some() {
            said = true;
            break;
        }
    }
    assert!(said, "Free PC RAM says what it freed");
    h.get_by_label("Restart Roblox").click();
    steps(&mut h, 2);
    assert!(h.query_by_label("Click Again To Restart").is_some(), "Restart Roblox asks for a second click");
    h.get_by_label("Click Again To Restart").click();
    let mut said = false;
    for _ in 0..160 {
        steps(&mut h, 1);
        if h.query_all_by_label_contains("Couldn't Tell Which Server").count() + h.query_all_by_label_contains("Restarting").count() > 0 {
            said = true;
            break;
        }
    }
    assert!(said, "the second click restarts");
    h.get_by_role_and_label(Role::RadioButton, "RAM").click();
    steps(&mut h, 4);
    assert!(h.query_by_label_contains("RAM over the last").is_some(), "the graph switches to RAM");
    save(&mut h, "clicked-overview");

    // Accounts: open Alt1's card, pick a preset, then type an FPS cap over it
    h.get_by_role_and_label(Role::Tab, "Accounts").click();
    steps(&mut h, 4);
    // every open Roblox sits in its own Windows user's box: under that user's name, above the next one's
    let top = |h: &Harness<'static, potato::app::App>, name: &str| h.get_by_role_and_label(Role::Button, name).rect().top();
    for (roblox, user, next) in [("Shedletsky, on Jay", "Jay", "Roblox"), ("FFJosh, on Jay", "Jay", "Roblox"), ("builderman, on Main", "Main", "Alt1"), ("John Doe, on Alt1", "Alt1", "Alt2")] {
        assert!(top(&h, user) < top(&h, roblox) && top(&h, roblox) < top(&h, next), "{roblox} belongs inside {user}'s box");
    }
    // a row's switch turns Potato off and on for that account without leaving the list
    for want in [false, true] {
        h.get_by_role_and_label(Role::Switch, "Potato Runs Alt2").click();
        steps(&mut h, 4);
        assert_eq!(saved()["accounts"]["S-1-5-21-4"]["on"], want, "the row's switch");
        assert!(h.query_by_role_and_label(Role::Switch, "Potato Runs Alt2").is_some(), "and the list stays open");
    }
    save(&mut h, "clicked-accounts");
    // a row opens its account's page
    h.get_by_role_and_label(Role::Button, "Alt2").click();
    steps(&mut h, 4);
    assert!(h.query_by_role_and_label(Role::Switch, "Let Potato Run This Account").is_some(), "Alt2's page");
    h.get_by_role_and_label(Role::Button, "Alt1").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::RadioButton, "Max Savings").click();
    steps(&mut h, 4);
    let a = &saved()["accounts"]["S-1-5-21-3"];
    assert_eq!((a["ultraLow"].as_bool(), a["fpsCap"].as_u64(), a["priority"].as_str()), (Some(true), Some(30), Some("belowNormal")), "Max Savings");
    let fps = h.get_by_label("FPS Cap");
    fps.focus();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label("FPS Cap").type_text("45 fps");
    steps(&mut h, 4);
    assert_eq!(saved()["accounts"]["S-1-5-21-3"]["fpsCap"], 45, "typing 45 fps saves 45");
    h.get_by_role_and_label(Role::RadioButton, "Low").scroll_to_me();   // priority, further down the panel
    steps(&mut h, 20);
    h.get_by_role_and_label(Role::RadioButton, "Low").click();
    steps(&mut h, 4);
    assert_eq!(saved()["accounts"]["S-1-5-21-3"]["priority"], "idle");
    h.get_by_role_and_label(Role::Switch, "Mute").scroll_to_me();
    steps(&mut h, 20);
    h.get_by_role_and_label(Role::Switch, "Mute").click();
    steps(&mut h, 4);
    assert_eq!(saved()["accounts"]["S-1-5-21-3"]["mute"], false, "Mute switch flips");
    save(&mut h, "clicked-account");

    // Performance: Apply Recommended Tweaks, a switch back off, then the core split by hand
    h.get_by_role_and_label(Role::Tab, "Performance").click();
    steps(&mut h, 10);
    h.get_by_role_and_label(Role::Button, "Apply Recommended Tweaks").click();
    steps(&mut h, 30);
    assert_eq!((saved()["coresPerRdp"].as_u64(), saved()["coresForRdps"].as_u64(), saved()["trimMinutes"].as_u64()), (Some(2), Some(2), Some(1)), "RAM every minute, and the cores are the guide's");
    assert_eq!((saved()["restartHours"].as_u64(), saved()["slowHogs"].as_bool(), saved()["shutdownAt"].as_str()), (Some(0), Some(true), Some("")));
    assert!(saved()["accounts"].as_object().unwrap().values().all(|a| a["ultraLow"] == true && a["fpsCap"] == 30 && a["mute"] == true), "every account is on Max Savings");
    assert_eq!(saved()["lightRdps"], true, "and turns Lighter RDPs on");
    let p = potato::power::read();
    assert!(p.high_performance && p.fast_startup_off, "and Windows is set like the guides");
    assert!(!p.updates_off, "but never stops Windows Updates by itself");
    assert!(h.query_by_label_contains("Recommended Tweaks Are On").is_some());
    h.get_by_role_and_label(Role::Switch, "High Performance Power Plan").click();
    steps(&mut h, 30);
    assert!(!potato::power::read().high_performance, "its switch puts the power plan back");
    save(&mut h, "performance-optimize");
    scroll_to(&mut h, "Slow Down CPU Hogs");
    save(&mut h, "performance-cpu");
    h.get_by_role_and_label(Role::Switch, "Slow Down CPU Hogs").click();
    steps(&mut h, 4);
    assert_eq!(saved()["slowHogs"], false, "its switch turns it off");
    scroll_to(&mut h, "Above 4G Decoding");
    save(&mut h, "performance-bios");
    scroll_to(&mut h, "Remove Windows Bloat");
    h.get_by_role_and_label(Role::Button, "Remove Windows Bloat").click();
    steps(&mut h, 30);
    assert!(h.query_by_label_contains("Opened The Script").is_some(), "the script opens after a restore point");
    scroll_to(&mut h, "Stop Windows Updates");
    h.get_by_role_and_label(Role::Button, "Stop Windows Updates").click();
    steps(&mut h, 30);
    assert!(potato::power::read().updates_off && saved()["blockUpdates"] == true, "Stop Windows Updates stops them and remembers it");
    assert!(h.query_all_by_label_contains("Microsoft Store").count() >= 2, "and warns about the Microsoft Store, on the page and when it's done");
    save(&mut h, "performance-windows");
    scroll_to(&mut h, "Restart Roblox");
    save(&mut h, "performance-ram");
    scroll_to(&mut h, "Potato Itself");
    assert!(h.query_by_label("Small Preview").is_some() && h.query_by_label("About 4%").is_some(), "it says what a preview costs");
    save(&mut h, "performance-costs");
    h.get_by_label("Logical Cores For RDPs And Macros").scroll_to_me();
    steps(&mut h, 20);
    h.get_by_label("Logical Cores For RDPs And Macros").click();
    steps(&mut h, 4);
    h.get_by_label("Last 3").click();
    steps(&mut h, 4);
    assert_eq!(saved()["coresForRdps"], 3);
    save(&mut h, "clicked-performance");

    // RDPs: the lag switches answer (the demo Windows keeps its answers, so the toast is the check)
    assert!(h.query_all_by_label("Restart The PC").count() >= 2, "settings say what they need");
    for (name, says) in [("Use The Graphics Card In RDPs", "Restart The PC To"), ("Use The Older RDP Display Driver", "Restart The PC To"), ("Use TCP Instead Of UDP", "Reconnect Your RDPs")] {
        scroll_to(&mut h, name);
        h.get_by_role_and_label(Role::Switch, name).click();
        steps(&mut h, 30);
        assert!(h.query_by_label_contains(says).is_some(), "{name}");
    }
    save(&mut h, "rdp-lag");
    h.get_by_role_and_label(Role::Tab, "Multiple RDPs").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Make Every Account Never Expire").click();
    steps(&mut h, 30);
    assert!(h.query_by_label_contains("Never Expires").is_some(), "Never Expire ran");

    // RDPs: boosting size, a desktop shortcut, a new account typed in
    save(&mut h, "rdp-service");
    h.get_by_role_and_label(Role::Tab, "Performance").click();
    steps(&mut h, 4);
    scroll_to(&mut h, "Stop Windows Updates");
    h.get_by_role_and_label(Role::Button, "Stop Windows Updates").click();   // now its Undo
    steps(&mut h, 30);
    assert!(!potato::power::read().updates_off && saved()["blockUpdates"] == false, "Undo turns updates back on");
    h.get_by_role_and_label(Role::Tab, "RDPs").click();
    steps(&mut h, 4);
    h.get_all_by_role_and_label(Role::RadioButton, "1800x768").next().expect("Alt1's size").scroll_to_me();
    steps(&mut h, 4);
    h.get_all_by_role_and_label(Role::RadioButton, "1800x768").next().unwrap().click();
    steps(&mut h, 4);
    assert_eq!(saved()["rdpWide"], serde_json::json!(["Alt1"]));
    let file = std::fs::read_to_string(data_dir().join("Potato").join("rdp").join("Alt1.rdp")).expect("Alt1.rdp written");
    for line in ["desktopwidth:i:1800", "audiomode:i:2", "redirectdrives:i:0", "disable wallpaper:i:1", "keyboardhook:i:0"] {
        assert!(file.contains(line), "{line}");
    }
    h.get_by_role_and_label(Role::Switch, "Open Alt1 When I Sign In To Windows").click();
    steps(&mut h, 4);
    assert_eq!(saved()["rdpStartup"], serde_json::json!(["Alt1"]), "the sign-in switch saves");
    h.get_by_label("More For Alt1").click();
    steps(&mut h, 4);
    save(&mut h, "rdp-menu");
    h.get_by_label("Desktop Shortcut").click();
    steps(&mut h, 6);
    assert!(h.query_by_label_contains("On Your Desktop").is_some(), "the shortcut says where it went");
    h.get_by_label("More For Alt1").click();
    steps(&mut h, 4);
    h.get_by_label("Remove").click();
    steps(&mut h, 4);
    h.get_by_label("Click Again").click();
    steps(&mut h, 30);
    assert!(h.query_by_label_contains("Removed The Alt").is_some(), "Remove asks twice, then removes");
    h.get_by_role_and_label(Role::Button, "New Alt").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::TextInput, "Name").focus();
    steps(&mut h, 2);
    h.get_by_role_and_label(Role::TextInput, "Name").type_text("Alt3");
    h.get_by_role_and_label(Role::PasswordInput, "Password").focus();
    steps(&mut h, 2);
    h.get_by_role_and_label(Role::PasswordInput, "Password").type_text("Potato123!");
    steps(&mut h, 2);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Name").value().as_deref(), Some("Alt3"), "the name was typed");
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Add Alt").click();
    steps(&mut h, 30);
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Name").value().as_deref(), Some(""), "the name box clears once the account is made");
    save(&mut h, "clicked-rdp");

    // Settings: a wrong webhook is caught as it's typed
    h.get_by_role_and_label(Role::Tab, "Settings").click();
    steps(&mut h, 4);
    h.get_by_role_and_label(Role::Switch, "Tell Me When RAM Is Freed").click();
    steps(&mut h, 4);
    assert_eq!(saved()["notify"], false, "the notification switch flips");
    h.get_by_label("Webhook").focus();
    steps(&mut h, 2);
    h.get_by_label("Webhook").type_text("https://example.com/not-discord");
    steps(&mut h, 4);
    save(&mut h, "clicked-settings");
    assert!(h.query_by_label("Not A Discord Webhook").is_some());
}
