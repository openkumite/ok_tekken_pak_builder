//! THEATER's EMBU (game mode 10): Jin's two kata, alone in Hon-Maru, no fight and no HUD. His round-start move
//! (shortcut 0, whose list picks the intros too) goes by requirement 0xD4 (the mode's flag) into a chain of moves, which
//! one by requirement 0xD5 (the EMBU's number, 0x2A9896), filmed by his own camera of that number (command 0x80B3
//! 0x4000 | n of its first move). His opponent is slot 93, a model of nothing: here a hidden Jin, out of his way.

use super::{Phase, T4Fight};
use anyhow::{Context, Result};
use std::sync::Arc;
use tekken_sim::t4::MoveList;

/// Who plays it (the pack's fighter) and its arena (0x1E7570).
pub const JIN: usize = 9;
pub const ARENA: usize = 16;
/// The frame each fades out from (0x19A714, 0x19A720) and its fade's.
const ENDS: [u32; 2] = [1737, 2180];
const FADE: u32 = 11;

/// The EMBU under way: its number and its frames so far.
#[derive(Clone, Copy, Debug)]
pub struct Embu {
    number: usize,
    frames: u32,
}

/// The chain's first move: the round start's entry asking 0xD5 for 0, or the one asking the flag alone.
fn first_move(l: &MoveList, number: usize) -> Option<u32> {
    let m = &l.moves;
    let from = l.word(*m.aliases.first()?, 3)? as usize;
    let asks = |list: u32, code: u16| m.requirements.get(list as usize..).into_iter().flatten().take_while(|r| r[0] != 0x107).any(|r| r[0] == code);
    let own = m.cancels.get(from..)?.iter().take_while(|c| c[0] != 0x8000).filter(|c| asks(c[1], 0xD4));
    let mut by_number = own.clone().filter(|c| asks(c[1], 0xD5)).chain(own.filter(|c| !asks(c[1], 0xD5)));
    by_number.nth(number).map(|c| c[2])
}

impl T4Fight {
    /// EMBU `number` from its first frame, in the model only it shows (an older pack: his first).
    pub fn embu(&mut self, number: usize) -> Result<()> {
        let first = first_move(&self.lists[0], number).context("no EMBU in Jin's list")?;
        if let Some((k, c)) = self.lists[0].costumes.iter().enumerate().find_map(|(k, c)| Some((k, (c.show.clone()?, c.scale)))) {
            let mut ch = ok_pak_assets::Character::load(&self.root.join(c.0))?;
            ch.take_clips(&self.characters[0]);
            ch.vertices.iter_mut().for_each(|v| v.normal = v.normal.map(|n| n * super::tekken::UNITS));
            for l in [&mut self.lists[0], &mut self.lent[1]] {
                let l = Arc::make_mut(l);
                (l.scale, l.skeleton) = (c.1.unwrap_or(l.scale), ch.t4_skeleton());
            }
            self.characters[0] = Arc::new(ch);
            self.costume[0] = k as u8;
            (self.swing[0], self.cloth[0]) = self.data[0].attachments(JIN, k);
        }
        self.fight = self.start_fight();
        let [a, b] = [0, 1].map(|k| self.fight.p[k].root);
        self.fight.p[1].shift([0, 1].map(|i| (b[i] - a[i]) * 20.0));
        let l = self.lists[0].clone();
        self.fight.p[0].play(&l, first);
        self.shot = Some((0, number, glam::Vec3::ZERO, 0, 0));
        self.place_shot();
        (self.embu, self.phase) = (Some(Embu { number, frames: 0 }), Phase::Intro(0, 1));
        Ok(())
    }

    /// A frame on.
    pub(super) fn step_embu(&mut self) {
        if let Some(e) = &mut self.embu {
            e.frames += 1;
        }
    }

    /// How black its end is (over 1: gone).
    pub(super) fn embu_black(&self) -> Option<f32> {
        self.embu.map(|e| e.frames.saturating_sub(ENDS[e.number.min(1)]) as f32 / FADE as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jin_goes_through_both() -> Result<()> {
        let Some(root) = super::super::tests::pack() else { return Ok(()) };
        for (number, motions) in [(0, 0x4003..=0x4009), (1, 0x400A..=0x4012)] {
            let mut f = T4Fight::load(&root, [JIN; 2], [1, 2], None, Arc::default())?;
            f.embu(number)?;
            let (mut seen, mut n) = (std::collections::BTreeSet::new(), 0);
            while f.attract_black() <= 1.0 {
                assert!(f.visible(0) && !f.visible(1) && !f.hud_shown() && f.shot_view().is_some(), "frame {n}");
                if f.attract_black() == 0.0 {
                    seen.insert(f.lists[0].motion_of(f.fight.p[0].mv));
                }
                f.step([Default::default(); 2]);
                n += 1;
                assert!(n < 3000, "it never ends");
            }
            assert_eq!(n, ENDS[number] + FADE + 1);
            assert_eq!(seen, motions.collect(), "EMBU {number}'s chain");
        }
        Ok(())
    }
}
