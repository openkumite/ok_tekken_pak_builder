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

/// A combo the player recorded in the COMMAND LIST ("Personal Combo", 0x19C118): in the save, [`COMBOS`] a fighter.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Combo {
    /// The fighter's number in the move lists, and which of its combos.
    pub character: u16,
    pub slot: usize,
    /// When (Unix seconds).
    pub at: u64,
    /// The pads held (the game's bits, 0x2000 the screen's right), each with its frames.
    pub runs: Vec<(u16, u16)>,
}

/// A fighter's combos, and a recording's most frames (0x1AC0DC).
pub const COMBOS: usize = 3;
pub const COMBO_FRAMES: usize = 1800;

impl Combo {
    pub fn record(&mut self, pad: Pad) {
        let bits = bits(pad);
        match self.runs.last_mut() {
            Some(r) if r.0 == bits && r.1 < u16::MAX => r.1 += 1,
            _ => self.runs.push((bits, 1)),
        }
    }

    /// Its playback: the first pad held as the demonstrations' (0x19C41C).
    pub fn script(&self) -> Script {
        // (a save edited by hand: never more than a recording can hold)
        let pads = self.runs.iter().flat_map(|&(b, n)| std::iter::repeat_n(b, usize::from(n))).take(COMBO_FRAMES).collect();
        Script { pads, count: 0 }
    }

    /// Its row's text, day first (0x30ADC0 "%02x/%02x/%02x %02x:%02x").
    /// shortcut: in UTC, as the replays' file names; the player's own time once the engine tells its zone.
    pub fn date(&self) -> String {
        let (y, m, d) = crate::replay::civil(self.at / 86400);
        format!("{d:02}/{m:02}/{:02} {:02}:{:02}", y.rem_euclid(100), self.at % 86400 / 3600, self.at % 3600 / 60)
    }
}

/// The pad of the game's bits `bits` as a combo keeps them.
pub fn pad(bits: u16) -> Pad {
    super::defence::pad(bits, false)
}

/// `pad` as the game's bits, [`super::defence::pad`]'s other way (on the left).
fn bits(pad: Pad) -> u16 {
    let ways = [(pad.up, 0x1000), (pad.down, 0x4000), (pad.left, 0x8000), (pad.right, 0x2000)];
    let buttons = [0x80, 0x10, 0x40, 0x20].iter().enumerate().map(|(k, &b)| (pad.buttons >> k & 1 != 0, b));
    ways.into_iter().chain(buttons).filter(|w| w.0).map(|w| w.1).sum()
}

impl Script {
    /// The next frame's pad; None: over.
    pub fn pad(&mut self) -> Option<u16> {
        self.count += 1;
        self.pads.get(self.at()).copied()
    }

    /// The frame of the script last played.
    pub fn at(&self) -> usize {
        self.count.saturating_sub(DEMO_LEAD as usize)
    }
}

impl T4Fight {
    /// The demonstration of P1's row `row`: its fight, P1 as here against the mannequin, and its script.
    pub fn demo(&self, row: usize) -> Result<(Self, Script)> {
        let w = self.lists[0].rows.get(row).context("no such row")?;
        let play = *w.plays.first().context("a pack from before the demonstrations")?;
        Ok((self.against_dummy(play)?, Script { pads: w.play(0).to_vec(), count: 0 }))
    }

    /// The room a combo is recorded and played in (0x1ABDF8): the mannequin 1802 mm away, on its own pad (behaviour 1).
    pub fn combo(&self) -> Result<Self> {
        let mut f = self.against_dummy([1, 1802, 0, 0, 0, 0, 0, 0])?;
        // (the player's sides as in any fight, by the camera: 0x19E's recorded byte)
        f.fight.demo = None;
        Ok(f)
    }

    /// P1 as here against the mannequin, placed by `play`.
    fn against_dummy(&self, play: [u16; 8]) -> Result<Self> {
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
        Ok(f)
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

    /// A frame of a combo recorded or played, `pad` as the player holds it.
    pub fn step_combo(&mut self, pad: Pad) {
        self.step([pad, Pad::default()]);
    }

    /// PRACTICE again after a demonstration: at the round's start, its counts cleared (0x19C51C-0x19C58C).
    pub fn practice_again(&mut self) {
        self.practice(None);
        (self.damage, self.lines, self.totals) = ((0, 0), [0; 3], [0; 2]);
        (self.combo, self.suffered, self.said) = (Default::default(), Default::default(), super::Said::default());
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

    #[test]
    fn a_combo_keeps_its_pads_and_its_date() {
        let pad = |b| super::super::defence::pad(b, false);
        for b in [0, 0x1000, 0x4000 | 0x2000 | 0x80, 0x8000 | 0x70] {
            assert_eq!(bits(pad(b)), b);
        }
        let mut c = Combo { at: 1_798_151_400, ..Combo::default() };
        [0, 0, 0x2000, 0x80].into_iter().for_each(|b| c.record(pad(b)));
        assert_eq!((c.runs.clone(), c.date()), (vec![(0, 2), (0x2000, 1), (0x80, 1)], "24/12/26 22:30".to_string()));
        let mut s = c.script();
        assert_eq!(std::iter::from_fn(|| s.pad()).skip(DEMO_LEAD as usize).collect::<Vec<_>>(), [0, 0x2000, 0x80]);
        let broken = Combo { runs: vec![(0, u16::MAX); 9], ..Combo::default() };
        assert_eq!(broken.script().pads.len(), COMBO_FRAMES);
    }

    /// `OK_T4_PACK=<a Tekken 4 pack>`: a combo recorded against the mannequin plays the same moves and hits as hard.
    #[test]
    fn a_combo_plays_as_it_was_recorded() {
        let Some(root) = super::super::tests::pack() else { return };
        let mine = T4Fight::load(&root, [14, 14], [1, 1], None, Arc::default()).unwrap();
        let moves = |pads: &mut dyn FnMut() -> Option<Pad>| {
            let (mut f, mut seen) = (mine.combo().unwrap(), vec![]);
            while let Some(p) = pads() {
                f.step_combo(p);
                if seen.last() != Some(&f.fight.p[0].mv) {
                    seen.push(f.fight.p[0].mv);
                }
            }
            (seen, f.fight.p[1].health)
        };
        let held: Vec<u16> = [(0, 40), (0x2000, 45), (0, 8), (0x80, 3), (0, 6), (0x80, 3), (0, 6), (0x10, 3), (0, 60)].into_iter().flat_map(|(b, n)| vec![b; n]).collect();
        let (mut c, mut it) = (Combo::default(), held.iter().map(|&b| super::super::defence::pad(b, false)));
        let recorded = moves(&mut || it.next().inspect(|&p| c.record(p)));
        let mut s = c.script();
        assert_eq!(moves(&mut || s.pad().map(|b| super::super::defence::pad(b, false))), recorded);
        assert!(recorded.0.len() > 4 && recorded.1 < mine.max_health, "{recorded:?}");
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
