//! A Tekken 4 arena's own sounds (the pack's `t4/manifest.json`, `stages[].sounds`): the sea, the planes, the city, the
//! crowd. Each is set going as the fight loads (0x222750) and its two speakers' volumes are set every frame (0x222D68).
use anyhow::{Context, Result};
use glam::Vec3;
use serde_json::Value;
use std::path::Path;

/// The right speaker's cheer comes this many frames after the left's (0x221F98, 0x222048).
const CHEER_LATE: u32 = 5;
/// The effects' volume at its option's most (104 of 128): the sounds whose volumes are set every frame have it twice
/// (0x225030), those that play once only as they start.
const FULL: f32 = 104.0 / 128.0;

struct Clip {
    samples: Vec<f32>,
    rate: f64,
    /// The sample a loop goes back to (None: plays once).
    loop_at: Option<usize>,
    role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// Always, at these left and right volumes.
    Always([f32; 2]),
    /// By the eye's distance to the shore's line, in one speaker (0x222E30).
    Shore {
        side: [f32; 2],
        p1: Vec3,
        p2: Vec3,
        near: f32,
        far: f32,
    },
    /// From a point (0x222EF8), or the arena's moving object of this number (0x222418).
    Point {
        at: Vec3,
        near: f32,
        far: f32,
    },
    Object {
        k: usize,
        near: f32,
        far: f32,
    },
    /// Again and again (0x2223A0): the frames to the next, and between two.
    Every {
        left: u32,
        period: u32,
    },
    HitCheer,
    KoCheer,
}

/// A clip playing: where it is, its volumes now and the frames till it starts.
struct Voice {
    clip: usize,
    at: f64,
    gain: [f32; 2],
    wait: u32,
}

/// What the volumes go by: the eye, the way it looks (metres) and the moving objects.
pub struct Ears<'a> {
    pub eye: Vec3,
    /// The eye in the arena's own axes, as the PS2 has them.
    pub own_eye: Vec3,
    pub forward: Vec3,
    pub objects: &'a [Vec3],
    /// The K.O.'s replay is on: silence.
    pub replay: bool,
    /// The crowd's cheers so far: at big hits, at K.O.s ([`crate::rules::t4::roar::Roar`]).
    pub cheers: [u32; 2],
}

pub struct Ambience {
    pub stage: usize,
    clips: Vec<Clip>,
    voices: Vec<Voice>,
    cheers: [u32; 2],
    stream: kumite_sdk::Stream,
}

fn role(v: &Value) -> Option<Role> {
    let f = |v: &Value| v.as_f64().map(|x| x as f32);
    let p = |v: &Value| Some(Vec3::new(f(&v[0])?, f(&v[1])?, f(&v[2])?));
    let frames = |v: &Value| Some((v.as_f64()? * 60.0).round() as u32);
    let gain = f(&v["gain"]).unwrap_or(1.0);
    let side = |side: [f32; 2]| match &v["shoreline"] {
        Value::Null => Some(Role::Always(side)),
        s => Some(Role::Shore { side, p1: p(&s["p1"])?, p2: p(&s["p2"])?, near: f(&s["near"])?, far: f(&s["far"])? }),
    };
    match v["kind"].as_str()? {
        "centre" => Some(Role::Always([gain; 2])),
        "left" => side([gain, 0.0]),
        "right" => side([0.0, gain]),
        "point" => Some(Role::Point { at: p(&v["position"])?, near: f(&v["near"])?, far: f(&v["far"])? }),
        "follow_object" => Some(Role::Object { k: v["object"].as_u64()? as usize, near: f(&v["near"])?, far: f(&v["far"])? }),
        "periodic" => Some(Role::Every { left: frames(&v["first_s"])?, period: frames(&v["period_s"])? }),
        "hit_cheer" => Some(Role::HitCheer),
        "ko_cheer" => Some(Role::KoCheer),
        _ => None,
    }
}

/// The left and right volumes of a sound at `to` (0x2220C0): full within `near` of the eye, none from `far` on; ahead or
/// behind it half in each speaker, at a side whole in that one.
fn heard(ears: &Ears, to: Vec3, near: f32, far: f32) -> [f32; 2] {
    let d = to - ears.eye;
    let level = 1.0 - ((d.length() - near) / (far - near)).clamp(0.0, 1.0);
    let right = ears.forward.cross(Vec3::Y).normalize_or_zero();
    let (x, z) = (d.dot(right), d.dot(ears.forward));
    let z = if z < 0.0 { z * 1.6 } else { z };
    let side = 1.0 - z.abs() / x.hypot(z).max(1e-6);
    let (on, off) = (level * (1.0 + side) / 2.0, level * (1.0 - side) / 2.0);
    if x < 0.0 {
        [on, off]
    } else {
        [off, on]
    }
}

impl Role {
    /// Its volumes now (None: a sound that plays once keeps its own).
    fn gain(&self, ears: &Ears) -> Option<[f32; 2]> {
        let g = match *self {
            Role::Always(g) => g,
            Role::Shore { side, p1, p2, near, far } => {
                // (the line's points are metres, the eye millimetres, as on the PS2)
                let eye = ears.own_eye * 1000.0;
                let d = (eye - p1).cross(eye - p2).length() / (p2 - p1).length();
                let level = 1.0 - ((d - near) / (far - near)).clamp(0.0, 1.0);
                side.map(|s| s * level)
            }
            Role::Point { at, near, far } => heard(ears, at, near, far),
            Role::Object { k, near, far } => ears.objects.get(k).map_or([0.0; 2], |&at| heard(ears, at, near, far)),
            Role::Every { .. } | Role::HitCheer | Role::KoCheer => return None,
        };
        Some(if ears.replay { [0.0; 2] } else { g })
    }
}

fn clip(root: &Path, v: &Value) -> Result<Option<Clip>> {
    let Some(role) = role(&v["role"]) else { return Ok(None) };
    let file = root.join(v["file"].as_str().context("no file")?);
    let mut flac = claxon::FlacReader::new(std::io::Cursor::new(kumite_fs::read(&file)?))?;
    let info = flac.streaminfo();
    anyhow::ensure!(info.channels == 1, "{}: not mono", file.display());
    let full = 1.0 / (1u32 << (info.bits_per_sample - 1)) as f32 * v["volume"].as_f64().unwrap_or(1.0) as f32;
    let samples = flac.samples().map(|s| Ok(s? as f32 * full)).collect::<Result<Vec<_>>>()?;
    anyhow::ensure!(!samples.is_empty(), "{}: empty", file.display());
    let rate = f64::from(info.sample_rate);
    let loop_at = v["loop_start_s"].as_f64().map(|s| ((s * rate).round() as usize).min(samples.len() - 1));
    Ok(Some(Clip { samples, rate, loop_at, role }))
}

impl Ambience {
    /// Arena `stage`'s sounds from the pack at `root` (none where it has none).
    pub fn load(root: &Path, stage: usize) -> Self {
        let entry = crate::ttt::t4_entry(root, stage).unwrap_or_default();
        let sounds = entry["sounds"].as_array().into_iter().flatten();
        Self::of(stage, sounds.filter_map(|v| clip(root, v).inspect_err(|e| log::warn!("arena sound: {e:#}")).ok().flatten()).collect())
    }

    fn of(stage: usize, clips: Vec<Clip>) -> Self {
        let voices = (0..clips.len()).filter(|&k| clips[k].loop_at.is_some()).map(|clip| Voice { clip, at: 0.0, gain: [0.0; 2], wait: 0 }).collect();
        Self { stage, clips, voices, cheers: [0; 2], stream: Default::default() }
    }

    /// A step: what the speakers want next. `volume`: the effects', its option's share of the most, `mono` both speakers
    /// alike.
    pub fn step(&mut self, ears: &Ears, volume: [f32; 2], mono: bool) {
        if self.clips.is_empty() {
            return;
        }
        let samples = self.mix(ears, self.stream.rate, self.stream.wanted as usize, volume, mono);
        self.stream = kumite_sdk::stream(&samples);
    }

    /// `n` stereo frames at `rate`.
    fn mix(&mut self, ears: &Ears, rate: u32, n: usize, volume: [f32; 2], mono: bool) -> Vec<f32> {
        self.start(ears);
        let mut out = vec![0.0; 2 * n];
        let Self { clips, voices, .. } = self;
        voices.retain_mut(|v| {
            if v.wait > 0 {
                v.wait -= 1;
                return true;
            }
            let c = &clips[v.clip];
            let steady = c.role.gain(ears).map(|g| g.map(|g| g * volume[1] * FULL));
            let to = steady.unwrap_or(v.gain);
            let (from, step) = (std::mem::replace(&mut v.gain, to), c.rate / f64::from(rate.max(1)));
            for (k, pair) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let i = v.at as usize;
                let Some(&a) = c.samples.get(i) else { return false };
                let b = c.samples.get(i + 1).or(c.loop_at.and_then(|l| c.samples.get(l))).copied().unwrap_or(0.0);
                let s = (a + (b - a) * v.at.fract() as f32) * volume[0];
                // (the volume slides over the step: no click)
                let t = (k + 1) as f32 / n as f32;
                (0..2).for_each(|e| pair[e] += s * (from[e] + (to[e] - from[e]) * t));
                v.at += step;
                if let Some(l) = c.loop_at.filter(|_| v.at >= c.samples.len() as f64) {
                    v.at = l as f64 + (v.at - c.samples.len() as f64) % (c.samples.len() - l) as f64;
                }
            }
            true
        });
        for pair in out.as_chunks_mut::<2>().0 {
            if mono {
                *pair = [(pair[0] + pair[1]) / 2.0; 2];
            }
            pair.iter_mut().for_each(|s| *s = s.clamp(-1.0, 1.0));
        }
        out
    }

    /// The sounds that start in this step.
    fn start(&mut self, ears: &Ears) {
        // (a count a rollback took back is not cheered again)
        let cheer = [0, 1].map(|k| ears.cheers[k] > self.cheers[k]);
        (0..2).for_each(|k| self.cheers[k] = self.cheers[k].max(ears.cheers[k]));
        for (clip, c) in self.clips.iter_mut().enumerate() {
            let ko = c.role == Role::KoCheer;
            match &mut c.role {
                Role::Every { left, period } => {
                    *left = left.saturating_sub(1);
                    if *left == 0 && !ears.replay {
                        *left = *period;
                        self.voices.push(Voice { clip, at: 0.0, gain: [1.0; 2], wait: 0 });
                    }
                }
                Role::HitCheer | Role::KoCheer if cheer[usize::from(ko)] => {
                    self.voices.push(Voice { clip, at: 0.0, gain: [1.0, 0.0], wait: 0 });
                    self.voices.push(Voice { clip, at: 0.0, gain: [0.0, 1.0], wait: CHEER_LATE });
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (a steady sound's two volumes make 1)
    const FULL_VOLUME: [f32; 2] = [1.0, 1.0 / FULL];

    fn ears(objects: &[Vec3]) -> Ears<'_> {
        Ears { eye: Vec3::ZERO, own_eye: Vec3::ZERO, forward: Vec3::NEG_Z, objects, replay: false, cheers: [0; 2] }
    }

    fn one(role: Role, loop_at: Option<usize>) -> Ambience {
        Ambience::of(200, vec![Clip { samples: vec![0.5; 100], rate: 48_000.0, loop_at, role }])
    }

    #[test]
    fn a_sound_is_louder_near_and_on_its_side() {
        let e = ears(&[]);
        let near = |g: [f32; 2], to: [f32; 2]| assert!((g[0] - to[0]).abs() < 1e-5 && (g[1] - to[1]).abs() < 1e-5, "{g:?} {to:?}");
        // the sound chip's volumes in PCSX2's saved states 28 (Airport, behind the eye), 33 and 34 (a helicopter)
        let state = |eye: [f32; 3], forward: [f32; 3], to: [f32; 3], near, far, lr: [f32; 2]| {
            let g = heard(&Ears { eye: eye.into(), forward: forward.into(), ..ears(&[]) }, to.into(), near, far);
            assert!((g[0] - lr[0]).abs() < 0.003 && (g[1] - lr[1]).abs() < 0.003, "{g:?} {lr:?}");
        };
        state([16.959, 5.481, -37.634], [-0.748, -0.02, 0.664], [20.336, 0.0, -45.104], 5.0, 60.0, [0.4385, 0.4730]);
        state([-25.243, 2.07, 8.183], [0.6337, -0.008, -0.7735], [-8.6, 5.415, 9.037], 3.0, 60.0, [0.2229, 0.5295]);
        state([-24.572, 2.07, 8.616], [0.4818, 0.0152, -0.8762], [-6.2, 5.178, 8.563], 3.0, 60.0, [0.1759, 0.5478]);
        // Beach's shore, state 23
        let shore = serde_json::json!({"kind": "left", "gain": 1.0, "shoreline": {"p1": [9.573, 0.4, -36.988], "p2": [-11.239, 0.4, 39.573], "near": 6000.0, "far": 30000.0}});
        let beach = Ears { own_eye: Vec3::new(-4.173, 1.4, -18.558), ..ears(&[]) };
        near(role(&shore).unwrap().gain(&beach).unwrap().map(|g| (g * 100.0).round()), [87.0, 0.0]);
        // ahead half in each speaker, at a side all in that one, too far none
        near(heard(&e, Vec3::new(0.0, 0.0, -4.0), 5.0, 60.0), [0.5, 0.5]);
        near(heard(&e, Vec3::new(4.0, 0.0, 0.0), 5.0, 60.0), [0.0, 1.0]);
        near(heard(&e, Vec3::new(-32.5, 0.0, 0.0), 5.0, 60.0), [0.5, 0.0]);
        near(heard(&e, Vec3::new(0.0, 0.0, 70.0), 5.0, 60.0), [0.0, 0.0]);
    }

    #[test]
    fn loops_go_on_and_stop_for_the_replay() {
        let mut a = one(Role::Always([1.0, 0.0]), Some(40));
        a.mix(&ears(&[]), 48_000, 800, FULL_VOLUME, false);
        let on = a.mix(&ears(&[]), 48_000, 800, FULL_VOLUME, false);
        assert!(on.as_chunks::<2>().0.iter().all(|p| *p == [0.5, 0.0]));
        assert_eq!(a.mix(&ears(&[]), 48_000, 1, FULL_VOLUME, true), [0.25, 0.25]);
        let replay = Ears { replay: true, ..ears(&[]) };
        a.mix(&replay, 48_000, 800, FULL_VOLUME, false);
        assert!(a.mix(&replay, 48_000, 800, FULL_VOLUME, false).iter().all(|&s| s == 0.0));
        // a helicopter the arena has not: silent
        let mut a = one(Role::Object { k: 2, near: 3.0, far: 60.0 }, Some(0));
        assert!(a.mix(&ears(&[Vec3::X; 2]), 48_000, 800, FULL_VOLUME, false).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn a_plane_passes_and_a_cheer_comes_once() {
        let mut a = one(Role::Every { left: 3, period: 10 }, None);
        let loud: Vec<bool> = (0..14).map(|_| a.mix(&ears(&[]), 48_000, 100, FULL_VOLUME, false)[0] > 0.0).collect();
        assert_eq!((0..14).filter(|&k| loud[k]).collect::<Vec<_>>(), [2, 12]);
        let mut a = one(Role::HitCheer, None);
        let cheer = Ears { cheers: [1, 0], ..ears(&[]) };
        let got: Vec<[bool; 2]> = (0..8).map(|_| a.mix(&cheer, 48_000, 100, FULL_VOLUME, false)).map(|m| [m[0] > 0.0, m[1] > 0.0]).collect();
        assert_eq!((got[0], got[5]), ([true, false], [false, true]));
        assert_eq!(got.iter().flatten().filter(|&&on| on).count(), 2);
    }
}
