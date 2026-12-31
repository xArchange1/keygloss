//! Learning from undo (`UndoLearner.swift`).
//!
//! After an automatic conversion W→C, a manual hotkey flip C→W within [`UNDO_WINDOW_SECS`] counts
//! as a strike on W. A live fix converts a word's start, so the flip may cover the rest of the word
//! typed after it. Every undo protects W for the current typing context; after
//! [`STRIKE_THRESHOLD`] strikes (decaying after [`STRIKE_DECAY_SECS`]) the engine asks "Keep W as
//! is?".
//!
//! Typing W again within [`RETYPE_WINDOW_SECS`], as the next word after an automatic layout
//! conversion, is also an undo. The conversion switched the layout, so W can only be typed after
//! switching it back: the engine keeps W until the app restarts and asks at once.
//!
//! Times are Unix seconds (`f64`), passed in; strike times are persisted in [`Settings`].

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::exceptions::Exceptions;
use crate::settings::Settings;

/// An undo must follow the conversion within this many seconds.
pub const UNDO_WINDOW_SECS: f64 = 4.0;
/// A retyped original must be finished within this many seconds of the conversion.
pub const RETYPE_WINDOW_SECS: f64 = 30.0;
/// Undos of one word before the "keep as is?" question.
pub const STRIKE_THRESHOLD: u32 = 2;
/// A strike older than this resets the count.
pub const STRIKE_DECAY_SECS: f64 = 7.0 * 24.0 * 3600.0;

#[derive(Clone, Debug)]
struct Candidate {
    original: String,
    converted: String,
    created_at: f64,
}

/// The last automatic layout conversion, while the user may still retype its original.
#[derive(Clone, Debug)]
struct Retype {
    original: String,
    converted: String,
    /// A mid-word fix: `original` is only the start of the word.
    live: bool,
    created_at: f64,
}

/// A confirmed undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoEvent {
    /// The restored original (lowercase).
    pub original: String,
    /// Show the "Keep … as is?" question for this word.
    pub ask: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UndoLearner {
    /// `learnOnUndoEnabled`. Session protection works even when off.
    pub enabled: bool,
    strike_count: BTreeMap<String, u32>,
    strike_time: BTreeMap<String, f64>,
    declined: BTreeSet<String>,
    pending: HashSet<String>,
    session_protected: HashSet<String>,
    candidate: Option<Candidate>,
    /// Tracked even when learning is off.
    retype: Option<Retype>,
    /// Our last automatic conversion `(converted, original, at)`, lowercase, tracked even when
    /// learning is off or the word cannot be learned.
    last_auto: Option<(String, String, f64)>,
}

impl UndoLearner {
    /// Loads the persisted state. Counts that already reached the threshold (an old model that
    /// asked without remembering it) are dropped.
    pub fn from_settings(s: &Settings) -> UndoLearner {
        let mut u = UndoLearner {
            enabled: s.learn_on_undo_enabled,
            strike_count: s.undo_strike_count.clone(),
            strike_time: s.undo_strike_time.clone(),
            declined: s.undo_declined_words.iter().cloned().collect(),
            ..Default::default()
        };
        let done: Vec<String> =
            u.strike_count.iter().filter(|(_, n)| **n >= STRIKE_THRESHOLD).map(|(w, _)| w.clone()).collect();
        for w in done {
            u.clear_strikes(&w);
        }
        u
    }

    pub fn write_to(&self, s: &mut Settings) {
        s.undo_strike_count = self.strike_count.clone();
        s.undo_strike_time = self.strike_time.clone();
        s.undo_declined_words = self.declined.iter().cloned().collect();
    }

    pub fn strike_count(&self, word: &str) -> u32 {
        self.strike_count.get(&word.to_lowercase()).copied().unwrap_or(0)
    }

    fn register_strike(&mut self, w: &str, now: f64) -> bool {
        if self.strike_time.get(w).is_some_and(|&last| now - last > STRIKE_DECAY_SECS) {
            self.strike_count.insert(w.to_string(), 0);
        }
        let c = self.strike_count.get(w).copied().unwrap_or(0) + 1;
        self.strike_count.insert(w.to_string(), c);
        self.strike_time.insert(w.to_string(), now);
        c >= STRIKE_THRESHOLD
    }

    fn clear_strikes(&mut self, w: &str) {
        self.strike_count.remove(w);
        self.strike_time.remove(w);
    }

    fn suggest_learn(&mut self, w: &str, learned: &HashSet<String>) -> Option<String> {
        if !self.enabled || learned.contains(w) || self.declined.contains(w) || self.pending.contains(w) {
            return None;
        }
        self.pending.insert(w.to_string());
        Some(w.to_string())
    }

    fn record_relevant_undo(&mut self, w: &str, now: f64, learned: &HashSet<String>) -> Option<String> {
        self.session_protected.insert(w.to_string());
        if self.pending.contains(w) || !self.register_strike(w, now) {
            return None;
        }
        let ask = self.suggest_learn(w, learned);
        if ask.is_some() {
            self.clear_strikes(w);
        }
        ask
    }

    fn live_candidate(&mut self, now: f64) -> Option<Candidate> {
        let c = self.candidate.as_ref()?;
        if now - c.created_at > UNDO_WINDOW_SECS {
            self.candidate = None;
            return None;
        }
        Some(c.clone())
    }

    /// We converted `original` into `converted` automatically (or fixed a typo).
    pub fn note_conversion(&mut self, original: &str, converted: &str, now: f64, learned: &HashSet<String>) {
        self.candidate = None;
        let (o, c) = (original.to_lowercase(), converted.to_lowercase());
        self.last_auto = Some((c.clone(), o.clone(), now));
        if !self.enabled || o == c || o.is_empty() || c.is_empty() || learned.contains(&o) || self.declined.contains(&o) {
            return;
        }
        self.candidate = Some(Candidate { original: o, converted: c, created_at: now });
    }

    /// `from`→`to` by hotkey reverses our recent automatic conversion (an undo, not a switch).
    pub fn reverses_last_conversion(&self, from: &str, to: &str, now: f64) -> bool {
        self.last_auto.as_ref().is_some_and(|(c, o, at)| {
            now - at <= UNDO_WINDOW_SECS && from.to_lowercase().starts_with(c) && to.to_lowercase().starts_with(o)
        })
    }

    /// The user flipped `from` into `to` by hotkey. A reversal of our recent conversion is an
    /// undo of `to`, also when the word went on past a live fix (`from` starts with our output).
    pub fn note_manual_convert(&mut self, from: &str, to: &str, now: f64, learned: &HashSet<String>) -> Option<UndoEvent> {
        if !self.enabled {
            return None;
        }
        let cand = self.live_candidate(now)?;
        let (from, to) = (from.to_lowercase(), to.to_lowercase());
        if !from.starts_with(&cand.converted) || !to.starts_with(&cand.original) {
            return None;
        }
        self.candidate = None;
        let ask = self.record_relevant_undo(&to, now, learned);
        Some(UndoEvent { original: to, ask })
    }

    /// We converted the layout of `original` automatically; `live`: mid-word. This and the two
    /// functions below take words lowercase and without outer punctuation.
    pub fn note_layout_fix(&mut self, original: String, converted: String, live: bool, now: f64) {
        self.retype = Some(Retype { original, converted, live, created_at: now });
    }

    /// The user finished `word`. `Some` when it is the retyped original of our last conversion.
    pub fn finish_word(&mut self, word: &str, now: f64, learned: &HashSet<String>) -> Option<UndoEvent> {
        // Our own output, finished after a live fix or once more.
        if word.starts_with(&self.retype.as_ref()?.converted) {
            return None;
        }
        // Any other word ends the wait.
        let r = self.retype.take()?;
        if now - r.created_at > RETYPE_WINDOW_SECS || !(word == r.original || r.live && word.starts_with(&r.original)) {
            return None;
        }
        let ask = self.suggest_learn(word, learned);
        if ask.is_some() {
            self.clear_strikes(word);
        }
        Some(UndoEvent { original: word.to_string(), ask })
    }

    /// The user may be retyping the original: hold live fixes of the unfinished `word`.
    pub fn is_retyping(&self, word: &str, now: f64) -> bool {
        self.retype.as_ref().is_some_and(|r| {
            now - r.created_at <= RETYPE_WINDOW_SECS
                && (r.original.starts_with(word) || r.live && word.starts_with(&r.original))
        })
    }

    /// The app changed, or the user converted by hand: a retype no longer means "keep".
    pub fn forget_retype(&mut self) {
        self.retype = None;
    }

    pub fn is_session_protected(&self, word: &str) -> bool {
        self.session_protected.contains(&word.to_lowercase())
    }

    /// Protects a word the user just set by hand from immediate automatic re-conversion.
    pub fn protect(&mut self, word: &str) {
        let w = word.to_lowercase();
        if !w.is_empty() {
            self.session_protected.insert(w);
        }
    }

    /// Typing context changed (click, navigation). A retype may follow: the user can select the
    /// converted word with the mouse and type over it.
    pub fn reset_context(&mut self) {
        self.candidate = None;
        self.session_protected.clear();
    }

    /// "Add": the word becomes a learned exception. Returns false if it already was.
    pub fn confirm_learn(&mut self, word: &str, exceptions: &mut Exceptions) -> bool {
        let w = word.to_lowercase();
        self.pending.remove(&w);
        if exceptions.ignored.contains(&w) {
            return false;
        }
        exceptions.add_learned(&w);
        self.clear_strikes(&w);
        true
    }

    /// "No thanks": never ask about this word again.
    pub fn decline_learn(&mut self, word: &str) {
        let w = word.to_lowercase();
        self.pending.remove(&w);
        self.clear_strikes(&w);
        self.declined.insert(w);
    }

    /// The question was dismissed without an answer: forget this round only.
    pub fn dismiss_learn(&mut self, word: &str) {
        let w = word.to_lowercase();
        self.pending.remove(&w);
        self.clear_strikes(&w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn learner() -> UndoLearner {
        UndoLearner { enabled: true, ..Default::default() }
    }

    /// Converts and undoes by hotkey, starting at `t`.
    fn flip_undo(u: &mut UndoLearner, t: f64) -> Option<UndoEvent> {
        let none = HashSet::new();
        u.note_conversion("гифки", "ubarb", t, &none);
        u.note_manual_convert("ubarb", "гифки", t + 1.0, &none)
    }

    #[test]
    fn two_strikes_ask_once() {
        let mut u = learner();
        let e1 = flip_undo(&mut u, 0.0).unwrap();
        assert_eq!(e1, UndoEvent { original: "гифки".into(), ask: None });
        assert!(u.is_session_protected("Гифки"));
        assert_eq!(u.strike_count("гифки"), 1);
        let e2 = flip_undo(&mut u, 20.0).unwrap();
        assert_eq!(e2.ask.as_deref(), Some("гифки"));
        assert_eq!(u.strike_count("гифки"), 0); // the strikes were spent on the question
        // While the question is pending, undos do not count.
        assert!(flip_undo(&mut u, 30.0).unwrap().ask.is_none());
        assert_eq!(u.strike_count("гифки"), 0);
        let mut exc = Exceptions::default();
        assert!(u.confirm_learn("гифки", &mut exc));
        assert!(exc.ignored.contains("гифки"));
        // A learned word is no longer a candidate.
        u.note_conversion("гифки", "ubarb", 40.0, &exc.ignored);
        assert!(u.note_manual_convert("ubarb", "гифки", 41.0, &exc.ignored).is_none());
    }

    #[test]
    fn retyping_the_original_asks_at_once() {
        let none = HashSet::new();
        let mut u = learner();
        let fix = |u: &mut UndoLearner, live: bool, t: f64| {
            let (o, c) = if live { ("ghbd", "прив") } else { ("ghbdtn", "привет") };
            u.note_layout_fix(o.into(), c.into(), live, t);
        };
        // Finishing our own output does not end the wait; clicks do not either.
        fix(&mut u, true, 0.0);
        assert!(u.finish_word("привет", 1.0, &none).is_none());
        u.reset_context();
        assert!(u.is_retyping("gh", 10.0) && u.is_retyping("ghbdt", 10.0) && !u.is_retyping("ghj", 10.0));
        let ev = u.finish_word("ghbdtn", 20.0, &none).unwrap();
        assert_eq!(ev, UndoEvent { original: "ghbdtn".into(), ask: Some("ghbdtn".into()) });
        assert!(!u.is_retyping("ghbd", 20.0));
        // Too late, another word first, or only the start of a finished word.
        fix(&mut u, false, 0.0);
        assert!(!u.is_retyping("ghbd", 31.0));
        assert!(u.finish_word("ghbdtn", 31.0, &none).is_none());
        fix(&mut u, false, 40.0);
        assert!(u.finish_word("hello", 41.0, &none).is_none());
        assert!(u.finish_word("ghbdtn", 42.0, &none).is_none());
        fix(&mut u, false, 50.0);
        assert!(u.finish_word("ghbdtns", 51.0, &none).is_none());
        // Learning off: still an undo, without the question.
        let mut off = UndoLearner::default();
        fix(&mut off, false, 0.0);
        assert_eq!(off.finish_word("ghbdtn", 1.0, &none), Some(UndoEvent { original: "ghbdtn".into(), ask: None }));
    }

    #[test]
    fn manual_flip_counts_within_window() {
        let none = HashSet::new();
        let mut u = learner();
        u.note_conversion("ghbdtn", "привет", 0.0, &none);
        assert!(u.note_manual_convert("привет", "ghbdtn", 5.0, &none).is_none()); // window passed
        u.note_conversion("ghbdtn", "привет", 10.0, &none);
        assert!(u.note_manual_convert("привет", "nope", 11.0, &none).is_none());
        let ev = u.note_manual_convert("Привет", "Ghbdtn", 12.0, &none).unwrap();
        assert_eq!(ev.original, "ghbdtn");
        u.reset_context();
        assert!(!u.is_session_protected("ghbdtn"));
    }

    #[test]
    fn manual_flip_after_typing_on_past_a_live_fix() {
        let none = HashSet::new();
        let mut u = learner();
        u.note_conversion("ghbd", "прив", 0.0, &none);
        let ev = u.note_manual_convert("Привет", "Ghbdtn", 1.0, &none).unwrap();
        assert_eq!(ev.original, "ghbdtn");
        assert_eq!(u.strike_count("ghbdtn"), 1);
        assert!(u.is_session_protected("ghbdtn"));
    }

    #[test]
    fn strikes_decay_after_a_week() {
        let none = HashSet::new();
        let mut u = learner();
        u.note_conversion("a1", "b1", 0.0, &none);
        u.note_manual_convert("b1", "a1", 1.0, &none).unwrap();
        assert_eq!(u.strike_count("a1"), 1);
        let later = 1.0 + STRIKE_DECAY_SECS + 1.0;
        u.note_conversion("a1", "b1", later, &none);
        let ev = u.note_manual_convert("b1", "a1", later + 1.0, &none).unwrap();
        assert!(ev.ask.is_none());
        assert_eq!(u.strike_count("a1"), 1);
    }

    #[test]
    fn decline_and_persistence() {
        let none = HashSet::new();
        let mut u = learner();
        u.decline_learn("x1");
        u.note_conversion("x1", "y1", 0.0, &none);
        assert!(u.note_manual_convert("y1", "x1", 1.0, &none).is_none());
        let mut s = Settings::default();
        s.undo_strike_count.insert("old".into(), 2);
        s.undo_strike_count.insert("w".into(), 1);
        let mut u = UndoLearner::from_settings(&s);
        assert_eq!(u.strike_count("old"), 0);
        assert_eq!(u.strike_count("w"), 1);
        u.decline_learn("z");
        u.write_to(&mut s);
        assert_eq!(s.undo_declined_words, vec!["z".to_string()]);
        assert!(!s.undo_strike_count.contains_key("old"));
    }
}
