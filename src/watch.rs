//! Tells an alt that's stuck from one where nothing moves. Windows sends no picture while an alt's screen stands
//! still, so silence alone means nothing: Potato's helper in the alt is asked to draw a dot, and only an alt whose
//! dot never arrives is stuck.

use std::time::{Duration, Instant};

/// Silence this long gets a question; a still screen that answers is asked less and less often.
const QUIET: Duration = Duration::from_secs(30);
const ASK_AT_MOST: Duration = Duration::from_secs(300);
/// How long the answer may take: the helper looks once a second and a hidden alt's picture comes every 5
const ANSWER: Duration = Duration::from_secs(20);
/// Connecting again is tried first; an alt whose helper is gone quiet too this soon after is restarted. One whose
/// helper still answers never is (its screen may just be locked): that would close its Roblox for nothing.
const SOON: Duration = Duration::from_secs(300);
/// Then it's left alone, so an alt that freezes every time isn't restarted all night.
const MOST: usize = 3;
const WITHIN: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, PartialEq)]
pub enum Do {
    Nothing,
    /// have the helper draw its dot
    Ask,
    Reconnect,
    /// sign the alt out and open it again
    Restart,
    /// fixed too often already
    GiveUp,
}

pub struct Watch {
    asked: Option<Instant>,
    ask_after: Duration,
    reconnected: Option<Instant>,
    fixes: Vec<Instant>,
}

impl Default for Watch {
    fn default() -> Self {
        Watch { asked: None, ask_after: QUIET, reconnected: None, fixes: Vec::new() }
    }
}

impl Watch {
    /// `quiet`: how long no picture came. `helper`: Potato's helper runs in the alt (without it there's nobody to
    /// ask, so nothing is ever called stuck). `answered`: it says it drew its dot.
    pub fn look(&mut self, now: Instant, quiet: Duration, helper: bool, answered: bool) -> Do {
        if let Some(at) = self.asked {
            if quiet < now - at {
                self.asked = None;   // the dot arrived
                self.reconnected = None;
                self.ask_after = (self.ask_after * 2).min(ASK_AT_MOST);
                return Do::Nothing;
            }
            if now - at < ANSWER {
                return Do::Nothing;
            }
            self.asked = None;
            self.ask_after = QUIET;
            self.fixes.retain(|t| now - *t < WITHIN);
            if self.fixes.len() >= MOST {
                return Do::GiveUp;
            }
            self.fixes.push(now);
            return if self.reconnected.replace(now).is_some_and(|t| now - t < SOON) && !answered { Do::Restart } else { Do::Reconnect };
        }
        if quiet < Duration::from_secs(1) {
            self.ask_after = QUIET;
        }
        if helper && quiet >= self.ask_after {
            self.asked = Some(now);
            return Do::Ask;
        }
        Do::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays `minutes` second by second. `answers` says whether the alt draws when asked at that second.
    fn play(minutes: u64, helper: bool, answers: impl Fn(u64) -> bool) -> Vec<(u64, Do)> {
        let (start, mut w, mut heard, mut out) = (Instant::now(), Watch::default(), 0, Vec::new());
        for s in 0..minutes * 60 {
            match w.look(start + Duration::from_secs(s), Duration::from_secs(s - heard), helper, false) {
                Do::Nothing => {}
                Do::Ask => if answers(s) { heard = s + 1 },
                d => {
                    if matches!(d, Do::Reconnect | Do::Restart) { heard = s; }
                    out.push((s, d));
                }
            }
            heard = heard.min(s + 1);
        }
        out
    }

    #[test]
    fn a_still_screen_is_left_alone() {
        assert_eq!(play(120, true, |_| true), []);
    }

    #[test]
    fn nobody_to_ask_means_no_guessing() {
        assert_eq!(play(120, false, |_| false), []);
    }

    #[test]
    fn a_stuck_alt_is_connected_again_then_restarted_then_left() {
        let did = play(20, true, |_| false);
        let kinds: Vec<&Do> = did.iter().map(|d| &d.1).collect();
        assert_eq!(kinds[..4], [&Do::Reconnect, &Do::Restart, &Do::Restart, &Do::GiveUp]);
        assert!(did[0].0 >= 50, "never before half a minute of silence and a missed answer: {did:?}");
    }

    #[test]
    fn one_whose_helper_answers_is_never_signed_out() {
        let (start, mut w) = (Instant::now(), Watch::default());
        let did: Vec<Do> = (0..1200).map(|s| w.look(start + Duration::from_secs(s), Duration::from_secs(s % 60), true, true)).collect();
        assert!(did.contains(&Do::Reconnect) && !did.contains(&Do::Restart));
    }

    #[test]
    fn one_that_recovers_starts_over() {
        // stuck for its first minute, fine after connecting again, stuck once more an hour later
        let did = play(90, true, |s| (60..3600).contains(&s) || s > 3900);
        assert_eq!(did.iter().map(|d| &d.1).collect::<Vec<_>>()[..2], [&Do::Reconnect, &Do::Reconnect], "{did:?}");
    }
}
