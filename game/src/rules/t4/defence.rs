//! PRACTICE's DEFENSIVE TRAINING (0x1AE140): SELECT starts the dummy on the COMMAND LIST rows picked for it, one at random
//! after another, till SELECT again; between two it waits out INTERVAL back in its stance.

use tekken_sim::input::Pad;
use tekken_sim::t4::cpu::Rand;
use tekken_sim::t4::Row;

/// The frames a move is played at least before it can be over, and the longest wait for the dummy to stand after it.
const LEAST: u32 = 60;
const STAND: i32 = 120;
/// INTERVAL's frames: FAST, NORMAL, SLOW.
const INTERVALS: [i32; 3] = [1, 60, 120];

/// What a step reads of the fight.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// The player's attack hit this frame.
    pub hit: bool,
    /// The dummy's knocked down or lies, is in its stance, came to it from the move's end, faces the player and stands on
    /// the left.
    pub down: bool,
    pub stance: bool,
    pub back: bool,
    pub faces: bool,
    pub left: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Defence {
    pub running: bool,
    /// Frames to the next move (-1: one plays), counted from the dummy's stance on (`ended`: not back in it yet).
    wait: i32,
    ended: bool,
    frames: u32,
    /// The move's pad and its frames played, how it plays (its row's +0x34).
    play: Vec<u16>,
    at: usize,
    pick: u16,
    held: bool,
}

impl Defence {
    pub fn stop(&mut self) {
        *self = Self { held: self.held, ..Self::default() };
    }

    /// A frame: the dummy's pad.
    pub fn step(&mut self, select: bool, picked: &[&Row], interval: usize, seen: Seen, rand: &mut Rand) -> Pad {
        let pressed = !std::mem::replace(&mut self.held, select) && select;
        if self.running {
            if picked.is_empty() {
                self.stop();
            } else {
                if self.wait == 0 {
                    self.start(picked, rand);
                }
                let over = self.at >= self.play.len() || seen.stance && self.play[self.at..].iter().all(|&b| b == 0);
                let long = self.frames >= LEAST;
                if seen.hit || seen.down || over && long && self.wait == -1 || matches!(self.pick, 3 | 4) && long && seen.stance && seen.back && self.wait <= 0 {
                    (self.ended, self.wait) = (true, STAND);
                    self.play.clear();
                }
                if self.wait >= 0 {
                    if self.ended && seen.stance && seen.faces {
                        (self.ended, self.wait) = (false, INTERVALS[interval.min(2)]);
                    }
                    self.wait -= 1;
                }
                self.frames += 1;
            }
        }
        if pressed {
            if self.running || picked.is_empty() {
                self.stop();
            } else {
                self.running = true;
                self.start(picked, rand);
                self.wait = -1;
            }
        }
        let Some(&bits) = self.play.get(self.at) else {
            // (behaviour 8, 0x19EB94: its back to the player it holds back, which turns it)
            let away = !seen.faces && !seen.down;
            return Pad { left: away && seen.left, right: away && !seen.left, ..Pad::default() };
        };
        self.at += 1;
        pad(bits, !seen.left)
    }

    fn start(&mut self, picked: &[&Row], rand: &mut Rand) {
        let row = picked[rand.rand() as usize % picked.len()];
        self.pick = row.pick();
        let n = row.plays.len().max(1);
        // (0x1AE1D8: a row of 2 or 4 its second demonstration, another any of its own)
        let k = if matches!(self.pick, 2 | 4) { 1.min(n - 1) } else { rand.rand() as usize % n };
        self.play = row.play(k).to_vec();
        (self.at, self.frames, self.ended) = (0, 0, false);
    }
}

/// The game's pad `bits` (0x8000 back, 0x2000 forward) as the pad of a player on the screen's left, or `right`.
pub(super) fn pad(bits: u16, on_right: bool) -> Pad {
    let on = |b: u16| bits & b != 0;
    let (back, forward) = (on(0x8000), on(0x2000));
    let (left, right) = if on_right { (forward, back) } else { (back, forward) };
    let buttons = [0x80, 0x10, 0x40, 0x20].iter().enumerate().map(|(k, &b)| u8::from(on(b)) << k).sum();
    Pad { up: on(0x1000), down: on(0x4000), left, right, buttons, ..Pad::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pick: u16, plays: &[&[u16]]) -> Row {
        Row { pick, demo: plays.concat(), plays: plays.iter().map(|p| [0, 0, 0, 0, 0, 0, 0, p.len() as u16]).collect(), ..Row::default() }
    }

    /// SELECT starts it only with a move picked; the next one comes INTERVAL after the dummy's stance; a hit cuts it off;
    /// SELECT stops it.
    #[test]
    fn it_plays_the_picked_moves_until_stopped() {
        let (mut d, mut rand) = (Defence::default(), Rand::default());
        let idle = Seen { faces: true, left: true, ..Seen::default() };
        let stance = Seen { stance: true, ..idle };
        let (jab, throw) = (row(1, &[&[0x80; 4]]), row(4, &[&[0x10; 4], &[0x2040; 4]]));
        d.step(true, &[], 1, stance, &mut rand);
        assert!(!d.running, "nothing picked");
        d.step(false, &[&jab], 1, stance, &mut rand);
        for (interval, frames) in [(0, 1), (1, 60), (2, 120)] {
            let mut pads = vec![d.step(true, &[&jab], interval, stance, &mut rand)];
            assert!(d.running);
            // (30 frames of the move, then the stance)
            pads.extend((0..400).map(|t| d.step(false, &[&jab], interval, if t < 30 { idle } else { stance }, &mut rand)));
            let on: Vec<usize> = (0..pads.len()).filter(|&t| pads[t].buttons == 1 && (t == 0 || pads[t - 1].buttons == 0)).collect();
            assert_eq!(on[1] - on[0], LEAST as usize + frames + 1, "{on:?}");
            assert!(pads[0] == pads[3] && pads[4] == Pad::default());
            d.step(true, &[&jab], interval, stance, &mut rand);
            assert!(!d.running);
            d.step(false, &[&jab], interval, stance, &mut rand);
        }
        // (its second demonstration, forward to the left from the right side)
        let pad = d.step(true, &[&throw], 1, Seen { left: false, ..stance }, &mut rand);
        assert_eq!(pad, Pad { left: true, buttons: 4, ..Pad::default() });
        assert_eq!(d.step(false, &[&throw], 1, Seen { hit: true, ..stance }, &mut rand), Pad::default());
        let away = Seen { faces: false, ..stance };
        assert_eq!(d.step(false, &[&throw], 1, away, &mut rand), Pad { left: true, ..Pad::default() }, "turns to the player");
    }
}
