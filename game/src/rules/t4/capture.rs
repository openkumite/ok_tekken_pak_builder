//! PRACTICE's COMMAND CAPTURE (0x1ADE5C, 0x1AC568): with SELECT held circle records the player's pad, cross plays it back
//! in its place once and square over and over; SELECT alone stops either.

use tekken_sim::input::Pad;

/// The recording's most runs of one pad (0x19C098) and a run's most frames (0x19C194).
const RUNS: usize = 0x1734;
const RUN: u8 = 0xFE;
/// The frames its end blinks when it ran full, with a beep (sound 0xA9) at three of them.
const FULL: u16 = 200;
const BEEPS: [u16; 3] = [0xBE, 0xA0, 0x82];
/// The pad's buttons it reads: square, cross and circle.
const SQUARE: u8 = 1;
const CROSS: u8 = 4;
const CIRCLE: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tape {
    #[default]
    Still,
    Recording,
    Playing,
}

#[derive(Clone, Debug, Default)]
pub struct Capture {
    pub tape: Tape,
    /// Played over and over (+0x2A8).
    pub looping: bool,
    /// The frames left of the full recording's blink (+0x2B2).
    pub full: u16,
    /// The buttons it began under are let go (+0x2AC): what is recorded, and played, till then is a pad at rest.
    ready: bool,
    held: (u8, bool),
    runs: Vec<(u8, Pad)>,
    /// The run playing and its frames played.
    at: (usize, u8),
}

impl Capture {
    /// Is there a recording to play (+0x2A4)?
    pub fn kept(&self) -> bool {
        self.tape != Tape::Recording && !self.runs.is_empty()
    }

    /// The fight paused (0x1AE0CC): what records or plays ends.
    pub fn stop(&mut self) {
        (self.tape, self.looping) = (Tape::Still, false);
    }

    /// A frame with the setting on: the player's pad for the fight, and whether a beep sounds.
    pub fn step(&mut self, pad: Pad, select: bool) -> (Pad, bool) {
        let (was, select_was) = std::mem::replace(&mut self.held, (pad.buttons, select));
        let mut beep = false;
        if self.full > 0 {
            self.full -= 1;
            beep = BEEPS.contains(&self.full);
        } else {
            let on = |b: u8| pad.buttons & b != 0;
            let new = |b: u8| select && on(b) && (!select_was || was & b == 0);
            if select && !select_was && !on(CIRCLE | CROSS) {
                self.stop();
            } else if new(CIRCLE) {
                match self.tape {
                    Tape::Still => (self.tape, self.ready, self.runs) = (Tape::Recording, false, Vec::new()),
                    Tape::Recording => self.stop(),
                    Tape::Playing => {}
                }
            } else if new(CROSS) {
                match self.tape {
                    Tape::Still => self.play(),
                    Tape::Recording => self.stop(),
                    Tape::Playing => {}
                }
            } else if new(SQUARE) && self.tape == Tape::Still && self.kept() {
                self.looping = true;
            }
            if self.looping && self.tape == Tape::Still {
                self.play();
            }
        }
        if self.tape == Tape::Playing {
            let (n, out) = self.runs[self.at.0];
            self.at.1 += 1;
            if self.at.1 == n {
                self.at = (self.at.0 + 1, 0);
                if self.at.0 == self.runs.len() {
                    self.tape = Tape::Still;
                }
            }
            return (out, beep);
        }
        let mut out = if select { Pad::default() } else { pad };
        if self.tape == Tape::Recording {
            if !self.ready {
                self.ready = pad.buttons == 0 && !select;
                out = Pad::default();
            }
            let full = self.runs.len() == RUNS;
            match self.runs.last_mut() {
                Some(r) if r.1 == out && r.0 < RUN => r.0 += 1,
                _ if full => {
                    self.stop();
                    self.full = FULL;
                }
                _ => self.runs.push((1, out)),
            }
        }
        (out, beep)
    }

    fn play(&mut self) {
        if self.kept() {
            (self.tape, self.at) = (Tape::Playing, (0, 0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded under SELECT + circle, played once by SELECT + cross and over and over by SELECT + square.
    #[test]
    fn a_recording_plays_back_as_it_was_held() {
        let hold = |buttons: u8, right: bool| Pad { buttons, right, ..Default::default() };
        let mut c = Capture::default();
        assert_eq!(c.step(hold(CROSS, false), true).0, Pad::default(), "SELECT's own buttons stay out of the fight");
        assert_eq!(c.tape, Tape::Still, "nothing to play yet");
        c.step(Pad::default(), false);
        c.step(hold(CIRCLE, false), true);
        assert_eq!(c.tape, Tape::Recording);
        assert_eq!(c.step(hold(CIRCLE, true), false).0, Pad::default(), "until circle is let go");
        c.step(Pad::default(), false);
        let moves = [hold(0, true), hold(0, true), hold(2, true), hold(1, false)];
        for m in moves {
            assert_eq!(c.step(m, false).0, m, "the player still moves");
        }
        c.step(Pad::default(), true);
        assert!(c.tape == Tape::Still && c.kept());
        c.step(Pad::default(), false);
        let first = c.step(hold(CROSS, false), true).0;
        let mut got = vec![first];
        while c.tape == Tape::Playing {
            got.push(c.step(Pad::default(), false).0);
        }
        assert_eq!(got.iter().skip_while(|p| **p == Pad::default()).copied().collect::<Vec<_>>(), moves);
        c.step(Pad::default(), true);
        c.step(hold(SQUARE, false), true);
        for _ in 0..3 * got.len() {
            c.step(Pad::default(), false);
            assert!(c.looping);
        }
        c.step(Pad::default(), true);
        assert!(c.tape == Tape::Still && !c.looping);
    }

    /// Full, it is kept and beeps three times.
    #[test]
    fn a_full_recording_beeps() {
        let mut c = Capture::default();
        c.step(Pad { buttons: CIRCLE, ..Default::default() }, true);
        let mut n = 0;
        for t in 0..RUNS + 300 {
            let (_, beep) = c.step(Pad { right: t % 2 == 1, ..Default::default() }, false);
            n += u32::from(beep);
        }
        assert!(n == 3 && c.kept() && c.tape == Tape::Still && c.full == 0);
    }
}
