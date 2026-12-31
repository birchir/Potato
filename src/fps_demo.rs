//! fps.rs faked for the demo build.

pub fn start() {}

pub fn read() -> Option<std::collections::HashMap<u32, f32>> {
    Some((0..20_000).map(|pid| (pid, 29.0 + (pid % 3) as f32)).collect())
}
