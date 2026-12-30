//! Tekken Tag's arenas' background characters as their scripts move them (stages.json `people`; the converter's
//! FORMATS.md 12, the PS2's 0x3D8908 start, 0x3D8B20 / 0x3D8848 a step's motion, 0x3D8D38 / 0x3D8E30 a motion's end,
//! 0x3D9718 the frames): unseen while they wait, a motion of the step's at random, steps repeated and gone back to,
//! moved on by how far each motion takes them. They draw from the PS2's rand(): a fight's one (tekken_sim's
//! `Objects::seed`, its task runner in [`crate::rules::Game`]), elsewhere their own.

use glam::{Mat3, Mat4, Vec3};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// A step of a script.
#[derive(Clone)]
struct Step {
    motions: Vec<usize>,
    model: i8,
    repeat: i8,
    back: i8,
    wait: i16,
    start: i16,
    frames: i16,
}

/// The arena and the motions of Underground's spectators who react (Tekken 4's move list of type 4, kind 11): each one's
/// idle motions, the one of them (move 5) that no cheer breaks, the cheers (moves 17, 18) and the flinch (move 23) with
/// its reach (m).
const UNDERGROUND: u16 = 208;
const IDLE: [usize; 7] = [2002, 2004, 2006, 2008, 2010, 2012, 2013];
const RAPT: usize = 2004;
const CHEER: [usize; 2] = [2016, 2017];
const FLINCH: usize = 2022;
const REACH: f32 = 0.7;
/// How far back the flinch takes them (m), its last frame's root.
const RECOIL: f32 = 1.5;

/// What a person of arena `stage` with these motions plays besides them.
pub fn reactions(stage: u16, motions: &[u64]) -> impl Iterator<Item = u64> + use<> {
    let reacts = stage == UNDERGROUND && motions.iter().any(|&m| IDLE.contains(&(m as usize)));
    CHEER.into_iter().chain([FLINCH]).filter(move |_| reacts).map(|m| m as u64)
}

/// Whether a person of Tekken 4's arena `stage` with these motions watches the fight (0x258878, their moves' +0x28 bit
/// 29): all but Underground's of type 5 (motion set 3), whose motions turn their heads.
pub fn watches(stage: u16, motions: &[u64]) -> bool {
    !(stage == UNDERGROUND && motions.iter().any(|&m| m / 1000 == 3))
}

/// Which way a head is turned: yaw and pitch on the spine (radians, 0x258878), the side the fight was last on, and the
/// frames left of going back to its motion's own way.
#[derive(Clone, Default)]
struct Head {
    yaw: f32,
    pitch: f32,
    side: u8,
    back: u8,
}

impl Head {
    /// A frame's turn towards `to` (the spine's own axes: x up, y ahead, z aside): the motion's own way, or the fight.
    fn turn(&mut self, to: Vec3, fight: bool) {
        let small = 5f32.to_radians();
        let (mut yaw, mut pitch) = (to.z.atan2(to.y), (-to.x).atan2(to.y.hypot(to.z)));
        // (behind it: 3 and 4, and there it stays on the side it was on)
        let side = match yaw.to_degrees() {
            a if a < -160.0 => 4,
            a if a > 160.0 => 3,
            a if a > 0.0 => 1,
            _ => 2,
        };
        if side > 2 {
            if self.side + side == 7 {
                yaw = self.yaw;
            }
            pitch = 0.0;
        }
        let rate = if fight { 0.125 } else { 0.25 };
        let by = (yaw.clamp(-75f32.to_radians(), 75f32.to_radians()) - self.yaw) * rate;
        self.yaw += by;
        // (the fight's height only once it faces the fight, and only when it is well off)
        if !fight || (by.abs() <= small && (pitch - self.pitch).abs() >= small) {
            self.pitch += (pitch.clamp(-60f32.to_radians(), 30f32.to_radians()) - self.pitch) * rate;
        }
        if side < 3 || self.side < 3 {
            self.side = side;
        }
    }

    /// The head's axes on the spine (0x1D6CA0, 0x1D6058, 0x1D5FE8).
    fn axes(&self) -> Mat3 {
        let ((sy, cy), (sp, cp)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        Mat3::from_cols(Vec3::new(-sp, cp * cy, cp * sy), Vec3::new(0.0, -sy, cy), Vec3::new(cp, sp * cy, sp * sy))
    }
}

/// A person's script and where it is in it.
#[derive(Clone)]
pub struct Walker {
    /// It turns its head to the fight ([`watches`]).
    pub watches: bool,
    head: Head,
    at: Vec3,
    heading: f32,
    /// Where it stands by the fight's start area, of a Tekken 4 crowd's person who has such places, and that area.
    spots: Vec<Option<Vec3>>,
    area: Option<usize>,
    wait_range: [i32; 2],
    start_range: [i32; 2],
    /// The motion and repeat of one without a script.
    motion0: usize,
    repeat0: i8,
    script: Vec<Step>,
    stop: bool,
    /// How far each motion takes it: [dx, dz] (m, its own axes), the turn (degrees); its model, and each model's
    /// scale of that and of its root's motion (stages.json `scales`, 0x3D87A8).
    walk: HashMap<usize, [f32; 3]>,
    model: usize,
    scales: Vec<f32>,
    // the state (the PS2's person +0x50 .. +0x8E)
    pos: Vec3,
    turn: f32,
    step: usize,
    /// The repeats being counted: (count left, the step), innermost last (three at most).
    loops: Vec<(i8, usize)>,
    motion: usize,
    frame: i32,
    wait: i32,
    budget: i32,
    gone: bool,
    pub seed: u32,
    /// How it gives way to the fight (Tekken 4's, 0x254AE0), and the round it stands on its spot for.
    pub dodge: Option<super::dodge::Dodge>,
    round: Option<u32>,
    /// It has moved off its spot this round: where it is is where its hips are.
    free: bool,
    /// Where each of a Tekken 4 crowd's (model, motion)'s frames has the hips (x, z of its root, m).
    /// Shared: a replay's snapshots copy the walker.
    pub paths: std::sync::Arc<BTreeMap<(usize, usize), Vec<glam::Vec2>>>,
    /// Each (model, motion)'s frames, of the models it can show (none: one not loaded, which holds it).
    pub frames: BTreeMap<(usize, usize), i32>,
}

fn i(v: &Value) -> i64 {
    v.as_i64().unwrap_or(-1)
}

impl Walker {
    /// A person of stages.json `people`, `walk` and `scales` the arena's tables, `seed` its own random numbers' start.
    pub fn new(p: &Value, walk: &Value, scales: &Value, seed: u32) -> Self {
        let f = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let pair = |v: &Value| [i(&v[0]).max(0) as i32, i(&v[1]).max(0) as i32];
        let script = (p["script"].as_array().into_iter().flatten())
            .map(|s| Step {
                motions: s["motions"].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|m| m as usize).collect(),
                model: i(&s["model"]).clamp(-16, 16) as i8,
                repeat: i(&s["repeat"]) as i8,
                back: i(&s["back"]) as i8,
                wait: i(&s["wait"]) as i16,
                start: i(&s["start"]) as i16,
                frames: i(&s["frames"]) as i16,
            })
            .collect();
        let walk = (walk.as_object().into_iter().flatten()).filter_map(|(m, w)| Some((m.parse().ok()?, [f(&w[0]), f(&w[1]), f(&w[2])]))).collect();
        let at = Vec3::new(f(&p["at"][0]), f(&p["at"][1]), f(&p["at"][2]));
        let motion0 = p["motions"][0].as_u64().unwrap_or(0) as usize;
        let mut me = Self {
            watches: false,
            head: Head::default(),
            at,
            heading: f(&p["heading"]),
            spots: (p["spots"].as_array().into_iter().flatten()).map(|s| s.is_array().then(|| Vec3::new(f(&s[0]), f(&s[1]), f(&s[2])))).collect(),
            area: None,
            wait_range: pair(&p["wait"]),
            start_range: pair(&p["start"]),
            motion0,
            repeat0: i(&p["repeat"]) as i8,
            script,
            stop: p["stop"].as_bool().unwrap_or(false),
            walk,
            model: p["model"].as_u64().unwrap_or(0) as usize,
            scales: scales.as_array().into_iter().flatten().map(f).collect(),
            pos: at,
            turn: 0.0,
            step: 0,
            loops: vec![],
            motion: motion0,
            frame: 0,
            wait: 0,
            budget: -1,
            gone: false,
            seed,
            dodge: super::dodge::Dodge::new(&p["dodge"]),
            round: None,
            free: false,
            paths: Default::default(),
            frames: BTreeMap::new(),
        };
        me.restart();
        me
    }

    /// Tekken 4's fight in start area `area` about `middle`, its round `round` (0x1A84E0): it stands on its spot there
    /// (none: where it was), facing the fight.
    pub fn stand(&mut self, area: usize, round: u32, middle: Vec3) {
        let moved = self.round.replace(round) != Some(round) && self.free;
        if moved {
            self.free = false;
            if let Some(d) = &mut self.dodge {
                d.reset();
            }
            self.restart();
        }
        if self.spots.is_empty() || self.area == Some(area) && !moved {
            return;
        }
        self.area = Some(area);
        self.at = self.spots.get(area).copied().flatten().unwrap_or(self.at);
        let to = middle - self.at;
        self.heading = to.x.atan2(to.z).to_degrees();
        (self.pos, self.turn) = (self.at, 0.0);
    }

    /// Where its root is off the hips' place this frame (its own axes, turned to the arena).
    fn off(&self) -> Vec3 {
        let p = self.paths.get(&(self.model, self.motion)).and_then(|p| p.get(self.frame.max(0) as usize)).copied().unwrap_or_default();
        glam::Quat::from_rotation_y((self.heading + self.turn).to_radians()) * Vec3::new(p.x, 0.0, p.y)
    }

    /// Where its hips are (m, at its floor's height).
    pub fn hips(&self) -> Vec3 {
        if self.free {
            self.pos
        } else {
            self.pos + self.off()
        }
    }

    /// Where it is is where its hips are: its motion's root is not to be drawn as well.
    pub fn in_place(&self) -> bool {
        self.free
    }

    /// A frame of giving way to the fight about `middle` (after [`Self::step`]): what it does, its turn and how far its
    /// motion takes it, and out of every fighter's way. `floor`: the height at a place.
    pub fn give_way(&mut self, a: &super::dodge::Around, middle: Vec3, floor: impl Fn(Vec3) -> Option<f32>) {
        use super::dodge;
        if self.gone || self.wait > 0 || self.paths.is_empty() {
            return;
        }
        let at = self.hips();
        let mut to = at;
        // (one flinching goes on with that, and is moved off all the same)
        if self.motion != FLINCH
            && let Some(mut d) = self.dodge.take()
        {
            d.look(at, a);
            if d.playing.is_none()
                && let Some(m) = d.advance()
            {
                (self.pos, self.free) = (at, true);
                (self.motion, self.frame) = (m, 0);
            }
            if self.free {
                let was = (self.heading + self.turn).to_radians();
                self.turn += (d.turn(at, was, middle) - was).to_degrees();
            }
            if d.playing.is_some()
                && self.frame > 0
                && let Some(p) = self.paths.get(&(self.model, self.motion))
            {
                let f = |k: i32| p.get(k as usize).copied().unwrap_or_default();
                let by = f(self.frame) - f(self.frame - 1);
                let by = glam::Quat::from_rotation_y((self.heading + self.turn).to_radians()) * Vec3::new(by.x, 0.0, by.y);
                let q = dodge::walk(a.walls, glam::Vec2::new(at.x, at.z), glam::Vec2::new(by.x, by.z));
                to = Vec3::new(q.x, at.y, q.y);
            }
            self.dodge = Some(d);
        }
        to = dodge::clear(to, a.fighters, a.limbs, a.walls);
        if to != at {
            (self.pos, self.free) = (to, true);
            // (up or down a step, not onto what stands over it)
            if let Some(y) = floor(to).filter(|y| (y - to.y).abs() < 0.5) {
                self.pos.y = y;
            }
        }
    }

    /// Underground's spectators (Tekken 4): the crowd cheers now, bodies fall at `falls` (m). Then back to its script.
    /// shortcut: the PS2 then picks one of its idle motions again; ours goes on with its own
    pub fn react(&mut self, cheer: bool, falls: &[Vec3]) {
        let has = |m: usize| self.frames.contains_key(&(self.model, m));
        if self.gone || self.wait > 0 || self.motion == FLINCH || !has(FLINCH) {
            return;
        }
        let near = |at: &Vec3| (*at - self.pos).with_y(0.0).length() <= REACH;
        if falls.iter().any(near) {
            (self.motion, self.frame) = (FLINCH, 0);
        } else if cheer && self.motion != RAPT && !CHEER.contains(&self.motion) {
            let k = (self.rand() >> 16 & 1) as usize;
            (self.motion, self.frame) = (CHEER[k], 0);
        }
    }

    /// Its head this frame: to the nearest of the `fighters`' hips, or as its motion has it, `spine` and `head` its
    /// bones as posed (m).
    pub fn watch(&mut self, spine: Mat4, head: Mat4, fighters: &[Vec3]) {
        let inside = spine.inverse();
        let from = spine.w_axis.truncate();
        let far = |p: &Vec3| (p.x - from.x).abs() + (p.z - from.z).abs();
        let own = inside.transform_vector3(head.x_axis.truncate());
        match fighters.iter().filter(|_| self.watches && self.motion != FLINCH).min_by(|a, b| far(a).total_cmp(&far(b))) {
            Some(&at) => {
                self.head.back = 4;
                self.head.turn(inside.transform_point3(at), true);
            }
            None if self.head.back > 0 => {
                self.head.back -= 1;
                self.head.turn(own, false);
            }
            None => (self.head.yaw, self.head.pitch) = (own.z.atan2(own.y), (-own.x).atan2(own.y.hypot(own.z))),
        }
    }

    /// Its head's axes on the spine; None: as its motion has them.
    pub fn head(&self) -> Option<Mat3> {
        (self.head.back > 0).then(|| self.head.axes())
    }

    /// The PS2's rand() (0x40FBD0).
    fn rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        self.seed & 0x7FFF_FFFF
    }

    /// A value from `lo` up to `hi` at random (0x3D8908's ranges: the larger less the smaller added).
    fn between(&mut self, [lo, hi]: [i32; 2]) -> i32 {
        let span = (hi - lo).abs();
        if span == 0 {
            lo
        } else {
            lo + (self.rand() / (0x7FFF_FFFF / span as u32 + 1)) as i32
        }
    }

    /// The script from its start (0x3D8908): back where it stands, its wait and start frame at random.
    fn restart(&mut self) {
        self.step = 0;
        if !self.free {
            (self.pos, self.turn) = (self.at, 0.0);
        }
        self.loops.clear();
        self.wait = self.between(self.wait_range);
        self.frame = self.between(self.start_range);
        self.budget = -1;
        self.overrides();
        self.pick();
    }

    /// The step's own wait, start frame and frames where it has them.
    fn overrides(&mut self) {
        if let Some(s) = self.script.get(self.step) {
            if s.wait >= 0 {
                self.wait = i32::from(s.wait);
            }
            if s.start >= 0 {
                self.frame = i32::from(s.start);
            }
            if s.frames > 0 {
                self.budget = i32::from(s.frames);
            }
        }
    }

    /// The step's motion (0x3D8848): one of its motions at random.
    fn pick(&mut self) {
        self.motion = match self.script.get(self.step).map(|s| s.motions.len()) {
            None => self.motion0,
            Some(n) if n >= 2 => {
                let k = (self.rand() / (0x7FFF_FFFF / n as u32 + 1)) as usize;
                self.script[self.step].motions.get(k).copied().unwrap_or(0)
            }
            Some(_) => self.script[self.step].motions.first().copied().unwrap_or(0),
        };
    }

    /// A step begun (0x3D8B20): moved on by how far the motion just played took it, the step's frames from 0.
    fn begin(&mut self) {
        if let Some([dx, dz, turn]) = self.walk.get(&self.motion).copied() {
            let (dx, dz) = (dx * self.scale(), dz * self.scale());
            let (sin, cos) = (self.heading + self.turn).to_radians().sin_cos();
            self.pos += Vec3::new(dx * cos + dz * sin, 0.0, dz * cos - dx * sin);
            self.turn += turn;
        }
        (self.wait, self.frame, self.budget) = (0, 0, -1);
        self.overrides();
        self.pick();
    }

    /// Its motion ended (0x3D8D38 decides, 0x3D8E30 does it).
    fn end(&mut self) {
        if let Some(d) = self.dodge.as_mut().filter(|d| d.playing.is_some()) {
            match d.advance() {
                Some(m) => (self.motion, self.frame) = (m, 0),
                None => self.restart(),
            }
            return;
        }
        if self.motion == FLINCH {
            // (a new motion goes on from where the hips are, as a fighter's: 0x183514)
            let back = glam::Quat::from_rotation_y((self.heading + self.turn).to_radians()) * Vec3::Z * RECOIL;
            (self.at, self.pos) = (self.at - back, self.pos - back);
        }
        if self.motion == FLINCH || CHEER.contains(&self.motion) {
            return self.restart();
        }
        let scripted = !self.script.is_empty();
        let (repeat, back, n) = match self.script.get(self.step) {
            Some(s) => (s.repeat, s.back, s.motions.len()),
            None => (self.repeat0, 0, 1),
        };
        // 0 next step, 1 back (once more), 2 the motion on, 3 the step again, 4 restart
        let code = if repeat < 0 {
            if back == 0 && n == 1 {
                2
            } else if back != 0 {
                1
            } else {
                3
            }
        } else if repeat == 0 {
            0
        } else if self.loops.last().is_some_and(|l| l.1 == self.step) {
            let top = self.loops.len() - 1;
            self.loops[top].0 -= 1;
            if self.loops[top].0 > 0 {
                1
            } else {
                self.loops.pop();
                0
            }
        } else if self.loops.len() < 3 {
            self.loops.push((repeat - 1, self.step));
            1
        } else {
            0
        };
        match (code, scripted) {
            (2, _) => self.frame = 0,
            (0, true) => {
                self.step += 1;
                if self.step < self.script.len() {
                    self.begin();
                } else if self.stop {
                    self.gone = true;
                } else {
                    self.restart();
                }
            }
            (1, true) => match self.step.checked_sub(back.max(0) as usize) {
                Some(s) => {
                    self.step = s;
                    self.begin();
                }
                None => self.restart(),
            },
            (1 | 3, _) => self.begin(),
            _ => self.restart(),
        }
    }

    /// A frame on (0x3D9718).
    pub fn step(&mut self) {
        let model = self.model();
        if self.gone || self.frames.range((model, 0)..=(model, usize::MAX)).next().is_none() {
            return;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        if self.frame + 1 < self.frames.get(&(model, self.motion)).copied().unwrap_or(1) && self.budget != 0 {
            self.frame += 1;
            if self.budget > 0 {
                self.budget -= 1;
            }
        } else {
            self.end();
        }
    }

    /// On step `step`'s `motion` at `frame`, seen: for a case run from an emulator's state.
    pub fn resume(&mut self, step: usize, motion: usize, frame: i32) {
        (self.step, self.motion, self.frame, self.wait, self.budget, self.gone) = (step, motion, frame, 0, -1, false);
        self.loops.clear();
    }

    /// The model it shows now: its own plus its step's (0x3D87A8).
    pub fn model(&self) -> usize {
        let add = self.script.get(self.step).map_or(0, |s| s.model);
        self.model.saturating_add_signed(isize::from(add))
    }

    /// Its model's scale of its root's motion and its walk (1 without one).
    pub fn scale(&self) -> f32 {
        self.scales.get(self.model()).copied().filter(|s| *s > 0.0).unwrap_or(1.0)
    }

    /// What it shows now: its motion, the frame of it, where it stands and its heading (degrees); None while unseen.
    /// Where it first stands (m, the arena's axes).
    pub fn home(&self) -> Vec3 {
        self.at
    }

    /// Gone for good (Tekken Bowl's spectator the ball hit: +0x85 bit 2, 0x3DB860).
    pub fn leave(&mut self) {
        self.gone = true;
    }

    pub fn now(&self) -> Option<(usize, usize, Vec3, f32)> {
        (!self.gone && self.wait <= 0).then_some((self.motion, self.frame.max(0) as usize, self.pos, self.heading + self.turn))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_head_turns_to_the_fight_stays_on_its_side_and_goes_back() {
        let to = |yaw: f32, pitch: f32| {
            let ((sy, cy), (sp, cp)) = (yaw.to_radians().sin_cos(), pitch.to_radians().sin_cos());
            Vec3::new(-sp, cp * cy, cp * sy) * 5.0
        };
        let mut h = Head::default();
        h.turn(to(40.0, -20.0), true);
        // (an eighth of the way, 0x258878)
        assert!((h.yaw.to_degrees() - 5.0).abs() < 0.01, "{}", h.yaw.to_degrees());
        (0..200).for_each(|_| h.turn(to(40.0, -20.0), true));
        assert!((h.yaw.to_degrees() - 40.0).abs() < 0.1 && (-20.1..=-14.0).contains(&h.pitch.to_degrees()), "{} {}", h.yaw.to_degrees(), h.pitch.to_degrees());
        assert!((h.axes().x_axis - to(h.yaw.to_degrees(), h.pitch.to_degrees()) / 5.0).length() < 1e-3);
        // behind it: no further than 75 degrees, and there still when the fight passes behind to its other side
        (0..200).for_each(|_| h.turn(to(170.0, 0.0), true));
        (0..200).for_each(|_| h.turn(to(-170.0, 0.0), true));
        assert!((h.yaw.to_degrees() - 75.0).abs() < 0.1, "{}", h.yaw.to_degrees());
        (0..200).for_each(|_| h.turn(to(-100.0, 0.0), true));
        assert!((h.yaw.to_degrees() + 75.0).abs() < 0.1);
        // its motion's own way again, a quarter each frame
        h.turn(to(0.0, 0.0), false);
        assert!((h.yaw.to_degrees() + 56.25).abs() < 0.1);
        assert!(watches(200, &[3001]) && watches(UNDERGROUND, &[2002]) && !watches(UNDERGROUND, &[3001]));
    }

    #[test]
    fn a_script_repeats_goes_back_walks_and_starts_again() {
        // step 0: motion 10 twice (repeat 2); step 1: motion 11, then back to step 0 once (repeat 1, back 1); then the
        // script again from the start; motion 10 takes it 1 m along +z and turns it 90 degrees
        let p = json!({"at": [5.0, 0.0, 0.0], "heading": 0.0, "motions": [10, 11], "wait": [0, 0], "start": [0, 0], "repeat": -1, "stop": false,
            "script": [{"motions": [10], "repeat": 2, "back": 0, "wait": -1, "start": -1, "frames": -1},
                       {"motions": [11], "repeat": 1, "back": 1, "wait": -1, "start": -1, "frames": -1}]});
        let mut w = Walker::new(&p, &json!({"10": [0.0, 1.0, 90.0]}), &json!([]), 1);
        w.frames = [((0, 10), 4), ((0, 11), 4)].into();
        let mut seen = vec![];
        for _ in 0..40 {
            let (m, f, at, h) = w.now().unwrap();
            if f == 0 {
                seen.push((m, at.round(), h));
            }
            w.step();
        }
        // 10 twice, 11, back: 10 twice, 11 (its repeat done), the script again from where it stood
        let order: Vec<usize> = seen.iter().map(|s| s.0).collect();
        assert_eq!(order[..7], [10, 10, 11, 10, 10, 11, 10]);
        // after the first 10: 1 m along +z; after the second, turned 90 degrees: 1 m along +x
        assert_eq!((seen[1].1, seen[2].1, seen[2].2), (Vec3::new(5.0, 0.0, 1.0), Vec3::new(6.0, 0.0, 1.0), 180.0));
        assert_eq!(seen[6].1, Vec3::new(5.0, 0.0, 0.0));
    }

    #[test]
    fn it_stands_by_the_fights_area() {
        let p = json!({"at": [1.0, 0.0, 0.0], "heading": 0.0, "motions": [3], "wait": [0, 0], "start": [0, 0], "repeat": -1, "stop": false,
            "script": [], "spots": [[1.0, 0.0, 0.0], [8.0, 0.0, 0.0], null]});
        let mut w = Walker::new(&p, &json!({}), &json!([]), 1);
        w.frames = [((0, 3), 100)].into();
        w.stand(1, 1, Vec3::ZERO);
        assert_eq!(w.now().map(|n| (n.2, n.3)), Some((Vec3::new(8.0, 0.0, 0.0), -90.0)));
        // (no spot in area 2: it stays, facing the fight there)
        w.stand(2, 2, Vec3::new(20.0, 0.0, 0.0));
        assert_eq!(w.now().map(|n| (n.2, n.3)), Some((Vec3::new(8.0, 0.0, 0.0), 90.0)));
    }

    #[test]
    fn it_gives_way_and_stands_on_its_spot_again_next_round() {
        use super::super::dodge::Around;
        let p = json!({"at": [0.0, 0.0, 0.0], "heading": 0.0, "motions": [9], "wait": [0, 0], "start": [0, 0], "repeat": -1, "script": [],
            "spots": [[0.0, 0.0, 0.0]], "dodge": {"back": [1, 2], "away": [3, 4, 5], "hold": 1}});
        let mut w = Walker::new(&p, &json!({}), &json!([]), 1);
        let way = |by: f32| (0..10).map(|k| glam::Vec2::new(0.0, by * k as f32)).collect::<Vec<_>>();
        w.frames = [1, 2, 3, 4, 5, 9].map(|m| ((0, m), 10)).into();
        w.paths = std::sync::Arc::new([(1, -0.02), (2, -0.03), (3, -0.05), (4, -0.1), (5, -0.05), (9, 0.0)].map(|(m, by)| ((0, m), way(by))).into());
        w.stand(0, 1, Vec3::Z * 9.0);
        let run = |w: &mut Walker, z: f32| {
            w.step();
            let (f, at) = ([Vec3::new(0.0, 1.0, z)], [w.hips()]);
            w.give_way(&Around { fighters: &f, limbs: &[], wide: false, room: 0.0, people: &at, me: 0, walls: &[] }, Vec3::Z * z, |_| Some(0.0));
            w.hips().z
        };
        // nobody near: still on its spot, on its own motion
        (0..30).for_each(|_| _ = run(&mut w, 9.0));
        assert_eq!((w.motion, w.in_place(), w.hips()), (9, false, Vec3::ZERO));
        // a fighter walks up at 5 cm a frame: it is always clear of it, and its hips never jump
        let mut last = 0.0;
        for k in 0..200 {
            let f = 9.0 - 0.05 * k as f32;
            let z = run(&mut w, f);
            assert!(f - z > 0.6, "frame {k}: {z} {f}");
            assert!((z - last).abs() < 0.12, "frame {k}: {last} to {z}");
            last = z;
        }
        assert!(w.in_place() && last < -2.5);
        // the fight goes: its motion ends, it stands where it is
        (0..60).for_each(|_| _ = run(&mut w, 30.0));
        assert_eq!(w.motion, 9);
        assert!((w.hips().z - last).abs() < 1.5);
        w.stand(0, 2, Vec3::Z * 9.0);
        assert_eq!((w.motion, w.in_place(), w.hips()), (9, false, Vec3::ZERO));
    }

    #[test]
    fn undergrounds_spectators_cheer_and_flinch() {
        let motions = [2006, 2018];
        assert_eq!(reactions(208, &motions[..1]).collect::<Vec<_>>(), [2016, 2017, 2022]);
        assert_eq!(reactions(208, &motions[1..]).count() + reactions(200, &motions).count(), 0);
        let p = json!({"at": [5.0, 0.0, 0.0], "heading": 0.0, "motions": [2006], "wait": [0, 0], "start": [0, 0], "repeat": -1, "script": []});
        let mut w = Walker::new(&p, &json!({}), &json!([]), 1);
        w.frames = [((0, 2006), 9), ((0, 2016), 4), ((0, 2017), 4), ((0, 2022), 4)].into();
        w.react(false, &[Vec3::new(5.0, 2.0, 0.8)]);
        assert_eq!(w.motion, 2006, "too far");
        w.react(true, &[]);
        assert!(CHEER.contains(&w.motion));
        // a body falling before it breaks the cheer; then its own motion again
        w.react(true, &[Vec3::new(5.0, 2.0, 0.6)]);
        assert_eq!(w.motion, 2022);
        (0..4).for_each(|_| w.step());
        // from where it recoiled to
        assert_eq!((w.motion, w.now().map(|n| n.2)), (2006, Some(Vec3::new(5.0, 0.0, -RECOIL))));
        // one without those motions stays as it is
        w.frames = [((0, 2006), 9)].into();
        w.react(true, &[w.pos]);
        assert_eq!(w.motion, 2006);
    }

    #[test]
    fn it_waits_unseen_and_is_gone_at_a_stopping_end() {
        let p = json!({"at": [0.0, 0.0, 0.0], "heading": 0.0, "motions": [3], "wait": [0, 0], "start": [0, 0], "repeat": -1, "stop": true,
            "script": [{"motions": [3], "repeat": 0, "back": 0, "wait": 2, "start": -1, "frames": 3}]});
        let mut w = Walker::new(&p, &json!({}), &json!([2.0]), 1);
        w.frames = [((0, 3), 100)].into();
        assert!(w.now().is_none());
        w.step();
        w.step();
        // seen for its 3 frames, then gone
        let frames: Vec<Option<usize>> = (0..6).map(|_| (w.now().map(|n| n.1), w.step()).0).collect();
        assert_eq!(frames, [Some(0), Some(1), Some(2), Some(3), None, None]);
    }

    /// Underground's crowd (Tekken 4 pack, OK_T4_ROOT: a game folder with it; skipped without) moves: every person who
    /// shows has some bone elsewhere 15 frames on, as PCSX2's stills 0.25 s apart show them (job t4arenalife).
    #[test]
    fn undergrounds_people_move() {
        let Some(root) = std::env::var_os("OK_T4_ROOT").map(|r| std::path::PathBuf::from(r).join("packs/t4")).filter(|r| r.join("manifest.json").is_file()) else {
            return eprintln!("skipping: no OK_T4_ROOT");
        };
        let manifest: Value = serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
        let entry = manifest["stages"].as_array().unwrap().iter().find(|s| s["id"] == 8).unwrap();
        let mut moved = 0;
        for (k, p) in entry["people"].as_array().unwrap().iter().enumerate() {
            let model = p["model"].as_u64().unwrap() as usize;
            let mut ch = ok_pak_assets::Character::load(&root.join(format!("assets/stages/stage_208_p{model}.glb"))).unwrap();
            for set in 0..4 {
                if let Ok(b) = std::fs::read(root.join(format!("assets/stages/stage_208_motions_{set}.glb"))) {
                    ch.add_motions(&b).unwrap();
                }
            }
            let mut w = Walker::new(p, &entry["walk"], &entry["scales"], k as u32 + 1);
            for m in p["motions"].as_array().unwrap().iter().filter_map(Value::as_u64) {
                let c = ch.clip(&format!("stage_208_m{m}")).unwrap();
                w.frames.insert((model, m as usize), ch.clips[c].frames.max(1) as i32);
            }
            // (only while in its own model: a script step may wear another)
            let pose = |w: &Walker| w.now().filter(|_| w.model() == model).map(|(m, f, _, _)| ch.pose(ch.clip(&format!("stage_208_m{m}")).unwrap(), f, false));
            let before = pose(&w);
            (0..15).for_each(|_| w.step());
            if let (Some(a), Some(b)) = (before, pose(&w)) {
                assert!(a.iter().zip(&b).any(|(a, b)| !a.abs_diff_eq(*b, 1e-4)), "person {k} stands still");
                moved += 1;
            }
        }
        assert!(moved > 50, "{moved}");
    }
}
