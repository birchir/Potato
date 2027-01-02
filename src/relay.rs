//! The hop between an alt's picture and Windows' Remote Desktop service, on this PC only. It passes every byte on
//! untouched (they're encrypted) but can hold the picture back: while nobody is watching an alt it only reads what
//! Windows sent every so often. Windows notices the picture isn't being taken and stops drawing frames nobody sees;
//! the alt itself, and any macro in it, keeps running at full speed.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

/// How often an alt's picture is taken while the Overview shows it small, and while nothing shows it.
pub const PREVIEW: Duration = Duration::from_millis(500);
pub const HIDDEN: Duration = Duration::from_secs(5);
/// One read takes what's there until Windows pauses this long, or for this long in all: a whole picture, not half of one.
const PAUSE: Duration = Duration::from_millis(25);
const MOST: Duration = Duration::from_millis(200);
/// Signing in needs many round trips, so nothing is held back at first.
const SIGN_IN: Duration = Duration::from_secs(20);
/// The alt's window answers a picture within this. Anything later is its own: someone is pasting what was copied in the alt.
const REPLY: Duration = Duration::from_millis(100);
/// Then nothing is held back for this long, and again with each question (a big file is many). Held, pasting in
/// another alt hung for 4.5 seconds.
const PASTE: Duration = Duration::from_secs(1);

pub struct Relay {
    pub port: u16,
    /// how often, and until when nothing is held back because of a paste
    every: Mutex<(Duration, Instant)>,
    changed: Condvar,
    started: Instant,
    /// until then nothing is held back
    signing_in: Mutex<Instant>,
    /// milliseconds after `started` that the alt last sent anything
    heard: AtomicU64,
    /// milliseconds after `started` that its window last got anything
    passed: AtomicU64,
    /// what's on the clipboard was copied in this alt
    lends: AtomicBool,
    pub bytes: AtomicU64,
}

impl Relay {
    /// Listen on `at` (any free port) and pass one connection on to `to`.
    pub fn start(at: SocketAddr, to: SocketAddr) -> io::Result<Arc<Relay>> {
        let listener = TcpListener::bind(at)?;
        let relay = Arc::new(Relay {
            port: listener.local_addr()?.port(), every: Mutex::new((Duration::ZERO, Instant::now())), changed: Condvar::new(),
            started: Instant::now(), signing_in: Mutex::new(Instant::now() + SIGN_IN), heard: AtomicU64::new(0),
            passed: AtomicU64::new(0), lends: AtomicBool::new(false), bytes: AtomicU64::new(0),
        });
        let r = relay.clone();
        std::thread::spawn(move || {
            let Ok((alt, _)) = listener.accept() else { return };
            drop(listener);   // one connection each: a reconnect makes a new relay
            let Ok(windows) = TcpStream::connect(to) else { return };
            let _ = (alt.set_nodelay(true), windows.set_nodelay(true));
            let (Ok(mut up_from), Ok(mut up_to)) = (alt.try_clone(), windows.try_clone()) else { return };
            let (up, heard) = (r.clone(), r.clone());
            let (said, answers) = mpsc::sync_channel(256);
            std::thread::spawn(move || heard.listen(&mut up_from, &said));
            std::thread::spawn(move || {
                let _ = up.answers(&answers, &mut up_to);
                let _ = up_to.shutdown(Shutdown::Both);
            });
            let _ = r.pictures(&windows, &alt);
            let _ = (alt.shutdown(Shutdown::Both), windows.shutdown(Shutdown::Both));
        });
        Ok(relay)
    }

    /// Take a picture this often from now on (zero: every frame).
    pub fn set(&self, every: Duration) {
        self.every.lock().unwrap().0 = every;
        self.changed.notify_all();
    }

    /// Whether what's on the clipboard was copied in this alt.
    pub fn lend(&self, on: bool) {
        self.lends.store(on, Ordering::Relaxed);
    }

    #[cfg(test)]
    fn hold_now(&self) {
        *self.signing_in.lock().unwrap() = Instant::now();
    }

    /// How long the alt has sent no picture.
    pub fn quiet(&self) -> Duration {
        self.started.elapsed().saturating_sub(Duration::from_millis(self.heard.load(Ordering::Relaxed)))
    }

    /// Waits out the time between two pictures, `most` at the longest. False: nothing is held back right now.
    fn hold(&self, most: Duration) -> bool {
        let every = self.every.lock().unwrap();
        let held = !every.0.is_zero() && Instant::now() >= every.1 && Instant::now() >= *self.signing_in.lock().unwrap();
        if held {
            // a question right behind a picture looks like an answer to it: then the wait for it stays short
            let most = if self.lends.load(Ordering::Relaxed) { most.min(PREVIEW) } else { most };
            let was = *every;   // a change (someone clicked the alt, or pastes from it) ends the wait at once
            drop(self.changed.wait_timeout_while(every, was.0.min(most), |e| *e == was).unwrap());
        }
        held
    }

    /// What the alt's window sends back. Windows only draws the next picture once it hears the last one arrived, so
    /// these go one at a time while the picture is held back: let through together, each one is another picture drawn.
    fn answers(&self, said: &mpsc::Receiver<(Vec<u8>, bool)>, to: &mut TcpStream) -> io::Result<()> {
        for (message, known) in said {
            to.write_all(&message)?;
            if known {
                self.hold(HIDDEN);
            }
        }
        Ok(())
    }

    /// Reads those answers as they come, so a paste is noticed behind ones still waiting. Ends with the connection.
    fn listen(&self, from: &mut TcpStream, said: &mpsc::SyncSender<(Vec<u8>, bool)>) {
        loop {
            let mut message = vec![0; HEAD];
            if from.read_exact(&mut message).is_err() {
                return;
            }
            let Some(size) = size(&message) else {   // not a kind of message this knows: nothing is held
                let mut rest = vec![0; 64 * 1024];
                while said.send((message, false)).is_ok() {
                    let Ok(n @ 1..) = from.read(&mut rest) else { return };
                    message = rest[..n].to_vec();
                }
                return;
            };
            message.resize(size, 0);
            if from.read_exact(&mut message[HEAD..]).is_err() {
                return;
            }
            let passed = Duration::from_millis(self.passed.load(Ordering::Relaxed));
            if self.lends.load(Ordering::Relaxed) && self.started.elapsed().saturating_sub(passed) > REPLY {
                self.every.lock().unwrap().1 = Instant::now() + PASTE;
                self.changed.notify_all();
            }
            if said.send((message, true)).is_err() {
                return;
            }
        }
    }

    fn pictures(&self, mut from: &TcpStream, mut to: &TcpStream) -> io::Result<()> {
        let mut buf = vec![0; 64 * 1024];
        let mut messages = Messages::default();
        loop {
            let held = self.hold(Duration::MAX);
            from.set_read_timeout(Some(if held { PAUSE } else { Duration::from_secs(1) }))?;
            let began = Instant::now();
            loop {
                match from.read(&mut buf) {
                    Ok(0) => return Ok(()),
                    Ok(n) => {
                        if messages.picture(&buf[..n], Instant::now() >= *self.signing_in.lock().unwrap()) {
                            self.heard.store(self.started.elapsed().as_millis() as u64, Ordering::Relaxed);
                        }
                        self.bytes.fetch_add(n as u64, Ordering::Relaxed);
                        to.write_all(&buf[..n])?;
                        self.passed.store(self.started.elapsed().as_millis() as u64, Ordering::Relaxed);
                    }
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => break,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(e),
                }
                if !held || began.elapsed() >= MOST {
                    break;
                }
            }
        }
    }
}

/// A message counts as a picture when it's this much bigger than the smallest one. Measured: heartbeats 51 bytes, now
/// and then something a little smaller or 53, the helper's dot 164, a clock tick over 1200.
const MARGIN: usize = 25;

/// How much of a message says how long it is.
const HEAD: usize = 5;

/// How long the message starting with `h` is. None: not a kind this knows.
fn size(h: &[u8]) -> Option<usize> {
    match h[0] {
        0x14..=0x17 => Some(u16::from_be_bytes([h[3], h[4]]) as usize + HEAD),   // TLS
        0x03 => Some(u16::from_be_bytes([h[2], h[3]]) as usize).filter(|n| *n >= HEAD),   // the hello before it
        _ => None,
    }
}

/// Tells pictures from Windows' heartbeat: a still alt sends one every second or two, about the smallest message there is. It's all encrypted, but how long each message is can be read.
#[derive(Default)]
struct Messages {
    head: Vec<u8>,
    left: usize,
    least: Option<usize>,
    /// not a kind of message this knows: then anything counts, and no alt is called stuck by mistake
    lost: bool,
}

impl Messages {
    fn picture(&mut self, mut bytes: &[u8], signed_in: bool) -> bool {
        let mut found = self.lost || !signed_in;
        while !bytes.is_empty() && !self.lost {
            if self.left > 0 {
                let n = self.left.min(bytes.len());
                self.left -= n;
                bytes = &bytes[n..];
                continue;
            }
            self.head.push(bytes[0]);
            bytes = &bytes[1..];
            if self.head.len() < HEAD {
                continue;
            }
            let h = std::mem::take(&mut self.head);
            let Some(size) = size(&h) else {
                self.lost = true;
                return true;
            };
            self.left = size - HEAD;
            if signed_in {
                found |= self.least.is_some_and(|l| size > l + MARGIN);
                self.least = Some(self.least.map_or(size, |l| l.min(size)));
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heartbeat_is_not_a_picture() {
        let msg = |size: usize| { let mut m = vec![0x17, 3, 3, ((size - 5) >> 8) as u8, (size - 5) as u8]; m.resize(size, 0); m };
        let mut m = Messages::default();
        assert!(m.picture(&[3, 0, 0, 19, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], false));
        assert!(m.picture(&msg(1200), false), "anything counts while it signs in");
        let beats = [msg(51), msg(51), msg(51)].concat();
        assert!(!m.picture(&beats, true), "three heartbeats read at once");
        assert!(!m.picture(&msg(51)[..3], true) && !m.picture(&msg(51)[3..], true), "one cut in half");
        assert!(!m.picture(&[msg(40), msg(51), msg(53)].concat(), true), "one odd small message doesn't make heartbeats pictures");
        assert!(m.picture(&[msg(51), msg(90)].concat(), true), "a small picture behind a heartbeat");
        assert!(m.picture(b"what is this", true) && m.picture(&msg(51), true), "unknown: everything counts");
    }

    /// A pretend Remote Desktop: sends `text` and echoes back what it hears.
    fn pair() -> (Arc<Relay>, TcpStream, TcpStream) {
        let windows = TcpListener::bind("127.0.0.1:0").unwrap();
        let relay = Relay::start("127.0.0.1:0".parse().unwrap(), windows.local_addr().unwrap()).unwrap();
        let alt = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
        alt.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        (relay, alt, windows.accept().unwrap().0)
    }

    #[test]
    fn a_paste_wakes_a_hidden_alt() {
        let (relay, alt, windows) = pair();
        let ask = [0x17, 3, 3, 0, 1, 9];
        relay.hold_now();
        relay.set(Duration::from_secs(60));
        (&alt).write_all(&ask.repeat(3)).unwrap();   // answers still waiting
        took(&windows, 6);
        std::thread::sleep(Duration::from_millis(1200));
        (&alt).write_all(&ask).unwrap();
        windows.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
        assert!((&windows).read(&mut [0; 6]).is_err(), "copied somewhere else: still held");
        windows.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        relay.lend(true);
        (&alt).write_all(&ask).unwrap();
        assert!(took(&windows, 24) < Duration::from_millis(300), "the question and all before it go through");
        (&windows).write_all(b"copied").unwrap();
        assert!(took(&alt, 6) < Duration::from_millis(300), "and so does what was copied");
        relay.lend(false);
        std::thread::sleep(PASTE + Duration::from_millis(1200));
        (&windows).write_all(b"frame").unwrap();
        alt.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
        assert!((&alt).read(&mut [0; 8]).is_err(), "then it's held again");
    }

    fn took(mut s: &TcpStream, n: usize) -> Duration {
        let at = Instant::now();
        s.read_exact(&mut vec![0; n]).unwrap();
        at.elapsed()
    }

    #[test]
    fn passes_both_ways_and_ends_with_either_side() {
        let (relay, alt, windows) = pair();
        (&alt).write_all(b"hello, not a message it knows").unwrap();
        took(&windows, 29);
        (&windows).write_all(&[7; 300_000]).unwrap();
        took(&alt, 300_000);
        assert_eq!(relay.bytes.load(Ordering::Relaxed), 300_000);
        assert!(relay.quiet() < Duration::from_secs(1));
        drop(windows);
        assert_eq!((&alt).read(&mut [0; 8]).unwrap(), 0);
    }

    #[test]
    fn holds_the_picture_back_until_someone_looks() {
        let (relay, alt, windows) = pair();
        relay.hold_now();
        relay.set(Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(1200));   // the read that was already waiting ends
        (&windows).write_all(b"frame").unwrap();
        alt.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
        assert!((&alt).read(&mut [0; 8]).is_err(), "nobody is watching");
        alt.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        relay.set(PREVIEW);
        let answer = [0x17, 3, 3, 0, 1, 9];
        (&alt).write_all(&answer.repeat(12)).unwrap();
        assert!(took(&windows, 6) < Duration::from_millis(300), "the first answer goes straight through");
        windows.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        assert!((&windows).read(&mut [0; 8]).is_err(), "the next one waits");
        windows.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let two = took(&windows, 12);
        assert!(two > PREVIEW / 2 && two < PREVIEW * 3, "one at a time: {two:?}");
        relay.set(Duration::ZERO);
        assert!(took(&alt, 5) < Duration::from_millis(300), "a click brings the picture at once");
        assert!(took(&windows, 54) < Duration::from_millis(300), "and everything the alt still had to say");
    }
}
