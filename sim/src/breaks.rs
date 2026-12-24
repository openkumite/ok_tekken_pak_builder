//! A Tekken 4 arena's breakable objects (Shinjuku's phone booths, Parking Area's columns: the pack's `t4_breaks`,
//! ok_tekken4_converter breaks.rs): a POS record's script that runs only on the frames a fighter thrown into its walls
//! gives it (0x1B7AB0 writes the record's +0x10). Its waits are the object's health, its keys show and hide the nodes
//! of its stages (whole, cracked, gone), start its effects, and its last key takes its walls away. They last the
//! match: PCSX2 keeps a broken column broken and the damage of another into round 2 (VS, Parking Area).

use std::collections::BTreeMap;

/// A breakable object: its POS record's id, place and z axis (the fight's space, mm: its effects start there along
/// it), its script's keys (`[command, value]`), the quads of the fight's walls it stands on (`t4_quads` indices) and
/// those standing at the fighters' height (`t4_walls`), and the walk-grid cells it alone blocks (`[column, row]`).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Record {
    pub id: u32,
    /// The id TEKKEN FORCE's events name its object by, and whether it starts locked (+0x1D: hits do not break it).
    pub object: Option<i16>,
    pub locked: bool,
    pub at: [f32; 3],
    pub z: [f32; 3],
    pub keys: Vec<Vec<[u32; 2]>>,
    pub quads: Vec<usize>,
    pub walls: Vec<usize>,
    pub cells: Vec<[usize; 2]>,
}

/// The arena's objects as the match left them: each one's script state (the runtime record 0x20 bytes: +0x10 the
/// frames given this frame, +0x14 / +0x18 its key, +0x1C ended) and waits (written back into the script, 0x20D850),
/// the nodes' shown flags (+0xA6) and this frame's effects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Breaks {
    pub records: Vec<Record>,
    waits: Vec<Vec<i32>>,
    budget: Vec<u32>,
    key: Vec<usize>,
    ended: Vec<bool>,
    locked: Vec<bool>,
    /// (+0x1E: the whole script this frame)
    burst: Vec<bool>,
    shown: BTreeMap<u32, bool>,
    /// The nodes hidden at the start.
    start_hidden: Vec<u32>,
    /// The effects this frame's keys started: the record and the effect (under 100 a particles' kind, 0x23CAF8; else
    /// the debris model and its sound, 0x23FA80).
    pub fx: Vec<(usize, u32)>,
}

impl Breaks {
    /// The pack's `t4_breaks` (`{records, hidden}`; none: an arena without them).
    pub fn from_pack(v: &serde_json::Value) -> Self {
        let records = serde_json::from_value(v["records"].clone()).unwrap_or_default();
        let hidden: Vec<u32> = serde_json::from_value(v["hidden"].clone()).unwrap_or_default();
        Breaks::new(records, &hidden)
    }

    /// The arena's objects, the nodes of `hidden` not shown till a script shows them (+0x60 & 0x800).
    pub fn new(records: Vec<Record>, hidden: &[u32]) -> Self {
        let n = records.len();
        let waits = records.iter().map(|r| r.keys.iter().map(|k| k.first().filter(|c| c[0] == 0).map_or(0, |c| c[1] as i32)).collect()).collect();
        let mut shown: BTreeMap<u32, bool> = records.iter().flat_map(|r| r.keys.iter().flatten()).filter(|c| matches!(c[0], 2 | 3)).map(|c| (c[1], true)).collect();
        shown.extend(hidden.iter().map(|&id| (id, false)));
        let locked = records.iter().map(|r| r.locked).collect();
        Breaks { records, waits, budget: vec![0; n], key: vec![0; n], ended: vec![false; n], locked, burst: vec![false; n], shown, start_hidden: hidden.to_vec(), fx: vec![] }
    }

    /// These objects as the arena starts with them.
    pub fn whole(&self) -> Self {
        Breaks::new(self.records.clone(), &self.start_hidden)
    }

    /// The record of the object TEKKEN FORCE's events name `id` (0x206C58).
    pub fn object(&self, id: i16) -> Option<usize> {
        self.records.iter().position(|r| r.object == Some(id))
    }

    /// Record `k` locked (hits do not break it, event 20) or let free (event 12).
    pub fn lock(&mut self, k: usize, on: bool) {
        if let Some(l) = self.locked.get_mut(k) {
            *l = on;
        }
    }

    /// Record `k` breaks whole this frame, locked or not (event 11).
    pub fn burst(&mut self, k: usize) {
        if let Some(b) = self.burst.get_mut(k) {
            *b = true;
        }
    }

    /// Record `k`'s script has run out (condition 5: its next key +0x14 none).
    pub fn spent(&self, k: usize) -> bool {
        self.records.get(k).zip(self.key.get(k)).is_some_and(|(r, &at)| at >= r.keys.len())
    }

    /// Record `k`'s object stands again, its nodes as at the start, its script left where it is (event 24: +0x5C & 2,
    /// 0x206DB0).
    pub fn rebuild(&mut self, k: usize) {
        let (Some(e), Some(r)) = (self.ended.get_mut(k), self.records.get(k)) else { return };
        *e = false;
        for c in r.keys.iter().flatten().filter(|c| matches!(c[0], 2 | 3)) {
            self.shown.insert(c[1], !self.start_hidden.contains(&c[1]));
        }
    }

    /// Whether node `id` shows (one no script names: always).
    pub fn shown(&self, id: u32) -> bool {
        self.shown.get(&id).copied().unwrap_or(true)
    }

    /// The nodes hidden now.
    pub fn hidden(&self) -> impl Iterator<Item = u32> + '_ {
        self.shown.iter().filter(|s| !*s.1).map(|s| *s.0)
    }

    /// Record `k`'s script ended (its walls gone, 0x206D28).
    pub fn ended(&self, k: usize) -> bool {
        self.ended.get(k).copied().unwrap_or(false)
    }

    /// A wall hit gives record `k` `frames` (+0x10 = them: the last hit this frame wins).
    pub fn hit(&mut self, k: usize, frames: u32) {
        if let Some(b) = self.budget.get_mut(k) {
            *b = frames;
        }
    }

    /// The scripts' frame (0x20D6F8): each record given frames runs its keys while they last: a key's commands each
    /// time it is reached (0 its wait less the frames, written back; 1 an effect, once a record a frame; 2 / 3 show /
    /// hide a node; 4 the end), the next key once the wait is spent.
    pub fn step(&mut self) {
        self.fx.clear();
        for k in 0..self.records.len() {
            let (Some(budget), Some(r), Some(waits), Some(at)) = (self.budget.get_mut(k), self.records.get(k), self.waits.get_mut(k), self.key.get_mut(k)) else { continue };
            let all = self.burst.get_mut(k).is_some_and(std::mem::take);
            let given = std::mem::take(budget) as i32;
            let mut left = if all {
                0xFFFF
            } else if self.locked.get(k) == Some(&true) {
                0
            } else {
                given
            };
            let mut started: Vec<u32> = vec![];
            while left > 0 {
                let (Some(key), Some(wait)) = (r.keys.get(*at), waits.get_mut(*at)) else { break };
                // (the key's first command a wait: its frames, else none)
                let w = if key.first().is_some_and(|c| c[0] == 0) { *wait } else { 0 };
                let rest = w - left;
                left -= if all { 0 } else { w };
                for c in key {
                    match c[0] {
                        0 => *wait = rest,
                        1 if !started.contains(&c[1]) => {
                            started.push(c[1]);
                            self.fx.push((k, c[1]));
                        }
                        2 => _ = self.shown.insert(c[1], true),
                        3 => _ = self.shown.insert(c[1], false),
                        4 => {
                            if let Some(e) = self.ended.get_mut(k) {
                                *e = true;
                            }
                        }
                        _ => {}
                    }
                }
                if rest <= 0 {
                    *at += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shinjuku's booth (POS record 2, PCSX2 RAM): 120 frames crack it (wait 100 spent, its glass swapped for the cracked
    /// one, 20 of the next 100 taken), 120 more break it whole (its nodes hidden, the walls gone) as PCSX2's waits -20,
    /// -20, -40, -40 show.
    #[test]
    fn booth_cracks_then_breaks() {
        let keys = vec![vec![[0, 100]], vec![[0, 0], [1, 0x67], [1, 0xE], [2, 204], [3, 203]], vec![[0, 100]], vec![[0, 0], [1, 0x68], [3, 201], [3, 204], [4, 0]]];
        let mut b = Breaks::new(vec![Record { id: 2, keys, ..Record::default() }], &[204]);
        assert!(!b.shown(204) && b.shown(203));
        b.hit(0, 120);
        b.step();
        assert_eq!((b.shown(204), b.shown(203), b.ended(0), b.fx.clone()), (true, false, false, vec![(0, 0x67), (0, 0xE)]));
        assert_eq!(b.waits[0], [-20, -20, 80, 0]);
        b.step();
        assert!(b.fx.is_empty());
        b.hit(0, 120);
        b.step();
        assert_eq!((b.shown(204), b.shown(201), b.ended(0)), (false, false, true));
        assert_eq!(b.waits[0], [-20, -20, -40, -40]);
    }
    /// A Force stage 2 barrier (POS record 100, PCSX2 RAM): locked it takes nothing; let free, 100 frames break it, its
    /// script then run out; built again it stands, its script still out. A stage 4 paper door broken at once whole.
    #[test]
    fn barrier_locks_breaks_and_stands_again() {
        let keys = vec![vec![[0, 100], [1, 21]], vec![[0, 0], [1, 21], [1, 110], [3, 7], [4, 0]]];
        let mut b = Breaks::new(vec![Record { id: 100, object: Some(100), locked: true, keys, ..Record::default() }], &[]);
        assert_eq!((b.object(100), b.object(101)), (Some(0), None));
        b.hit(0, 150);
        b.step();
        assert!(!b.ended(0) && !b.spent(0) && b.fx.is_empty());
        b.lock(0, false);
        b.step();
        assert!(!b.ended(0), "the locked hit is not kept");
        b.hit(0, 150);
        b.step();
        assert!(b.ended(0) && b.spent(0) && !b.shown(7));
        b.rebuild(0);
        assert!(!b.ended(0) && b.spent(0) && b.shown(7));
        b.hit(0, 150);
        b.step();
        assert!(!b.ended(0));
        let keys = vec![vec![[0, 20], [1, 21]], vec![[0, 0], [3, 7], [4, 0]]];
        let mut b = Breaks::new(vec![Record { id: 1, object: Some(11), locked: true, keys, ..Record::default() }], &[]);
        b.burst(0);
        b.step();
        assert!(b.ended(0) && b.spent(0) && !b.shown(7));
        assert_eq!(b.waits[0], [20 - 0xFFFF, -0xFFFF]);
    }
}
