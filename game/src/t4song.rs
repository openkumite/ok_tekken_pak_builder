//! A Tekken 4 arena's song over a match (the pack's `t4/manifest.json`, `stages[].parts`, `rounds` and `ending`): at a
//! K.O. it jumps to its ending (0x1BBEE8 -> 0x223930), and goes on from another of its parts once that is over, or at
//! the next round's FIGHT! (0x1BCD08; the sound driver's 0x2364). Jungle's has no ending: it goes on by the round alone.
use crate::rules::sound::Track;
use serde_json::Value;
use std::path::Path;

/// Steps a second.
const RATE: f64 = 60.0;

/// What the match asks of the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// Nothing new.
    None,
    /// Round `.0` (from 1) is over by a K.O. (not a draw nor a time up).
    Over(u32),
    /// The next round's FIGHT! is out.
    Fight,
}

pub struct Song {
    track: Track,
    /// Where its parts start (s), as they follow each other; the last goes back to the one at `track.loop_at`.
    parts: Vec<f64>,
    /// Its end (s).
    seconds: f64,
    /// Does each round go on at its own part?
    rounds: bool,
    ending: Option<(Track, f64)>,
    /// Where the music that plays now began in its file (s), and the steps since.
    from: f64,
    steps: u32,
    /// Where it goes on (s), from the K.O. to the next round's FIGHT!; is its ending playing, is that over?
    next: Option<f64>,
    ended: bool,
    over: bool,
}

impl Song {
    /// Arena entry `e`'s, `track` its music (None: a pack without the parts, or a song that no K.O. changes).
    pub fn new(root: &Path, e: &Value, track: &Track) -> Option<Self> {
        let parts: Vec<f64> = e["parts"].as_array()?.iter().filter_map(Value::as_f64).collect();
        let rounds = e["rounds"].as_bool().unwrap_or(false);
        let ending = e["ending"]["file"].as_str().zip(e["ending"]["seconds"].as_f64()).map(|(f, s)| (Track::plain(&root.join(f), false), s));
        if root.join(e["music"].as_str()?) != track.file || parts.is_empty() || !(rounds || ending.is_some()) {
            return None;
        }
        Some(Self { track: track.clone(), parts, seconds: e["seconds"].as_f64()?, rounds, ending, from: track.start, steps: 0, next: None, ended: false, over: false })
    }

    /// The part after the one playing.
    fn after(&self) -> f64 {
        let (at, back) = (self.from + f64::from(self.steps) / RATE, self.track.loop_at);
        let at = if at < self.seconds { at } else { back + (at - back) % (self.seconds - back).max(1.0) };
        self.parts.iter().copied().find(|&p| p > at).unwrap_or(back)
    }

    fn play(&mut self, from: f64) -> Track {
        log::info!("Tekken 4 song: on from {from:.2} s");
        (self.from, self.steps, self.next, self.ended, self.over) = (from, 0, None, false, false);
        Track { start: from, ..self.track.clone() }
    }

    /// A step: the music to play from now on, where it changes.
    pub fn step(&mut self, cue: Cue) -> Option<Track> {
        self.steps += 1;
        match (cue, self.next) {
            (Cue::Over(round), None) => {
                self.next = Some(if self.rounds { self.parts.get(round as usize % 3).copied().unwrap_or(0.0) } else { self.after() });
                let (track, _) = self.ending.clone()?;
                log::info!("Tekken 4 song: its ending, {:.2} s next", self.next.unwrap_or_default());
                (self.steps, self.ended) = (0, true);
                Some(track)
            }
            // (gone on by itself already)
            (Cue::Fight, Some(_)) if self.over && !self.ended => {
                (self.next, self.over) = (None, false);
                None
            }
            (Cue::Fight, Some(next)) => Some(self.play(next)),
            (_, Some(next)) if self.ended && self.ending.as_ref().is_some_and(|e| f64::from(self.steps) >= e.1 * RATE) => {
                // (the round's end is still the same one, till FIGHT!)
                let track = self.play(next);
                (self.next, self.over) = (Some(next), true);
                Some(track)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(rounds: bool, ending: bool) -> Song {
        let end = if ending { serde_json::json!({"file": "ko.flac", "seconds": 2.0}) } else { Value::Null };
        let e = serde_json::json!({"music": "a.flac", "seconds": 40.0, "parts": [0.0, 10.0, 20.0], "rounds": rounds, "ending": end});
        let track = Track { looped: true, loop_at: 10.0, ..Track::plain(Path::new("/x/a.flac"), false) };
        Song::new(Path::new("/x"), &e, &track).unwrap()
    }

    fn run(s: &mut Song, cue: Cue, steps: u32) -> Vec<(u32, String, f64)> {
        (0..steps).filter_map(|n| s.step(cue).map(|t| (n, t.file.file_name().unwrap().to_string_lossy().into_owned(), t.start))).collect()
    }

    /// A K.O. plays the ending at once; the song goes on from the part after the one left, at FIGHT!.
    #[test]
    fn a_ko_plays_the_ending() {
        let mut s = song(false, true);
        assert_eq!(run(&mut s, Cue::None, 12 * 60), []);
        assert_eq!(run(&mut s, Cue::Over(1), 60), [(0, "ko.flac".into(), 0.0)]);
        assert_eq!(run(&mut s, Cue::Fight, 60), [(0, "a.flac".into(), 20.0)]);
        // (in its last part, round again: back to the loop's)
        assert_eq!(run(&mut s, Cue::None, 35 * 60), []);
        assert_eq!(run(&mut s, Cue::Over(2), 1), [(0, "ko.flac".into(), 0.0)]);
        assert_eq!(run(&mut s, Cue::Fight, 1), [(0, "a.flac".into(), 10.0)]);
    }

    /// The ending over before the next round: the song goes on by itself, once.
    #[test]
    fn an_ending_over_goes_on() {
        let mut s = song(false, true);
        assert_eq!(run(&mut s, Cue::Over(1), 300), [(0, "ko.flac".into(), 0.0), (120, "a.flac".into(), 10.0)]);
        assert_eq!(run(&mut s, Cue::Fight, 60), []);
        assert_eq!(run(&mut s, Cue::Over(2), 1), [(0, "ko.flac".into(), 0.0)]);
    }

    /// Each round its own part, with an ending or without.
    #[test]
    fn rounds_have_their_parts() {
        let mut s = song(true, false);
        let parts: Vec<f64> = (1..5).flat_map(|r| [run(&mut s, Cue::Over(r), 9), run(&mut s, Cue::Fight, 9)].concat()).map(|p| p.2).collect();
        assert_eq!(parts, [10.0, 20.0, 0.0, 10.0]);
        assert_eq!(run(&mut song(true, true), Cue::Over(2), 200), [(0, "ko.flac".into(), 0.0), (120, "a.flac".into(), 20.0)]);
    }

    /// A pack from before, a song that no K.O. changes, another song than the arena's: left alone.
    #[test]
    fn other_songs_are_left_alone() {
        let track = Track::plain(Path::new("/x/a.flac"), true);
        let new = |e: Value| Song::new(Path::new("/x"), &e, &track).is_some();
        assert!(!new(serde_json::json!({"music": "a.flac", "seconds": 9.0})));
        assert!(!new(serde_json::json!({"music": "a.flac", "seconds": 9.0, "parts": [0.0], "rounds": false})));
        assert!(!new(serde_json::json!({"music": "b.flac", "seconds": 9.0, "parts": [0.0], "rounds": true})));
    }
}
