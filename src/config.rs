//! Potato's own settings, one JSON file shared by every Windows user on the PC: one set of settings per
//! Windows account (each RDP login is its own account), plus a few that are the same for the whole PC.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::tweaks::Plan;

/// CPU priority for Roblox clients. Normal leaves Windows' default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Priority {
    Normal,
    BelowNormal,
    Idle,
}

impl Priority {
    pub const ALL: [Priority; 3] = [Priority::Normal, Priority::BelowNormal, Priority::Idle];

    pub fn label(self) -> &'static str {
        match self {
            Priority::Normal => "Normal",
            Priority::BelowNormal => "Lower",
            Priority::Idle => "Low",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Priority::Normal => "normal",
            Priority::BelowNormal => "belowNormal",
            Priority::Idle => "idle",
        }
    }
}

/// Everything Potato does to one Windows account's Roblox.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    /// off: Potato leaves this account alone
    pub on: bool,
    pub plan: Plan,
    pub priority: Priority,
    /// Windows 11 Efficiency Mode
    pub efficiency: bool,
    /// Windows ignores Roblox asking to be woken every millisecond (Windows 11 only)
    pub fewer_wakeups: bool,
    /// keep only this many Roblox clients, the newest; older ones are closed (0 = off)
    pub max_clients: u32,
    /// let several Roblox clients run at once in this account's login (its helper holds Roblox's one-client lock)
    pub multi_roblox: bool,
    /// silence the clients (the account's helper does it, in its own login)
    pub mute: bool,
    /// restart a client into its server once it uses more than this many MB (0 = off)
    pub ram_limit_mb: u32,
    /// reopen a crashed client in the server it was in
    pub rejoin_crashed: bool,
}

/// One-click setups for an account, from the guides: alts that just need to stay in game, a middle ground, or
/// Roblox left as it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Preset {
    MaxSavings,
    Balanced,
    FullQuality,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::MaxSavings, Preset::Balanced, Preset::FullQuality];

    pub fn label(self) -> &'static str {
        match self {
            Preset::MaxSavings => "Max Savings",
            Preset::Balanced => "Balanced",
            Preset::FullQuality => "Full Quality",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Preset::MaxSavings => "Best for alts: even lower graphics, 30 FPS, lower priority, no sound",
            Preset::Balanced => "Lowest graphics, 60 FPS, no sound",
            Preset::FullQuality => "Roblox the way it normally is: no FPS cap, normal graphics",
        }
    }

    /// (lowest graphics, Ultra Low, FPS cap, priority, mute)
    fn values(self) -> (bool, bool, Option<u32>, Priority, bool) {
        match self {
            Preset::MaxSavings => (true, true, Some(30), Priority::BelowNormal, true),
            Preset::Balanced => (true, false, Some(60), Priority::Normal, true),
            Preset::FullQuality => (false, false, None, Priority::Normal, false),
        }
    }

    pub fn apply(self, a: &mut Account) {
        (a.plan.lowest_graphics, a.plan.ultra_low, a.plan.fps_cap, a.priority, a.mute) = self.values();
    }

    /// The preset an account matches, if any (anything changed by hand is "Custom").
    pub fn of(a: &Account) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.values() == (a.plan.lowest_graphics, a.plan.ultra_low, a.plan.fps_cap, a.priority, a.mute))
    }
}

impl Default for Account {
    /// what an account gets before anyone changes it: lowest graphics at 30 FPS, opened maximized
    fn default() -> Self {
        Account {
            on: true,
            plan: Plan { lowest_graphics: true, fps_cap: Some(30), ultra_low: false, maximized: true },
            priority: Priority::Normal,
            efficiency: false,
            fewer_wakeups: false,
            max_clients: 0,
            multi_roblox: false,
            mute: false,
            ram_limit_mb: 0,
            rejoin_crashed: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// by Windows account SID; accounts not listed get `Account::default()`
    pub accounts: BTreeMap<String, Account>,
    /// logical cores for each RDP, shared by every Roblox (0 = off: Windows decides)
    pub cores_per_rdp: u32,
    /// the last logical cores kept for Remote Desktop windows and AutoHotkey macros, away from Roblox (0 = off)
    pub helper_cores: u32,
    /// trim every Roblox client this often (0 = off)
    pub trim_minutes: u32,
    /// empty the standby list when RAM in use goes over this percent (0 = off)
    pub clean_above: u32,
    /// restart every client into its server this often (0 = off)
    pub restart_hours: u32,
    /// Roblox's upload speed limit in kbit/s (0 = none)
    pub upload_kbps: u32,
    /// Windows' Remote Desktop file has been seen patched for several sessions, so a revert gets a warning
    pub rdp_patched: bool,
    /// keep Windows Update stopped: Potato turns its service off again whenever Windows turns it back on
    pub block_updates: bool,
    /// Remote Desktop accounts opened when you sign in to Windows
    pub rdp_startup: Vec<String>,
    /// the Windows user (SID) who picked them: they open in that login only
    pub rdp_startup_user: String,
    /// Remote Desktop accounts that open at 1800x768 (the guide's size for boosting and Honeyday) instead of 1366x768
    pub rdp_wide: Vec<String>,
    /// Remote Desktop accounts that open at 1920x1080 (full HD)
    pub rdp_full: Vec<String>,
    /// programs hogging a full CPU wait behind Roblox (balance.rs)
    pub slow_hogs: bool,
    /// Lighter RDPs (light.rs): alts' own Windows runs less, and its idle RAM is freed
    pub light_rdps: bool,
    /// the Overview shows no live pictures, so alts count as hidden there too
    pub hide_previews: bool,
    /// an alt that stops answering is connected again, then restarted (watch.rs)
    pub fix_frozen: bool,
    /// saved private servers: a name and the link Roblox gave for it
    pub servers: Vec<(String, String)>,
    /// the saved server each alt joins, by the alt's name
    pub server_of: BTreeMap<String, String>,
    /// turn the PC off at this time each day, "HH:MM" (empty = never)
    pub shutdown_at: String,
    /// a Windows notification each time a trim or clean frees RAM
    pub notify: bool,
    pub discord: Discord,
}

/// Status reports posted to a Discord channel through a webhook.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Discord {
    /// https://discord.com/api/webhooks/... (empty = off)
    pub webhook: String,
    pub screenshots: bool,
}

impl Discord {
    /// Only Discord's own webhook addresses are used, so a typo can't send reports somewhere else.
    pub fn valid_webhook(url: &str) -> bool {
        ["https://discord.com/api/webhooks/", "https://discordapp.com/api/webhooks/", "https://ptb.discord.com/api/webhooks/", "https://canary.discord.com/api/webhooks/"]
            .iter().any(|p| url.strip_prefix(p).is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_'))))
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            accounts: BTreeMap::new(), cores_per_rdp: 2, helper_cores: 2, trim_minutes: 5, clean_above: 0, restart_hours: 0, upload_kbps: 0, rdp_patched: false, block_updates: false, rdp_startup: Vec::new(), rdp_startup_user: String::new(), rdp_wide: Vec::new(), rdp_full: Vec::new(), slow_hogs: true, light_rdps: false,
            hide_previews: false, fix_frozen: true, servers: Vec::new(), server_of: BTreeMap::new(),
            shutdown_at: String::new(), notify: true, discord: Discord { webhook: String::new(), screenshots: true },
        }
    }
}

impl Config {
    /// The window size an alt's Remote Desktop opens at: 1366x768 unless picked otherwise.
    pub fn rdp_size(&self, name: &str) -> (u32, u32) {
        let has = |l: &Vec<String>| l.iter().any(|n| n == name);
        if has(&self.rdp_full) { (1920, 1080) } else if has(&self.rdp_wide) { (1800, 768) } else { (1366, 768) }
    }

    /// The private server an alt joins, if one is picked for it and still saved.
    pub fn server(&self, alt: &str) -> Option<crate::rejoin::Server> {
        let name = self.server_of.iter().find(|(a, _)| a.eq_ignore_ascii_case(alt))?.1;
        self.servers.iter().find(|(n, _)| n == name).and_then(|(_, link)| crate::rejoin::from_link(link))
    }

    /// Save a private server under a name (the same name again replaces its link). False when the link isn't one.
    pub fn save_server(&mut self, name: &str, link: &str) -> bool {
        let (name, link) = (name.trim(), link.trim());
        if name.is_empty() || crate::rejoin::from_link(link).is_none() {
            return false;
        }
        match self.servers.iter_mut().find(|(n, _)| n == name) {
            Some(s) => s.1 = link.into(),
            None => self.servers.push((name.into(), link.into())),
        }
        true
    }

    pub fn drop_server(&mut self, name: &str) {
        self.servers.retain(|(n, _)| n != name);
        self.server_of.retain(|_, n| n != name);
    }

    /// Pick an alt's size: it's in at most one of the lists.
    pub fn set_rdp_size(&mut self, name: &str, size: (u32, u32)) {
        self.rdp_wide.retain(|n| n != name);
        self.rdp_full.retain(|n| n != name);
        match size {
            (1920, _) => self.rdp_full.push(name.into()),
            (1800, _) => self.rdp_wide.push(name.into()),
            _ => {}
        }
    }

    pub fn account(&self, sid: &str) -> Account {
        self.accounts.get(sid).cloned().unwrap_or_default()
    }

    pub fn account_mut(&mut self, sid: &str) -> &mut Account {
        self.accounts.entry(sid.to_string()).or_default()
    }

    pub fn to_json(&self) -> String {
        let accounts: serde_json::Map<String, Value> = self.accounts.iter().map(|(sid, a)| (sid.clone(), json!({
            "on": a.on, "lowestGraphics": a.plan.lowest_graphics, "fpsCap": a.plan.fps_cap, "ultraLow": a.plan.ultra_low,
            "maximized": a.plan.maximized, "priority": a.priority.key(), "efficiency": a.efficiency, "fewerWakeups": a.fewer_wakeups, "maxClients": a.max_clients, "multiRoblox": a.multi_roblox,
            "mute": a.mute, "ramLimitMb": a.ram_limit_mb, "rejoinCrashed": a.rejoin_crashed,
        }))).collect();
        serde_json::to_string_pretty(&json!({
            "accounts": accounts, "coresPerRdp": self.cores_per_rdp, "coresForRdps": self.helper_cores, "trimMinutes": self.trim_minutes, "cleanAbove": self.clean_above,
            "restartHours": self.restart_hours, "uploadKbps": self.upload_kbps, "rdpPatched": self.rdp_patched, "blockUpdates": self.block_updates, "rdpStartup": self.rdp_startup, "rdpStartupUser": self.rdp_startup_user, "rdpWide": self.rdp_wide, "rdpFull": self.rdp_full, "slowHogs": self.slow_hogs, "lightRdps": self.light_rdps, "shutdownAt": self.shutdown_at, "notify": self.notify,
            "hidePreviews": self.hide_previews, "fixFrozen": self.fix_frozen, "serverOf": self.server_of,
            "servers": self.servers.iter().map(|(name, link)| json!({ "name": name, "link": link })).collect::<Vec<_>>(),
            "discord": { "webhook": self.discord.webhook, "screenshots": self.discord.screenshots },
        }))
        .unwrap()
    }

    /// Settings from the file; anything missing or broken falls back to the default.
    pub fn from_json(text: &str) -> Config {
        let d = Config::default();
        let Ok(v) = serde_json::from_str::<Value>(text) else { return d };
        let names = |v: &Value| -> Vec<String> { v.as_array().map(|a| a.iter().filter_map(|n| n.as_str()).filter(|n| crate::rdp::valid_name(n)).map(String::from).collect()).unwrap_or_default() };
        let num = |v: &Value, or: u32| v.as_u64().map(|n| n as u32).unwrap_or(or);
        let accounts = v["accounts"].as_object().map(|m| m.iter().filter(|(sid, _)| !sid.starts_with("roblox:")).map(|(sid, a)| {   // older Potatos let a Roblox account have its own
            let base = Account::default();
            let flag = |k: &str, or: bool| a[k].as_bool().unwrap_or(or);
            (sid.clone(), Account {
                on: flag("on", base.on),
                plan: Plan {
                    lowest_graphics: flag("lowestGraphics", base.plan.lowest_graphics),
                    fps_cap: if a.get("fpsCap").is_some_and(Value::is_null) { None } else { Some(num(&a["fpsCap"], 30)) },
                    ultra_low: flag("ultraLow", base.plan.ultra_low),
                    maximized: flag("maximized", base.plan.maximized),
                },
                priority: Priority::ALL.into_iter().find(|p| a["priority"].as_str() == Some(p.key())).unwrap_or(base.priority),
                efficiency: flag("efficiency", base.efficiency),
                fewer_wakeups: flag("fewerWakeups", base.fewer_wakeups),
                max_clients: num(&a["maxClients"], 0),
                multi_roblox: flag("multiRoblox", base.multi_roblox),
                mute: flag("mute", base.mute),
                ram_limit_mb: num(&a["ramLimitMb"], 0),
                rejoin_crashed: flag("rejoinCrashed", base.rejoin_crashed),
            })
        }).collect()).unwrap_or_default();
        // up to 1.0.0 both were off unless picked, under the older names: a picked number stays, off becomes the guide's 2
        let cores = |now: &str, before: &str, guide: u32| num(&v[now], match num(&v[before], 0) { 0 => guide, picked => picked });
        Config {
            accounts,
            cores_per_rdp: cores("coresPerRdp", "coresPerClient", d.cores_per_rdp),
            helper_cores: cores("coresForRdps", "helperCores", d.helper_cores).min(4),
            trim_minutes: num(&v["trimMinutes"], d.trim_minutes),
            clean_above: num(&v["cleanAbove"], d.clean_above),
            restart_hours: num(&v["restartHours"], d.restart_hours),
            upload_kbps: num(&v["uploadKbps"], d.upload_kbps),
            rdp_patched: v["rdpPatched"].as_bool().unwrap_or(d.rdp_patched),
            block_updates: v["blockUpdates"].as_bool().unwrap_or(d.block_updates),
            rdp_startup: names(&v["rdpStartup"]),
            rdp_startup_user: v["rdpStartupUser"].as_str().unwrap_or_default().to_string(),
            rdp_wide: names(&v["rdpWide"]),
            rdp_full: names(&v["rdpFull"]),
            slow_hogs: v["slowHogs"].as_bool().unwrap_or(d.slow_hogs),
            light_rdps: v["lightRdps"].as_bool().unwrap_or(d.light_rdps),
            hide_previews: v["hidePreviews"].as_bool().unwrap_or(d.hide_previews),
            fix_frozen: v["fixFrozen"].as_bool().unwrap_or(d.fix_frozen),
            servers: v["servers"].as_array().into_iter().flatten().filter_map(|s| Some((s["name"].as_str()?.to_string(), s["link"].as_str()?.to_string())))
                .filter(|(_, link)| crate::rejoin::from_link(link).is_some()).collect(),
            server_of: v["serverOf"].as_object().into_iter().flatten().filter_map(|(alt, s)| Some((alt.clone(), s.as_str()?.to_string()))).collect(),
            shutdown_at: v["shutdownAt"].as_str().and_then(parse_time).map(format_time).unwrap_or_default(),
            notify: v["notify"].as_bool().unwrap_or(d.notify),
            discord: Discord {
                webhook: v["discord"]["webhook"].as_str().filter(|u| Discord::valid_webhook(u)).unwrap_or_default().to_string(),
                screenshots: v["discord"]["screenshots"].as_bool().unwrap_or(d.discord.screenshots),
            },
        }
    }
}

/// A time of day as minutes after midnight. Forgiving about how it's typed: "06:30", "6:30", "6.30", "630",
/// "0630", "18", "6pm", "6:30 pm".
pub fn parse_time(t: &str) -> Option<u32> {
    let t = t.trim().to_ascii_lowercase();
    let (t, pm) = match (t.strip_suffix("pm"), t.strip_suffix("am")) {
        (Some(x), _) => (x.trim().to_string(), Some(true)),
        (_, Some(x)) => (x.trim().to_string(), Some(false)),
        _ => (t, None),
    };
    let (h, m) = match t.split_once([':', '.']) {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None if t.len() >= 3 && t.len() <= 4 => (t[..t.len() - 2].parse().ok()?, t[t.len() - 2..].parse().ok()?),
        None => (t.parse().ok()?, 0),
    };
    let h = match pm {
        Some(true) if h < 12 => h + 12,
        Some(false) if h == 12 => 0,
        Some(_) if h > 12 => return None,
        _ => h,
    };
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A time back as "HH:MM".
pub fn format_time(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The clients to close when accounts have a client limit: per account, everything but its newest
/// `max_clients`. Each client is (account SID, PID, start time).
pub fn extra_clients(config: &Config, clients: &[(&str, u32, u64)]) -> Vec<u32> {
    let mut by_account: BTreeMap<&str, Vec<(u64, u32)>> = BTreeMap::new();
    for &(sid, pid, started) in clients {
        by_account.entry(sid).or_default().push((started, pid));
    }
    let mut out = Vec::new();
    for (sid, mut list) in by_account {
        let a = config.account(sid);
        if !a.on || a.max_clients == 0 || sid.is_empty() {
            continue;   // no limit, or a client whose account Potato couldn't read
        }
        list.sort_by(|x, y| y.cmp(x));   // newest first
        out.extend(list.into_iter().skip(a.max_clients as usize).map(|(_, pid)| pid));
    }
    out
}

/// How long a Roblox client may run without a window before it counts as stuck.
pub const STUCK_AFTER: std::time::Duration = std::time::Duration::from_secs(120);

/// Roblox clients that started but never opened a window (a launch without internet sits in the tray like
/// that, and new launches quit while it runs). `hidden` is every windowless client now; `first_seen` keeps
/// when each was first seen that way. Returns the ones windowless for `STUCK_AFTER` or longer.
pub fn stuck_clients(first_seen: &mut std::collections::HashMap<u32, std::time::Instant>, hidden: &[u32], now: std::time::Instant) -> Vec<u32> {
    first_seen.retain(|pid, _| hidden.contains(pid));
    hidden.iter().copied().filter(|pid| now.duration_since(*first_seen.entry(*pid).or_insert(now)) >= STUCK_AFTER).collect()
}

/// How long a Roblox Windows won't let Potato clear can hold up the others' next round.
const TRIM_GIVE_UP: std::time::Duration = std::time::Duration::from_secs(60);

/// One go at the timer's round: frees every client in `ready` that isn't in `done` yet. The round is over, and the
/// timer starts again, only once they're all done (or some are, and the rest kept failing for a minute). Until then
/// it returns None and the next tick tries again, so a miss never costs a whole interval. Returns how many it left.
pub fn trim_round(ready: &[u32], done: &mut std::collections::HashSet<u32>, overdue: std::time::Duration, mut free: impl FnMut(u32) -> bool) -> Option<usize> {
    for &pid in ready {
        if !done.contains(&pid) && free(pid) {
            done.insert(pid);
        }
    }
    let left = ready.iter().filter(|pid| !done.contains(pid)).count();
    (!done.is_empty() && (left == 0 || overdue >= TRIM_GIVE_UP)).then_some(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trim_round_only_ends_once_roblox_was_really_freed() {
        let secs = std::time::Duration::from_secs;
        let mut done = Default::default();
        assert_eq!(trim_round(&[], &mut done, secs(900), |_| true), None, "no Roblox open: still due, not skipped");
        assert_eq!(trim_round(&[1, 2], &mut done, secs(0), |_| false), None, "Windows said no: try again next tick");
        assert_eq!(trim_round(&[1, 2], &mut done, secs(2), |pid| pid == 1), None, "one is left");
        let mut asked = Vec::new();
        assert_eq!(trim_round(&[1, 2], &mut done, secs(4), |pid| { asked.push(pid); true }), Some(0));
        assert_eq!(asked, [2], "the one already freed isn't freed twice");
        done.clear();
        assert_eq!(trim_round(&[1, 2], &mut done, secs(60), |pid| pid == 1), Some(1), "one that never works can't stop the others' timer");
    }

    #[test]
    fn extra_clients_closes_the_oldest_past_the_limit() {
        let mut c = Config::default();
        c.account_mut("A").max_clients = 1;
        c.account_mut("B").max_clients = 2;
        let clients = [("A", 1, 100), ("A", 2, 300), ("A", 3, 200), ("B", 4, 1), ("B", 5, 2), ("C", 6, 1), ("C", 7, 2), ("", 8, 1), ("", 9, 2)];
        let mut out = extra_clients(&c, &clients);
        out.sort();
        assert_eq!(out, vec![1, 3]);   // A keeps its newest (2); B is within its limit; C has none; unknown accounts are left alone
        c.account_mut("A").on = false;
        assert!(extra_clients(&c, &clients).is_empty());
    }

    #[test]
    fn only_clients_windowless_long_enough_are_stuck() {
        let mut seen = std::collections::HashMap::new();
        let t0 = std::time::Instant::now();
        assert!(stuck_clients(&mut seen, &[1, 2], t0).is_empty());   // just seen: give them time to open a window
        let later = t0 + STUCK_AFTER;
        assert_eq!(stuck_clients(&mut seen, &[1, 3], later), vec![1]);   // 2 opened a window, 3 is new
        assert!(!seen.contains_key(&2));
        assert_eq!(stuck_clients(&mut seen, &[3], later + STUCK_AFTER), vec![3]);
    }

    #[test]
    fn presets_apply_and_are_recognised() {
        let mut a = Account::default();
        for p in Preset::ALL {
            p.apply(&mut a);
            assert_eq!(Preset::of(&a), Some(p));
        }
        a.plan.fps_cap = Some(45);
        assert_eq!(Preset::of(&a), None, "changed by hand");
    }

    #[test]
    fn round_trips() {
        let mut c = Config { cores_per_rdp: 2, helper_cores: 3, trim_minutes: 0, clean_above: 85, restart_hours: 6, upload_kbps: 512, rdp_patched: true, block_updates: true, rdp_startup: vec!["Alt1".into()], rdp_startup_user: "S-1-5-21-9".into(), rdp_wide: vec!["Alt2".into()], rdp_full: vec!["Alt3".into()],
                                shutdown_at: "06:30".into(), notify: false, ..Config::default() };
        c.discord = Discord { webhook: "https://discord.com/api/webhooks/123/abc-DEF_9".into(), screenshots: false };
        c.account_mut("S-1-5-21-4").mute = true;
        c.account_mut("S-1-5-21-4").multi_roblox = true;
        c.account_mut("S-1-5-21-4").ram_limit_mb = 2500;
        c.account_mut("S-1-5-21-4").rejoin_crashed = true;
        c.account_mut("S-1-5-21-4").fewer_wakeups = true;
        c.account_mut("S-1-5-21-1").plan.ultra_low = true;
        c.account_mut("S-1-5-21-1").priority = Priority::Idle;
        c.account_mut("S-1-5-21-2").plan.fps_cap = None;
        c.account_mut("S-1-5-21-2").max_clients = 1;
        c.account_mut("S-1-5-21-3").on = false;
        assert_eq!(Config::from_json(&c.to_json()), c);
        assert_eq!((c.rdp_size("Alt1"), c.rdp_size("Alt2"), c.rdp_size("Alt3")), ((1366, 768), (1800, 768), (1920, 1080)));
        c.set_rdp_size("Alt2", (1920, 1080));
        assert_eq!((c.rdp_wide.len(), c.rdp_size("Alt2")), (0, (1920, 1080)));
        c.set_rdp_size("Alt2", (1366, 768));
        assert_eq!(c.rdp_size("Alt2"), (1366, 768));
        (c.light_rdps, c.slow_hogs) = (true, false);
        let c = Config::from_json(&c.to_json());
        assert!(c.light_rdps && !c.slow_hogs);
    }

    #[test]
    fn times_and_webhooks_are_checked() {
        assert_eq!(parse_time("06:30"), Some(390));
        assert_eq!(parse_time("23:59"), Some(1439));
        assert_eq!(parse_time("24:00"), None);
        for (typed, want) in [("6:30", 390), ("6.30", 390), ("630", 390), ("0630", 390), ("18", 1080), ("6pm", 1080),
                              ("6:30 PM", 1110), ("12am", 0), ("12pm", 720), (" 23:05 ", 1385)] {
            assert_eq!(parse_time(typed), Some(want), "{typed}");
        }
        for bad in ["13pm", "25", "6:75", "abc", ""] {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
        assert_eq!(format_time(390), "06:30");
        assert!(Discord::valid_webhook("https://discord.com/api/webhooks/123/abc-DEF_9"));
        assert!(!Discord::valid_webhook("https://evil.example/api/webhooks/1/2"));
        assert!(!Discord::valid_webhook("https://discord.com/api/webhooks/1/2?x=<script>"));
        assert!(!Discord::valid_webhook("https://discord.com/api/webhooks/"));
    }

    #[test]
    fn the_guides_cores_turn_on_once() {
        let of = |t: &str| { let c = Config::from_json(t); (c.cores_per_rdp, c.helper_cores) };
        assert_eq!(of(r#"{"coresPerClient": 0, "helperCores": 0}"#), (2, 2), "saved by 1.0.0, where off was the default");
        assert_eq!(of(r#"{"coresPerClient": 3, "helperCores": 0}"#), (3, 2), "a picked number stays");
        assert_eq!(of(r#"{"coresPerRdp": 0, "coresForRdps": 0}"#), (0, 0), "turned off stays off");
    }

    #[test]
    fn broken_file_gives_defaults() {
        assert_eq!(Config::from_json("{"), Config::default());
        assert_eq!(Config::from_json("{}"), Config::default());
    }


    #[test]
    fn private_servers_are_saved_and_picked() {
        let mut c = Config::default();
        assert!(!c.save_server("Farm", "https://example.com") && !c.save_server(" ", "https://www.roblox.com/share?code=a1&type=Server"));
        assert!(c.save_server(" Farm ", "https://www.roblox.com/share?code=a1&type=Server"));
        assert!(c.save_server("Farm", "https://www.roblox.com/share?code=b2&type=Server"), "the same name again changes its link");
        c.server_of.insert("Alt1".into(), "Farm".into());
        c.hide_previews = true;
        let mut c = Config::from_json(&c.to_json());
        assert!(c.hide_previews);
        assert_eq!(c.servers.len(), 1);
        assert_eq!(c.server("Alt1"), Some(crate::rejoin::Server::Shared { code: "b2".into() }));
        assert_eq!(c.server("alt1"), c.server("Alt1"), "Windows names ignore case");
        let old = Config::from_json(r#"{"accounts":{"roblox:5":{"on":false},"S-1-5-21-4":{"mute":true}}}"#);
        assert!(old.accounts.len() == 1 && old.account("S-1-5-21-4").mute, "settings are per Windows user only");
        assert_eq!(c.server("Alt2"), None);
        c.drop_server("Farm");
        assert!(c.servers.is_empty() && c.server_of.is_empty());
        assert!(Config::from_json("{}").fix_frozen);
    }
}
