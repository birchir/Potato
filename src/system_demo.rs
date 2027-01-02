//! The Windows calls, faked with the accounts and clients of a typical RDP setup, so the window can be drawn
//! on any OS. Mirrors system.rs.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::Priority;

#[derive(Clone, Debug)]
pub struct Client {
    pub pid: u32,
    pub session: u32,
    pub sid: String,
    pub user: String,
    pub ram: u64,
    pub started: u64,
    pub cpu_time: u64,
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub sid: String,
    pub name: String,
    pub local: PathBuf,
}

pub struct Cpu {
    pub priority: Priority,
    pub cores: Option<u64>,
    pub efficiency: bool,
    pub fewer_wakeups: bool,
}

const MB: u64 = 1 << 20;
/// After a trim the sample clients use 12% of their RAM: 3.4 GB freed, like a user's real 4 clients.
fn seconds() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}
/// A few percent of the PC each, up and down.
fn cpu_time(i: f64) -> u64 {
    ((seconds() * (4.0 + i * 0.8) + (seconds() * 0.6 + i * 2.0).sin() * 3.5) * 1_000_000.0) as u64
}
static TRIMMED: AtomicBool = AtomicBool::new(false);
fn ram(mb: u64) -> u64 {
    // breathes a little, so the graphs have something to draw
    let mb = (mb as f64 * (1.0 + 0.05 * (seconds() * 0.35 + mb as f64).sin() + 0.03 * (seconds() * 1.1 + mb as f64 * 3.0).sin())) as u64;
    if TRIMMED.load(Ordering::Relaxed) { mb * MB * 12 / 100 } else { mb * MB }
}
const ACCOUNTS: [(&str, u32, u64); 5] = [("Jay", 1, 0), ("Roblox", 10, 1450), ("Main", 7, 1020), ("Alt1", 8, 797), ("Alt2", 9, 713)];

pub fn already_running() -> bool {
    false
}

pub fn is_admin() -> bool {
    true
}

pub fn relaunch_as_admin() -> bool {
    false
}

pub fn enable_privileges() {}

pub fn clients() -> Vec<Client> {
    let mut out: Vec<Client> = ACCOUNTS.iter().enumerate().filter(|(_, a)| a.2 > 0).map(|(i, (name, session, mb))| Client {
        pid: 1000 + i as u32, session: *session, sid: format!("S-1-5-21-{i}"), user: name.to_string(), ram: ram(*mb), started: i as u64,
        cpu_time: cpu_time(i as f64),
    }).collect();
    // Jay plays several Roblox accounts on the desktop at once: one client per log the demo
    // left in Jay's Roblox\logs, started when its log was made (as a real client makes its log when it opens)
    let logs = std::env::temp_dir().join("potato-demo").join("Jay").join("Roblox").join("logs");
    let mut made: Vec<u64> = std::fs::read_dir(logs).into_iter().flatten().flatten()
        .filter_map(|e| e.metadata().ok()?.created().ok()).map(crate::files::file_time).collect();
    made.sort();
    out.extend(made.into_iter().enumerate().map(|(i, started)| Client {
        pid: 2000 + i as u32, session: 1, sid: "S-1-5-21-0".into(), user: "Jay".into(), ram: ram(420 + 30 * i as u64), started,
        cpu_time: cpu_time(i as f64 + 5.0),
    }));
    out
}

pub fn pids_of(_: &[&str]) -> Vec<u32> {
    Vec::new()
}

pub fn rdp_service_pid() -> Option<u32> {
    None
}

pub fn trim_rdps(_: &[&str]) {}

pub fn launch(_: &str) -> bool {
    true
}

pub fn profiles() -> Vec<Profile> {
    ACCOUNTS.iter().enumerate().map(|(i, (name, _, _))| Profile {
        sid: format!("S-1-5-21-{i}"), name: name.to_string(), local: std::env::temp_dir().join("potato-demo").join(name),
    }).collect()
}

pub fn command_line(_: u32) -> Option<String> {
    None
}

pub fn current_session() -> u32 {
    1
}

pub fn console_session() -> u32 {
    1
}

pub fn set_startup(_: Option<&str>) -> bool {
    true
}

pub fn current_sid() -> String {
    "S-1-5-21-0".into()
}

pub fn close(_: u32) -> bool {
    true
}

pub fn trim(_: u32) -> bool {
    TRIMMED.store(true, Ordering::Relaxed);
    true
}

pub fn logical_cores() -> usize {
    16
}

pub fn physical_cores() -> usize {
    8
}

pub fn base_mhz() -> u32 {
    3600
}

pub fn windows_11() -> bool {
    true
}

pub fn set_cpu(_: u32, _: &Cpu) -> bool {
    true
}

pub fn animations_on() -> bool {
    true
}

pub fn local_minutes() -> u32 {
    12 * 60
}

pub fn run(_: &str, _: &[&str]) -> bool {
    true
}

pub fn clean_ram() -> bool {
    true
}

pub fn notify(_: &str) {}

/// About 45% busy, up and down.
pub struct Program {
    pub key: crate::balance::Key,
    pub parent: u32,
    pub name: String,
    pub cpu_time: u64,
}

pub fn programs() -> Vec<Program> {
    Vec::new()
}

pub fn front_program() -> Option<u32> {
    None
}

pub fn macro_programs() -> Vec<u32> {
    Vec::new()
}

pub fn is_slowed(_: crate::balance::Key) -> bool {
    false
}

pub fn slow_down(_: crate::balance::Key, _: bool) -> bool {
    true
}

pub fn open_script(_: &str) -> bool {
    true
}

pub fn cpu_times() -> (u64, u64) {
    let all = seconds() * 1e7;
    let busy = all * 0.45 + ((seconds() * 0.5).sin() * 0.16 + (seconds() * 1.7).sin() * 0.05 + (seconds() * 3.1).sin() * 0.02) * 1e7;
    ((all - busy) as u64, all as u64)
}

pub fn memory() -> (u64, u64) {
    let roblox: u64 = ACCOUNTS.iter().map(|a| ram(a.2)).sum();
    (19_560 * MB - ACCOUNTS.iter().map(|a| a.2 * MB).sum::<u64>() + roblox, 31_850 * MB)
}

pub fn powershell(_: &str, _: &[(&str, &str)]) -> Result<String, String> {
    Ok("WINDOWS=22H2, build 19045.6466\nSERVICE=Running\nPORT=3389\nLISTENING=True\nTCPONLY=True\nFPS60=False\nGPU=False\nOLDDRIVER=False\nKEEPMIN=False\nHIDEALTS=False\nQUALITY=4\nCOMPRESSION=\nSERVICEDLL=%SystemRoot%\\System32\\termsrv.dll\nAlt1\nAlt2".into())
}

/// Set by a test: no alt has a saved password.
pub static NO_LOGIN: AtomicBool = AtomicBool::new(false);

pub fn read_rdp_login(_: &str) -> Option<(String, String)> {
    (!NO_LOGIN.load(Ordering::Relaxed)).then(|| ("Alt1".into(), "demo".into()))
}

pub fn login_problem(_: &str, password: &str) -> Option<&'static str> {
    (password == "wrong").then_some("That Password Is Wrong")
}

pub fn save_rdp_login(_: &str, _: &str, _: &str) -> bool {
    NO_LOGIN.store(false, Ordering::Relaxed);
    true
}

pub fn trust_rdp_file(_: &str) {}

pub fn refresh_icon(_: &std::path::Path) {}
pub fn hide_file(_: &std::path::Path) {}
