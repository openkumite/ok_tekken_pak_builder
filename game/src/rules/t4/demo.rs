//! A COMMAND LIST row's demonstration (0x1AB580): the player's fighter plays the row by its script (0x19C348) against the
//! game's own mannequin (0x206648: a list of 51 moves, its model `t4/fighters/dummy.glb`) in an empty room.

use super::{RoundData, T4Fight};
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;
use tekken_sim::input::Pad;
use tekken_sim::t4::{Fight, MoveList, DEMO_LEAD};

/// Whether the pack at `root` has the mannequin (an older one: no demonstrations).
pub fn has_dummy(root: &Path) -> bool {
    kumite_fs::exists(&root.join("t4/fighters/dummy.json"))
}

/// The script under way: the player's pads and the frames played.
#[derive(Clone, Debug)]
pub struct Script {
    pads: Vec<u16>,
    count: usize,
}

impl Script {
    /// The next frame's pad; None: over.
    pub fn pad(&mut self) -> Option<u16> {
        self.count += 1;
        self.pads.get(self.count.saturating_sub(DEMO_LEAD as usize)).copied()
    }
}

impl T4Fight {
    /// The demonstration of P1's row `row`: its fight, P1 as here against the mannequin, and its script.
    pub fn demo(&self, row: usize) -> Result<(Self, Script)> {
        let w = self.lists[0].rows.get(row).context("no such row")?;
        let play = *w.plays.first().context("a pack from before the demonstrations")?;
        let (model, list) = Self::load_dummy(&self.root)?;
        let mut f = Self::new([self.characters[0].clone(), model], [self.lists[0].clone(), list], None, Arc::default());
        // (0x1AE768: Jin's number, by which some throws go; set once the lists are told apart, he may be the player)
        for l in [&mut f.lists[1], &mut f.lent[1]] {
            Arc::make_mut(l).character = 9;
        }
        f.data = [self.data[0].clone(), Arc::new(RoundData::default())];
        f.costume = [self.costume[0], 0];
        (f.swing[0], f.cloth[0]) = f.data[0].attachments(self.lists[0].character as usize, self.costume[0] as usize);
        (f.ui, f.se, f.root) = (self.ui.clone(), self.se.clone(), self.root.clone());
        f.effects = super::fx::Effects::new(self.effects.data.clone());
        f.effects.attacks[0] = self.effects.attacks[0].clone();
        f.camera_events = Arc::new(tekken_sim::t4::CameraEvents { floor: None, ..(*self.camera_events).clone() });
        f.fight = Fight::demo([&*f.lists[0], &*f.lists[1]], play);
        f.fight.camera_events = f.camera_events.clone();
        (f.phase, f.practice) = (super::Phase::Fight, true);
        Ok((f, Script { pads: w.play(0).to_vec(), count: 0 }))
    }

    /// The mannequin, as [`T4Fight::load_fighter`] a fighter.
    fn load_dummy(root: &Path) -> Result<(Arc<ok_pak_assets::Character>, Arc<MoveList>)> {
        let mut ch = ok_pak_assets::Character::load(&root.join("t4/fighters/dummy.glb"))?;
        anyhow::ensure!(!ch.clips.is_empty(), "the mannequin has no motions");
        let mut list = MoveList::load(&root.join("t4/fighters/dummy.json"))?;
        ch.vertices.iter_mut().for_each(|v| v.normal = v.normal.map(|n| n * super::tekken::UNITS));
        list.skeleton = ch.t4_skeleton();
        Ok((Arc::new(ch), Arc::new(list)))
    }

    /// A demonstration's frame, P1's pad `bits` (its forward to the right, whatever its screen side: 0x19F9C4).
    pub fn step_demo(&mut self, bits: u16) {
        // (behaviour 3, STAND GUARD 0x19EBC4: back against P1's highs and mids, as PRACTICE's; its frames the fight's)
        let back = self.fight.dummy_does == 1 && self.level(0) & 0x10 != 0;
        self.step([super::defence::pad(bits, false), Pad { right: back, ..Pad::default() }]);
    }

    /// PRACTICE again after a demonstration: at the round's start, its counts cleared (0x19C51C-0x19C58C).
    pub fn practice_again(&mut self) {
        self.practice(None);
        (self.damage, self.lines, self.totals) = ((0, 0), [0; 3], [0; 2]);
        (self.combo, self.suffered, self.said) = (Default::default(), Default::default(), [(0, 0); 8]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_holds_its_first_pad_then_runs() {
        let mut s = Script { pads: vec![0, 1, 2], count: 0 };
        let played: Vec<u16> = std::iter::from_fn(|| s.pad()).collect();
        assert_eq!(played, [vec![0; DEMO_LEAD as usize], vec![1, 2]].concat());
    }

    /// `OK_T4_PACK=<a Tekken 4 pack>`: every fighter's demonstrations have the row's own name said (0x1B26B0) on some
    /// frame; taunts and a few chains have none said: the converter's moves for them, and
    /// Jin's Parry, which it plays against no attack.
    #[test]
    fn every_row_is_demonstrated() {
        let Some(root) = super::super::tests::pack() else { return };
        let (mut rows, mut wrong) = (0, vec![]);
        for id in 0..18 {
            let mine = T4Fight::load(&root, [id, id], [1, 1], None, Arc::default()).unwrap();
            let l = mine.lists[0].clone();
            for (i, row) in l.rows.iter().enumerate().filter(|(_, r)| !r.demo.is_empty() && r.kind == 0) {
                let (mut f, mut script) = mine.demo(i).unwrap();
                let (mut said, mut moves) = (std::collections::BTreeSet::new(), vec![]);
                while let Some(bits) = script.pad() {
                    f.step_demo(bits);
                    said.extend(f.fight.p[0].named.iter().filter_map(|&k| l.rows.get(k)).map(|r| r.name.trim()));
                    let now = f.fight.p[0].mv;
                    if moves.last() != Some(&now) {
                        moves.push(now);
                    }
                }
                rows += 1;
                moves.retain(|&m| m != l.stance());
                if !said.contains(row.name.trim()) && !row.moves.starts_with(&moves) && row.name != "Parry" {
                    wrong.push(format!("{} {i} {} {:?}: {said:?} {moves:?}", l.name, row.name, row.plays[0]));
                }
            }
        }
        assert!(wrong.is_empty(), "{} of {rows}: {wrong:#?}", wrong.len());
    }
}
