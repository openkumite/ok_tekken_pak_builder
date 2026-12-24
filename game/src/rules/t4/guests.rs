//! Tekken Tag Tournament's fighters in Tekken 4's TAG BRAWL: each steps its own game against the one its stand-in faces
//! in the melee ([`tekken_sim::t4::melee::Melee::guest`]), its blows and those on it cross by the crossover's contacts as
//! in a fight of two ([`super::extra`]). A Tekken 4 fighter's grab takes the stand-in as one of its own; a guest's throw
//! plays in its game, both stand-ins following it.
use super::brawl::{half, Brawl};
use super::extra::{land, Extra, Pair, Side};
use super::*;
use crate::rules as tekken;
use crate::rules::rig::rig;
use tekken_sim::crossover::{contacts, View};
use tekken_sim::t4::{melee::Melee, Fighter};

/// A throw between the games: thrower and thrown (actors), and its frames ([`Pair::thrower`] unused).
#[derive(Clone)]
pub(super) struct Throw {
    who: [usize; 2],
    pair: Pair,
}

/// A step's guests between the melee's two sides ([`T4Fight::guests_act`], [`T4Fight::guests_react`]): the four as
/// seen before it, each guest's root before its own step (none: thrown, or throwing).
pub(super) struct Acted {
    seen: Vec<View>,
    before: [Option<Vec3>; 4],
    control: bool,
}

/// The list actor `a` of `m` plays.
fn playing<'a>(m: &Melee, a: usize, own: &[&'a MoveList], lent: &dyn Fn(usize, usize) -> &'a MoveList) -> &'a MoveList {
    if m.actors[a].borrowed {
        lent(a, m.facing(a))
    } else {
        own[a]
    }
}

/// A fighter of `l` in `p`'s place as `partner` was left: its place, heading and health, down or up.
fn put(p: &mut Fighter, l: &MoveList, partner: &View) {
    let at = partner.position * tekken::UNITS;
    let yaw = (partner.forward.x.atan2(partner.forward.z) * 65536.0 / std::f32::consts::TAU) as i32 as u16;
    p.crossover_renew(l, [at.x, at.z], yaw, true);
    p.health = health(partner);
    if partner.down {
        p.crossover_down(l);
    }
}

/// `v`'s health in T4's points (0 only at 0).
fn health(v: &View) -> i32 {
    (v.health * tekken_sim::t4::HEALTH + 9999) / 10000
}

impl Brawl {
    fn seat<'a>(&'a mut self, main: &'a mut T4Fight, a: usize) -> (&'a mut T4Fight, usize) {
        let (h, k) = half(a);
        (if h == 0 { main } else { &mut self.mates }, k)
    }

    fn guest<'a>(&'a mut self, main: &'a mut T4Fight, a: usize) -> Option<&'a mut Extra> {
        let (f, k) = self.seat(main, a);
        f.extra[k].as_deref_mut()
    }
}

impl T4Fight {
    /// Is TAG BRAWL's actor `a` a TTT fighter?
    pub(super) fn guest_at(&self, b: &Brawl, a: usize) -> bool {
        let (h, k) = half(a);
        if h == 0 { self } else { &b.mates }.is_extra(k)
    }

    /// The four as the contacts see them (m).
    fn guests_seen<'a>(&mut self, b: &mut Brawl, m: &Melee, own: &[&'a MoveList], lent: &dyn Fn(usize, usize) -> &'a MoveList) -> Vec<View> {
        (0..m.actors.len())
            .map(|a| match b.guest(self, a) {
                Some(x) => x.view(),
                None => m.actors[a].crossover_view(playing(m, a, own, lent), self.under(&m.actors[a]) / tekken::UNITS),
            })
            .collect()
    }

    /// The floor's height (mm) under `p`.
    pub(super) fn under(&self, p: &Fighter) -> f32 {
        self.floor.as_ref().map_or(0.0, |fl| p.floor_at(fl, Vec3::from(p.hips)))
    }

    /// The guests on their stand-ins' places for a round, all on their feet.
    pub(super) fn seat_guests(&mut self, b: &mut Brawl) {
        b.throws.clear();
        for a in 0..4 {
            if let Some(x) = b.guest(self, a) {
                let f = &mut x.game.fight.fighters[0];
                f.health = f.max_health;
            }
        }
        self.seat_extras();
        b.mates.seat_extras();
    }

    /// The guests' own frame before the melee's (none: no guest): each against the one it faces, their throws both
    /// roles; the melee's stand-ins then follow them.
    pub(super) fn guests_act<'a>(&mut self, b: &mut Brawl, m: &mut Melee, own: &[&'a MoveList], lent: &dyn Fn(usize, usize) -> &'a MoveList, pads: &[Pad]) -> Option<Acted> {
        m.guest = Vec::new();
        if !(0..4).any(|a| self.guest_at(b, a)) {
            return None;
        }
        let control = self.phase == Phase::Fight;
        let (eye, at) = m.camera();
        let axis = (Vec3::from(at) - Vec3::from(eye)).with_y(0.0).cross(Vec3::Y).normalize_or(Vec3::X);
        let seen = self.guests_seen(b, m, own, lent);
        let mut out = vec![None; 4];
        for a in 0..4 {
            if let Some(x) = b.guest(self, a) {
                x.hits.clear();
            }
        }
        let mut throws = std::mem::take(&mut b.throws);
        throws.retain_mut(|t| {
            let [a, v] = t.who;
            if !self.guest_at(b, a) {
                return true;
            }
            t.pair.frames += 1;
            let previous = [a, v].map(|k| m.actors[k].hips);
            let Some(x) = b.guest(self, a) else { return false };
            let (connected, recovered, partner, pose) = x.throw_frame([pads[a], pads[v]], previous, &m.actors[v]);
            out[a] = Some(x.view());
            if let Some(x) = b.guest(self, v) {
                x.follow(&partner);
            }
            let over = t.pair.over(connected, recovered);
            self.guest_thrown(b, v, (!over).then(|| t.pair.target.map(&t.pair.source, &pose)));
            if over {
                m.links.retain(|&l| l != (a, v));
                match b.guest(self, v) {
                    Some(x) => {
                        x.game.fight.crossover_release(partner.position, partner.forward, partner.health, partner.down);
                        out[v] = Some(partner);
                    }
                    // (this step on its own again)
                    None => put(&mut m.actors[v], own[v], &partner),
                }
            } else {
                out[v] = Some(partner);
            }
            !over
        });
        b.throws = throws;
        let mut before = [None; 4];
        for a in 0..4 {
            let foe = m.facing(a);
            if b.throws.iter().any(|t| t.who.contains(&a)) || out[a].is_some() {
                continue;
            }
            let Some(x) = b.guest(self, a) else { continue };
            before[a] = Some(x.game.fight.fighters[0].root());
            // (the CPU of one down plays no more)
            x.act(pads[a], &seen[foe], axis, control);
            out[a] = Some(x.view());
        }
        m.guest = out;
        Some(Acted { seen, before, control })
    }

    /// After the melee's frame: the guests where it pushed their stand-ins, the blows between the games, the grabs.
    pub(super) fn guests_react<'a>(&mut self, b: &mut Brawl, m: &mut Melee, own: &[&'a MoveList], lent: &dyn Fn(usize, usize) -> &'a MoveList, was: Acted) {
        // (a T4 fighter's grab took a stand-in: the guest is thrown as it is)
        for (a, v) in m.links.clone() {
            if self.guest_at(b, v) && !self.guest_at(b, a) && !b.throws.iter().any(|t| t.who == [a, v]) {
                let (f, k) = b.seat(self, v);
                let Some(x) = f.extra[k].as_ref() else { continue };
                let pair = Pair { thrower: 0, frames: 0, connected: true, source: rig(&f.characters[k], Some(1.0)), target: rig(&x.game.bodies[0].character, None) };
                b.throws.push(Throw { who: [a, v], pair });
            }
        }
        let held = |b: &Brawl, a: usize| b.throws.iter().any(|t| t.who.contains(&a));
        for a in 0..4 {
            let (Some(Some(view)), false) = (m.guest.get(a), held(b, a)) else { continue };
            let d = (Vec3::from(m.actors[a].hips) - view.position * tekken::UNITS).with_y(0.0);
            if let Some(x) = b.guest(self, a) {
                x.game.fight.fighters[0].shift_on_stage(d);
            }
        }
        // the blows between the games
        let mut now = self.guests_seen(b, m, own, lent);
        for (v, old) in now.iter_mut().zip(&was.seen) {
            v.sweep_from(&old.hurt);
        }
        let mut struck = [None; 4];
        let mut landed = false;
        for (i, j) in (0..4).flat_map(|i| (i + 1..4).map(move |j| (i, j))) {
            let guest = [i, j].map(|a| self.guest_at(b, a));
            let out = |a: usize| held(b, a) || m.links.iter().any(|&(x, y)| x == a || y == a) || m.actors[a].health <= 0;
            if guest == [false; 2] || m.team[i] == m.team[j] || out(i) || out(j) {
                continue;
            }
            for h in contacts([&now[i], &now[j]]) {
                let (a, v) = if h.attacker == 0 { (i, j) } else { (j, i) };
                let floors = [a, v].map(|k| self.under(&m.actors[k]));
                let lists = [a, v].map(|k| playing(m, k, own, lent));
                // (the two fighters and their games out of their places, then back)
                let mut xs = [a, v].map(|k| {
                    let (f, side) = b.seat(self, k);
                    f.extra[side].take()
                });
                let mut ps = [a, v].map(|k| std::mem::take(&mut m.actors[k]));
                let [x0, x1] = &mut xs;
                let [p0, p1] = &mut ps;
                let mut by = Side { x: x0.as_deref_mut(), p: p0, list: lists[0], floor: floors[0] };
                let mut on = Side { x: x1.as_deref_mut(), p: p1, list: lists[1], floor: floors[1] };
                let damage = land(&h, &mut by, &mut on, [&now[a], &now[v]]);
                for ((k, x), p) in [a, v].into_iter().zip(xs).zip(ps) {
                    let (f, side) = b.seat(self, k);
                    (f.extra[side], m.actors[k]) = (x, p);
                }
                if self.guest_at(b, v) {
                    struck[v] = Some(h.attack.native_damage);
                }
                m.hits.push((a, v, damage, h.blocked));
                if !h.blocked {
                    m.taken[v] += damage as i32;
                }
                landed = true;
            }
        }
        for a in 0..4 {
            let Some(root) = was.before[a].filter(|_| !held(b, a)) else { continue };
            let full = self.max_health;
            let Some(x) = b.guest(self, a) else { continue };
            x.keep_in(root, struck[a]);
            m.actors[a].health = x.share(full);
        }
        // (a T4 fighter in a guest's throw: its partner's health)
        for t in &b.throws {
            if let Some(Some(partner)) = m.guest.get(t.who[1]) {
                m.actors[t.who[1]].health = health(partner);
            }
        }
        if !landed && was.control {
            self.guests_grab(b, m, own, &now);
        }
    }

    /// A guest's grab that reaches the one it faces starts its throw.
    fn guests_grab(&mut self, b: &mut Brawl, m: &mut Melee, own: &[&MoveList], now: &[View]) {
        for a in 0..4 {
            let v = m.facing(a);
            let out = |k: usize| m.links.iter().any(|&(x, y)| x == k || y == k) || b.throws.iter().any(|t| t.who.contains(&k)) || m.actors[k].health <= 0;
            if out(a) || out(v) || m.team[a] == m.team[v] {
                continue;
            }
            let Some(x) = b.guest(self, a).filter(|x| x.grab().is_some_and(|g| g.touches(&now[v]))) else { continue };
            x.game.fight.crossover_begin_throw(&now[v]);
            let source = rig(&x.game.bodies[1].character, None);
            let (f, k) = b.seat(self, v);
            let target = match &f.extra[k] {
                Some(x) => rig(&x.game.bodies[0].character, None),
                None => rig(&f.characters[k], Some(1.0)),
            };
            // (one still in a move of another's list: its own again, as the stand-ins play)
            if m.actors[v].borrowed {
                put(&mut m.actors[v], own[v], &now[v]);
            }
            m.links.push((a, v));
            m.target[v] = a;
            b.throws.push(Throw { who: [a, v], pair: Pair { thrower: 0, frames: 0, connected: false, source, target } });
        }
    }

    /// Actor `v` drawn thrown in `pose` (its bones, world, m), or no more.
    fn guest_thrown(&mut self, b: &mut Brawl, v: usize, pose: Option<Vec<Mat4>>) {
        let (f, k) = b.seat(self, v);
        f.paired.shown[k] = pose.map(|mut p| {
            if !f.is_extra(k) {
                tekken::t4::rig::apply_helpers(&mut p, &f.bones[k], &f.parents[k]);
            }
            p
        });
    }

    /// The guests a T4 fighter throws follow their stand-ins, posed as they are, till these stand or lie free; all look
    /// at the one they face. (The two fights show the melee's frame.)
    pub(super) fn guests_shown<'a>(&mut self, b: &mut Brawl, own: &[&'a MoveList], lent: &dyn Fn(usize, usize) -> &'a MoveList) {
        let mut m = std::mem::take(&mut b.melee);
        let mut throws = std::mem::take(&mut b.throws);
        throws.retain(|t| {
            let [a, v] = t.who;
            if self.guest_at(b, a) {
                return true;
            }
            let list = playing(&m, v, own, lent);
            let partner = m.actors[v].crossover_view(list, self.under(&m.actors[v]) / tekken::UNITS);
            let over = !m.links.contains(&(a, v)) && m.actors[v].crossover_recovered(list);
            let (f, k) = b.seat(self, v);
            let (pose, place) = f.rigid_pose(k);
            let pose: Vec<Mat4> = pose.into_iter().map(|p| place * p).collect();
            if let Some(x) = f.extra[k].as_mut() {
                x.follow(&partner);
                if over {
                    x.game.fight.crossover_release(partner.position, partner.forward, partner.health, partner.down);
                    put(&mut m.actors[v], own[v], &partner);
                }
            }
            self.guest_thrown(b, v, (!over).then(|| t.pair.target.map(&t.pair.source, &pose)));
            !over
        });
        b.throws = throws;
        let active = matches!(self.phase, Phase::Start(_) | Phase::Fight | Phase::Over(..));
        for a in (0..4).filter(|&a| self.guest_at(b, a)).collect::<Vec<_>>() {
            let foe = &m.actors[m.facing(a)];
            let head = (Vec3::from(foe.bone(4)) + Vec3::Y * self.under(foe)) / tekken::UNITS;
            let up = foe.health > 0;
            let (f, k) = b.seat(self, a);
            f.gaze_at(k, (active && up).then_some(head));
        }
        b.melee = m;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)] // tests: a failure stops them
mod tests {
    use super::*;

    /// `OK_T4_PACK` and `OK_TTT_ASSETS`: Jin (T4) and Anna (TTT) against Lei (TTT) and King (T4), the CPU in all four
    /// slots, over whole rounds: the same twice over, blows and throws between the games both ways and none within a
    /// team, each guest drawn where its stand-in is, a round won and the next begun with all on their feet; then each for
    /// themselves.
    #[test]
    fn mixed_brawls() {
        let (Some(t4), Some(ttt)) = (std::env::var_os("OK_T4_PACK"), std::env::var_os("OK_TTT_ASSETS")) else { return eprintln!("skipped: OK_T4_PACK or OK_TTT_ASSETS unset") };
        let root = Path::new(&t4).join("assets");
        let assets = ok_pak_assets::Assets::new(Path::new(&ttt)).unwrap();
        let ai = tekken::ai_data(&assets).ok();
        let guest = |f: &mut T4Fight, k: usize, record: usize, name: &str| f.set_extra(k, tekken::Game::load(&assets, [record, record]).unwrap(), name.into(), ai.clone());
        let run = |teams: &[usize]| {
            let mut f = T4Fight::load(&root, [9, 0], [1, 1], None, Arc::default()).unwrap();
            guest(&mut f, 1, 378, "LEI");
            let mut mates = T4Fight::load(&root, [1, 3], [1, 1], None, Arc::default()).unwrap();
            guest(&mut mates, 0, 573, "ANNA");
            f.brawl(mates, teams.to_vec(), [Some(Level { mode: 2, difficulty: 2, stage: 0 }); 4]);
            f.step_brawl([Pad { start: true, ..Pad::default() }; 4]);
            let (mut trace, mut hits, mut throws, mut rounds) = (Vec::new(), Vec::new(), Vec::new(), 0);
            for i in 0..60 * 150 {
                f.step_brawl([Pad::default(); 4]);
                let b = f.brawl.as_ref().unwrap();
                hits.extend(b.melee.hits.iter().map(|h| (h.0, h.1)));
                for t in &b.throws {
                    if t.pair.connected && !throws.contains(&t.who) {
                        throws.push(t.who);
                    }
                }
                if f.phase == Phase::Start(0) {
                    rounds += 1;
                    assert!(b.melee.actors.iter().all(|a| a.health > 0), "all on their feet");
                }
                for a in 0..4 {
                    let (g, k) = f.replay_actor(b, a);
                    let (pose, place) = g.pose(k);
                    assert!(pose.iter().all(|m| m.is_finite()) && place.is_finite(), "frame {i} actor {a}");
                    if let (Some(x), Phase::Fight) = (&g.extra[k], f.phase) {
                        let (hips, at) = (b.melee.actors[a].hips, x.game.fight.fighters[0].root());
                        let off = (Vec3::from(hips) - at).with_y(0.0).length();
                        assert!(off < 400.0, "frame {i}: actor {a} {off} mm off its stand-in");
                    }
                }
                trace.push(format!("{:?}", b.melee.actors.iter().map(|a| (a.hips, a.health, a.mv)).collect::<Vec<_>>()));
                if f.match_won() {
                    break;
                }
            }
            (trace, hits, throws, rounds, f.round)
        };
        let (_, hits, _, _, round) = run(&[0, 1, 2, 3]);
        assert!(hits.iter().any(|&(s, v)| s / 2 == v / 2) && round > 1, "each for themselves: {} hits, round {round}", hits.len());
        let (a, hits, throws, rounds, round) = run(&[0, 0, 1, 1]);
        let (b, ..) = run(&[0, 0, 1, 1]);
        assert!(a == b, "the runs part at frame {:?}", a.iter().zip(&b).position(|(x, y)| x != y));
        let count = |by: [usize; 2], on: [usize; 2]| hits.iter().filter(|h| by.contains(&h.0) && on.contains(&h.1)).count();
        eprintln!(
            "{} frames, {rounds} starts, round {round}; T4 on TTT {}, TTT on T4 {}, TTT on TTT {}, T4 on T4 {}; throws {throws:?}",
            a.len(),
            count([0, 3], [1, 2]),
            count([1, 2], [0, 3]),
            count([1, 2], [1, 2]),
            count([0, 3], [0, 3])
        );
        assert!(hits.iter().all(|&(s, v)| s / 2 != v / 2), "a hit within a team");
        assert!(count([0, 3], [1, 2]) > 3 && count([1, 2], [0, 3]) > 3, "blows both ways between the games");
        assert!(round > 1, "a round won");
    }
}
