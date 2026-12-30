//! How Tekken 4's spectators give way to the fight (the PAL program's 0x254AE0): forces push a person off the
//! fighters (0x255AF0), the nearest other person (0x255E08) and the walls (0x256060); by the fighters' it stands,
//! steps back or runs away (0x2559A0 .. 0x255A98), its face to the fight, on its move list's own motions. Metres.
//! shortcut: the walls push by their nearest point (the PS2 weighs each by the angle it fills), and nobody slides off
//! unseen (0x256628); upgrade: transcribe those.
//! Ours: nobody is ever nearer than [`TOUCH`] to a fighter, which the PS2 lets happen in a corner.

use glam::{Vec2, Vec3};
use serde_json::Value;

/// How near a fighter's hips the PS2's motions may leave a person, and where it is moved off at once.
const ROOM: f32 = 0.9;
const TOUCH: f32 = 0.6;
/// How near a fighter's head, hands and feet are.
const LIMB: f32 = 0.5;
/// The most it is moved off in a frame between the two (0x256628's 100 mm).
const SHOVE: f32 = 0.1;
/// How near a wall it goes.
const WALL: f32 = 0.35;
/// The most it turns in a frame (radians): walking (2048 of 65536), standing (512).
const TURN: [f32; 2] = [std::f32::consts::TAU / 32.0, std::f32::consts::TAU / 128.0];

/// What it does (rec +0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Stand,
    Back,
    Away,
}

/// What a person sees of the arena this frame.
pub struct Around<'a> {
    /// The fighters' hips.
    pub fighters: &'a [Vec3],
    /// Their heads, hands and feet.
    pub limbs: &'a [Vec3],
    /// A fighter is in a throw or its attack's counter window (+0x14C, +0x261): room for it.
    pub wide: bool,
    /// The arena's own room more ([`room`]).
    pub room: f32,
    /// Everybody's place, `me` its own.
    pub people: &'a [Vec3],
    pub me: usize,
    /// The walls (ends x, z to x, z and the outward normal).
    pub walls: &'a [[f32; 6]],
}

/// A person who gives way: its motions and where it is with them.
#[derive(Clone, Debug, Default)]
pub struct Dodge {
    back: Vec<usize>,
    away: Vec<usize>,
    /// The motion of `away` that goes on while it runs.
    hold: Option<usize>,
    pub way: Way,
    /// The motion playing: of `away` or `back`, and which.
    pub playing: Option<(bool, usize)>,
    /// How long it has given way (+0x118: m; the room it asks shrinks by it).
    tired: f32,
    /// The way it wants to go.
    want: Vec2,
}

/// How much more room than 2 m Tekken 4's arena `stage` gives the fight at first (0x254E08).
pub fn room(stage: u16) -> f32 {
    match stage {
        0 | 5 => 2.5,
        2 | 4 => 0.9,
        _ => 0.0,
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The weight at `d` of a line through three (distance, weight), level outside them; none from the last on.
fn weight(d: f32, [near, mid, far]: [(f32, f32); 3]) -> f32 {
    let line = |a: (f32, f32), b: (f32, f32)| a.1 + (b.1 - a.1) * (d - a.0) / (b.0 - a.0);
    match d {
        _ if d >= far.0 => 0.0,
        _ if d <= near.0 => near.1,
        _ if d < mid.0 => line(near, mid),
        _ => line(mid, far),
    }
}

/// A wall's nearest point to `p`.
fn nearest(w: &[f32; 6], p: Vec2) -> Vec2 {
    let (a, b) = (Vec2::new(w[0], w[1]), Vec2::new(w[2], w[3]));
    let ab = b - a;
    a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0)
}

/// Whether a wall stands between `p` and `q`.
fn parted(walls: &[[f32; 6]], p: Vec2, q: Vec2) -> bool {
    walls.iter().any(|w| {
        let (a, b) = (Vec2::new(w[0], w[1]), Vec2::new(w[2], w[3]));
        let side = |o: Vec2, d: Vec2, x: Vec2| d.perp_dot(x - o);
        side(a, b - a, p) * side(a, b - a, q) < 0.0 && side(p, q - p, a) * side(p, q - p, b) <= 0.0
    })
}

/// Where a step from `p` by `by` ends: along a wall in its way, never through one nor nearer to one than [`WALL`]
/// (or than it was).
pub fn walk(walls: &[[f32; 6]], p: Vec2, by: Vec2) -> Vec2 {
    let bad = |q: Vec2| {
        parted(walls, p, q)
            || walls.iter().any(|w| {
                let d = nearest(w, q).distance(q);
                d < WALL && d < nearest(w, p).distance(p) - 1e-5
            })
    };
    if by == Vec2::ZERO || !bad(p + by) {
        return p + by;
    }
    // (along the walls near it, the way that takes it farthest)
    let near = walls.iter().filter(|w| nearest(w, p).distance(p) < WALL + by.length());
    let along = near.map(|w| (Vec2::new(w[2], w[3]) - Vec2::new(w[0], w[1])).normalize_or_zero());
    along.map(|t| t * t.dot(by)).filter(|s| !bad(p + *s)).max_by(|a, b| a.length().total_cmp(&b.length())).map_or(p, |s| p + s)
}

impl Dodge {
    /// A person's `dodge` of the pack; None without.
    pub fn new(v: &Value) -> Option<Self> {
        let list = |k: &str| -> Vec<usize> { v[k].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|m| m as usize).collect() };
        let me = Self { back: list("back"), away: list("away"), hold: v["hold"].as_u64().map(|h| h as usize), ..Default::default() };
        (!me.back.is_empty() && !me.away.is_empty()).then_some(me)
    }

    /// The motions it plays.
    pub fn motions(&self) -> impl Iterator<Item = usize> + '_ {
        self.back.iter().chain(&self.away).copied()
    }

    /// Standing on its spot again.
    pub fn reset(&mut self) {
        (self.way, self.playing, self.tired) = (Way::Stand, None, 0.0);
    }

    /// A frame's look round from `at` (0x254AE0): what it does now.
    pub fn look(&mut self, at: Vec3, a: &Around) {
        let p = flat(at);
        let more = (a.room - self.tired).max(0.0);
        let line = if a.wide { [(3.5 + more, 6.0), (5.0 + more, 1.0), (8.0 + more, 0.0)] } else { [(2.0 + more, 6.0), (2.5 + more, 1.0), (8.0 + more, 0.0)] };
        let from = |q: Vec2| ((p - q).normalize_or(Vec2::Y), p.distance(q));
        let mut seen: Vec<(Vec2, f32)> = a.fighters.iter().map(|&f| flat(f)).filter(|&f| !parted(a.walls, p, f)).map(from).collect();
        seen.sort_by(|a, b| a.1.total_cmp(&b.1));
        // (one within the first distance counts alone, twice)
        let fight = match seen.first() {
            Some(&(way, d)) if d < line[0].0 => way * weight(d, line) * 2.0,
            _ => seen.iter().map(|&(way, d)| way * weight(d, line)).sum(),
        };
        let other = (a.people.iter().enumerate().filter(|(k, _)| *k != a.me)).map(|(_, &q)| from(flat(q))).min_by(|a, b| a.1.total_cmp(&b.1));
        let others = other.map_or(Vec2::ZERO, |(way, d)| way * weight(d, [(0.6, 4.2), (0.7, 2.4), (8.0, 0.0)]));
        // (a wall's push turned 45 degrees, to the side that takes it along: it backs off along the wall)
        let wall: Vec2 = (a.walls.iter().map(|w| from(nearest(w, p))).filter(|w| w.1 < 1.3)).map(|(way, d)| way * weight(d, [(0.7, 10.0), (1.3, 2.0), (8.0, 0.0)])).sum();
        let slid = [1.0, -1.0].map(|s| Vec2::new(wall.x + s * wall.y, wall.y - s * wall.x) * std::f32::consts::FRAC_1_SQRT_2);
        let slid = if slid[0].dot(fight) >= slid[1].dot(fight) { slid[0] } else { slid[1] };
        self.want = fight + others + slid;
        let push = fight.length_squared();
        self.way = match self.way {
            Way::Stand if push > 16.0 => Way::Away,
            Way::Stand if push > 4.0 || others.length_squared() > 16.0 => Way::Back,
            Way::Stand => Way::Stand,
            Way::Back if push > 16.0 => Way::Away,
            _ if push <= 9.0 => Way::Stand,
            w => w,
        };
        self.tired = (self.tired + if self.way == Way::Stand { -0.001 } else { 0.006 }).clamp(0.0, 60.0);
    }

    /// The motion after the one playing (None: standing), by what it does now: a step back goes on in the next, a run
    /// in its held one, and a run once begun ends in its own time.
    pub fn advance(&mut self) -> Option<usize> {
        self.playing = match (self.playing, self.way) {
            (Some((true, k)), Way::Away) if self.hold == Some(k) => Some((true, k)),
            (Some((true, k)), _) if k + 1 < self.away.len() => Some((true, k + 1)),
            (Some((false, k)), Way::Back) => Some((false, (k + 1).min(self.back.len() - 1))),
            (_, Way::Away) => Some((true, 0)),
            (None, Way::Back) => Some((false, 0)),
            _ => None,
        };
        self.playing.and_then(|(away, k)| if away { self.away.get(k) } else { self.back.get(k) }.copied())
    }

    /// Its heading (radians, 0 = +z) a frame on: backing off the way it wants to go, or standing with its face to
    /// `middle`.
    pub fn turn(&self, at: Vec3, heading: f32, middle: Vec3) -> f32 {
        let (to, most) = if self.playing.is_some() { (-self.want, TURN[0]) } else { (flat(middle - at), TURN[1]) };
        if to.length_squared() < 1e-6 {
            return heading;
        }
        let off = (to.x.atan2(to.y) - heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        heading + off.clamp(-most, most)
    }
}

/// Where a person at `at` is moved so that no fighter is in it: a little a frame within [`ROOM`] or [`LIMB`], at once
/// within [`TOUCH`], along a wall in the way. Behind the fight's wall it gives way too to one that leans over it.
pub fn clear(at: Vec3, fighters: &[Vec3], limbs: &[Vec3], walls: &[[f32; 6]]) -> Vec3 {
    let mut p = flat(at);
    for l in limbs.iter().map(|&l| flat(l)) {
        let d = p.distance(l);
        if d < LIMB {
            p = walk(walls, p, (p - l).normalize_or(Vec2::Y) * (LIMB - d).min(SHOVE));
        }
    }
    for f in fighters.iter().map(|&f| flat(f)) {
        let d = p.distance(f);
        let way = (p - f).normalize_or(Vec2::Y);
        if parted(walls, p, f) {
            if d < TOUCH {
                p = walk(walls, p, way * (TOUCH - d).min(SHOVE));
            }
            continue;
        }
        if d >= ROOM {
            continue;
        }
        let by = (ROOM - d).min(SHOVE).max(TOUCH - d);
        let q = walk(walls, p, way * by);
        // (a wall behind it: round the fighter, the side with more room)
        let round = [way.perp(), -way.perp()].map(|s| walk(walls, p, (s + way * 0.2).normalize() * by.max(SHOVE)));
        p = [q, round[0], round[1]].into_iter().reduce(|a, b| if b.distance(f) > a.distance(f) + 0.02 { b } else { a }).unwrap_or(q);
        if p.distance(f) < TOUCH - 0.02 {
            p = slip(p, f, walls).unwrap_or(p);
        }
    }
    Vec3::new(p.x, at.y, p.y)
}

/// A frame of slipping past the fighter at `f` out of the corner it holds the person at `p` in: round it, to the
/// nearest free place beside it.
fn slip(p: Vec2, f: Vec2, walls: &[[f32; 6]]) -> Option<Vec2> {
    let off = p - f;
    let fits = |q: Vec2, room: f32| !parted(walls, f, q) && walls.iter().all(|w| nearest(w, q).distance(q) >= room);
    let round = |by: f32, r: f32| f + Vec2::from_angle(by).rotate(off.normalize_or(Vec2::Y)) * r;
    let ways = (1..=12).flat_map(|k| [1.0, -1.0].map(|s| s * k as f32 * std::f32::consts::PI / 12.0));
    let to = ways.into_iter().find(|&by| fits(round(by, TOUCH), WALL))?;
    let turn = SHOVE / off.length().max(0.3);
    [1.0, 0.92, 0.84, 0.76].map(|r| round(to.clamp(-turn, turn), TOUCH * r)).into_iter().find(|&q| fits(q, 0.02) && !parted(walls, p, q))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn around<'a>(fighters: &'a [Vec3], people: &'a [Vec3], walls: &'a [[f32; 6]]) -> Around<'a> {
        Around { fighters, limbs: &[], wide: false, room: 0.0, people, me: 0, walls }
    }

    fn one() -> Dodge {
        Dodge::new(&json!({"back": [1, 2], "away": [3, 4, 5], "hold": 1})).unwrap()
    }

    #[test]
    fn it_stands_steps_back_and_runs_by_how_near_the_fight_is() {
        let at = [Vec3::ZERO];
        let way = |d: &[f32], more: f32, wide: bool| {
            let f: Vec<Vec3> = d.iter().map(|&z| Vec3::new(0.0, 1.0, z)).collect();
            let mut me = one();
            me.look(at[0], &Around { room: more, wide, ..around(&f, &at, &[]) });
            me.way
        };
        // (2 at 2.4 m, 4 at 2.2 m)
        assert_eq!([3.0, 2.35, 1.0].map(|d| way(&[d], 0.0, false)), [Way::Stand, Way::Back, Way::Away]);
        // the arena's own room, a throw's
        assert_eq!((way(&[4.0], 2.5, false), way(&[4.5], 0.0, true), way(&[4.5], 0.0, false)), (Way::Away, Way::Back, Way::Stand));
        // both fighters on either side at once pull it nowhere
        assert_eq!(way(&[2.35, -2.35], 0.0, false), Way::Stand);
        // a wall between them: it stays
        let mut me = one();
        me.look(at[0], &around(&[Vec3::Z], &at, &[[-5.0, 0.5, 5.0, 0.5, 0.0, -1.0]]));
        assert_eq!(me.way, Way::Stand);
    }

    #[test]
    fn its_motions_follow_on_and_end() {
        let mut me = one();
        me.way = Way::Back;
        assert_eq!([0; 3].map(|_| me.advance()), [Some(1), Some(2), Some(2)]);
        me.way = Way::Away;
        assert_eq!([0; 4].map(|_| me.advance()), [Some(3), Some(4), Some(4), Some(4)]);
        me.way = Way::Stand;
        assert_eq!([0; 3].map(|_| me.advance()), [Some(5), None, None]);
    }

    #[test]
    fn it_turns_its_face_to_what_it_leaves() {
        let mut me = one();
        let f = [Vec3::new(2.0, 0.0, 0.0)];
        me.look(Vec3::ZERO, &around(&f, &[Vec3::ZERO], &[]));
        me.advance();
        let h = (0..60).fold(0.0, |h, _| me.turn(Vec3::ZERO, h, Vec3::ZERO));
        assert!((h - std::f32::consts::FRAC_PI_2).abs() < 0.01, "{h}");
    }

    #[test]
    fn a_step_stops_at_a_wall_and_slides_along_it() {
        let wall = [[-5.0, 1.0, 5.0, 1.0, 0.0, -1.0]];
        assert_eq!(walk(&wall, Vec2::ZERO, Vec2::new(0.0, 0.5)), Vec2::new(0.0, 0.5));
        assert_eq!(walk(&wall, Vec2::new(0.0, 0.6), Vec2::new(0.0, 0.8)), Vec2::new(0.0, 0.6));
        assert_eq!(walk(&wall, Vec2::new(0.0, 0.6), Vec2::new(0.3, 0.3)), Vec2::new(0.3, 0.6));
    }

    #[test]
    fn no_fighter_is_ever_in_it() {
        // against a wall, then in its corner, a fighter walking onto it from anywhere
        let walls = [[-5.0, 1.0, 5.0, 1.0, 0.0, -1.0], [2.0, -5.0, 2.0, 5.0, -1.0, 0.0]];
        for (from, start) in [(Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, 0.6)), (Vec3::new(-2.0, 0.0, -3.0), Vec3::new(1.5, 0.0, 0.5)), (Vec3::new(1.5, 0.0, -3.0), Vec3::new(1.5, 0.0, 0.5))] {
            let mut p = start;
            for k in 0..=200 {
                let f = from.lerp(start, k as f32 / 200.0);
                p = clear(p, &[f], &[], &walls);
                assert!(p.z < 1.0 && p.x < 2.0, "through a wall: {p}");
                // (half a metre is all a fighter leaves before these walls)
                assert!(p.distance(f) > 0.42, "step {k}: {p} {f}");
            }
            // and out of the corner in the end
            p = (0..60).fold(p, |p, _| clear(p, &[start], &[], &walls));
            assert!(p.distance(start) > TOUCH - 0.02, "{p}");
        }
        // a wall between: it stays, or moves off from one right at the wall, never to its side
        let p = Vec3::new(0.0, 0.0, 1.3);
        assert_eq!(clear(p, &[Vec3::new(0.0, 0.0, 0.6)], &[], &walls), p);
        let q = (0..9).fold(p, |q, _| clear(q, &[Vec3::new(0.0, 0.0, 0.95)], &[Vec3::new(0.0, 1.5, 1.2)], &walls));
        assert!(q.z > 1.69 && q.z < 1.72, "{q}");
        // a lying fighter's feet
        let q = (0..9).fold(Vec3::ZERO, |q, _| clear(q, &[Vec3::X], &[Vec3::X * 0.1], &[]));
        assert!((q.distance(Vec3::X * 0.1) - LIMB).abs() < 0.01, "{q}");
    }
}
