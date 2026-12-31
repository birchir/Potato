//! Which alt is on stage: the window says which alts it's showing and which one is being played, and every open
//! viewer (viewer.rs, a process each) is told so twice a second. A viewer that stops hearing from Potato knows it
//! closed and turns into a normal window.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::preview_shared::Px;

/// What a viewer is told: sent as six numbers, since it's another process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// nobody sees it: a picture every few seconds
    Hidden,
    /// small on the Overview: two pictures a second
    Preview,
    /// played inside `owner` (Potato's window), at this place in it
    Play { owner: isize, at: Px },
    Close,
    /// a normal window of its own (the setting)
    Own,
    /// one opened by a desktop shortcut comes inside Potato, without connecting again
    Join,
    /// out of Potato, into a window of its own, without connecting again
    Out,
}

impl Want {
    pub fn pack(self) -> [i64; 6] {
        match self {
            Want::Hidden => [0; 6],
            Want::Preview => [1, 0, 0, 0, 0, 0],
            Want::Play { owner, at } => [2, owner as i64, at[0] as i64, at[1] as i64, at[2] as i64, at[3] as i64],
            Want::Close => [3, 0, 0, 0, 0, 0],
            Want::Own => [4, 0, 0, 0, 0, 0],
            Want::Join => [5, 0, 0, 0, 0, 0],
            Want::Out => [6, 0, 0, 0, 0, 0],
        }
    }

    pub fn unpack(n: [i64; 6]) -> Option<Want> {
        Some(match n[0] {
            0 => Want::Hidden,
            1 => Want::Preview,
            2 => Want::Play { owner: n[1] as isize, at: [n[2] as i32, n[3] as i32, n[4] as i32, n[5] as i32] },
            3 => Want::Close,
            4 => Want::Own,
            5 => Want::Join,
            6 => Want::Out,
            _ => return None,
        })
    }
}

/// How an alt's connection is doing, as its viewer tells it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    Connecting = 1,
    On,
    /// lost, trying again
    Retrying,
    /// stopped answering, and fixing it didn't help
    Stuck,
    /// Windows won't sign it in (most often a changed password)
    Refused,
}

impl Link {
    pub fn from(n: usize) -> Option<Link> {
        [Link::Connecting, Link::On, Link::Retrying, Link::Stuck, Link::Refused].into_iter().find(|l| *l as usize == n)
    }

    /// What to say over its picture; nothing when it's fine.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Link::On => None,
            Link::Connecting => Some("Signing In"),
            Link::Retrying => Some("Connecting Again"),
            Link::Stuck => Some("Not Responding"),
            Link::Refused => Some("Couldn't Sign In"),
        }
    }
}

#[derive(Default)]
struct Inner {
    owner: isize,
    own: bool,
    play: Option<(String, Px, Instant)>,
    seen: HashMap<String, Instant>,
    close: HashSet<String>,
    join: HashSet<String>,
    out: HashSet<String>,
    dirty: bool,
}

/// The window draws several times a second while it's up; anything it hasn't mentioned for this long isn't on screen.
const FORGET: Duration = Duration::from_millis(2500);

impl Inner {
    #[cfg_attr(not(windows), allow(dead_code))]   // viewers only exist on Windows
    fn want(&self, name: &str, now: Instant) -> Want {
        if self.close.contains(name) {
            return Want::Close;
        }
        if self.join.contains(name) {
            return Want::Join;
        }
        if self.out.contains(name) {
            return Want::Out;
        }
        if self.own {
            return Want::Own;
        }
        match &self.play {
            Some((n, at, when)) if n == name && now - *when < FORGET => Want::Play { owner: self.owner, at: *at },
            _ if self.seen.get(name).is_some_and(|t| now - *t < FORGET) => Want::Preview,
            _ => Want::Hidden,
        }
    }
}

#[derive(Clone, Default)]
pub struct Stage(Arc<(Mutex<Inner>, Condvar)>);

impl Stage {
    /// `owner` is Potato's own window.
    pub fn start(owner: Option<isize>) -> Stage {
        let stage = Stage::default();
        stage.0.0.lock().unwrap().owner = owner.unwrap_or(0);
        #[cfg(windows)]
        {
            let s = stage.clone();
            std::thread::spawn(move || s.tell_everyone());
        }
        stage
    }

    /// This alt fills `at` of Potato's window from now on (call it every frame).
    pub fn play(&self, name: &str, at: Px) {
        let mut i = self.0.0.lock().unwrap();
        let new = i.play.as_ref().is_none_or(|(n, r, _)| n != name || *r != at);
        i.play = Some((name.into(), at, Instant::now()));
        i.dirty |= new;
        if new {
            self.0.1.notify_all();
        }
    }

    /// Nobody is playing (another page).
    pub fn leave(&self) {
        let mut i = self.0.0.lock().unwrap();
        if i.play.take().is_some() {
            i.dirty = true;
            self.0.1.notify_all();
        }
    }

    /// This alt's small picture is on screen.
    pub fn seen(&self, name: &str) {
        let mut i = self.0.0.lock().unwrap();
        if i.seen.insert(name.into(), Instant::now()).is_none_or(|t| t.elapsed() > FORGET) {
            i.dirty = true;
            self.0.1.notify_all();
        }
    }

    /// Close the alt's window. It stays signed in, like closing a Remote Desktop.
    pub fn close(&self, name: &str) {
        let mut i = self.0.0.lock().unwrap();
        i.close.insert(name.into());
        i.dirty = true;
        self.0.1.notify_all();
    }

    /// Bring an alt's own window (a desktop shortcut's) into Potato. It stays connected.
    pub fn join(&self, name: &str) {
        let mut i = self.0.0.lock().unwrap();
        i.out.remove(name);
        i.join.insert(name.into());
        i.dirty = true;
        self.0.1.notify_all();
    }

    /// Give an alt a window of its own. It stays connected.
    pub fn out(&self, name: &str) {
        let mut i = self.0.0.lock().unwrap();
        i.join.remove(name);
        i.out.insert(name.into());
        i.dirty = true;
        self.0.1.notify_all();
    }

    /// Every alt in a window of its own, or all of them inside Potato.
    pub fn own_windows(&self, on: bool) {
        let mut i = self.0.0.lock().unwrap();
        if i.own != on {
            i.own = on;
            i.dirty = true;
            self.0.1.notify_all();
        }
    }

    #[cfg(windows)]
    fn tell_everyone(&self) {
        loop {
            {
                let i = self.0.0.lock().unwrap();
                let (mut i, _) = self.0.1.wait_timeout_while(i, Duration::from_millis(500), |i| !i.dirty).unwrap();
                i.dirty = false;
            }
            for (hwnd, name) in crate::preview::viewers() {
                let want = self.0.0.lock().unwrap().want(&name, Instant::now());
                crate::preview::tell(hwnd, want);
                match want {   // once: it may be opened again
                    Want::Close => { self.0.0.lock().unwrap().close.remove(&name); }
                    Want::Join => { self.0.0.lock().unwrap().join.remove(&name); }
                    Want::Out => { self.0.0.lock().unwrap().out.remove(&name); }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wants_survive_the_trip() {
        for w in [Want::Hidden, Want::Preview, Want::Close, Want::Own, Want::Join, Want::Out, Want::Play { owner: 0x1234_5678, at: [-5, 40, 1300, 768] }] {
            assert_eq!(Want::unpack(w.pack()), Some(w));
        }
        assert_eq!(Want::unpack([9; 6]), None);
        assert_eq!((Link::from(2), Link::from(0), Link::from(6)), (Some(Link::On), None, None));
    }

    #[test]
    fn only_what_is_on_screen_gets_pictures() {
        let s = Stage::default();
        s.seen("Alt1");
        s.play("Alt2", [0, 0, 10, 10]);
        let i = s.0.0.lock().unwrap();
        let now = Instant::now();
        assert_eq!(i.want("Alt1", now), Want::Preview);
        assert_eq!(i.want("Alt2", now), Want::Play { owner: 0, at: [0, 0, 10, 10] });
        assert_eq!(i.want("Alt3", now), Want::Hidden);
        let later = now + Duration::from_secs(5);   // Potato was minimized: it stopped drawing
        assert_eq!((i.want("Alt1", later), i.want("Alt2", later)), (Want::Hidden, Want::Hidden));
        drop(i);
        s.join("Alt3");
        assert_eq!(s.0.0.lock().unwrap().want("Alt3", now), Want::Join);
        s.out("Alt3");
        assert_eq!(s.0.0.lock().unwrap().want("Alt3", now), Want::Out, "the last click wins");
        s.close("Alt1");
        assert_eq!(s.0.0.lock().unwrap().want("Alt1", now), Want::Close);
        s.own_windows(true);
        assert_eq!(s.0.0.lock().unwrap().want("Alt2", now), Want::Own);
    }
}
