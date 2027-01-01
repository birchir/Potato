//! The whole PC's CPU and RAM and Roblox's share of them, once a second for the last minute, on a thread of its own: it
//! never waits for the engine or the window, so the graphs have no gaps.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How far back it goes.
pub const SPAN: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
pub struct Point {
    pub at: Instant,
    /// shares of the whole PC, 0 to 1
    pub cpu: f32,
    pub ram: f32,
    /// not known until the engine measured twice
    pub roblox: Option<Roblox>,
}

/// What every Roblox uses together, as shares of the whole PC. The engine writes it each time it measures.
#[derive(Clone, Copy, Default)]
pub struct Roblox {
    pub cpu: f32,
    pub ram: f32,
}

pub type Share = Arc<Mutex<Option<Roblox>>>;

pub type Live = Arc<Mutex<Vec<Point>>>;

pub fn start(share: Share) -> Live {
    let live = Live::default();
    let l = live.clone();
    std::thread::spawn(move || {
        let mut before = crate::system::cpu_times();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = crate::system::cpu_times();
            let (used, total) = crate::system::memory();
            let (cpu, ram) = (busy(before, now), used as f32 / total.max(1) as f32);
            before = now;
            let roblox = *share.lock().unwrap();
            let least = roblox.unwrap_or_default();
            let (cpu, ram) = (cpu.max(least.cpu), ram.max(least.ram));   // measured apart, but Roblox is part of the PC
            let mut v = l.lock().unwrap();
            let at = Instant::now();
            v.push(Point { at, cpu, ram, roblox });
            v.retain(|p| at - p.at <= SPAN + Duration::from_secs(2));   // a little past the edge, so the line reaches it
        }
    });
    live
}

/// The share of the time between two readings (idle, all) that wasn't idle.
pub fn busy(before: (u64, u64), now: (u64, u64)) -> f32 {
    let (idle, all) = (now.0.saturating_sub(before.0) as f32, now.1.saturating_sub(before.1) as f32);
    if all > 0.0 { (1.0 - idle / all).clamp(0.0, 1.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::busy;

    #[test]
    fn busy_share() {
        assert_eq!(busy((100, 1000), (125, 1100)), 0.75);
        assert_eq!(busy((0, 0), (0, 0)), 0.0, "no time passed");
        assert_eq!(busy((500, 1000), (400, 1100)), 1.0, "a counter that went back isn't below zero or above all of it");
    }
}
