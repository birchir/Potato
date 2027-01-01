//! Slow Down CPU Hogs: while the PC's CPU is nearly full, programs hogging it get a lower priority, so Roblox, RDPs and
//! macros go first. They go back to normal once it calms down. Nothing is looked at while the CPU has room.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::system;

/// A program: its process id and when it started, since Windows gives old ids to new programs.
pub type Key = (u32, u64);

/// The PC is nearly full from here, and has room again below `CALM`. Shares of the whole PC, 0 to 1.
const FULL: f32 = 0.8;
const CALM: f32 = 0.6;
/// A program using this much is a hog. One busy thread on a 12 thread PC is 0.08.
const HOG: f32 = 0.08;
/// Seconds in a row before it's slowed down, so a program that only starts up is left alone.
const SECONDS: u32 = 2;

static ON: AtomicBool = AtomicBool::new(false);
/// what's slowed down now, by exe name
static SLOWED: Mutex<Vec<(Key, String)>> = Mutex::new(Vec::new());

/// Programs that hogged the full CPU for long enough. `hot` counts the seconds.
fn hogs(hot: &mut HashMap<Key, u32>, pc: f32, shares: &[(Key, f32)]) -> Vec<Key> {
    let now: Vec<Key> = shares.iter().filter(|(_, share)| pc >= FULL && *share >= HOG).map(|(k, _)| *k).collect();
    hot.retain(|k, _| now.contains(k));
    for k in &now {
        *hot.entry(*k).or_default() += 1;
    }
    now.into_iter().filter(|k| hot[k] >= SECONDS).collect()
}

/// Never slowed down: Roblox, Potato, Remote Desktop and macros, and what the person is using.
fn spared(name: &str, front: &str) -> bool {
    name == front || name.starts_with("roblox") || name.starts_with("potato") || crate::engine::HELPER_EXES.iter().any(|h| h.eq_ignore_ascii_case(name))
}

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The programs slowed down right now.
pub fn slowed() -> Vec<String> {
    let mut names: Vec<String> = SLOWED.lock().unwrap().iter().map(|(_, n)| n.clone()).collect();
    names.sort();
    names.dedup();
    names
}

/// Everything back to normal, and nothing slowed down again until `set`. Potato does this as it quits.
// shortcut: a Potato that is killed leaves a slowed program that way until the program restarts; keep a list on disk if that matters
pub fn stop() {
    set(false);
    free_all(&mut SLOWED.lock().unwrap());
}

fn free_all(slowed: &mut Vec<(Key, String)>) {
    for (key, _) in slowed.drain(..) {
        system::slow_down(key, false);
    }
}

pub fn start() {
    std::thread::spawn(|| {
        let mut before = system::cpu_times();
        let mut used: HashMap<Key, u64> = HashMap::new();
        let mut hot = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = system::cpu_times();
            let (pc, all) = (crate::live::busy(before, now), now.1.saturating_sub(before.1).max(1));
            before = now;
            let mut slowed = SLOWED.lock().unwrap();
            if !ON.load(Ordering::Relaxed) || pc < CALM {
                free_all(&mut slowed);
            }
            if !ON.load(Ordering::Relaxed) || (pc < FULL && slowed.is_empty()) {
                used.clear();
                hot.clear();
                continue;
            }
            let programs = system::programs();
            let front = system::front_program().and_then(|pid| programs.iter().find(|p| p.key.0 == pid)).map_or(String::new(), |p| p.name.clone());
            // what a slowed program starts is slowed with it by Windows, so it has to go back to normal too
            let children: Vec<_> = programs.iter().filter(|p| slowed.iter().any(|(k, _)| k.0 == p.parent && k.1 <= p.key.1) && !slowed.iter().any(|(k, _)| *k == p.key) && system::is_slowed(p.key))
                .map(|p| (p.key, p.name.clone())).collect();
            slowed.extend(children);
            slowed.retain(|(key, name)| {
                if name == &front {
                    system::slow_down(*key, false);
                }
                name != &front && programs.iter().any(|p| p.key == *key)
            });
            let shares: Vec<(Key, f32)> = programs.iter().filter(|p| !spared(&p.name, &front))
                .filter_map(|p| Some((p.key, p.cpu_time.saturating_sub(*used.get(&p.key)?) as f32 / all as f32))).collect();
            used = programs.iter().map(|p| (p.key, p.cpu_time)).collect();
            let hogs = hogs(&mut hot, pc, &shares);
            if hogs.is_empty() {
                continue;
            }
            let macros = system::macro_programs();   // a macro made into an exe can have any name
            for key in hogs {
                if !slowed.iter().any(|(k, _)| *k == key) && !macros.contains(&key.0) && system::slow_down(key, true)
                    && let Some(p) = programs.iter().find(|p| p.key == key) {
                    slowed.push((key, p.name.clone()));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_hog_on_a_full_pc_counts() {
        let (hog, small) = ((1, 10), (2, 10));
        let mut hot = HashMap::new();
        let shares = [(hog, 0.3), (small, 0.02)];
        assert!(hogs(&mut hot, 0.95, &shares).is_empty(), "one second is a program starting up");
        assert_eq!(hogs(&mut hot, 0.95, &shares), [hog]);
        assert!(hogs(&mut hot, 0.5, &shares).is_empty(), "the PC has room");
        assert!(hogs(&mut hot, 0.95, &shares).is_empty(), "and the count starts over");
    }

    #[test]
    fn games_macros_and_the_program_in_use_are_spared() {
        for name in ["robloxplayerbeta.exe", "potato.exe", "mstsc.exe", "autohotkey64.exe", "chrome.exe"] {
            assert!(spared(name, "chrome.exe"), "{name}");
        }
        assert!(!spared("discord.exe", "chrome.exe") && !spared("discord.exe", ""));
    }
}
