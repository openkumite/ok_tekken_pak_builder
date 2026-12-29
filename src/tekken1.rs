//! Tekken's arenas in Tekken 3: the 11 of the player's own disc (PlayStation, USA, SLUS-00006), each a floor plan of
//! 10 x 10 tiles, repeated, and a panorama of 6144 pixels a turn, as [`ok_tekken1_converter`] reads them, laid out as
//! the game takes Tekken 2's (`camera_drum`) and listed in stages.json under a menu of their own.
//!
//! Tekken's program sets no colours of light (the library's call for them is in none of its code), so there is none to
//! convert: the fighters have the game's plain light, and a shadow of OpenKumite's own.

use anyhow::{Context, Result};
use ok_converter_common::io::{Ctx, Vfs};
use ok_tekken1_converter::exe::STAGES;
use ok_tekken1_converter::export_stages::{read_all, Stage};
use ok_tekken1_converter::glb::Glb;
use ok_tekken1_converter::ps1::{Image, Source};
use serde_json::{json, Value};
use std::f32::consts::TAU;

/// The arenas' ids in stages.json from here (40.. are Counter-Strike's, 60.. Tekken 2's).
const FIRST_ID: usize = 90;
/// What the game's menu calls them.
const MENU: &str = "TEKKEN 1 ARENAS";
/// A floor tile's side (m), the plan's tiles a side, and the tiles a side the game draws round the fighters.
const TILE: f32 = 6.0;
const PLAN: i32 = 10;
const SHOWN: i32 = 20;
/// The panorama's slices: 1536 pixels each, which every GPU takes.
const SLICES: usize = 4;
/// Steps of the drum in a slice.
const STEPS: usize = 24;
/// How much taller than wide a pixel of the 512 x 240 picture is.
const TALL: f32 = 1.6;
/// How far the plain colours go on above and below the panorama (its lines).
const FAR: f32 = 4000.0;

/// Triangles as the converter's glb takes them: places, texture places and (for plain colours) colours.
#[derive(Default)]
struct Faces {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    colour: Vec<[u8; 4]>,
}

impl Faces {
    /// A quad from its corners (left top, right top, left bottom, right bottom).
    fn quad(&mut self, pos: [[f32; 3]; 4], uv: [[f32; 2]; 4]) {
        for k in [0, 2, 1, 1, 2, 3] {
            self.pos.push(pos[k]);
            self.uv.push(uv[k]);
        }
    }
    fn primitive(&self, g: &mut Glb, material: usize) -> Value {
        let mut attributes = json!({"POSITION": g.floats(&self.pos), "TEXCOORD_0": g.floats(&self.uv)});
        if !self.colour.is_empty() {
            attributes["COLOR_0"] = json!(g.bytes4(&self.colour, true));
        }
        json!({"attributes": attributes, "material": material})
    }
}

/// The floor: three plans a side, so that the part the game shows always lies on them.
fn floor() -> Faces {
    let mut f = Faces::default();
    let reach = PLAN / 2 * 3;
    let plan = PLAN as f32;
    for row in -reach..reach {
        for column in -reach..reach {
            // (the plan's middle is the arena's, its rows going away from the viewer: down the picture, z grows)
            let (u, v) = ((column + PLAN / 2).rem_euclid(PLAN) as f32, (row + PLAN / 2).rem_euclid(PLAN) as f32);
            let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
            f.quad(corners.map(|(x, z)| [(column as f32 + x) * TILE, 0.0, (row as f32 + z) * TILE]), corners.map(|(x, z)| [(u + x) / plan, (v + z) / plan]));
        }
    }
    f
}

/// A place on the drum of radius 1 round the eye: `turn` to the right (radians), `line` of the panorama down from the
/// horizon.
fn drum(turn: f32, line: f32, lines_a_radian: f32) -> [f32; 3] {
    [turn.sin(), -line / lines_a_radian, -turn.cos()]
}

/// The mean colour of a line of the picture, as glTF's linear vertex colour.
fn mean(im: &Image, y: usize) -> [u8; 4] {
    let mean = |k: usize| (0..im.w).map(|x| f32::from(im.get(x, y)[k])).sum::<f32>() / im.w.max(1) as f32 / 255.0;
    let linear = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let [r, g, b] = [0, 1, 2].map(|k| (linear(mean(k)) * 255.0).round() as u8);
    [r, g, b, 255]
}

/// Columns `from`.. of the picture, `w` of them.
fn slice(im: &Image, from: usize, w: usize) -> Image {
    let mut out = Image::new(w, im.h);
    for y in 0..im.h {
        let at = (y * im.w + from) * 4;
        out.px[y * w * 4..(y + 1) * w * 4].copy_from_slice(&im.px[at..at + w * 4]);
    }
    out
}

/// The arena as one of the game's stages.
fn write(stage: &Stage, name: &str, out: &dyn Vfs, path: &str) -> Result<()> {
    let mut g = Glb::default();
    let material = g.material("floor", Some(&stage.floor()))?;
    let ground = floor().primitive(&mut g, material);

    let view = stage.panorama();
    // (the picture's line 240 is the horizon; its rows are taller than wide)
    let lines_a_radian = view.w as f32 / TAU / TALL;
    let (top, bottom) = (-240.0, view.h as f32 - 240.0);
    let mut fill = Faces::default();
    for (from, to, colour) in [(-FAR, top, mean(&view, 0)), (bottom, FAR, mean(&view, view.h - 1))] {
        for k in 0..SLICES * STEPS {
            let [a, b] = [k, k + 1].map(|k| k as f32 * TAU / (SLICES * STEPS) as f32);
            fill.quad([(a, from), (b, from), (a, to), (b, to)].map(|(a, y)| drum(a, y, lines_a_radian)), [[0.5; 2]; 4]);
            fill.colour.extend([colour; 6]);
        }
    }
    let mut white = Image::new(2, 2);
    white.px.fill(255);
    let material = g.material("fill", Some(&white))?;
    let mut sky = vec![fill.primitive(&mut g, material)];
    let w = view.w / SLICES;
    for s in 0..SLICES {
        let material = g.material(&format!("panorama_{s}"), Some(&slice(&view, s * w, w)))?;
        let mut f = Faces::default();
        for k in 0..STEPS {
            let [u, v] = [k, k + 1].map(|k| k as f32 / STEPS as f32);
            let [a, b] = [u, v].map(|u| (s as f32 + u) * TAU / SLICES as f32);
            f.quad([(a, top), (b, top), (a, bottom), (b, bottom)].map(|(a, y)| drum(a, y, lines_a_radian)), [[u, 0.0], [v, 0.0], [u, 1.0], [v, 1.0]]);
        }
        sky.push(f.primitive(&mut g, material));
    }
    g.meshes = vec![json!({"name": "floor", "primitives": [ground]}), json!({"name": "sky", "primitives": sky})];
    g.nodes = vec![json!({"name": "floor", "mesh": 0}), json!({"name": "sky", "mesh": 1})];
    g.roots = vec![0, 1];
    g.write(out, path)?;
    let period = TILE * PLAN as f32;
    let extras = json!({"game": "tekken1", "camera_drum": true, "drum_before_floor": true, "drum_y_scale": 1.0,
                        "floor_period": [period, period], "floor_patch": [TILE, SHOWN]});
    out.write(path, &describe(&out.read(path)?, name, extras)?)
}

/// The glb with what the converter's writer has no place for: its scene's name and extras, and the triangles' indices
/// (each corner its own vertex: 0, 1, 2...), which the game wants.
fn describe(glb: &[u8], name: &str, extras: Value) -> Result<Vec<u8>> {
    let long = |at: usize| Ok::<_, anyhow::Error>(u32::from_le_bytes(glb.get(at..at + 4).context("a glb cut short")?.try_into()?) as usize);
    let end = 20 + long(12)?;
    let mut doc: Value = serde_json::from_slice(glb.get(20..end).context("a glb cut short")?)?;
    let mut bin = glb.get(end + 8..).context("a glb cut short")?.to_vec();
    let scene = &mut doc["scenes"][0];
    (scene["name"], scene["extras"]) = (json!(name), extras);
    let mut accessors = doc["accessors"].as_array().context("a glb without accessors")?.clone();
    let mut views = doc["bufferViews"].as_array().context("a glb without views")?.clone();
    let corners = |p: &Value| accessors.get(p["attributes"]["POSITION"].as_u64()? as usize)?["count"].as_u64();
    let primitives = doc["meshes"].as_array().into_iter().flatten().flat_map(|m| m["primitives"].as_array().into_iter().flatten());
    let counts: Vec<u64> = primitives.map(corners).collect::<Option<_>>().context("a primitive without places")?;
    let all = counts.iter().copied().max().unwrap_or(0) as u32;
    bin.resize(bin.len().next_multiple_of(4), 0);
    views.push(json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": all * 4}));
    bin.extend((0..all).flat_map(u32::to_le_bytes));
    let mut counts = counts.into_iter();
    for p in doc["meshes"].as_array_mut().into_iter().flatten().flat_map(|m| m["primitives"].as_array_mut().into_iter().flatten()) {
        p["indices"] = json!(accessors.len());
        accessors.push(json!({"bufferView": views.len() - 1, "componentType": 5125, "count": counts.next(), "type": "SCALAR"}));
    }
    (doc["accessors"], doc["bufferViews"]) = (json!(accessors), json!(views));
    doc["buffers"][0]["byteLength"] = json!(bin.len());
    let mut text = serde_json::to_vec(&doc)?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = glb[..8].to_vec();
    out.extend((28 + text.len() as u32 + bin.len() as u32).to_le_bytes());
    for (tag, chunk) in [(b"JSON", &text), (b"BIN\0", &bin)] {
        out.extend((chunk.len() as u32).to_le_bytes());
        out.extend(tag);
        out.extend(chunk);
    }
    Ok(out)
}

/// The arenas of the disc into Tekken 3's files (`ctx.out`).
pub fn install(ctx: &Ctx, disc: &Source) -> Result<()> {
    let path = "gamedata/stages.json";
    let mut index: Value = serde_json::from_slice(&ctx.out.read(path)?).context(path)?;
    let list = index["stages"].as_array_mut().context("stages.json has no stages")?;
    for (k, file, data) in read_all(&mut disc.files()?)? {
        let (id, name) = (FIRST_ID + k, STAGES[k]);
        let stage = Stage::parse(&data).with_context(|| format!("arena {k}, {file}"))?;
        write(&stage, name, ctx.out, &format!("stages/stage_{id}.glb"))?;
        list.retain(|s| s["id"] != id);
        list.push(json!({"id": id, "name": name, "glb": format!("stage_{id}.glb"), "source": format!("Tekken, {file}"),
                         "menu": MENU, "home_characters": [], "home_names": [],
                         "shadow": {"toward": [0.35, 1.0, 0.25], "colour": [0, 0, 0], "alpha": 0.5}}));
        ctx.log(&format!("stage_{id}.glb {name}"));
    }
    ctx.out.write(path, serde_json::to_string_pretty(&index)?.as_bytes())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use ok_converter_common::io::StdFs;

    /// The part of the floor the game shows round fighters anywhere lies on the three plans, which join without a seam.
    #[test]
    fn the_floor_never_ends() {
        let f = floor();
        let side = f.pos.iter().map(|p| p[0]).fold(0.0, f32::max);
        // (the floor moves by whole plans, the shown part by whole tiles: at most half a plan apart)
        assert!(side >= TILE * (SHOWN + PLAN) as f32 / 2.0);
        assert_eq!(f.pos.len(), f.uv.len());
        assert!(f.uv.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }

    /// Column 0 of the panorama lies ahead, a quarter of a turn on to the right, and lines go down.
    #[test]
    fn the_drum_turns_to_the_right() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(near(drum(0.0, 0.0, 600.0), [0.0, 0.0, -1.0]));
        assert!(near(drum(TAU / 4.0, 600.0, 600.0), [1.0, -1.0, 0.0]));
    }

    /// The arenas of the disc `OK_T1_DISC` names, as the game loads them.
    #[test]
    fn the_arenas_of_the_disc() {
        let Some(disc) = std::env::var_os("OK_T1_DISC") else { return println!("no OK_T1_DISC: skipped") };
        let dir = std::env::temp_dir().join(format!("tekken1_{}", std::process::id()));
        let files = StdFs(dir.clone());
        files.write("gamedata/stages.json", br#"{"stages": [{"id": 0, "name": "Own"}, {"id": 90, "name": "Old"}]}"#).unwrap();
        install(&Ctx { out: &files, log: &|_| {}, jobs: 1 }, &Source::open(disc).unwrap()).unwrap();
        let index: Value = serde_json::from_slice(&files.read("gamedata/stages.json").unwrap()).unwrap();
        let list = index["stages"].as_array().unwrap();
        assert_eq!(list.iter().map(|s| s["id"].as_u64().unwrap()).collect::<Vec<_>>(), [0].into_iter().chain(90..101).collect::<Vec<_>>());
        for s in &list[1..] {
            assert_eq!(s["menu"], MENU);
            let st = ok_pak_assets::Stage::load(&dir.join("stages").join(s["glb"].as_str().unwrap())).unwrap();
            assert_eq!(st.name, s["name"].as_str().unwrap());
            assert!(st.camera_drum && st.sky_first && !st.meshes.is_empty());
            assert_eq!((st.floor_period, st.floor_patch), (Some([60.0; 2]), Some([6.0, 20.0])));
            assert_eq!(st.sky.len(), 1 + SLICES, "the fills and the panorama");
            assert!(st.textures.iter().all(|t| t.width.max(t.height) <= 2048), "a picture every GPU takes");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
