//! Tekken 2's fighters in Tekken 3's rules (ok_tekken2_converter's transplant): every motion input of theirs starts its
//! move, their throws take hold, and a chain's next parts follow on their inputs. Needs the converted Tekken 3 with
//! Tekken 2 installed in `OPENKUMITE_ASSETS`; skips without.
//!
//! The bodies are stand-ins (no skeleton is posed here and no root motion read), as in tekken_tag.rs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // tests: a failure stops them

use glam::Vec3;
use std::path::PathBuf;
use std::sync::Arc;
use tekken_sim::data::{Cancel, CancelKind, Moveset, Step};
use tekken_sim::dialect::COND_TIMER;
use tekken_sim::input::Pad;
use tekken_sim::{Animations, BodyVolumes, Fight, Fighter, GameData, RoundState, Sphere, ROUND_FRAMES};

struct NoRoot;
impl Animations for NoRoot {
    fn root(&self, _: &str, _: u32, _: bool, _: bool) -> Option<Vec3> {
        None
    }
}

fn body(f: &Fighter, opponent: &Fighter) -> BodyVolumes {
    let r = f.root();
    BodyVolumes {
        hurt: (0..14).map(|k| Sphere { centre: r + Vec3::Y * (150.0 + 110.0 * k as f32), radius: 250.0, zone: k }).collect(),
        push: vec![Sphere { centre: r + Vec3::Y * 900.0, radius: 300.0, zone: 0 }],
        bones: vec![opponent.root() + Vec3::Y * 1100.0; 18],
        ..Default::default()
    }
}

fn pad(dir: u32, buttons: u32) -> Pad {
    let (x, y) = ((dir + 2) % 3, (dir.max(1) - 1) / 3);
    Pad { left: x == 0, right: x == 2, down: y == 0, up: y == 2, buttons: buttons as u8, ..Default::default() }
}

/// A step's pad (any of its buttons: the first).
fn step_pad(s: &Step) -> Pad {
    let all = s.buttons.iter().fold(0u32, |m, b| m | 1 << (b - 1));
    pad(if s.dir == 0 { 5 } else { s.dir }, if s.any_of { all.isolate_lowest_one() } else { all })
}

struct Ring {
    gd: Arc<GameData>,
    fight: Fight,
}

impl Ring {
    fn new(gd: &Arc<GameData>, set: &Arc<Moveset>, apart: f32) -> Self {
        let mut fight = Fight::new(gd.clone(), set.clone(), set.clone());
        (fight.state, fight.clock) = (RoundState::Fighting, ROUND_FRAMES);
        for (k, f) in fight.fighters.iter_mut().enumerate() {
            assert!(f.play_alias(f.moveset.fixed.neutral));
            let yaw = [1.0, -1.0][k] * std::f32::consts::FRAC_PI_2;
            (f.position, f.yaw, f.root_yaw, f.offset) = (Vec3::new([-0.5, 0.5][k] * apart, 0.0, 0.0), yaw, yaw, Vec3::ZERO);
            f.guard_input = false;
        }
        let mut ring = Self { gd: gd.clone(), fight };
        ring.wait(3);
        ring
    }
    fn step(&mut self, p: Pad) {
        let [a, b] = &self.fight.fighters;
        let bodies = [body(a, b), body(b, a)];
        self.fight.step([p, Pad::default()], &bodies, [&NoRoot, &NoRoot]);
    }
    fn wait(&mut self, n: usize) {
        (0..n).for_each(|_| self.step(Pad::default()));
    }
    /// The entry's input: its directions held a few frames (one, in a short window), the last step's buttons `late`
    /// frames after its direction; the aliases P1 played from its last step on, over `after` frames.
    fn input(&mut self, e: &Cancel, late: usize, after: usize) -> Vec<usize> {
        let (pads, hold): (Vec<Pad>, usize) = match e.kind {
            CancelKind::Sequence => {
                let s = self.gd.shared.sequences.entries.iter().find(|s| s.cmd == e.cmd).expect("a sequence of the shared table");
                (s.steps.iter().map(step_pad).collect(), if s.window < 10 { 1 } else { 3 })
            }
            _ => {
                let dir = (1..=9).find(|n| e.cmd & 1 << (4 + n) != 0).unwrap_or(5);
                (vec![pad(dir, e.cmd & 0xF)], 1)
            }
        };
        let (last, steps) = pads.split_last().expect("a step");
        for p in steps {
            (0..if p.buttons == 0 { hold } else { 1 }).for_each(|_| self.step(*p));
        }
        (0..late).for_each(|_| self.step(Pad { buttons: 0, ..*last }));
        self.step(*last);
        let mut seen = vec![self.fight.fighters[0].alias];
        for _ in 0..after {
            self.wait(1);
            seen.push(self.fight.fighters[0].alias);
        }
        seen
    }
}

fn list(set: &Moveset, start: usize) -> impl Iterator<Item = &Cancel> {
    set.cancels.iter().skip(start).take_while(|c| c.kind != CancelKind::End)
}

/// The game's data and Tekken 2's sets by name (none without the assets).
fn sets() -> Option<(Arc<GameData>, Vec<(String, Arc<Moveset>)>)> {
    let Some(root) = std::env::var_os("OPENKUMITE_ASSETS").map(PathBuf::from) else {
        eprintln!("skipped: OPENKUMITE_ASSETS is not set");
        return None;
    };
    let dir = root.join("gamedata");
    let gd = Arc::new(GameData::load(&dir).unwrap());
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("movesets")).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let of = |f: PathBuf| Some((f.file_stem()?.to_string_lossy().strip_prefix("moveset_t2_")?.to_string(), Arc::new(tekken_sim::data::load::<Moveset>(&f).unwrap())));
    let sets: Vec<_> = files.into_iter().filter_map(of).collect();
    if sets.is_empty() {
        eprintln!("skipped: no Tekken 2 in OPENKUMITE_ASSETS");
        return None;
    }
    Some((gd, sets))
}

/// Nina's and Anna's reversals: the stance's counter throw by the limb of a high or mid attack.
#[test]
fn reversals_catch_by_the_limb() {
    let Some((gd, sets)) = sets() else { return };
    let (mut caught, mut wrong) = (0, Vec::new());
    for (name, set) in sets.iter().filter(|(n, _)| n == "nina" || n == "anna") {
        let aliases = set.aliases.as_ref().unwrap();
        let moves = |a: usize| aliases[a].index.filter(|_| aliases[a].bank == tekken_sim::data::Bank::Own).map(|m| &set.moves[m]);
        let stance = (0x1000..aliases.len()).find(|&a| moves(a).is_some_and(|m| list(set, m.cancel_start).any(|e| e.cond == 0x49))).expect("a reversal stance");
        for e in list(set, moves(stance).unwrap().cancel_start).filter(|e| e.cond == 0x49) {
            let strikes = |a: &usize| {
                moves(*a).is_some_and(|m| {
                    let limb = m.attack.as_ref().and_then(|a| a.header_bytes.first()) == Some(&e.param);
                    limb && matches!(m.attack_mask.mask, 0x412 | 0x217) && m.flags24.raw & 0x800 == 0 && (10..20).contains(&m.active[0])
                })
            };
            // (the stand-in bodies: any of the limb's attacks that reaches)
            let hit = (0x1000..aliases.len()).filter(strikes).any(|a| {
                let mut ring = Ring::new(&gd, set, 1000.0);
                assert!(ring.fight.fighters[1].play_alias(a));
                ring.wait(moves(a).unwrap().active[0] as usize - 6);
                assert!(ring.fight.fighters[0].play_alias(stance));
                (0..12).any(|_| {
                    ring.wait(1);
                    ring.fight.fighters[0].alias == e.dest && ring.fight.link.is_some()
                })
            });
            caught += usize::from(hit);
            if !hit {
                wrong.push(format!("{name}: limb {} is not caught", e.param));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(caught, 8);
}

/// The shared kick (a move's timer, conditions 0x2D / 0x2E): done again within 90 frames it is another one, later
/// itself again.
#[test]
fn a_kick_repeated_soon_is_another() {
    let Some((gd, sets)) = sets() else { return };
    let mut checked = 0;
    for (name, set) in &sets {
        let stance = set.aliases.as_ref().unwrap()[set.fixed.neutral].index.unwrap();
        let entries: Vec<_> = list(set, set.moves[stance].cancel_start).collect();
        let Some(again) = entries.iter().find(|e| e.cond == COND_TIMER + 1) else { continue };
        let first = entries.iter().find(|e| e.cond == COND_TIMER && e.cmd == again.cmd).expect("the kick itself");
        // (some have a kick without the timer: Ganryu's)
        let kick = &set.moves[set.aliases.as_ref().unwrap()[first.dest].index.unwrap()];
        if kick.timers[0] == 0 {
            eprintln!("{name}: no timer");
            continue;
        }
        for (gap, want) in [(0, again.dest), (100, first.dest)] {
            // (far apart: neither lands)
            let mut ring = Ring::new(&gd, set, 6000.0);
            assert!(ring.input(first, 0, 2).contains(&first.dest), "{name}: the kick");
            assert_eq!(ring.fight.fighters[0].timers[0] / 10, 8, "{name}: its timer");
            while ring.fight.fighters[0].alias != set.fixed.neutral {
                ring.wait(1);
            }
            ring.wait(gap);
            let left = ring.fight.fighters[0].timers[0];
            assert_eq!(left == 0, gap != 0, "{name}: {left} left");
            let seen = ring.input(again, 0, 2);
            assert!(seen.contains(&want), "{name}: after {gap} more frames {seen:?}, not {want}");
        }
        checked += 1;
    }
    eprintln!("{checked} fighters");
    assert!(checked > 15);
}

#[test]
fn motion_inputs_and_chain_throws() {
    let Some((gd, sets)) = sets() else { return };
    let (mut inputs, mut throws, mut chains, mut wrong) = (0, 0, 0, Vec::new());
    for (name, set) in &sets {
        let aliases = set.aliases.as_ref().unwrap();
        let of = |alias: usize| &set.moves[aliases[alias].index.unwrap()];
        for e in list(set, of(set.fixed.neutral).cancel_start).filter(|e| e.kind == CancelKind::Sequence && e.cmd >= 0xFF00) {
            inputs += 1;
            // (close, so that a throw's attempt takes hold; its buttons with its last direction, or just after: a
            // dash has Kazuya's f, f+1+2, a tap's return to neutral has not)
            let play = |late: usize, after: usize| {
                let mut ring = Ring::new(&gd, set, 1000.0);
                let seen = ring.input(e, late, after);
                (ring, seen)
            };
            let Some(late) = [0, 2].into_iter().find(|&late| play(late, 40).1.contains(&e.dest)) else {
                wrong.push(format!("{name}: {:x} -> {} not played: {:?}", e.cmd, e.dest, play(0, 8).1));
                continue;
            };
            let attempt = of(e.dest);
            if !list(set, attempt.cancel_start).any(|l| (2..=5).contains(&l.cond)) {
                continue;
            }
            throws += 1;
            let (ring, seen) = play(late, 40);
            if ring.fight.link.is_none() {
                wrong.push(format!("{name}: {:x} -> {} takes no hold: {:?}", e.cmd, e.dest, &seen[..8]));
                continue;
            }
            // every next part of it
            let first = ring.fight.fighters[0].alias;
            for part in list(set, of(first).cancel_start).filter(|p| p.transition & 0x3F == 0x21) {
                chains += 1;
                let mut ring = play(late, 30).0;
                while ring.fight.fighters[0].alias == first && ring.fight.fighters[0].frame < part.win_start {
                    ring.wait(1);
                }
                let seen = ring.input(part, 0, 230);
                if !seen.contains(&part.dest) {
                    wrong.push(format!("{name}: {first}'s part {:x} -> {} not played: {:?}", part.cmd, part.dest, &seen[..10]));
                }
            }
        }
    }
    eprintln!("{inputs} motion inputs, {throws} throws, {chains} next parts");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(inputs > 20 && throws > 10 && chains > 5);
}

/// An attack done with the back turned turns the fighter round to the opponent (Tekken 2's transitions 0x0F..=0x11),
/// and the parts of a move that share its motion go on where the last one was instead of starting it again (0x06).
#[test]
fn back_turned_attacks_turn_round_and_parts_go_on() {
    let Some((gd, sets)) = sets() else { return };
    let (mut turned, mut parts, mut on, mut wrong) = (0, 0, 0, Vec::new());
    for (name, set) in &sets {
        let aliases = set.aliases.as_ref().unwrap();
        let own = |a: usize| aliases.get(a).filter(|x| x.bank == tekken_sim::data::Bank::Own).and_then(|x| x.index).map(|m| &set.moves[m]);
        let stance = own(set.fixed.neutral).unwrap();
        let back = list(set, stance.cancel_start).filter(|e| e.cond == 0x24 && e.transition & 0x80 != 0 && e.dest >= 0x1000 && e.kind == CancelKind::Command);
        for (e, to) in back.filter_map(|e| Some((e, own(e.dest)?))).filter(|(e, m)| m.active[0] > 1 || e.transition == 0x90) {
            let mut ring = Ring::new(&gd, set, 1500.0);
            let f = &mut ring.fight.fighters[0];
            (f.yaw, f.root_yaw) = (f.yaw + std::f32::consts::PI, f.root_yaw + std::f32::consts::PI);
            let (start, place) = (f.yaw, f.position);
            if !ring.input(e, 0, 3).contains(&e.dest) {
                continue; // (another entry of the same input comes first)
            }
            turned += usize::from(to.active[0] > 1);
            let by = (ring.fight.fighters[0].yaw - start).cos();
            if to.active[0] > 1 && by > 0.0 {
                wrong.push(format!("{name}: {:x} with the back turned -> {:x} stays turned away", e.cmd, e.dest));
            }
            // (nor is it thrown back: Tekken 3's 0x10 also jumps to the opponent, within a window these do not have)
            ring.wait(3);
            let shift = ring.fight.fighters[0].position.distance(place);
            if shift > 200.0 {
                wrong.push(format!("{name}: {:x} with the back turned -> {:x} goes {shift:.0} at once", e.cmd, e.dest));
            }
        }
        // (a kick done again starts again, as an attack does: 0x0C, 0x0E; the victims' reactions, 0x1C00 on, have
        // Tekken 3's entries into themselves, guarding again and landing)
        for m in set.moves.iter().filter(|m| m.anim.starts_with("t2")) {
            for e in list(set, m.cancel_start).filter(|e| e.dest < 0x1C00 && own(e.dest).is_some_and(|to| to.anim == m.anim) && !matches!(e.transition, 0xC | 0xE)) {
                parts += 1;
                on += usize::from(matches!(e.transition & 0x3F, 0x02 | 0x08 | 0x11 | 0x14 | 0x15));
            }
        }
    }
    eprintln!("{turned} back-turned attacks, {on} of {parts} parts go on");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(turned > 50 && parts > 500 && on * 5 > parts * 4);
}
