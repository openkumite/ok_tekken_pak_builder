//! Tekken 4's front end as the main game (Europe's, the pack's `t4/front/front.json`): MODE SELECT (scene 2: the 2DL
//! sprite engine's layouts as t4conv's gallery `menu.js` draws them from 0x24CC60 / 0x24CDE8 / 0x27D310 / 0x27C550, its
//! help box in font 6), the VS select (its layout; the stage picker in it) and the VS screen (0x1DF620, the gallery's
//! `vsscreen.js`), then the fight; after the match the select again.
//!
//! A fresh save (no `t4` in it) opens with SET GAME DIFFICULTY (0x27D8B0) and the roster of a new memory card.
//!
//! The title and 3D select loop movies 235 and 246 from the pack. The select's tints and timings
//! are estimated from the PCSX2 VS session.

use crate::art::{self, Art};
use crate::rules as tekken;
use crate::rules::sound::{Sound, Track};
use crate::rules::t4::demo::{Combo, COMBOS};
use egui::{epaint::Vertex, Color32, Mesh, Pos2};
use kumite_settings::controls::{Command, Controls, PadButton};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tekken_sim::input::Pad;

/// A node of a 2DL layout (menu.rs): its matrix (rows; translation in row 3), its corners (x, y, u, v in texels, the
/// colour 0.5 = 1.0), its picture and blend.
#[derive(Clone, Debug, Default, Deserialize)]
struct Node {
    id: i32,
    m: [[f32; 4]; 4],
    verts: [Corner; 2],
    image: i32,
    blend: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
struct Corner {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    rgba: [f32; 4],
}

#[derive(Clone, Debug, Default, Deserialize)]
struct Pic {
    file: String,
    size: [f32; 2],
}

#[derive(Clone, Debug, Default, Deserialize)]
struct LayoutFile {
    nodes: Vec<Node>,
    pictures: Vec<Pic>,
}

/// A 2DL layout: its nodes by id, its pictures.
#[derive(Default)]
struct Layout {
    nodes: HashMap<i32, Node>,
    pictures: Vec<Pic>,
}

/// How a sprite is drawn this frame: its matrix's translation moved, its picture, colour (0.5 = 1.0) and alpha.
#[derive(Clone, Copy, Default)]
struct Look {
    dx: f32,
    dy: f32,
    sy: Option<f32>,
    image: Option<i32>,
    color: Option<[f32; 4]>,
    alpha: Option<f32>,
    /// The share of its width kept from the left (negative: from the right), the texels with it.
    cut: Option<f32>,
    /// Stretched across a wider window about the screen's middle (OpenKumite's widescreen: the frame's smoke and bars).
    wide: bool,
}

/// The pictures of the front end and what it draws with.
struct Assets {
    root: PathBuf,
    frame: Layout,
    mode: Layout,
    select: Layout,
    /// ARCADE's flat select (Europe's file 1392; [`Front::draw_select3d`] is its other one) and PRACTICE's (1396): VS
    /// BATTLE's nodes, a picture more before the cells.
    arcade: Layout,
    practice: Layout,
    /// SURVIVAL's select and its RESULTS page (Europe's file 1395).
    survival: Layout,
    /// TEAM BATTLE's select and its RESULTS page (Europe's file 1394).
    team: Layout,
    /// TRAINING's select and RESULTS (Europe's file 1397).
    training: Layout,
    /// THEATER (Europe's file 1402, NTSC 1113).
    theater: Layout,
    /// PRACTICE's pause menu (Europe's file 1401, FREESTYLE) and its help lines (file 11).
    freestyle: Layout,
    practice_messages: Vec<String>,
    /// The fight's pause menu (Europe's file 1400; TRAINING's) and its help lines (file 10).
    pause: Layout,
    pause_messages: Vec<String>,
    /// TEKKEN FORCE's HOW TO PLAY page (file 13): its text beside the pad's picture, the one under it.
    force_messages: Vec<String>,
    /// OPTIONS' help lines (file 9: CONTROLLER SETUP's).
    options_messages: Vec<String>,
    /// OPTIONS (Europe's file 1403) and its pages GAME OPTIONS (1404) and SOUND OPTIONS (1405).
    /// OPTIONS, GAME OPTIONS, SOUND OPTIONS, CONTROLLER SETUP, ADJUST DISPLAY, MEMORY CARD (files 1403-1408).
    options: [Layout; 6],
    /// The records' pages (Europe's file 1409): CHARACTER USAGE, GREATEST SURVIVORS, ..; their portraits and names.
    records: Layout,
    /// The COMMAND LIST page's help lines (file 12).
    command_messages: Vec<String>,
    font: Value,
    /// STORY BATTLE's 24-pixel font 7 (Null in a pack without it: its pages in the help font).
    font7: Value,
    /// THEATER's MUSIC list: its serif font 8 (the help font in a pack without it) and its rows, each a name and its song
    /// (front.json's `theater_songs`; empty in a pack before it).
    font8: Value,
    /// THEATER's cells, each its rows by button.
    cells: Vec<Vec<TheaterRow>>,
    songs: Vec<(String, Track)>,
    messages: Vec<String>,
    vs: Value,
    music: Value,
    se: HashMap<String, (String, f32)>,
    /// The title's pictures (file 1388, masks).
    title: Vec<String>,
    /// The same in their own colours, the attract demo's (empty in a pack without them).
    demo: Vec<String>,
    /// STORY BATTLE's tables and page sets (`t4/story/story.json`; Null in a pack without it).
    story: Value,
    /// The movies' subtitles (`t4/video/movies.json`).
    movies: Value,
    /// TEKKEN FORCE's ending (`t4/force/ending.json`; empty in a pack without it).
    ending: tekken::t4::force::Ending,
}

impl Layout {
    fn load(root: &Path, file: &str) -> Layout {
        let f: LayoutFile = tekken_sim::data::load(&root.join(file)).map_err(|e| log::warn!("Tekken 4's front end {file}: {e:#}")).unwrap_or_default();
        Layout { nodes: f.nodes.into_iter().map(|n| (n.id, n)).collect(), pictures: f.pictures }
    }
}

/// The 640 x 448 screen's point on the window.
fn at(v: &art::Screen, x: f32, y: f32) -> Pos2 {
    v.pos(x * art::SCREEN_W / 640.0, y * art::SCREEN_H / 448.0)
}

/// Text `msg` in the help font `f` (front.json's `font`: font 6, 0x234CA8 / 0x2350E0's pen, 20-pixel lines) in its `colour`
/// from the pen (x0, y0) at `alpha`; `icon` draws an icon 0xF0 xx at the pen and gives its advance.
#[allow(clippy::too_many_arguments)]
fn font_text(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, f: &Value, msg: &str, (x0, y0): (f32, f32), alpha: f32, colour: usize, mut icon: impl FnMut(u32, f32, f32) -> f32) {
    let Some(image) = f["image"].as_str() else { return };
    let (cell, cols, first) = (f["cell"].as_f64().unwrap_or(20.0) as f32, f["cols"].as_u64().unwrap_or(16) as u32, f["first"].as_u64().unwrap_or(32) as u32);
    let col = f["colours"][colour].as_array().map_or([112.0; 3], |c| [0, 1, 2].map(|k| c.get(k).and_then(Value::as_f64).unwrap_or(112.0) as f32));
    let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    let Some((_, [sw, sh])) = art.pic(&root.join(image).to_string_lossy()).map(|(t, d)| (t, d.map(|k| k as f32))) else { return };
    let mut y = y0;
    for line in msg.split('\n') {
        let mut x = x0;
        let cs: Vec<u32> = line.chars().map(u32::from).collect();
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            i += 1;
            if c == 0xF0 {
                let code = cs.get(i).copied().unwrap_or(0);
                i += 1;
                x += icon(code, x, y);
                continue;
            }
            // (0x10: the help texts' padding, a pixel by the font's table)
            if c == 0x20 || c == 0x03 || c == 0x10 {
                x += if c == 0x10 { 1.0 } else { 8.0 };
                continue;
            }
            let g = c.checked_sub(first).and_then(|k| f["glyph"].get(k as usize)).and_then(Value::as_u64).unwrap_or(0) as u32;
            let (gx, gy) = ((g % cols) as f32 * cell, (g / cols) as f32 * cell);
            let yo = num(&f["yoff"][c as usize]);
            // (half a texel in from the cell's edge, or the filter shows the glyphs beside it)
            let (a, b) = (0.5, cell - 0.5);
            let q = [[x + a, y + yo + a], [x + b, y + yo + a], [x + a, y + yo + b], [x + b, y + yo + b]];
            quad(painter, v, art, root, Some((image, [sw, sh])), q, [gx + a, gy + a, gx + b, gy + b], col, alpha, "alpha");
            x += num(&f["advance"][c as usize]);
        }
        y += num(&f["line_pitch"]).max(20.0);
    }
}

/// The icons' light (0x30DE90, 128 = 1.0) by style (0 an input just done, 1 done or no demonstration's, 2 in brackets, 3 to
/// do) and [`icon_kind`].
const ICON_LIGHT: [[f32; 5]; 4] = [[255.0, 128.0, 255.0, 255.0, 255.0], [128.0; 5], [64.0, 90.0, 90.0, 90.0, 64.0], [38.0, 60.0, 60.0, 60.0, 38.0]];

/// An icon's kind, its row in the size and light tables.
fn icon_kind(code: u32) -> Option<usize> {
    Some(match code {
        0x54..=0x63 => 0,
        0x40..=0x4F | 0x74 | 0x75 => 1,
        0x64..=0x67 => 2,
        0x76 => 3,
        0x77 => 4,
        _ => return None,
    })
}

/// The icons of `command`: each its code and whether it is in brackets.
fn icons(command: &str) -> impl Iterator<Item = (u32, bool)> + '_ {
    let (mut it, mut inside) = (command.chars(), false);
    std::iter::from_fn(move || loop {
        match it.next()? {
            '(' => inside = true,
            ')' => inside = false,
            '\u{F0}' => return Some((it.next().map_or(0, u32::from), inside)),
            _ => {}
        }
    })
}

/// Whether an icon is an input a demonstration counts (0x24B354: a direction or buttons, not in brackets).
fn is_input((code, inside): (u32, bool)) -> bool {
    !inside && matches!(code, 0x40..=0x4F | 0x55..=0x63)
}

fn inputs(command: &str) -> usize {
    icons(command).filter(|&i| is_input(i)).count()
}

/// The inputs of `done` (their frames) done at frame `at`, three frames before and now (+0x276, +0x273).
fn done_by(done: &[u16], at: usize) -> [usize; 2] {
    [at.checked_sub(3), Some(at)].map(|t| done.iter().filter(|&&f| t.is_some_and(|t| usize::from(f) <= t)).count())
}

/// The styles of `command`'s icons, `before` inputs in the rows before it (0x24B2F0-0x24B400, 0x24BB9C).
fn input_styles(command: &str, before: usize, [old, new]: [usize; 2]) -> Vec<usize> {
    let mut n = before;
    let style = |i: (u32, bool)| {
        n += usize::from(is_input(i));
        // (another icon goes with the input before it)
        match () {
            () if i.1 => 2,
            () if n <= old => 1,
            () if n <= new => 0,
            () => 3,
        }
    };
    icons(command).map(style).collect()
}

/// The panel's top row at frame `at`: the one before the row under way, a row further in 4 frames (0x24B470-0x24B794).
fn panel_top(counts: &[usize], done: &[u16], at: usize) -> f32 {
    let row = |f: usize| {
        let mut sum = 0;
        counts.iter().position(|n| (sum += n, sum > done_by(done, f)[0]).1).unwrap_or(counts.len().saturating_sub(1))
    };
    (0..=at).fold(0.0f32, |top, f| (top + 0.25).min((row(f).saturating_sub(1) as f32).max(top)))
}

/// A quad of picture `file` (`size` texels) at the corners `q` (top left, top right, bottom left, bottom right, 640 x 448),
/// texels `uv`, the GS's colour (128 = 1.0), alpha and blend.
#[allow(clippy::too_many_arguments)]
fn quad(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, file: Option<(&str, [f32; 2])>, q: [[f32; 2]; 4], uv: [f32; 4], rgb: [f32; 3], alpha: f32, blend: &str) {
    // (the GS brightens a texel up to twice, a vertex colour here to its own at most: such a picture is brightened itself)
    // shortcut: "alpha" ones only; an additive one stops at the texel's own colour
    let bright = if blend == "alpha" { rgb.map(|k| k.clamp(128.0, 255.0) as u8) } else { [128; 3] };
    let (tex, size) = match file {
        Some((f, size)) => match art.pic_bright(&root.join(f).to_string_lossy(), bright) {
            Some((t, _)) => (Some(t), size),
            None => return,
        },
        None => (None, [1.0; 2]),
    };
    let c = |k: f32| (k / 128.0 * 255.0).clamp(0.0, 255.0) as u8;
    let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
    let color = match blend {
        // (the GS: the texel times the colour clamped to 255 first, then times the alpha: PCSX2's difficulty pips)
        "additive" => {
            let [r, g, b] = rgb.map(|k| (c(k) as f32 * alpha.clamp(0.0, 1.0)) as u8);
            art::additive(Color32::from_rgb(r, g, b))
        }
        "opaque" => Color32::from_rgb(c(rgb[0]), c(rgb[1]), c(rgb[2])),
        _ => Color32::from_rgba_unmultiplied(c(rgb[0]), c(rgb[1]), c(rgb[2]), a),
    };
    let mut m = tex.as_ref().map_or_else(Mesh::default, |t| Mesh::with_texture(t.id()));
    let uvs = [[uv[0], uv[1]], [uv[2], uv[1]], [uv[0], uv[3]], [uv[2], uv[3]]];
    for (p, t) in q.iter().zip(uvs) {
        let uv = if tex.is_some() { Pos2::new(t[0] / size[0].max(1.0), t[1] / size[1].max(1.0)) } else { egui::epaint::WHITE_UV };
        m.vertices.push(Vertex { pos: at(v, p[0], p[1]), uv, color });
    }
    m.indices.extend([0, 1, 2, 1, 3, 2]);
    painter.add(m);
}

/// The VS session's streak after a match `winner` won (None: drawn, 0x1DEA30): one more, at most 999, or the other side's
/// first (0x1DEA68).
pub fn streak((side, n): (usize, u32), winner: Option<usize>) -> (usize, u32) {
    match winner {
        Some(w) if w == side => (w, (n + 1).min(999)),
        Some(w) => (w, 1),
        None => (side, 0),
    }
}

/// A rectangle of the screen in one colour (fades).
/// A line of the glyph font (hud.json's `banners.glyphs`: type 2's 30 x 30 glyphs 27 apart, at `scale`) in palette
/// `palette` times `tint`, its middle at (`x`, `y`) (`x` None: the screen's).
#[allow(clippy::too_many_arguments)]
pub fn glyphs(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, hud: &Value, text: &str, palette: usize, (x, y): (Option<f32>, f32), scale: f32, tint: Color32) {
    let g = &hud["banners"]["glyphs"];
    let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    let (cw, ch, cols) = (num(&g["cell"][0]).max(1.0), num(&g["cell"][1]).max(1.0), g["columns"].as_u64().unwrap_or(6).max(1) as u32);
    // (an additive line's edges are the GS's filtered ones)
    let load = |f: &str| if tint.a() == 0 { art.pic_linear(&root.join(f).to_string_lossy()) } else { art.pic(&root.join(f).to_string_lossy()) };
    let Some((tex, [sw, sh])) = g["palettes"][palette].as_str().and_then(load) else { return };
    let (adv, gw, gh) = (27.0 * scale, 30.0 * scale, 30.0 * scale);
    let x0 = x.unwrap_or(320.0) - text.chars().count() as f32 * adv / 2.0;
    for (i, c) in text.chars().enumerate() {
        let k = u32::from(c).saturating_sub(0x20);
        if k == 0 {
            continue;
        }
        let (u, w) = ((k % cols) as f32 * cw / sw as f32, (k / cols) as f32 * ch / sh as f32);
        let uv = egui::Rect::from_min_max(Pos2::new(u, w), Pos2::new(u + cw / sw as f32, w + ch / sh as f32));
        let mx = x0 + i as f32 * adv + adv / 2.0;
        painter.image(tex.id(), egui::Rect::from_min_max(at(v, mx - gw / 2.0, y - gh / 2.0), at(v, mx + gw / 2.0, y + gh / 2.0)), uv, tint);
    }
}

/// The text printer's colours (0x22C478's %C: 0x3109D0's RGBAQ, 0x80 a texel's own), doubled as the GS does.
pub fn text_colour(id: u8) -> Color32 {
    const RGB: [[u8; 3]; 17] = [
        [0, 0, 0],
        [0, 0, 0x70],
        [0, 0x70, 0],
        [0x70, 0, 0],
        [0, 0x70, 0x70],
        [0x70, 0, 0x70],
        [0x70, 0x70, 0],
        [0x70, 0x70, 0x70],
        [0x70, 0x38, 0],
        [0x70, 0x2A, 0x2A],
        [0x30, 0x30, 0x30],
        [0x48, 0x48, 0x48],
        [0x70, 0x38, 0x38],
        [0x4D, 0x57, 0x57],
        [0x4D, 0x4E, 0x57],
        [0, 0x40, 0x40],
        [0xC8, 0x60, 0],
    ];
    let [r, g, b] = RGB.get(usize::from(id)).copied().unwrap_or([0x70; 3]).map(|c| c.saturating_mul(2));
    Color32::from_rgb(r, g, b)
}

/// TEKKEN FORCE's popup font (0x22C478's font 1): the glyph font at 0.515, palette 23 in text colour `colour`, its pen
/// at (`x`, `y`) its top left.
#[allow(clippy::too_many_arguments)]
pub fn force_text(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, hud: &Value, text: &str, (x, y): (f32, f32), colour: u8) {
    glyphs(painter, v, art, root, hud, text, 23, (Some(x + force_text_w(text) / 2.0), y + 8.0), 0.515, text_colour(colour));
}

/// A label over the fight's bars (0x22C478's font 1 at y 4, 14 a letter, added to the scene: PCSX2 t4eng30 c10, t4eng27
/// r10) in text colour `colour`, from `x` on.
#[allow(clippy::too_many_arguments)]
pub fn label(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, hud: &Value, text: &str, x: f32, colour: u8) {
    glyphs(painter, v, art, root, hud, text, 23, (Some(x + label_w(text) / 2.0), 12.6), 14.0 / 27.0, art::additive(text_colour(colour)));
}

/// [`label`]'s width of `text`.
fn label_w(text: &str) -> f32 {
    text.chars().count() as f32 * 14.0
}

/// A [`label`] in white, its middle at `x` (0x1EB230).
pub fn label_mid(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, hud: &Value, text: &str, x: f32) {
    label(painter, v, art, root, hud, text, x - label_w(text) / 2.0, 7);
}

/// Text in one of 0x22C478's big fonts, whose colour is a palette: `font` 2 (30 high, 27 a letter) or 4 (48, 41), its
/// pen from the top left (`x`, `y`) on.
#[allow(clippy::too_many_arguments)]
pub fn big_text(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, hud: &Value, text: &str, font: u8, (x, y): (f32, f32), palette: usize, alpha: f32) {
    let (adv, size) = if font == 4 { (41.0, 48.0) } else { (27.0, 30.0) };
    for (i, c) in text.chars().enumerate() {
        glyphs(painter, v, art, root, hud, c.encode_utf8(&mut [0; 4]), palette, (Some(x + adv * i as f32 + size / 2.0), y + size / 2.0), size / 30.0, Color32::from_white_alpha((alpha * 255.0) as u8));
    }
}

/// The attract demo's page over its fight (0x1FB078's table at 0x311190, the title's pictures of file 1388 added to the
/// scene): each its middle, the frames it waits and its palette's teal over its mask.
/// (a pack without the pictures in their own colours: the masks, cut at half brightness, each in its mean colour)
const DEMO_PAGE: [([f32; 2], u32, [u8; 3]); 5] =
    [([320.0, 72.0], 0, [115, 143, 145]), ([480.0, 360.0], 60, [69, 125, 128]), ([160.0, 360.0], 60, [89, 128, 126]), ([320.0, 224.0], 30, [90, 128, 126]), ([320.0, 400.0], 90, [98, 128, 128])];

/// `fought` frames into the demo's fight: how far GAME OVER (gone over 60 frames from the 300th, 0x1FB200) and each of
/// [`DEMO_PAGE`]'s pictures (in over 45) show.
fn demo_page(fought: u32) -> (f32, [f32; 5]) {
    let t = fought.saturating_sub(300);
    let ease = |n: u32, of: u32| (1.0 - (std::f32::consts::PI * n.min(of) as f32 / of as f32).cos()) / 2.0;
    (1.0 - ease(t, 60), DEMO_PAGE.map(|(_, wait, _)| ease(t.saturating_sub(wait), 45)))
}

/// The middle of the big win count's WIN: picture (0x1EB378): P1's at the left, P2's so far from the right as its digits
/// need.
fn big_wins_x(side: usize, n: u32) -> f32 {
    let cells = match n {
        ..10 => 2,
        10..100 => 3,
        _ => 4,
    };
    if side == 0 {
        78.0
    } else {
        596.0 - 34.0 * cells as f32
    }
}

/// The winner's count big at the bottom (0x1F2530): WIN: or WINS: (pictures 13 and 14 of the HUD), the digits (12's cells
/// of 34) 31 apart after it, added to the scene.
pub fn big_wins(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, hud: &Value, side: usize, n: u32) {
    let n = n.min(999);
    let cell = |k: usize, cell: Option<u32>, x: f32, y: f32| {
        let e = &hud["atlas"][k];
        let Some((tex, [w, _])) = e["file"].as_str().and_then(|f| art.pic(&root.join(f).to_string_lossy())) else { return };
        let (cw, h) = (cell.map_or(w as f32, |_| 34.0), e["size"][1].as_f64().unwrap_or(0.0) as f32);
        let u = cell.unwrap_or(0) as f32 * cw / w as f32;
        let uv = egui::Rect::from_min_max(Pos2::new(u, 0.0), Pos2::new(u + cw / w as f32, 1.0));
        painter.image(tex.id(), egui::Rect::from_min_max(at(v, x - cw / 2.0, y - h / 2.0), at(v, x + cw / 2.0, y + h / 2.0)), uv, art::additive(Color32::WHITE));
    };
    let x = big_wins_x(side, n);
    cell(if n > 1 { 14 } else { 13 }, None, x, 412.0);
    for (i, d) in n.to_string().bytes().enumerate() {
        cell(12, Some(u32::from(d - b'0')), x + 59.0 + 31.0 * i as f32, 410.0);
    }
}

/// SURVIVAL's count over the bars (0x1EB3F8: one win a space right).
pub fn wins_label(n: usize) -> String {
    if n == 1 {
        " WIN:1".to_string()
    } else {
        format!("WINS:{}", n.min(999))
    }
}

/// [`force_text`]'s width of `text`.
pub fn force_text_w(text: &str) -> f32 {
    text.chars().count() as f32 * 27.0 * 0.515
}

/// Scene 6's 3D: the projection 0x1D5EE0 (sx = 320 + 686.2423 X / Z, sy = 224 + 640.4928 Y / Z), row-vector matrices
/// (0x1D5A20 Rz Ry Rx T, the name bars' Rx Ry Rz) and the engine's sincos 0x1D4C60, whose sine has the wrong sign past pi
/// (P2's portrait turned -3.534 is so the mirror of P1's).
const FOC: f32 = 686.242_3;
const ASP: f32 = 0.933_333_3;
type M4 = [[f32; 4]; 4];
fn sincos(a: f32) -> (f32, f32) {
    const CO: [f32; 4] = [2.601_887e-6, -1.980_741_3e-4, 8.333_025_5e-3, -0.166_666_57];
    let half = std::f32::consts::FRAC_PI_2;
    let t = if a < 0.0 { a + half } else { half - a };
    let t2 = t * t;
    let c = t * (1.0 + t2 * (CO[3] + t2 * (CO[2] + t2 * (CO[1] + t2 * CO[0]))));
    let s = (1.0 - c * c).max(0.0).sqrt();
    (if a < 0.0 { -s } else { s }, c)
}
fn mul4(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}
fn translate(p: [f32; 3]) -> M4 {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [p[0], p[1], p[2], 1.0]]
}
fn rot(axis: usize, a: f32) -> M4 {
    let (s, c) = sincos(a);
    let mut m = translate([0.0; 3]);
    let (i, j) = match axis {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    };
    (m[i][i], m[i][j], m[j][i], m[j][j]) = (c, s, -s, c);
    m
}
fn obj_zyx(r: [f32; 3], p: [f32; 3]) -> M4 {
    mul4(&mul4(&mul4(&rot(2, r[2]), &rot(1, r[1])), &rot(0, r[0])), &translate(p))
}
fn obj_xyz(r: [f32; 3], p: [f32; 3]) -> M4 {
    mul4(&mul4(&mul4(&rot(0, r[0]), &rot(1, r[1])), &rot(2, r[2])), &translate(p))
}
fn xf(m: &M4, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|j| v[0] * m[0][j] + v[1] * m[1][j] + v[2] * m[2][j] + m[3][j])
}
fn project(v: [f32; 3]) -> [f32; 2] {
    let z = v[2].max(1.0);
    [320.0 + FOC * v[0] / z, 224.0 + FOC * ASP * v[1] / z]
}
/// A w x h quad (TL, TR, BL, BR; 0x1F22C8): w x h pixels at z = FOC.
fn quad3(w: f32, h: f32) -> [[f32; 3]; 4] {
    let (hw, hh) = (w / 2.0, h / ASP / 2.0);
    [[-hw, -hh, 0.0], [hw, -hh, 0.0], [-hw, hh, 0.0], [hw, hh, 0.0]]
}
/// The grid's plane, its cells 55 x 60 apart (0x30F078).
fn grid() -> M4 {
    obj_zyx([-0.327_24, 0.0, 0.0], [0.0, -13.0, 742.0])
}
fn cell_pos(c: usize) -> [f32; 2] {
    [(c % 4) as f32 * 55.0 - 82.5, (c / 4) as f32 * 60.0 - 120.0]
}
fn tile(c: usize, w: f32, h: f32) -> [[f32; 2]; 4] {
    let [x, y] = cell_pos(c);
    let m = mul4(&translate([x, y, 0.0]), &grid());
    quad3(w, h).map(|p| project(xf(&m, p)))
}
/// (the game's 0.39269: pi / 8 to five places)
const BAR_YAW: f32 = std::f32::consts::FRAC_PI_8;
const RANDOM_CELL: usize = 8;
const RING_COL: [[f32; 3]; 2] = [[192.0, 64.0, 64.0], [64.0, 64.0, 192.0]];
/// Each roster index's picture (0x329F30) and each picture's tint (0x32A0C0).
const ROSTER_IMG: [usize; 24] = [16, 17, 12, 8, 6, 13, 9, 10, 14, 3, 11, 19, 1, 15, 2, 18, 18, 5, 0, 7, 4, 20, 21, 22];
const SELECT_TINT: [[f32; 3]; 28] = [
    [150.0, 20.0, 16.0],
    [154.0, 154.0, 0.0],
    [26.0, 103.0, 171.0],
    [10.0, 142.0, 101.0],
    [0.0, 112.0, 30.0],
    [130.0, 15.0, 129.0],
    [18.0, 10.0, 240.0],
    [200.0, 22.0, 130.0],
    [121.0, 91.0, 0.0],
    [164.0, 19.0, 26.0],
    [172.0, 54.0, 6.0],
    [146.0, 146.0, 21.0],
    [114.0, 145.0, 192.0],
    [128.0, 128.0, 128.0],
    [225.0, 30.0, 24.0],
    [90.0, 0.0, 220.0],
    [15.0, 30.0, 175.0],
    [39.0, 97.0, 13.0],
    [57.0, 120.0, 0.0],
    [146.0, 146.0, 21.0],
    [90.0, 0.0, 220.0],
    [121.0, 91.0, 0.0],
    [200.0, 22.0, 130.0],
    [128.0, 128.0, 128.0],
    [225.0, 30.0, 24.0],
    [57.0, 120.0, 0.0],
    [114.0, 145.0, 192.0],
    [128.0, 128.0, 128.0],
];
/// The name bar's box (304 x 30 x 30), its faces, the plate on its front, its gloss and shadow.
const BOX: [[f32; 3]; 8] =
    [[-152.0, -15.0, 15.0], [152.0, -15.0, 15.0], [-152.0, -15.0, -15.0], [152.0, -15.0, -15.0], [-152.0, 15.0, 15.0], [152.0, 15.0, 15.0], [-152.0, 15.0, -15.0], [152.0, 15.0, -15.0]];
const FACES: [[usize; 4]; 6] = [[0, 1, 4, 5], [4, 5, 6, 7], [0, 1, 2, 3], [0, 2, 4, 6], [3, 1, 7, 5], [2, 3, 6, 7]];
const PLATE: [[f32; 3]; 4] = [[-92.0, -11.5, -15.0], [92.0, -11.5, -15.0], [-92.0, 11.5, -15.0], [92.0, 11.5, -15.0]];
const SHADOW: [[f32; 3]; 4] = [[-228.0, 46.0, 22.5], [228.0, 46.0, 22.5], [-228.0, 46.0, -22.5], [228.0, 46.0, -22.5]];
const GLOSS: [[f32; 3]; 4] = [[-152.0, 46.0, 22.5], [152.0, 46.0, 22.5], [-152.0, 46.0, -22.5], [152.0, 46.0, -22.5]];

/// Select the other side of the target if its name would run off the picture.
/// The projection uses the same 640 units at 4:3 on both standard and wide screens.
pub(crate) fn force_label_side(preferred: f32, anchor: f32, width: f32, aspect: f32) -> f32 {
    let edge = 240.0 * aspect - 6.0;
    if (anchor - 320.0) * preferred + width > edge {
        -preferred
    } else {
        preferred
    }
}

/// `line`'s width in help font `f`'s advances (a space 8).
/// The song of `m` (front.json's `music`): its file, back to its loop point at its end where it has one.
fn song_track(root: &Path, m: &Value) -> Option<Track> {
    let at = m["loop_start"].as_f64();
    m["file"].as_str().map(|f| Track { looped: at.is_some(), loop_at: at.unwrap_or(0.0), ..Track::plain(&root.join(f), false) })
}

/// The files of a list of pictures.
fn files(pictures: &Value) -> Vec<String> {
    pictures.as_array().into_iter().flatten().filter_map(|p| p["file"].as_str().map(str::to_string)).collect()
}

fn text_width(f: &Value, line: &str) -> f32 {
    line.chars().map(|c| if c == ' ' { 8.0 } else { f["advance"][u32::from(c) as usize].as_f64().unwrap_or(0.0) as f32 }).sum()
}

fn fill(painter: &egui::Painter, v: &art::Screen, rgb: [u8; 3], alpha: f32) {
    if alpha > 0.0 {
        // (a wider window's sides too: they show the scene or the frame's smoke, else are black)
        let window = egui::Rect::from_min_max(at(v, 0.0, 0.0), at(v, 640.0, 448.0)).union(painter.ctx().content_rect());
        let mut painter = painter.clone();
        painter.set_clip_rect(window);
        painter.rect_filled(window, 0.0, Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (alpha.clamp(0.0, 1.0) * 255.0) as u8));
    }
}

/// Node `id` of `l` as the sprite engine draws it (0x235A50: orthographic 1:1, px = 320 + X, py = 224 - Y; menu.js
/// `sprite`): the two corners through the matrix, the picture's texels between theirs, the corners' colour.
/// Picture `k` of `l` over the rectangle `r` (x0, y0, x1, y1) as it is.
fn sprite_picture(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, l: &Layout, k: i32, r: [f32; 4]) {
    let Some(p) = usize::try_from(k).ok().and_then(|k| l.pictures.get(k)) else { return };
    let [x0, y0, x1, y1] = r;
    quad(painter, v, art, root, Some((&p.file, p.size)), [[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [0.0, 0.0, p.size[0], p.size[1]], [128.0; 3], 1.0, "alpha");
}

/// How much a wide window stretches the 640-wide screen about its middle (1: none).
fn stretch(painter: &egui::Painter, v: &art::Screen) -> f32 {
    (painter.ctx().content_rect().width() / v.rect.width()).max(1.0)
}

fn sprite(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, l: &Layout, id: i32, look: Look) {
    let Some(n) = l.nodes.get(&id) else { return };
    let mut m = n.m;
    m[3][0] += look.dx;
    m[3][1] -= look.dy;
    if let Some(s) = look.sy {
        m[1][1] *= s;
    }
    let p = n.verts.map(|c| [320.0 + c.x * m[0][0] + c.y * m[1][0] + m[3][0], 224.0 - (c.x * m[0][1] + c.y * m[1][1] + m[3][1])]);
    let (x0, x1, y0, y1) = (p[0][0].min(p[1][0]), p[0][0].max(p[1][0]), p[0][1].min(p[1][1]), p[0][1].max(p[1][1]));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let [a, b] = n.verts;
    // (each corner keeps its texel: a node whose corners run the other way is drawn mirrored)
    let (left, top) = (if p[0][0] <= p[1][0] { [a, b] } else { [b, a] }, if p[0][1] <= p[1][1] { [a, b] } else { [b, a] });
    let mut uv = [left[0].u, top[0].v, left[1].u, top[1].v];
    let (mut x0, mut x1) = (x0, x1);
    let mut painter = painter.clone();
    if look.wide {
        let k = stretch(&painter, v);
        (x0, x1) = (320.0 + (x0 - 320.0) * k, 320.0 + (x1 - 320.0) * k);
        painter.set_clip_rect(painter.ctx().content_rect());
    }
    match look.cut {
        Some(k) if k >= 0.0 => {
            x1 = x0 + (x1 - x0) * k;
            uv[2] = uv[0] + (uv[2] - uv[0]) * k;
        }
        Some(k) => {
            x0 = x1 - (x1 - x0) * -k;
            uv[0] = uv[2] - (uv[2] - uv[0]) * -k;
        }
        None => {}
    }
    let c = look.color.unwrap_or(a.rgba);
    let rgb = [c[0], c[1], c[2]].map(|x| (x * 256.0).trunc().min(255.0));
    let alpha = (c[3] * 256.0 * look.alpha.unwrap_or(1.0)).trunc().clamp(0.0, 255.0) / 128.0;
    let image = look.image.unwrap_or(n.image);
    let Some(pic) = usize::try_from(image).ok().and_then(|k| l.pictures.get(k)) else { return };
    quad(&painter, v, art, root, Some((&pic.file, pic.size)), [[x0, y0], [x1, y0], [x0, y1], [x1, y1]], uv, rgb, alpha, &n.blend);
}

/// PRACTICE's fight HUD (Europe's file 1389, the layout gp-0x5084 that 0x24E120 draws): the DAMAGE line, WALL HIT, the
/// combo's line and the move names (in the help font, front.json's `font`).
pub struct PracticeHud(Layout, Value, std::path::PathBuf);

impl PracticeHud {
    pub fn load(root: &Path) -> Self {
        let front: Value = tekken_sim::data::load(&root.join("t4/front/front.json")).unwrap_or_default();
        Self(Layout::load(root, "t4/front/practice_hud.json"), front["font"].clone(), root.to_path_buf())
    }

    /// The combo's line while it shows (0x24E120 with +0x2EC): from 2 hits the hits' digits (nodes 180, 181: units first,
    /// the tens while what is left is not 0) and HITS (182), then the damage's (190-192) and DAMAGE (193), each digit a
    /// picture of the offscreen strip 300-309 (0x1CE8A50).
    pub fn combo(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, combo: &tekken_sim::t4::Combo) {
        let l = &self.0;
        if combo.frames > 0 {
            let (hits, damage) = combo.shown;
            let lines: &[(i32, u32, i32, usize)] = if hits >= 2 { &[(180, hits, 182, 2), (190, damage, 193, 3)] } else { &[(190, damage, 193, 3)] };
            for &(first, mut n, word, digits) in lines {
                for k in 0..digits {
                    if k == 0 || n != 0 {
                        let image = l.nodes.get(&(300 + (n % 10) as i32)).map(|d| d.image);
                        sprite(painter, v, art, root, l, first + k as i32, Look { image, ..Look::default() });
                    }
                    n /= 10;
                }
                sprite(painter, v, art, root, l, word, Look::default());
            }
        }
    }

    /// ATTACK DATA by numbers: the damage each side has taken in all (nodes 110-114 and 130-134, units first) on its label
    /// (100, 101 and 120, 121).
    pub fn totals(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, totals: [i32; 2]) {
        let l = &self.0;
        for (label, mut n) in [(100, totals[0]), (120, totals[1])] {
            for k in 0..5 {
                let image = l.nodes.get(&(290 + n % 10)).map(|d| d.image);
                sprite(painter, v, art, root, l, label + 10 + k, Look { image, ..Look::default() });
                n /= 10;
            }
            for id in [label, label + 1] {
                sprite(painter, v, art, root, l, id, Look::default());
            }
        }
    }

    /// COMMAND CAPTURE's lines (0x24E644): its name (node 210), how to record (220-224) and, with a recording, to play it
    /// (230-234); recording or playing, how to stop (310, 231, 233) and which of the two blinking in the first line (220, 230),
    /// 48 frames of 64; its end when it ran full (220, 225).
    pub fn capture(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, c: &tekken::t4::capture::Capture, frame: usize) {
        use tekken::t4::capture::Tape;
        let l = &self.0;
        let draw = |ids: &[i32]| ids.iter().for_each(|&id| sprite(painter, v, art, root, l, id, Look::default()));
        // (a node at another's place)
        let at = |id: i32, place: i32| {
            let ([x, y], [px, py]) = (centre(l, id), centre(l, place));
            sprite(painter, v, art, root, l, id, Look { dx: px - x, dy: py - y, ..Look::default() });
        };
        let lit = frame & 0x30 != 0;
        draw(&[210]);
        if c.tape == Tape::Still && !c.looping {
            match c.full {
                0 => draw(&[220, 221, 222, 223, 224]),
                _ if lit => draw(&[220, 225]),
                _ => {}
            }
            if c.full == 0 && c.kept() {
                draw(&[230, 231, 232, 233, 234]);
            }
            return;
        }
        at(310, 230);
        draw(&[231, 233]);
        match c.tape {
            Tape::Recording if lit => draw(&[220]),
            Tape::Playing | Tape::Still if lit => at(230, 220),
            _ => {}
        }
    }

    /// A personal combo recording (0x24E5E4): STOP : SELECT.
    pub fn recording(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path) {
        let l = &self.0;
        [221, 223].into_iter().for_each(|id| sprite(painter, v, art, root, l, id, Look::default()));
        // (STOP in the first line's place, as COMMAND CAPTURE's)
        let ([x, y], [px, py]) = (centre(l, 310), centre(l, 220));
        sprite(painter, v, art, root, l, 310, Look { dx: px - x, dy: py - y, ..Look::default() });
    }

    /// DEFENSIVE TRAINING's line (0x24E548): with nothing picked where to pick, else SELECT and START, or STOP while it runs
    /// (0x24E5A0: on COMMAND CAPTURE's first line).
    pub fn defence(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, text: Option<&str>, running: bool) {
        let l = &self.0;
        if let Some(text) = text {
            return font_text(painter, v, art, &self.2, &self.1, text, (36.0, 361.0), 1.0, 7, |_, _, _| 0.0);
        }
        [221, 223].into_iter().for_each(|id| sprite(painter, v, art, root, l, id, Look::default()));
        let word = if running { 310 } else { 230 };
        let ([x, y], [px, py]) = (centre(l, word), centre(l, 220));
        sprite(painter, v, art, root, l, word, Look { dx: px - x, dy: py - y, ..Look::default() });
    }

    /// DAMAGE (node 140, its brackets 141), the damage's digits (160-162, units first) and the percent's (150-152), each
    /// a digit picture of the offscreen strip 290-299; a digit past the units only while what is left is not 0.
    /// COUNTER, CLEAN and WALL HIT (nodes 170-172) while their `lines` run (0x24E4F4: +0x300, +0x304, +0x630).
    pub fn draw(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, (damage, percent): (u32, u32), lines: [bool; 3]) {
        let l = &self.0;
        for (id, _) in (170..).zip(lines).filter(|l| l.1) {
            sprite(painter, v, art, root, l, id, Look::default());
        }
        for id in [140, 141] {
            sprite(painter, v, art, root, l, id, Look::default());
        }
        for (first, mut n) in [(160, damage), (150, percent)] {
            for k in 0..3 {
                if k == 0 || n != 0 {
                    let image = l.nodes.get(&(290 + (n % 10) as i32)).map(|d| d.image);
                    sprite(painter, v, art, root, l, first + k, Look { image, ..Look::default() });
                }
                n /= 10;
            }
        }
    }

    /// The levels at the hits (0x237A70): group `kind`'s ring (node 240 + 10 kind), burst (+1) and label (+2) about the
    /// hit point on the screen (`project`: 640 x 448), each turned and scaled by [`Mark::look`], the ring's and burst's
    /// alpha x 0.3 when guarded (gp-0x7334).
    pub fn marks(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, marks: &[tekken::t4::Mark], project: impl Fn(glam::Vec3) -> Option<[f32; 2]>) {
        let l = &self.0;
        for m in marks {
            let Some([x, y]) = project(m.at / tekken::UNITS) else { continue };
            for (j, (scale, alpha, turn)) in m.look().into_iter().enumerate() {
                let Some(n) = l.nodes.get(&(240 + 10 * m.kind as i32 + j as i32)) else { continue };
                let Some(pic) = usize::try_from(n.image).ok().and_then(|k| l.pictures.get(k)) else { continue };
                // (the corners' texels are not the node's: its first corner's place is its half size)
                let (hw, hh, (s, c)) = (n.verts[0].x.abs() * scale, n.verts[0].y.abs() * scale, turn.sin_cos());
                let q = [[-hw, hh], [hw, hh], [-hw, -hh], [hw, -hh]].map(|[a, b]| [x + a * c - b * s, y - (a * s + b * c)]);
                let rgba = n.verts[0].rgba;
                let dim = if m.guarded && j < 2 { 0.3 } else { 1.0 };
                let alpha = rgba[3] * 256.0 / 128.0 * alpha * dim;
                quad(painter, v, art, root, Some((&pic.file, pic.size)), q, [0.0, 0.0, pic.size[0], pic.size[1]], [rgba[0], rgba[1], rgba[2]].map(|c| c * 256.0), alpha, &n.blend);
            }
        }
    }
}

/// HIT ANALYSIS's light (0x30B2C0..0x30B340): the arena's directions, dark blue or, for one that no command can move,
/// white.
pub fn analysis_light(arena: kumite_sdk::gpu::StageLight, frozen: bool) -> kumite_sdk::gpu::StageLight {
    let (ambient, lit) = if frozen { ([32.0; 3], [140.0; 3]) } else { ([16.0, 16.0, 32.0], [32.0, 32.0, 64.0]) };
    let [ambient, lit] = [ambient, lit].map(|c| glam::Vec3::from(c) / 128.0);
    kumite_sdk::gpu::StageLight { ambient, key: lit, more: arena.more.map(|m| m.map(|(_, dir)| (lit, dir))), ..arena }
}

/// The middle of node `id`'s rectangle on the 640 x 448 screen.
fn centre(l: &Layout, id: i32) -> [f32; 2] {
    let [x0, y0, x1, y1] = corners(l, id);
    [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
}

/// A node's picture's rectangle on the screen (x0, y0, x1, y1), top left first.
fn corners(l: &Layout, id: i32) -> [f32; 4] {
    let Some(n) = l.nodes.get(&id) else { return [320.0, 224.0, 320.0, 224.0] };
    let m = n.m;
    let p = n.verts.map(|c| [320.0 + c.x * m[0][0] + c.y * m[1][0] + m[3][0], 224.0 - (c.x * m[0][1] + c.y * m[1][1] + m[3][1])]);
    [p[0][0].min(p[1][0]), p[0][1].min(p[1][1]), p[0][0].max(p[1][0]), p[0][1].max(p[1][1])]
}

/// The edge of TEAM BATTLE's portrait frames left showing round EXTRA FIGHTERS' faces (by eye, as the cast's pictures).
const FRAME_EDGE: f32 = 3.0;

/// Node `id`'s rectangle moved `d` on the screen (as [`sprite`]'s `Look` moves it).
fn shifted(l: &Layout, id: i32, [dx, dy]: [f32; 2]) -> [f32; 4] {
    let [x0, y0, x1, y1] = corners(l, id);
    [x0 + dx, y0 + dy, x1 + dx, y1 + dy]
}

/// A whole picture (pictures/: EXTRA FIGHTERS' faces) on the rectangle [x0, y0, x1, y1], its colour `rgb` (128 = 1).
fn picture(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, file: &str, [x0, y0, x1, y1]: [f32; 4], rgb: f32) {
    quad(painter, v, art, root, Some((file, [1.0; 2])), [[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [0.0, 0.0, 1.0, 1.0], [rgb; 3], 1.0, "alpha");
}

/// The roster index cell `cell` shows (RANDOM: the pack's open fighters in turn, by the frame).
fn roster_of(fighters: &[Option<usize>], open: u32, cell: usize, frame: u32) -> usize {
    if cell >= 20 {
        return EXTRA_ROSTER + cell - 20;
    }
    CELL_ROSTER.get(cell).copied().flatten().unwrap_or_else(|| {
        let all: Vec<usize> = CELL_ROSTER.iter().flatten().copied().filter(|&r| open & 1 << r != 0 && fighters.get(r).copied().flatten().is_some()).collect();
        all.get(frame as usize / 3 % all.len().max(1)).copied().unwrap_or(0)
    })
}

/// The first cell of the page the select shows: the first side's still choosing, else the first side's.
fn grid_page(sides: &[Side; 2], on: [bool; 2]) -> usize {
    let shown = || sides.iter().zip(on).filter(|s| s.1).map(|s| s.0);
    shown().find(|s| s.phase == 0).or_else(|| shown().next()).map_or(0, |s| s.cell / 20 * 20)
}

/// EXTRA FIGHTERS' page is on in `mode`'s select (and the ladders' CPU draws them too).
/// shortcut: not STORY BATTLE (its stories are the T4 cast's) nor TRAINING / TEKKEN FORCE / TAG BRAWL yet
fn extras_on(p: &Progress, mode: Mode) -> bool {
    p.options.extra_fighters && matches!(mode, Mode::Vs | Mode::Practice | Mode::Arcade | Mode::TimeAttack | Mode::Team | Mode::Survival)
}

/// The VS screen's frames from its leaving to the fight (black over 16 and 15).
const VS_LEAVE: u32 = 31;

/// Is cell `cell` a fighter not open yet?
fn locked(open: u32, cell: usize) -> bool {
    CELL_ROSTER.get(cell).copied().flatten().is_some_and(|r| open & 1 << r == 0)
}

/// The stage picker's entries open with the save's stages `earned` ([`Progress::stages`]; 0x1EA1F0).
fn stages_open(earned: u32) -> Vec<usize> {
    let all = crate::save::unlock_all_characters();
    (0..STAGES.len()).filter(|&i| i < OPEN_STAGES || all || earned & 1 << STAGES[i].0 != 0).collect()
}

/// The stage picker's entry `i` as it shows on `frame` (RANDOM: one of the `open` ones, a frame each in turn).
fn shown_stage(i: usize, frame: u32, open: &[usize]) -> usize {
    if i == RANDOM_STAGE {
        open.get(frame as usize % open.len().max(1)).copied().unwrap_or(0)
    } else {
        i.min(STAGES.len() - 1)
    }
}

/// The side that picks the stage: the VS session's last loser, `streak` its last winner's; P1 before a win, against the
/// CPU and in the other modes.
fn picker(mode: Mode, streak: (usize, u32), cpu: bool) -> usize {
    usize::from(mode == Mode::Vs && !cpu && streak.1 > 0 && streak.0 == 0)
}

/// The stage picker (0x1E34D0): its entry, that stage's area, whether it is taken, and the picture sliding off since
/// the last step (the stage, its area, the way, the frames: 12 of them).
#[derive(Clone, Copy)]
struct StagePick {
    i: usize,
    area: usize,
    set: bool,
    wipe: Option<(usize, usize, Way, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// MODE SELECT's items (table 0x30D4C8): name, needs two pads, help text, separator / label / bullet / picture nodes.
const ITEMS: [(&str, bool, usize, [i32; 4]); 14] = [
    ("STORY BATTLE", false, 0, [100, 200, 400, 500]),
    ("ARCADE", false, 1, [101, 201, 401, 501]),
    ("VS BATTLE", true, 3, [102, 202, 402, 502]),
    ("TEAM BATTLE", false, 4, [103, 203, 403, 503]),
    ("SURVIVAL", false, 5, [104, 204, 404, 504]),
    ("PRACTICE", false, 6, [105, 205, 405, 505]),
    ("TRAINING", false, 7, [106, 206, 406, 506]),
    ("TEKKEN FORCE", false, 8, [107, 207, 407, 507]),
    ("OPTIONS", false, 9, [108, 208, 408, 508]),
    // (listed once open, [`Front::theater_open`])
    ("THEATER", false, 10, [109, 209, 409, 509]),
    // (reached with right on ARCADE)
    ("TIME ATTACK", false, 2, [-1, 211, -1, 511]),
    // (OpenKumite's own, reached with right on VS BATTLE: its picture and help)
    ("TAG BRAWL", false, 3, [-1, -1, -1, 502]),
    ("ONLINE", false, 3, [-1, -1, -1, 503]),
    ("REPLAYS", false, 3, [-1, -1, -1, 504]),
];
/// [`ITEMS`]' row of `name`.
fn item(name: &str) -> usize {
    ITEMS.iter().position(|i| i.0 == name).unwrap_or(0)
}

/// TEKKEN FORCE's stages (arenas 12..15) and their bosses (PCSX2 t4force1: P2's character, +0x40, at each stage; the
/// ending's CAST): the first P2's pick at the select (0x1DF3A8: its RANDOM record, 0x1E33B0 drawing from [`FORCE_POOL`]
/// for the CPU's side), then Kuma, Kazuya, Heihachi (the pack's fighters 11, 14, 13).
pub const FORCE_STAGES: [(usize, Option<usize>); 4] = [(12, None), (13, Some(11)), (14, Some(14)), (15, Some(13))];
/// The stages' bosses' costume masks (0x310240 through 0x358DE8: the drawn one, Kuma and Kazuya 0 or 1, Heihachi 1).
const FORCE_MASKS: [u8; 4] = [3, 3, 3, 2];
/// 0x1E33B0's list for the CPU's side (0x30FE10: all but Kuma, Heihachi and Kazuya).
const FORCE_POOL: [usize; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 16, 17];
/// ALL STAGE CLEAR (0x2649E8's states 15 to 24): a line each 32 frames after the first 31 (its title, the four stages, the
/// total), 1801 frames more; then black over 33 frames, gone after 60.
const FORCE_LINE: u32 = 32;
const FORCE_TOTAL: u32 = 31 + 5 * FORCE_LINE;
const FORCE_ALL_FRAMES: u32 = FORCE_TOTAL + 1801;
const FORCE_LEAVE: u32 = 60;
/// The clear's points a count of each (0x2DECF8: a second left, a percent of life, then an item of each kind: LIFE UP
/// small, medium, large, CHARGE, BONUS).
const FORCE_POINTS: [u32; 7] = [100, 100, 10, 30, 50, 100, 7650];

pub(crate) fn force_bonus(score: u32, (frames_left, health, full, [a, b, c, d, e]): (u32, i32, i32, [u32; 5])) -> (u32, [u32; 7]) {
    let left = [frames_left / 60, (health.max(0) * 100 / full.max(1)) as u32, a, b, c, d, e];
    let total = left.iter().zip(FORCE_POINTS).map(|(n, p)| n * p).sum::<u32>();
    ((score + total).min(999_999), left)
}

/// STAGE n CLEAR's item rows (kind, count) of the counts so far: LIFE UP's three and CHARGE, BONUS when one was taken
/// (`all` the whole counts; 0x264AF0).
fn force_rows(got: [u32; 7], all: [u32; 7]) -> impl Iterator<Item = (usize, u32)> {
    (0..5).filter(move |&k| k < 4 || all[2 + k] > 0).map(move |k| (k, got[2 + k]))
}

/// TEKKEN FORCE's fresh record (PCSX2 t4force1: 30000 by each character's initials).
const FORCE_FRESH: u32 = 30000;
/// TEKKEN FORCE's rows in [`Front::record_rows`]' pages.
const FORCE_ROWS: usize = 4;
/// The records scene's TEKKEN FORCE page in [`RECORD_PAGES`] (after the run alone, not in the attract's turn).
const FORCE_PAGE: usize = 3;

/// TEKKEN FORCE's run: P1's roster index, fighter and button, the stage (0..4), each cleared stage's total, the score
/// carried into the stage, the first stage's boss (drawn at the start), the players in (OpenKumite's co-op), each
/// cleared stage's CAST (its boss's name and the move that felled it, each fallen soldier's name and move).
#[derive(Clone, Debug)]
pub struct ForceRun {
    pub player: usize,
    pub fighter: usize,
    pub button: u8,
    pub stage: usize,
    pub totals: Vec<u32>,
    pub score: u32,
    boss: usize,
    /// Each stage's boss's costume, drawn at the run's start ([`FORCE_MASKS`]).
    costumes: [usize; 4],
    pub players: usize,
    /// Physical pad order carried to the next local stage, including out-of-order joins.
    pub seats: [usize; 4],
    cast: Vec<(String, Option<String>, Vec<(String, Option<String>)>)>,
}
/// MODE SELECT's TIME ATTACK and THEATER in [`ITEMS`].
const TIME_ATTACK_ITEM: usize = 10;
const THEATER_ITEM: usize = 9;
/// TAG BRAWL (OpenKumite's own mode: Tekken 3's four slots, [`crate::tagrun::TagSelect`], with Tekken 4's fighters) in
/// [`ITEMS`], beside VS BATTLE as TIME ATTACK is beside ARCADE.
const BRAWL_ITEM: usize = 11;
const ONLINE_ITEM: usize = 12;
const REPLAYS_ITEM: usize = 13;
/// MODE SELECT's row of an item (TIME ATTACK ARCADE's, TAG BRAWL VS BATTLE's).
fn mode_row(item: usize) -> usize {
    match item {
        TIME_ATTACK_ITEM => 1,
        BRAWL_ITEM => 2,
        ONLINE_ITEM => 3,
        REPLAYS_ITEM => 4,
        c => c,
    }
}
/// TAG BRAWL's slash a row below TIME ATTACK's and its name's middle (640 x 448, by eye after VS BATTLE's).
const BRAWL_DY: f32 = 24.0;
const BRAWL_X: f32 = 262.0;
const BRAWL_Y: f32 = 141.0;
/// The top of TAG BRAWL's setup's slots (640 x 448, below the menu frame's bar).
const SLOT_Y: f32 = 76.0;
/// TAG BRAWL's modes.
const BRAWL_MODES: [crate::tagrun::TagMode; 2] = [crate::tagrun::TagMode::Teams, crate::tagrun::TagMode::Free];
/// The cursor's colour 0x32D8F0, the others' 0x32D900.
const SEL: [f32; 4] = [0.784, 0.376, 0.0, 0.5];
const NORM: [f32; 4] = [0.5, 0.5, 0.5, 0.5];
/// The menus' colour sets (0x32C5F0, picked by 0x24D508): the frame's smoke, its bar, the pause's highlight: STORY's and
/// MODE SELECT's, then ARCADE's, VS's, TEAM's, SURVIVAL's, PRACTICE's, TRAINING's, FORCE's and OPTIONS'.
const SCHEMES: [[[f32; 4]; 3]; 9] = [
    [[0.3594, 0.3594, 0.4375, 0.5], [0.3125, 0.3125, 0.3125, 0.5], [0.3438, 0.3438, 0.4688, 0.5]],
    [[0.25, 0.4062, 0.5, 0.5], [0.0, 0.3125, 0.625, 0.5], [0.0781, 0.2344, 0.4688, 0.5]],
    [[0.4688, 0.3438, 0.3438, 0.5], [0.625, 0.1562, 0.1562, 0.5], [0.4688, 0.1562, 0.1562, 0.5]],
    [[0.4688, 0.375, 0.3125, 0.5], [0.625, 0.2188, 0.0938, 0.5], [0.4688, 0.2344, 0.0781, 0.5]],
    [[0.3438, 0.4688, 0.3438, 0.5], [0.1562, 0.625, 0.1562, 0.5], [0.1562, 0.4688, 0.1562, 0.5]],
    [[0.4375, 0.4375, 0.2812, 0.5], [0.4375, 0.4375, 0.0938, 0.5], [0.3906, 0.3906, 0.0, 0.5]],
    [[0.4062, 0.3125, 0.4375, 0.5], [0.3125, 0.0938, 0.5312, 0.5], [0.1953, 0.1172, 0.4688, 0.5]],
    [[0.3438, 0.3125, 0.5, 0.5], [0.2812, 0.1406, 0.5625, 0.5], [0.1562, 0.0781, 0.5469, 0.5]],
    [[0.3125, 0.3125, 0.5312, 0.5], [0.1562, 0.1562, 0.625, 0.5], [0.1562, 0.1562, 0.4688, 0.5]],
];
const SMOKE: [f32; 4] = SCHEMES[0][0];
const BAR: [f32; 4] = SCHEMES[0][1];
const OPTIONS_SMOKE: [f32; 4] = SCHEMES[8][0];
const OPTIONS_BAR: [f32; 4] = SCHEMES[8][1];
/// The records scene's pages (0x1FE190: table 0x311338 from gp-0x624C, 5 its end): TIME ATTACK, GREATEST SURVIVORS,
/// CHARACTER USAGE, each its title and subtracted bar (file 528's pictures; 0x1FC508 by gp-0x523C).
/// Then TEKKEN FORCE's (its title 10, its bar by eye on PCSX2 t4force1: purple).
const RECORD_PAGES: [(usize, usize); 4] = [(6, 3), (5, 2), (7, 4), (10, 2)];
/// The scene's fade in and out (0x1FE128 / 0x1FE1E8: 60 frames).
const RECORDS_FADE: u32 = 60;
/// Each character block's portrait in [`RECORD_FACES`] (PAUL .. COMBOT, as [`INITIALS`]).
const BLOCK_FACE: [usize; 19] = [9, 17, 7, 16, 2, 11, 1, 5, 13, 10, 3, 0, 14, 15, 8, 20, 12, 6, 18];
/// CHARACTER USAGE's bars' colours by character block (0x32CA40 by 0x24FBE0's index, the block's own here).
const BAR_COLOURS: [[u8; 3]; 19] = [
    [150, 20, 16],
    [154, 154, 0],
    [26, 103, 171],
    [10, 142, 101],
    [0, 112, 30],
    [130, 15, 129],
    [18, 10, 240],
    [200, 22, 130],
    [121, 91, 0],
    [164, 19, 26],
    [172, 54, 6],
    [146, 146, 21],
    [114, 145, 192],
    [128, 128, 128],
    [225, 30, 24],
    [90, 0, 220],
    [15, 30, 175],
    [39, 97, 13],
    [57, 120, 0],
];
/// TIME ATTACK's fresh record (0x1EA520: 99'00"00).
const TIME_FRESH: u32 = 99 * 60 * 100;
/// The records' portraits' characters (file 1409's pictures 2-25; their names 26-48, KUMA's 54).
/// (its name plate's picture in the records page: FORCE's the last, after EDDY's)
fn face_plate(face: usize) -> i32 {
    match face {
        0 => 54,
        19 => 48,
        20.. => 24 + face as i32,
        _ => 25 + face as i32,
    }
}
/// The fight's name plate of each of [`RECORD_FACES`] (0x24FBB0's numbers, FORCE none).
const FACE_NAME: [usize; 24] = [11, 6, 4, 10, 15, 7, 17, 2, 14, 0, 9, 5, 16, 8, 12, 13, 3, 1, 18, 24, 20, 19, 22, 21];
/// How far left of x 237 the records scene centres each name plate (0x311350): its letters from the portrait's left.
const NAME_LEFT: [f32; 23] = [35.0, 40.0, 46.0, 38.0, 0.0, 37.0, 4.0, 25.0, 15.0, 46.0, 32.0, 34.0, 29.0, 15.0, 22.0, 42.0, 29.0, 20.0, 19.0, 26.0, 25.0, 35.0, 26.0];
const RECORD_FACES: [&str; 24] = [
    "KUMA",
    "HWOARANG",
    "YOSHIMITSU",
    "JULIA",
    "LEE",
    "XIAOYU",
    "MARDUK",
    "LEI",
    "KAZUYA",
    "PAUL",
    "JIN",
    "NINA",
    "STEVE",
    "CHRISTIE",
    "BRYAN",
    "HEIHACHI",
    "KING",
    "LAW",
    "COMBOT",
    "FORCE",
    "VIOLET",
    "PANDA",
    "MIHARU",
    "EDDY",
];
/// A battle's box beside its names (nodes 2011-2014), PCSX2's brightness.
const PANEL: f32 = 0.62;
/// TRAINING's RESULTS initials' blue (PCSX2, by eye).
const INITIALS_BLUE: [f32; 4] = [0.2, 0.2, 0.9, 0.5];
/// TEAM BATTLE's blue (its PLAYERS ON TEAM line, the layout's nodes 1200 / 1202).
const TEAM_BLUE: [f32; 4] = [0.0, 0.38, 0.78, 0.5];

/// The modes this front end plays (the others are listed, not entered yet: PLAN.md phase 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// STORY BATTLE: ARCADE's ladder by the character's story (pages, fights, its ending movie).
    Story,
    Arcade,
    TimeAttack,
    Vs,
    Practice,
    /// SURVIVAL (0x2A9878 = 6): one round a fight against the CPU till P1 loses, its health carried over.
    Survival,
    /// TEAM BATTLE (0x2A9878 = 4): P1's team of 1-8 against the CPU's as many, one round a battle, the winner staying.
    Team,
    /// TRAINING (0x2A9878 = 8): PRACTICE's select and dummy, P1 doing its drill's COMMAND LIST rows against the clock.
    Training,
    /// The attract demo: the CPU on both sides.
    Demo,
    /// TEKKEN FORCE (0x2A9878 = 9): P1 through a stage's soldiers to its boss ([`crate::rules::t4::force`]).
    Force,
    /// THEATER's EMBU (0x2A9878 = 10) and which of its two: Jin alone ([`crate::rules::t4::embu`]).
    Embu(usize),
}

impl Mode {
    /// The game's own number of it (0x2A9878).
    pub fn number(self) -> i32 {
        match self {
            Mode::Arcade => 0,
            Mode::Demo => 1,
            Mode::Story => 2,
            Mode::Vs => 3,
            Mode::Team => 4,
            Mode::TimeAttack => 5,
            Mode::Survival => 6,
            Mode::Practice => 7,
            Mode::Training => 8,
            Mode::Force => 9,
            Mode::Embu(_) => 10,
        }
    }

    /// Its screens' smoke, bar and pause colours ([`SCHEMES`], the switch 0x24D568).
    fn scheme(self) -> [[f32; 4]; 3] {
        SCHEMES[match self {
            Mode::Story => 0,
            Mode::Arcade | Mode::Demo | Mode::TimeAttack | Mode::Embu(_) => 1,
            Mode::Vs => 2,
            Mode::Team => 3,
            Mode::Survival => 4,
            Mode::Practice => 5,
            Mode::Training => 6,
            Mode::Force => 7,
        }]
    }

    /// ARCADE, TIME ATTACK, STORY BATTLE and SURVIVAL: P1 alone against the CPU, fight after fight.
    pub fn ladder(self) -> bool {
        matches!(self, Mode::Arcade | Mode::TimeAttack | Mode::Story | Mode::Survival | Mode::Team)
    }

    /// The select's P1 side alone: the ladders and TEKKEN FORCE.
    pub fn solo(self) -> bool {
        self.ladder() || self == Mode::Force
    }

    /// Full health (0x1972D8: +0x6C0 = 165 x the mode's percent of 0x30AAB8 / 100; SURVIVAL 112, TEAM BATTLE 136: PCSX2
    /// t4eng27's 224), 16.16: SURVIVAL's 184.8, TEAM BATTLE's 224.4.
    fn full_exact(self) -> i32 {
        let percent = match self {
            Mode::Survival => 112,
            Mode::Team => 136,
            // (PCSX2 t4eng28: 264; TEKKEN FORCE's STAGE 1 CLEAR, t4force1: 231 of 264 its 87 %)
            Mode::Training | Mode::Force => 160,
            _ => 100,
        };
        (tekken_sim::t4::HEALTH << 16) / 100 * percent + (tekken_sim::t4::HEALTH << 16) % 100 * percent / 100
    }

    /// Full health in the rules' whole points ([`whole`]).
    pub fn full_health(self) -> i32 {
        whole(self.full_exact())
    }

    /// The rounds to win a match (SURVIVAL: one, its FINAL ROUND; TEAM BATTLE: one a battle).
    pub fn rounds(self) -> u32 {
        if matches!(self, Mode::Survival | Mode::Team) {
            1
        } else {
            tekken::t4::ROUNDS_TO_WIN
        }
    }
}

/// SURVIVAL's CPU (0x1C30E8, mode 6: table 0x2B5918): the first row whose wins reach the run's, its difficulty (on an
/// even draw at most 1) and its stage drawn from lo..=hi.
const SURVIVAL_CPU: [(u32, usize, usize, usize); 15] = [
    (4, 0, 0, 3),
    (9, 1, 2, 4),
    (14, 1, 3, 7),
    (19, 2, 2, 4),
    (29, 2, 3, 7),
    (39, 3, 3, 7),
    (49, 3, 4, 7),
    (54, 3, 5, 7),
    (59, 3, 6, 7),
    (64, 3, 7, 7),
    (74, 4, 3, 7),
    (99, 4, 5, 7),
    (763, 4, 7, 7),
    (764, 0, 0, 0),
    (9999, 4, 7, 7),
];
/// A 16.16 health at a fight's start in the rules' whole points, rounded up: hits take whole points, so what is left ends
/// at the same one.
pub fn whole(health: i32) -> i32 {
    (health + 0xFFFF) >> 16
}

/// The 16.16 health of a side that started at `start` (16.16) and has `left` whole points.
fn exact(start: i32, left: i32) -> i32 {
    if left <= 0 {
        0
    } else {
        start - ((whole(start) - left) << 16)
    }
}

/// The winner's health carried into SURVIVAL's next fight (0x197428): its health + full / 256 x 0x30AB48's by the
/// fight's frames (state +0x38: under 300, 600, .., 1800, 2100), at most full; 16.16 both.
pub fn survival_carry(health: i32, full: i32, frames: u32) -> i32 {
    const B: [i32; 8] = [112, 72, 64, 55, 45, 36, 27, 27];
    let k = if frames > 2099 { 7 } else { (frames / 300).min(6) as usize };
    if health <= 0 {
        return health;
    }
    (health + (full >> 8) * B[k]).min(full)
}

/// The winner's health carried into TEAM BATTLE's next battle (0x1973C0): its health + full / 256 x 0x30AB28's by
/// health x 8 / full, at most full (PCSX2 t4eng28: 150 of 224 into battle 2 as 164); 16.16 both.
fn team_carry(health: i32, full: i32) -> i32 {
    const A: [i32; 8] = [64, 51, 41, 32, 23, 16, 16, 16];
    if health <= 0 || full <= 0 {
        return health;
    }
    (health + (full >> 8) * A[(health * 8 / full).min(7) as usize]).min(full)
}

/// TEAM BATTLE's winner's 16.16 health in the next battle: `start` its 16.16 at this one's (None: full), `left` whole
/// points at its end.
pub fn team_next_health(start: Option<i32>, left: i32) -> i32 {
    let full = Mode::Team.full_exact();
    team_carry(exact(start.unwrap_or(full), left), full)
}

/// The rows ([`Front::record_rows`]' page) of the records scene's page `page`.
fn scene_rows(page: usize) -> usize {
    if page == FORCE_PAGE {
        FORCE_ROWS
    } else {
        page
    }
}

/// A records page's end (0x1FCC70, `t` from 0): its rows' scroll at 30 frames a row, 300 held, the 60 of its fade; a
/// placed run's page its fade alone after the name.
fn record_end(rows: usize, placed: bool) -> u32 {
    if placed {
        RECORDS_FADE
    } else {
        rows as u32 * 30 + 300 + RECORDS_FADE
    }
}

/// A records page's scroll (1/16 pixel, 0x39D5A8 +0xC) and opacity at `t` (0x1FCC70: from rows x 1200 - 0x4F0 down
/// 40 a frame, held, then (cos + 1) / 2 over 60 frames, +0x1C pi / 60 a frame); a placed run's eased from there over
/// the scene's first 60 frames (`frame`) till its place's row is the top one (states 4 / 5: +0x18 = -(rows - place) x
/// 1200, +0x1C from pi).
fn record_look(rows: usize, place: Option<usize>, t: u32, frame: u32) -> (f32, f32) {
    let fade = |k: u32| ((std::f32::consts::PI * k as f32 / RECORDS_FADE as f32).cos() + 1.0) / 2.0;
    let scroll = rows as u32 * 30;
    let start = rows as f32 * 1200.0 - 1264.0;
    match place {
        Some(p) => (start - (rows.saturating_sub(p) * 1200) as f32 * (1.0 - fade(frame.min(RECORDS_FADE))), fade(t)),
        None => (start - 40.0 * t.min(scroll) as f32, if t < scroll + 300 { 1.0 } else { fade(t - scroll - 300) }),
    }
}

/// CHARACTER USAGE's row `k`'s count at the page's frame `t` (0x1FD7C4, per mille): 4 more each frame it was drawn
/// (0x1FD238's seven rows from the scroll's) at least 39 pixels below its top (y 69), shown at most its share.
fn usage_count(k: usize, rows: usize, t: u32) -> u32 {
    let start = rows as i32 * 1200 - 1264;
    let frames = (0..t).filter(|&f| {
        let s = start - 40 * f.min(rows as u32 * 30) as i32;
        let first = s / 1200;
        (first..first + 7).contains(&(k as i32)) && (k as i32 * 1200 - s) / 16 >= 39
    });
    4 * frames.count() as u32
}

/// A time in frames as the records show it: mm'ss"cc.
fn frames_clock(f: u32) -> String {
    clock_text(hundredths(f))
}

fn hundredths(frames: u32) -> u32 {
    (u64::from(frames) * 100 / 60) as u32
}

fn clock_text(cs: u32) -> String {
    format!("{:02}'{:02}\"{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// A place in the records as the HUD writes it (0x2BD6D0's strings: " 1ST", " 2ND", .., "20TH").
pub fn rank_label(place: usize) -> String {
    let r = place + 1;
    let suffix = match r {
        1 => "ST",
        2 => "ND",
        3 => "RD",
        _ => "TH",
    };
    format!("{r:>2}{suffix}")
}

/// The line over the side no one plays (0x1E9F10 by the frame count gp-0x6460): none 16 frames of every 64, else 64
/// frames each the prompt (0x1EA0A8: PRESS P2 START with a pad in its port, INSERT COIN without) and the credits
/// (0x1E9E70: FREE PLAY with the pad, CREDIT 0 without; PCSX2 t4eng31 ARCADE, t4eng27 TEAM BATTLE).
pub fn join_prompt(t: u32, pad: bool, side: usize) -> Option<&'static str> {
    match (t & 0x30 != 0, t & 0x40 != 0, pad) {
        (false, ..) => None,
        (true, true, true) => Some("FREE PLAY"),
        (true, true, false) => Some("CREDIT 0"),
        (true, false, true) => Some(["PRESS P1 START", "PRESS P2 START"][side]),
        (true, false, false) => Some("INSERT COIN"),
    }
}

/// The stage over the player's bar (0x1EB2A0), by the frame count: the last one's turns to FINAL 64 frames of every 128.
pub fn stage_label((stage, last): (usize, bool), t: u32) -> String {
    if last && t & 0x40 != 0 {
        " FINAL  ".into()
    } else {
        format!("STAGE {stage:2}")
    }
}

/// The prompt's middle over each side.
pub const JOIN_X: [f32; 2] = [146.0, 486.0];

/// The VS select's cells (4 x 5, nodes 120 + k with pictures 3 + k): the roster index each shows (8: RANDOM).
const CELL_ROSTER: [Option<usize>; 20] =
    [Some(10), Some(4), Some(20), Some(7), Some(13), Some(19), Some(1), Some(14), None, Some(8), Some(18), Some(6), Some(17), Some(0), Some(3), Some(2), Some(5), Some(9), Some(12), Some(15)];
/// The roster open on a fresh save (PCSX2, a new memory card: Steve, Marduk, Christie, Hwoarang, Kazuya, King, Law, Paul,
/// Xiaoyu, Yoshimitsu; the other nine cells show the grey "?", picture 23).
const START: u32 = 1 | 1 << 1 | 1 << 3 | 1 << 4 | 1 << 8 | 1 << 9 | 1 << 12 | 1 << 18 | 1 << 19 | 1 << 20;
/// The roster open with the save's earned fighters `earned` (all: every one the pack has, `fighters`).
pub fn cross_selectable(name: &str, earned: u32) -> bool {
    ROSTER.iter().position(|&n| n == name).is_some_and(|i| (START | earned) & (1 << i) != 0)
}
fn opened(fighters: &[Option<usize>], earned: u32) -> u32 {
    if crate::save::unlock_all_characters() {
        fighters.iter().enumerate().filter(|f| f.1.is_some()).fold(0, |a, (r, _)| a | 1 << r)
    } else {
        START | earned
    }
}
/// The rosters a costume button dresses another cell's pack fighter as (its block's first costume: 0x1E4038's table,
/// [`crate::rules::t4::costume`]): (roster, the cell's roster, the button there). Lee's cell gives Lee on LP, Violet on
/// RP; Kuma's Panda, Christie's Eddy and Xiaoyu's Miharu on RP / RK.
const DRESSED: [(usize, usize, u8); 4] = [(21, 13, 2), (11, 10, 4), (22, 3, 2), (23, 19, 4)];
/// The costume button roster `r` is picked with (LP but [`DRESSED`]'s).
fn button_of(r: usize) -> u8 {
    DRESSED.iter().find(|d| d.0 == r).map_or(1, |d| d.2)
}
/// The roster cell roster `r` picked with `button` gives.
fn dressed(r: usize, button: u8) -> usize {
    DRESSED.iter().find(|d| d.1 == r && d.2 == button).map_or(r, |d| d.0)
}
/// A confirmed select-screen pick. Canonicalize buttons sharing a model so
/// an alias cannot claim it twice. The imported guest portraits have one model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LocalPick {
    roster: usize,
    button: u8,
}

impl LocalPick {
    fn new(cell_roster: usize, button: u8) -> Self {
        // Lee and Xiaoyu have four models, Christie has three. With two
        // models the punch buttons share the first and the kicks the second.
        let button = match (cell_roster, button) {
            (EXTRA_ROSTER.., _) => 1,
            (13 | 19, _) | (3, 2) => button,
            (_, 1 | 2) => 1,
            _ => 4,
        };
        let roster = if cell_roster == 13 && button == 4 { 21 } else { dressed(cell_roster, button) };
        Self { roster, button }
    }

    /// The pick with the roster `open`: Eddy, and Xiaoyu's two last costumes (Miharu's with them), are earned.
    fn within(self, open: u32) -> Self {
        match (self.roster, self.button) {
            (22, _) if open & 1 << 22 == 0 => Self::new(3, 1),
            (19, 2) if open & 1 << 23 == 0 => Self::new(19, 1),
            (23, _) if open & 1 << 23 == 0 => Self::new(19, 3),
            _ => self,
        }
    }

    /// The costume the other side's same pick turns this one into (0x1E41A4).
    fn next(self, open: u32) -> Self {
        let cell = DRESSED.iter().find(|d| d.0 == self.roster).map_or(self.roster, |d| d.1);
        let button = match (cell, self.button) {
            (3 | 19, 2) => 1,
            (13 | 19, 1) => 3,
            (13 | 19, 3) => 1,
            (13, 2) => 4,
            (_, 4) if cell == 13 || cell == 19 => 2,
            (_, 1) => 4,
            _ => 1,
        };
        Self::new(cell, button).within(open)
    }

    /// A costume at random, the select's timer out (0x20E888 of the open ones).
    fn random(cell_roster: usize, open: u32, seed: u32) -> Self {
        let mut all: Vec<Self> = Vec::new();
        for p in [1, 3, 2, 4].map(|b| Self::new(cell_roster, b).within(open)) {
            if !all.contains(&p) {
                all.push(p);
            }
        }
        all[(seed >> 8) as usize % all.len()]
    }
}

/// The VS select's picture of a locked cell.
const LOCKED_PICTURE: i32 = 23;
/// The roster's names (t4conv's select.js) as the pack's fighters are named.
const ROSTER: [&str; 24] = [
    "Steve Fox",
    "Craig Marduk",
    "Bryan Fury",
    "Christie Monteiro",
    "Hwoarang",
    "Heihachi Mishima",
    "Jin Kazama",
    "Julia Chang",
    "Kazuya Mishima",
    "King",
    "Kuma",
    "Panda",
    "Marshall Law",
    "Lee Chaolan",
    "Lei Wulong",
    "Combot",
    "Combot",
    "Nina Williams",
    "Paul Phoenix",
    "Ling Xiaoyu",
    "Yoshimitsu",
    "Violet",
    "Eddy Gordo",
    "Miharu Hirano",
];
/// The stage picker's list (the arenas' numbers, their name pictures, how far right of AIRPORT's their area's letter is:
/// 0x310060), then RANDOM, where it starts: the names in turn till picked (PCSX2, VS: PARKING AREA, later MALL). The last
/// two are to be earned ([`Progress::stages`]).
const STAGES: [(usize, i32, f32); 12] =
    [(0, 63, 0.0), (1, 65, 8.0), (2, 66, -16.0), (3, 67, 0.0), (4, 68, 8.0), (5, 69, 0.0), (6, 70, 0.0), (7, 71, 0.0), (8, 72, 0.0), (9, 73, 0.0), (STATUE, 74, -8.0), (HON_MARU, 76, 0.0)];
/// STATUE, opened by Steve's STORY BATTLE; [`HON_MARU`] by TEKKEN FORCE's clear (0x1BE42C).
const STATUE: usize = 10;
/// The first of [`STAGES`], open from the start.
const OPEN_STAGES: usize = 10;
const RANDOM_STAGE: usize = STAGES.len();
/// Each stage's fight areas (0x2BD090, 12 bytes a stage: the count first): a fight not started from VS's picker takes
/// record below the count at random (0x1E5480 -> 0x20E888; 0x1A7760 reads record +0x34 + 0xD0 k), VS its picker's.
const AREAS: [usize; 17] = [3, 3, 3, 1, 3, 2, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1];
/// ARCADE's ladder (PAL 0x310250, NTSC 0x30F2D0; 0x1E7240): for match m < 7 a stage not played yet from its list, the
/// eighth against the boss (block 13, Heihachi) on [`FINAL_STAGE`].
const LADDER: [&[usize]; 7] = [&[0, 2, 5], &[3, 4], &[3, 4, 8], &[0, 2, 5], &[1, 6], &[3, 8, 7], &[1, 6]];
const FINAL_STAGE: usize = 11;
const HON_MARU: usize = 16;
const BOSS: usize = 5;
/// The continue's count (0x1E0220 / 0x1E8878): 990 down, the digit counter / 110 + 1; GAME OVER for 180 frames.
const CONTINUE: u32 = 990;
/// The title as PCSX2 shows it (Europe, PAL60): MODE SELECT left alone this long fades out over [`IDLE_FADE`]; the
/// title fades in over [`TITLE_IN`], holds, fades out over [`TITLE_OUT`] and the attract demo plays.
/// shortcut: timed from a PCSX2 recording (t4eng7's), not traced in the code; upgrade from the scene's counters
const IDLE: u32 = 580;
const IDLE_FADE: u32 = 72;
const TITLE: u32 = 507;
const TITLE_IN: u32 = 150;
const TITLE_OUT: u32 = 70;
/// The pages cut to black while the next one is read (PCSX2 t4eng7's recording, no fade): MODE SELECT to a select,
/// the flat select to its VS screen.
/// shortcut: how long a page stays after the button is not in the recording; upgrade from one with the pad's log
const PAGE_BLACK: u32 = 18;
const SELECT_BLACK: u32 = 33;
/// The title's IPU movie (file 235: the logo in its lightning).
const TITLE_MOVIE: usize = 235;
/// The 3D select's sky (file 246).
const SKY_MOVIE: usize = 246;
/// The boot's namco logo (PCSX2: after the display mode's prompt, about 2.5 s, then the opening; by eye).
const BOOT: u32 = 150;
/// The opening the game plays at boot (0x1E17BC: movie 1, 60 frames into the boot scene).
const OPENING: usize = 1;
const GAME_OVER: u32 = 180;

/// TIME ATTACK's most a time shows (0x927BF: 99'59"99).
const TIME_CAP: u32 = 599_999;

/// A stage of a TIME ATTACK run: its opponent's roster, its rounds' times (hundredths), won after a CONTINUE (red).
#[derive(Clone, Debug, PartialEq)]
struct StageTime {
    opponent: usize,
    rounds: Vec<u32>,
    again: bool,
}

/// TIME ATTACK's RESULTS: its first row's frame (the fade in and a wait), a row's frames and those before it shows.
const TIME_ROWS: u32 = 60;
const TIME_ROW: u32 = 62;
const TIME_ROW_WAIT: u32 = 31;

/// Stage row `k`'s pieces shown `frame` into TIME ATTACK's RESULTS (0x267900: its three rounds, then their sum, 8 frames
/// each), and whether the last still rolls; None before the row.
fn time_pieces(frame: u32, k: u32) -> Option<(u32, bool)> {
    let t = frame.checked_sub(TIME_ROWS + TIME_ROW * k + TIME_ROW_WAIT)?;
    Some(if t < TIME_ROW - TIME_ROW_WAIT { (t / 8, true) } else { (3, false) })
}

/// The share of TIME ATTACK's total counted (60 frames once the rows are in); None before it.
fn time_total(frame: u32, rows: u32) -> Option<u32> {
    frame.checked_sub(TIME_ROWS + TIME_ROW * rows).map(|t| t.min(60))
}

/// YOU ARE THE CHAMPION!: its frames, those of its fade out (0x1EC288).
const CHAMPION: u32 = 420;
const CHAMPION_FADE: u32 = 60;

/// TEAM BATTLE's RESULTS after `frame` frames (0x2663E8: 20 before the first, 48 a battle): the battles in, and the
/// entering one's frame.
fn team_entry(frame: u32, battles: usize) -> (usize, u32) {
    let t = frame.saturating_sub(20);
    let cur = (t as usize / 48).min(battles);
    (cur, if cur < battles { t % 48 } else { 0 })
}

/// How far battle `k`'s row stands above the lowest place (0x266D70: 72 a row, the entering one rising from below;
/// fewer than three rows in the middle once all are in).
fn team_row(k: usize, frame: u32, battles: usize, (row, px): (i32, i32)) -> i32 {
    let (cur, c) = team_entry(frame, battles);
    let missing = 24 * 3usize.saturating_sub(battles) as i32;
    let lift = (frame as i32 - 20 - 48 * battles as i32).clamp(0, missing);
    (cur as i32 - k as i32) * 72 - (48 - c as i32) * 72 / 48 + row * 72 + px + lift * 72 / 48
}

/// An ARCADE run: the player's roster, the ladder's (opponent roster, arena id) and the match on now.
struct Ladder {
    mode: Mode,
    player: usize,
    player_button: u8,
    fights: Vec<(usize, usize)>,
    at: usize,
    /// The frames its won matches were fought (TIME ATTACK's total, +0x40), and those of this stage's lost ones, counted
    /// with the match that wins it (+0x3C).
    time: u32,
    lost: u32,
    /// Each stage won: its rounds' times (hundredths) and whether after a CONTINUE.
    splits: Vec<(Vec<u32>, bool)>,
    /// SURVIVAL: P1's health carried into the next fight (+0x6C4), TEAM BATTLE: the winner's; and the CPU's parameters
    /// for it; 16.16.
    carry: [Option<i32>; 2],
    level: Option<(usize, usize)>,
    /// STORY BATTLE: each fight's script (0x19 the next page set, 0x04 the VS screen and the fight, 0x1D the next movie),
    /// the page sets and movies still to come, the step of this fight's script next.
    story: Option<Story>,
    /// TEAM BATTLE: the run's player's team (`player` its member now; the CPU's in `fights`, `at` its beaten), its beaten and each
    /// battle's (the left member, the right one, the winning side).
    team: Option<Team>,
    /// ARCADE: the challenger the next match is against, in the ladder opponent's place.
    rival: Option<LocalPick>,
}

struct Team {
    members: Vec<usize>,
    buttons: [Vec<u8>; 2],
    beaten: usize,
    battles: Vec<(usize, usize, Option<usize>)>,
    /// P2's team a player's (after A NEW CHALLENGER!!), not the CPU's.
    two: bool,
}

/// TEAM BATTLE's select before the grid: the team's size (1-8, PCSX2: 4 first), whether it is set, the members picked.
struct TeamPick {
    count: usize,
    counted: bool,
    picks: Vec<LocalPick>,
}

impl TeamPick {
    fn new() -> Self {
        Self { count: 4, counted: false, picks: Vec::new() }
    }
}

/// The sides a player chooses on, on `mode`'s select: a run's player's, the challenger's too once in; else both.
fn choosing(mode: Mode, seats: [bool; 2], team: &[Option<TeamPick>; 2]) -> [bool; 2] {
    match mode {
        Mode::Team => [0, 1].map(|k| team[k].is_some()),
        m if m.solo() => seats,
        _ => [true; 2],
    }
}

struct Story {
    scripts: Vec<Vec<u8>>,
    pages: std::collections::VecDeque<usize>,
    movies: std::collections::VecDeque<usize>,
    step: usize,
}

/// A side of the VS select: its cell, its phase (0 choosing, 1 its handicap, 2 done) and the frames since it chose.
#[derive(Clone, Copy, Default)]
struct Side {
    cell: usize,
    phase: u8,
    since: u32,
    /// Freeze the roster as well as the outfit, including on the random cell.
    pick: Option<LocalPick>,
    look: SideLook,
}

/// What a side's portrait and name bar show (0x1E4A68): the roster now, the one before and the frame of 12 between them;
/// and the frame of 60 of its tile's flash after a pick.
#[derive(Clone, Copy, Default)]
struct SideLook {
    portrait: (Option<usize>, Option<usize>, u32),
    bar: (Option<usize>, Option<usize>, u32),
    flash: Option<u32>,
}

impl SideLook {
    /// A frame on at the select's frame `f`: `roster` shown, on the `random` cell (its portraits change at once, no bar
    /// till the pick) and `picked`.
    fn step(&mut self, f: u32, roster: usize, random: bool, picked: bool) {
        let turn = |s: &mut (Option<usize>, Option<usize>, u32), to: Option<usize>, at_once: bool| {
            s.2 = (s.2 + 1).min(12);
            if s.0 != to {
                *s = if at_once { (to, None, 12) } else { (to, s.0, 0) };
            }
        };
        turn(&mut self.portrait, (f >= 30).then_some(roster), random);
        turn(&mut self.bar, (f >= 24 && (picked || !random)).then_some(roster), picked);
        self.flash = picked.then(|| self.flash.map_or(0, |n| (n + 1).min(60)));
    }
}

enum Screen {
    /// TAG BRAWL's modes (OpenKumite's own): TWO ON TWO, FREE FOR ALL.
    BrawlModes {
        cursor: usize,
        frame: u32,
    },
    /// TAG BRAWL's setup.
    Brawl(Box<crate::tagrun::TagSelect>),
    /// MODE SELECT; `diff`: a fresh save's SET GAME DIFFICULTY prompt over it first (its row).
    Mode {
        cursor: usize,
        frame: u32,
        open: u32,
        phase: f32,
        idle: u32,
        leave: Option<u32>,
        pics: Vec<(usize, u8, u32)>,
        diff: Option<usize>,
    },
    Select {
        mode: Mode,
        sides: Box<[Side; 2]>,
        stage: Option<StagePick>,
        frame: u32,
        exit: Option<u32>,
    },
    Vs {
        rosters: [usize; 2],
        frame: u32,
        leave: Option<u32>,
    },
    /// The title (file 235's IPU movie, PRESS P1 START BUTTON, namco, the copyright), then the attract demo.
    Title {
        frame: u32,
    },
    /// STORY BATTLE's page set `set` (0..20 prologues, 21..39 epilogues): its sub-page and frames.
    Pages {
        set: usize,
        sub: usize,
        frame: u32,
    },
    /// STORY BATTLE between its steps (after a movie): the next step of the script.
    StoryStep,
    /// THEATER (OPTIONS; scene 0xD, update 0x213518, draw 0x213930): the left menu's row (MOVIE, MUSIC, REPLAY, EXIT),
    /// the grid's cell when it has the cursor, the open counter (6 down to 0) and the frames since.
    Theater {
        row: usize,
        cell: Option<usize>,
        open: u32,
        frame: u32,
    },
    /// OPTIONS (file 1403) and its pages (`page` 1 GAME OPTIONS, 2 SOUND OPTIONS): the cursor's row, the open counter,
    /// the frames, DEFAULT's question (true: YES) when it asks.
    Options {
        page: usize,
        cursor: usize,
        open: u32,
        frame: u32,
        ask: Option<bool>,
    },
    /// OPTIONS' CONTROLLER SETUP (file 1406): each player's row and DEFAULT's question, as the fight pause's page.
    Controller {
        setup: [(usize, Option<bool>); 2],
        frame: u32,
    },
    /// OPTIONS' RECORDS (PCSX2 t4eng33 m_h / t4eng34 r*): the heading ([`RANKINGS`]), the cursor's row, the top row shown,
    /// one character block's records when chosen (by character).
    Rankings {
        heading: usize,
        cursor: usize,
        top: usize,
        by: Option<u32>,
    },
    /// OPTIONS' ADJUST DISPLAY (file 1407): the help line of the last key (options' 49 at first).
    Display {
        help: usize,
    },
    /// OPTIONS' MEMORY CARD (PS2) (file 1408): the cursor's row (LOAD DATA, SAVE DATA, AUTO SAVE, EXIT), our save
    /// standing for the card; `ask`: LOAD's or SAVE's messages while they show.
    Card {
        cursor: usize,
        frame: u32,
        ask: Option<CardAsk>,
    },
    /// SURVIVAL lost (0x26CD40, mode 6): RESULTS, the run's character, wins, total and its place in the records, till
    /// START.
    Results {
        player: usize,
        wins: usize,
        time: u32,
        place: Option<usize>,
        frame: u32,
    },
    /// TRAINING's drill done: RESULTS (file 1397's page below its select), its character's four best times, a placed one's
    /// name entry, till START.
    TrainingResults {
        player: usize,
        time: u32,
        place: Option<usize>,
        entry: Option<Entry>,
        frame: u32,
    },
    /// The records scene after SURVIVAL's RESULTS (0x1FE0E4 .. 0x1FE2A4, scene 11) over the last stage's fly-through:
    /// its pages [`RECORD_PAGES`] from `page` (a placed run's GREATEST SURVIVORS first: its character's records about
    /// the new one and its name entry), `t` the page's frame (0x1FCC70's counter), till START or the scene's end.
    Records {
        player: usize,
        place: Option<usize>,
        entry: Option<Entry>,
        page: usize,
        t: u32,
        frame: u32,
    },
    /// TIME ATTACK cleared: RESULTS (the arcade select's page below it, 0x2678B8), each stage's opponent and times rolled in
    /// turn, the total (hundredths), then START to the records (`leave` its frames since).
    TimeResults {
        player: usize,
        rows: Vec<StageTime>,
        total: u32,
        place: Option<usize>,
        frame: u32,
        leave: Option<u32>,
    },
    /// ARCADE cleared (scene 9, 0x1EBC98): YOU ARE THE CHAMPION!, the run's `time` in frames, then the records.
    Champion {
        time: u32,
        frame: u32,
    },
    /// TEAM BATTLE over: RESULTS (file 1394's page below its select), each team and each battle entering in turn, then up /
    /// down through them (`scroll`: rows, the pixels still to go), till START.
    TeamResults {
        teams: [Vec<usize>; 2],
        battles: Vec<(usize, usize, Option<usize>)>,
        frame: u32,
        scroll: (i32, i32),
        leave: Option<u32>,
    },
    /// A NEW CHALLENGER!! over the battle (0x1E07B8: 150 frames), then TEAM BATTLE's select for both.
    Challenger {
        frame: u32,
    },
    /// TEKKEN FORCE's stage cleared, over its scene: STAGE n CLEAR, its bonuses (time, life, items) and their total,
    /// then the next stage.
    /// Its counts (seconds left, life percent, items by kind) still to count and counted, the score before them, and
    /// 0x2649E8's state and frame (+0x2DEC90, +0x2DEC94).
    ForceClear {
        stage: usize,
        left: [u32; 7],
        got: [u32; 7],
        base: u32,
        state: u8,
        frame: u32,
    },
    /// TEKKEN FORCE's last stage cleared: ALL STAGE CLEAR, each stage's total, the score (NEW RECORD! when placed),
    /// then its records.
    ForceAll {
        place: Option<usize>,
        frame: u32,
        leave: Option<u32>,
    },
    /// TEKKEN FORCE's ending over its scene (0x263F90, `place` the records' then): its state (+0x1D865A8) and count
    /// (+0x1D865AC), the roll's lines ([`Front::force_roll`]) and the next one, the lines up (x, y, text) and the gap
    /// left before the next (0x2656B0), the black layers' frames (0x252270's from state 6, 0x2517C8 / 0x251768's: its
    /// frames, their count, to black).
    ForceEnd {
        place: Option<usize>,
        state: u8,
        count: i32,
        roll: Vec<(u16, String, u16)>,
        next: usize,
        lines: Vec<(f32, f32, String)>,
        gap: f32,
        dim: u32,
        black: (u32, u32, bool),
    },
    /// ARCADE lost: CONTINUE? counting down (START goes on), then GAME OVER (`over`: its frames).
    Continue {
        count: u32,
        over: Option<u32>,
    },
}

/// A record's name entry (0x1FC6E8 / 0x1FC958): three letters, the first from A and each next from the one before, left
/// / right through [`ENTRY_LETTERS`], a button setting it (its `<` a letter back, its `>` a space); the count ends it as it
/// stands.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    letters: Vec<u8>,
    left: u32,
    /// A letter turned or set (0x35A050: untouched, the initials).
    touched: bool,
}

/// The name entry's letters (0x3113B0).
const ENTRY_LETTERS: &[u8; 54] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!&()*+,-./:;?@^_<>";
/// The names it refuses for the character's initials (0x2C05C8).
const REFUSED: [&str; 6] = ["   ", "AAA", "SEX", "SOB", "AUM", "ASS"];

impl Entry {
    fn new(left: u32) -> Self {
        Entry { letters: vec![0], left, touched: false }
    }

    /// The letters so far, the one being set last.
    fn shown(&self) -> String {
        let last = self.letters.len() - 1;
        self.letters.iter().enumerate().map(|(k, &c)| entry_letter(c, k == last)).collect()
    }

    /// A frame of it (the sounds to `se`): the name once set, empty for the character's initials.
    fn step(&mut self, (left, right, ok): (bool, bool, bool), se: &mut Vec<u16>) -> Option<String> {
        let n = self.letters.len() - 1;
        let count = ENTRY_LETTERS.len() as u8;
        if left || right {
            self.letters[n] = (self.letters[n] + if left { count - 1 } else { 1 }) % count;
            self.touched = true;
            se.push(8);
        }
        let mut done = false;
        if ok {
            self.touched = true;
            se.push(9);
            if self.letters[n] == count - 2 {
                if n > 0 {
                    self.letters.pop();
                }
            } else if n == 2 {
                done = true;
            } else {
                self.letters.push(self.letters[n]);
            }
        }
        self.left = self.left.saturating_sub(1);
        if self.left == 0 && !done {
            se.push(9);
            done = true;
        }
        done.then(|| {
            let name: String = (0..3).map(|k| self.letters.get(k).map_or(' ', |&c| entry_letter(c, false))).collect();
            if self.touched && !REFUSED.contains(&name.as_str()) {
                name
            } else {
                String::new()
            }
        })
    }
}

/// The frames TRAINING's RESULTS come in over (0x24FA10).
const RESULTS_IN: u32 = 12;

/// Letter `c` of [`ENTRY_LETTERS`]: its two arrows only while they are the `current` one, else a space.
fn entry_letter(c: u8, current: bool) -> char {
    match ENTRY_LETTERS.get(usize::from(c)) {
        Some(b'<' | b'>') if !current => ' ',
        Some(&l) => char::from(l),
        None => ' ',
    }
}

/// Record names (block, place, name): a new record at `place` of block `b`, its names below one place down, itself
/// unnamed.
fn push_down(names: &mut Vec<(u32, usize, String)>, b: u32, place: usize) {
    names.retain_mut(|n| {
        if n.0 == b && n.1 >= place {
            n.1 += 1;
        }
        !(n.0 == b && (n.1 == place || n.1 >= 20))
    });
}

/// The name of block `b`'s record `place` (its initials unless entered).
fn name_of(names: &[(u32, usize, String)], b: u32, place: usize) -> String {
    let fresh = || INITIALS.get(b as usize).copied().unwrap_or("AAA").to_string();
    names.iter().find(|n| n.0 == b && n.1 == place).map_or_else(fresh, |n| n.2.clone())
}

/// The name entry's count (0x24F400: 3600 frames; the records scene's shows 59 first).
const ENTRY_FRAMES: u32 = 60 * 60;
const RECORD_ENTRY_FRAMES: u32 = 60 * 60 - 1;
/// Each character block's three letters (TIME ATTACK's and TRAINING's fresh records, PCSX2: PAU, LAW, KIN .. KAZ).
const INITIALS: [&str; 19] = ["PAU", "LAW", "LEI", "KIN", "YOS", "NIN", "HWO", "XIA", "CHR", "JIN", "JUL", "KUM", "BRY", "HEI", "KAZ", "VIO", "STE", "MAR", "COM"];
/// TRAINING's records a character (PCSX2 t4eng28: four, a fresh one 03:00:00).
const TRAINING_RECORDS: usize = 4;
const TRAINING_FRESH: u32 = 3 * 3600;

/// What the front end chose: the mode, each side's fighter (the pack's number) and costume button, the arena's id.
pub struct Choice {
    pub mode: Mode,
    pub rosters: [usize; 2],
    pub fighters: [usize; 2],
    pub buttons: [u8; 2],
    pub stage: usize,
    /// The stage's fight area (its POS record, [`AREAS`]); None: the one VS's picker takes (the pack's start).
    pub area: Option<usize>,
}

/// Tekken 4's save (its own save file's `t4`; absent on a fresh one): the GAME DIFFICULTY set at the first boot and the
/// fighters earned since (roster bits beside [`START`]'s).
#[derive(Clone, Debug, Default, serde::Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub difficulty: usize,
    pub earned: u32,
    /// The characters (blocks, 0x1E3330) that cleared ARCADE or TIME ATTACK (the save's +0x40) and the rewards of
    /// [`REWARDS`] given (+0x50).
    pub cleared: u32,
    pub given: u32,
    /// The hidden stages earned (bits by arena number, the save's +0x58).
    pub stages: u32,
    /// TIME ATTACK's records of an older save (frames), [`Progress::upgraded`] to `times`.
    #[serde(skip_serializing)]
    pub records: Vec<(u32, u32)>,
    /// TIME ATTACK's records (0x1EA520: each character block's fastest 20, hundredths of a second, fastest first), the
    /// blocks run so far, and the names entered (block, place, name; the others their block's initials).
    pub times: Vec<(u32, u32)>,
    pub time_names: Vec<(u32, usize, String)>,
    /// The movies a STORY BATTLE played (bits by movie number), THEATER's to replay.
    pub movies: u32,
    /// SURVIVAL's records (0x36FED0: each character block's best 20 runs' wins, best first), the blocks run so far.
    pub survival: Vec<(u32, u32)>,
    /// The names of SURVIVAL's records entered (block, place, name); the others are their block's initials.
    pub survival_names: Vec<(u32, usize, String)>,
    /// TRAINING's records: each character block's fastest drills (frames, name), fastest first, the blocks done so far.
    pub training: Vec<(u32, u32, String)>,
    /// CHARACTER USAGE's counts by character block (0x1EB020: the save's +0x34 counters but the wins).
    pub usage: Vec<u32>,
    /// The combos recorded in PRACTICE's COMMAND LIST.
    pub combos: Vec<Combo>,
    /// TEKKEN FORCE's records: each character block's best score and its name, the blocks played so far.
    pub force: Vec<(u32, u32, String)>,
    /// GAME OPTIONS and SOUND OPTIONS but the difficulty.
    pub options: Options,
    /// THEATER open (the save's +0x75: a STORY BATTLE cleared) and MODE SELECT's replay notice still to show (+0x38).
    pub theater: bool,
    pub notice: bool,
    /// Each side's last picked cell (the save's +0x33, 0x1E2630), where CHARACTER SELECT CURSOR's HOLD opens the select.
    pub cells: Option<[usize; 2]>,
}

/// GAME OPTIONS (ROUNDS 1..5, ROUND TIME [`ROUND_TIMES`]' index, GUARD DAMAGE, CHARACTER SELECT CURSOR's HOLD, QUICK
/// SELECT) and SOUND OPTIONS (SPEAKER OUTPUT's MONO, BGM and SE VOLUME 0..10), DEFAULT's values the ones a fresh save
/// shows (PCSX2 t4eng33).
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub rounds: u32,
    pub time: usize,
    pub guard_damage: bool,
    pub cursor_hold: bool,
    pub quick: bool,
    pub mono: bool,
    pub bgm: u32,
    pub se: u32,
    /// MEMORY CARD's AUTO SAVE; ADJUST DISPLAY's SOFT (flicker-free) and the screen's place (pixels right / down).
    pub auto_save: bool,
    pub soft: bool,
    pub display: [i32; 2],
    /// EXTRA FIGHTERS (OpenKumite's own, GAME OPTIONS' last row with the Tekken Tag Tournament pack): its fighters on the
    /// select's second page; on by default. (Saved under a new name: saves before that hold the old default, off.)
    #[serde(rename = "ttt_fighters")]
    pub extra_fighters: bool,
}

impl Default for Options {
    fn default() -> Self {
        // shortcut: AUTO SAVE on (a fresh PS2 card's is off) so that nothing is lost by default; SOFT has no picture filter
        Options { rounds: 2, time: 2, guard_damage: false, cursor_hold: false, quick: false, mono: false, bgm: 10, se: 10, auto_save: true, soft: true, display: [0, 0], extra_fighters: true }
    }
}

/// GAME OPTIONS' (`page` 1) or SOUND OPTIONS' (2) row `row` a step `d` on (the lists round, the volumes stop at their
/// ends); whether it changed.
fn option_change(p: &mut Progress, page: usize, row: usize, d: i32) -> bool {
    let turn = |v: usize, n: usize| (v as i32 + d).rem_euclid(n as i32) as usize;
    let o = &mut p.options;
    let before = (p.difficulty, o.clone());
    match (page, row) {
        (1, 0) => p.difficulty = turn(p.difficulty, 5),
        (1, 1) => o.rounds = turn(o.rounds.clamp(1, 5) as usize - 1, 5) as u32 + 1,
        (1, 2) => o.time = turn(o.time, ROUND_TIMES.len()),
        (1, 3) => o.guard_damage = !o.guard_damage,
        (1, 4) => o.cursor_hold = !o.cursor_hold,
        (1, 5) => o.quick = !o.quick,
        (1, EXTRA_ROW) => o.extra_fighters = !o.extra_fighters,
        (2, 0) => o.mono = !o.mono,
        (2, 1) => o.bgm = o.bgm.saturating_add_signed(d).min(10),
        (2, 2) => o.se = o.se.saturating_add_signed(d).min(10),
        _ => {}
    }
    before != (p.difficulty, p.options.clone())
}

/// DEFAULT's YES: GAME OPTIONS' (`page` 1) or SOUND OPTIONS' (2) values as a fresh save's.
fn option_defaults(p: &mut Progress, page: usize) {
    let d = Options::default();
    let o = &mut p.options;
    if page == 1 {
        p.difficulty = DIFFICULTY_DEFAULT;
        (o.rounds, o.time, o.guard_damage, o.cursor_hold, o.quick, o.extra_fighters) = (d.rounds, d.time, d.guard_damage, d.cursor_hold, d.quick, d.extra_fighters);
    } else {
        (o.mono, o.bgm, o.se) = (d.mono, d.bgm, d.se);
    }
}

/// ROUND TIME's seconds (help texts 17..22: the last the infinity).
const ROUND_TIMES: [u32; 6] = [30, 40, 60, 80, 99, u32::MAX];
/// GAME DIFFICULTY's DEFAULT (MEDIUM, as a fresh save shows it).
pub(crate) const DIFFICULTY_DEFAULT: usize = 1;
/// The OPTIONS pages' rows: OPTIONS, GAME OPTIONS, SOUND OPTIONS (their layouts' nodes 100 / 200 / 400 + row).
const OPTION_ROWS: [usize; 3] = [7, 8, 5];
/// GAME OPTIONS' EXTRA FIGHTERS, a row after EXIT (there with the Tekken Tag Tournament pack only).
const EXTRA_ROW: usize = 8;

/// A Tekken Tag Tournament fighter of EXTRA FIGHTERS: its model record, name, select face and portrait (under the root).
pub struct ExtraFighter {
    pub record: usize,
    pub name: String,
    pub face: String,
    pub portrait: String,
}

/// EXTRA FIGHTERS' roster indexes: the first's (the select's cell 20 + i, its second page's).
const EXTRA_ROSTER: usize = 64;
/// Tekken Tag Tournament's fighters EXTRA FIGHTERS brings (character, its costume's name; the T4 cast's own left out),
/// then Tekken 3's two when their pack is in.
const EXTRAS: [(&str, Option<&str>); 19] = [
    ("Anna", None),
    ("Ogre", None),
    ("True Ogre", None),
    ("Unknown", None),
    ("Eddy / Tiger", Some("TIGER")),
    ("Jack-2", None),
    ("P.Jack", None),
    ("Kunimitsu", None),
    ("Bruce", None),
    ("Baek", None),
    ("Michelle", None),
    ("Jun", None),
    ("Roger / Alex", Some("ROGER")),
    ("Roger / Alex", Some("ALEX")),
    ("Ganryu", None),
    ("Wang", None),
    ("Armor King", None),
    ("Gon", None),
    ("Doctor B.", None),
];

/// EXTRA FIGHTERS' list from the Tekken Tag Tournament roster (none without its front end).
pub fn extras_of(roster: &crate::menu::Roster) -> Vec<ExtraFighter> {
    let Some(d) = roster.ttt.as_ref() else { return Vec::new() };
    EXTRAS
        .iter()
        .filter_map(|&(name, costume)| {
            let c = roster.characters.iter().find(|c| c.name == name)?;
            let record = *c.costumes.iter().find(|&&r| costume.is_none_or(|n| d.name(r).as_deref() == Some(n)))?;
            let [face, portrait] = d.face_and_portrait(record, c.id).map(|f| format!("pictures/{f}"));
            Some(ExtraFighter { record, name: roster.model_name(record).to_uppercase(), face, portrait })
        })
        .collect()
}
/// OPTIONS > RECORDS' headings in right's order (PCSX2 t4eng34): CHARACTER USAGE, GREATEST SURVIVORS, TIME ATTACK,
/// TRAINING, TEKKEN FORCE; each its title (file 1409's picture), its rows ([`Front::record_rows`]' page), its values'
/// last glyph's middle, its names' and plates' colour (the names' of its nodes 2050, 4250, 6250, 40050, 50050; GREATEST
/// SURVIVORS' plates darker, PCSX2 t4eng33 h1), its help lines all and by character (OPTIONS' file 9; None: none).
const RANKINGS: [(i32, usize, f32, [f32; 3], usize, Option<usize>); 5] = [
    (0, 2, 420.0, [0.549, 0.1176, 0.1176], 44, None),
    (131, 1, 493.0, [0.0, 0.784, 0.0], 46, Some(122)),
    (132, 0, 484.0, [0.0784, 0.2353, 0.4706], 45, Some(121)),
    (133, 3, 484.0, [0.196, 0.1176, 0.4706], 48, Some(123)),
    (134, FORCE_ROWS, 484.0, [0.157, 0.0784, 0.549], 47, None),
];
/// The help line's field of a character's name, the name in its middle (PCSX2 t4eng34 r3 Paul, r4 Law).
const HELP_NAME: f32 = 100.0;
/// File 1409's 24 x 24 font (its pictures 51-105) and each glyph's width in a value, as its nodes stand: 99:00:00 (6240..),
/// 100.0% (2050..), 7 WINS (4240.., 92 right of them in Europe: PCSX2 t4eng33 h1).
fn records_char(c: char) -> Option<(i32, f32)> {
    const LETTERS: [i32; 26] = [86, 87, 88, 61, 89, 90, 91, 65, 73, 92, 93, 94, 95, 60, 96, 97, 98, 63, 51, 52, 99, 100, 72, 101, 102, 103];
    match c {
        '0' => Some((56, 22.0)),
        '1'..='9' => Some((76 + (c as i32 - '0' as i32), 22.0)),
        'A'..='Z' => Some((
            LETTERS[(c as u8 - b'A') as usize],
            if c == 'I' {
                12.0
            } else if c == 'N' {
                20.0
            } else {
                22.0
            },
        )),
        ':' => Some((74, 10.0)),
        '.' => Some((57, 10.0)),
        '%' => Some((58, 26.0)),
        _ => None,
    }
}
/// A GAME OPTIONS label of OpenKumite's own (EXTRA FIGHTERS) as file 1404's label pictures draw theirs: the records'
/// italic font (their face, [`records_char`]) at 0.75, each glyph's middle 15 on from the last (an I's 8, a space's 8),
/// in a grey glow, shaded from white at the top to 60 % at the bottom, times the label's colour `c` (0.5 = 1), from
/// (`x`, `y`) its strip's top left.
/// shortcut: the size, advance, glow and shading by eye against EXIT's picture; upgrade with the labels' own glyphs
fn label_text(painter: &egui::Painter, v: &art::Screen, art: &Art, root: &Path, font: &[Pic], text: &str, (x, y): (f32, f32), c: [f32; 4]) {
    const SIZE: f32 = 24.0 * 0.75;
    const GLOW: [[f32; 2]; 12] = [[-1.0, -1.0], [0.0, -1.0], [1.0, -1.0], [-1.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [0.0, 1.0], [1.0, 1.0], [-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]];
    let mut glyphs = Vec::new();
    let mut pen = x + 1.5;
    for ch in text.chars() {
        let adv = if matches!(ch, 'I' | ' ') { 8.0 } else { 15.0 };
        if let Some(p) = records_char(ch).and_then(|(k, _)| font.get(k as usize)) {
            glyphs.push((p, pen + adv / 2.0 - SIZE / 2.0));
        }
        pen += adv;
    }
    let rgb = |k: f32, a: u8| {
        // (the tint's 2x clamped before the shade, as the layout's textured labels)
        let [r, g, b, _] = c.map(|x| ((x * 2.0).min(1.0) * k * 255.0) as u8);
        Color32::from_rgba_unmultiplied(r, g, b, a)
    };
    for pass in 0..2 {
        for &(p, gx) in &glyphs {
            let Some((tex, _)) = art.pic_linear(&root.join(&p.file).to_string_lossy()) else { continue };
            let offsets: &[[f32; 2]] = if pass == 0 { &GLOW } else { &[[0.0, 0.0]] };
            let mut m = Mesh::with_texture(tex.id());
            for (i, [dx, dy]) in offsets.iter().enumerate() {
                let (x0, y0) = (gx + dx, y + 3.0 + dy);
                for (corner, (px, py)) in [(x0, y0), (x0 + SIZE, y0), (x0, y0 + SIZE), (x0 + SIZE, y0 + SIZE)].into_iter().enumerate() {
                    let color = match (pass, corner) {
                        (0, _) => rgb(0.45, 90),
                        (_, 0 | 1) => rgb(1.0, 255),
                        _ => rgb(0.6, 255),
                    };
                    let uv = Pos2::new((corner & 1) as f32, (corner >> 1) as f32);
                    m.vertices.push(Vertex { pos: at(v, px, py), uv, color });
                }
                let k = 4 * i as u32;
                m.indices.extend([k, k + 1, k + 2, k + 1, k + 3, k + 2]);
            }
            painter.add(m);
        }
    }
}
/// The records' rows shown (69 pixels apart from y 109, PCSX2 t4eng34 r4).
const RANKING_ROWS: usize = 4;
const RANKING_GAP: f32 = 69.0;
/// ADJUST DISPLAY's reach of the screen's place (pixels).
/// shortcut: by eye (PCSX2 draws no shift); upgrade from 0x2373xx's display offsets
const DISPLAY_REACH: [i32; 2] = [32, 16];
/// GAME OPTIONS' value pictures (file 1404): DIFFICULTY LEVEL's EASY .. ULTRA HARD, the digits 0..9, OFF / ON,
/// DEFAULT / HOLD.
const GAME_DIFFICULTY_PICS: [i32; 5] = [20, 12, 21, 23, 22];
const GAME_DIGIT_PICS: [i32; 10] = [14, 26, 13, 27, 28, 29, 15, 30, 31, 32];
/// The changed values' colour (measured on PCSX2 t4eng33: 255, 198, 0; DEFAULT's green the layout's).
const CHANGED: [f32; 4] = [0.784, 0.392, 0.0, 0.5];

/// The rewards a character's first ARCADE / TIME ATTACK clear gives, the first not given yet (0x1EC530: table
/// 0x310720, each a list of (block, costumes) opened in the save's +0x60): Jin, Violet, Nina, Lei, Bryan, Julia, Kuma and
/// Panda, Heihachi and Lee, Combot (roster bits).
const REWARDS: [u32; 9] = [1 << 6, 1 << 21, 1 << 17, 1 << 14, 1 << 2, 1 << 7, 1 << 10 | 1 << 11, 1 << 5 | 1 << 13, 1 << 15 | 1 << 16];
/// Each roster index's character block (the slot table PAL 0x30F080: word 0, slot / 4).
/// Violet as Lee Chaolan.
pub const LEE: usize = 13;
const BLOCK: [u32; 24] = [16, 17, 12, 8, 6, 13, 9, 10, 14, 3, 11, 11, 1, 15, 2, 18, 18, 5, 0, 7, 4, 15, 8, 7];

impl Progress {
    /// Block `b`'s 20 SURVIVAL records (0x1EA2C0: a fresh save's all 7 wins).
    fn survival_of(&self, b: u32) -> Vec<u32> {
        self.survival.iter().filter(|r| r.0 == b).map(|r| r.1).chain(std::iter::repeat(7)).take(20).collect()
    }

    /// The place SURVIVAL's `wins` by `roster` would take (0x1EA7A8: the first record it beats), if one.
    pub fn survival_place(&self, roster: usize, wins: u32) -> Option<usize> {
        self.survival_of(*BLOCK.get(roster)?).iter().position(|&w| w < wins)
    }

    /// A SURVIVAL run lost by `roster` after `wins`: its place in the records, put there (0x1EA6C0), if one.
    pub fn survival_record(&mut self, roster: usize, wins: u32) -> Option<usize> {
        let b = *BLOCK.get(roster)?;
        let place = self.survival_place(roster, wins)?;
        let mut list = self.survival_of(b);
        list.insert(place, wins);
        list.truncate(20);
        self.survival.retain(|r| r.0 != b);
        self.survival.extend(list.into_iter().map(|w| (b, w)));
        push_down(&mut self.survival_names, b, place);
        Some(place)
    }

    /// The name of `roster`'s SURVIVAL record `place` (its block's initials unless entered).
    fn survivor(&self, roster: usize, place: usize) -> String {
        let b = BLOCK.get(roster).copied().unwrap_or(0);
        name_of(&self.survival_names, b, place)
    }

    /// SURVIVAL record `place` of `roster`'s named (empty: its block's initials).
    fn name_survivor(&mut self, roster: usize, place: usize, name: String) {
        let b = BLOCK.get(roster).copied().unwrap_or(0);
        self.survival_names.retain(|n| !(n.0 == b && n.1 == place));
        if !name.is_empty() {
            self.survival_names.push((b, place, name));
        }
    }

    /// `roster`'s TRAINING records (a fresh one 03:00:00 by its block's initials).
    fn training_of(&self, roster: usize) -> Vec<(u32, String)> {
        let b = BLOCK.get(roster).copied().unwrap_or(0);
        let fresh = (TRAINING_FRESH, INITIALS.get(b as usize).copied().unwrap_or("AAA").to_string());
        self.training.iter().filter(|r| r.0 == b).map(|r| (r.1, r.2.clone())).chain(std::iter::repeat(fresh)).take(TRAINING_RECORDS).collect()
    }

    /// A drill done by `roster` in `frames`: its place among its four fastest, put there unnamed, if one.
    pub fn training_record(&mut self, roster: usize, frames: u32) -> Option<usize> {
        let b = *BLOCK.get(roster)?;
        let mut list = self.training_of(roster);
        let place = list.iter().position(|r| frames < r.0)?;
        list.insert(place, (frames, String::new()));
        list.truncate(TRAINING_RECORDS);
        self.training.retain(|r| r.0 != b);
        self.training.extend(list.into_iter().map(|(f, n)| (b, f, n)));
        Some(place)
    }

    /// Record `place` of `roster`'s named (empty: its block's initials, PCSX2 t4eng28).
    fn name_training(&mut self, roster: usize, place: usize, name: String) {
        let b = BLOCK.get(roster).copied().unwrap_or(0);
        let name = if name.is_empty() { INITIALS.get(b as usize).copied().unwrap_or("AAA").to_string() } else { name };
        if let Some(r) = self.training.iter_mut().filter(|r| r.0 == b).nth(place) {
            r.2 = name;
        }
    }

    /// A TIME ATTACK clear by `roster` in `time` hundredths: its place among its character's 20 fastest (0x1EA520), put
    /// there unnamed, if one.
    pub fn record(&mut self, roster: usize, time: u32) -> Option<usize> {
        let b = *BLOCK.get(roster)?;
        let place = self.times_of(b).iter().position(|&t| time < t)?;
        let mut list = self.times_of(b);
        list.insert(place, time);
        list.truncate(20);
        self.times.retain(|r| r.0 != b);
        self.times.extend(list.into_iter().map(|t| (b, t)));
        push_down(&mut self.time_names, b, place);
        Some(place)
    }

    /// Block `b`'s 20 TIME ATTACK records, hundredths (a fresh one 99'00"00).
    fn times_of(&self, b: u32) -> Vec<u32> {
        self.times.iter().filter(|r| r.0 == b).map(|r| r.1).chain(std::iter::repeat(TIME_FRESH)).take(20).collect()
    }

    /// TIME ATTACK record `place` of `roster`'s named (empty: its block's initials).
    fn name_time(&mut self, roster: usize, place: usize, name: String) {
        let b = BLOCK.get(roster).copied().unwrap_or(0);
        self.time_names.retain(|n| !(n.0 == b && n.1 == place));
        if !name.is_empty() {
            self.time_names.push((b, place, name));
        }
    }

    /// An older save's TIME ATTACK records, kept in frames then, to hundredths.
    fn upgraded(mut self) -> Self {
        self.times.extend(std::mem::take(&mut self.records).into_iter().map(|(b, f)| (b, hundredths(f))));
        self
    }

    /// A personal combo recorded, in its slot's old one's place.
    pub fn keep_combo(&mut self, combo: Combo) {
        self.combos.retain(|c| (c.character, c.slot) != (combo.character, combo.slot));
        self.combos.push(combo);
    }

    /// A TEKKEN FORCE run by `roster` scoring `score`: its character's best (over the fresh 30000), kept unnamed, if so.
    pub fn force_record(&mut self, roster: usize, score: u32) -> bool {
        let Some(&b) = BLOCK.get(roster) else { return false };
        if score <= self.force.iter().find(|r| r.0 == b).map_or(FORCE_FRESH, |r| r.1) {
            return false;
        }
        self.force.retain(|r| r.0 != b);
        self.force.push((b, score, INITIALS.get(b as usize).copied().unwrap_or("AAA").to_string()));
        true
    }

    /// `roster`'s TEKKEN FORCE record named.
    fn name_force(&mut self, roster: usize, name: String) {
        let b = BLOCK.get(roster).copied().unwrap_or(0);
        // (empty: its block's initials, there since the run)
        if let Some(r) = self.force.iter_mut().find(|r| r.0 == b && !name.is_empty()) {
            r.2 = name;
        }
    }

    /// `roster` cleared ARCADE or TIME ATTACK: its character's first clear opens the next reward (0x1EC530).
    pub fn clear(&mut self, roster: usize) -> bool {
        let Some(&b) = BLOCK.get(roster) else { return false };
        if self.cleared & 1 << b != 0 {
            return false;
        }
        self.cleared |= 1 << b;
        if let Some(k) = (0..REWARDS.len()).find(|&k| self.given & 1 << k == 0) {
            self.given |= 1 << k;
            self.earned |= REWARDS[k];
        }
        true
    }

    /// `roster` cleared STORY BATTLE (0x1EC5D8, table 0x310768): its character's own reward each time, and on its first
    /// clear a set one of [`REWARDS`] for some, the next one for the others.
    pub fn story_clear(&mut self, roster: usize) {
        let Some(&b) = BLOCK.get(roster) else { return };
        match b {
            7 => self.earned |= 1 << 23,
            8 => self.earned |= 1 << 22,
            15 => self.earned |= 1 << 13,
            16 => self.stages |= 1 << STATUE,
            _ => {}
        }
        let own = [(4, 4), (5, 3), (6, 0), (7, 6), (14, 0), (15, 8), (16, 2)].into_iter().find(|o| o.0 == b).map(|o| o.1);
        match own.filter(|&k| self.given & 1 << k == 0 && self.cleared & 1 << b == 0) {
            Some(k) => {
                (self.cleared, self.given) = (self.cleared | 1 << b, self.given | 1 << k);
                self.earned |= REWARDS[k];
            }
            None => {
                self.clear(roster);
            }
        }
    }
}

/// Tekken 4's front end.
pub struct Front {
    /// SCREEN WIDE: the screens' smoke and bars across a wider window (else the PS2's 4:3 screen on black).
    pub wide: bool,
    a: Assets,
    screen: Screen,
    prev: [Pad; 2],
    /// The pack's fighters by roster index.
    fighters: Vec<Option<usize>>,
    /// The roster open to pick (bits by roster index).
    open: u32,
    /// The pick, waiting for the VS screen's end; then taken by the app.
    picked: Option<Choice>,
    pub done: Option<Choice>,
    /// This frame's sounds and the music wanted (None: silence).
    pub sounds: Vec<Sound>,
    /// The save's controls (the app's, CONTROLLER SETUP changes them: the app keeps them) and the buttons each
    /// player's gamepad holds (CONTROLLER SETUP's SETTINGS).
    pub controls: Controls,
    pub held: [Vec<PadButton>; 2],
    /// SELECT newly pressed this step (the app's).
    pub select: bool,
    pub music: Option<Track>,
    music_new: bool,
    /// The save's progress, and a copy to keep once changed (taken by the app).
    progress: Progress,
    pub saved: Option<Progress>,
    /// The progress as last written (MEMORY CARD's LOAD DATA takes it back; `on_disk`: there is one) and SAVE DATA's
    /// write asked.
    disk: Progress,
    on_disk: bool,
    save_now: bool,
    /// The ARCADE run under way.
    ladder: Option<Ladder>,
    /// The ladders' last arena: [`FINAL_STAGE`]; Hon-Maru over a pak made before it was in.
    last_stage: usize,
    /// TEKKEN FORCE's run in play.
    pub force: Option<ForceRun>,
    /// TEAM BATTLE's select's team.
    /// TEAM BATTLE's select: P1's side, P2's too after A NEW CHALLENGER!!
    team_pick: [Option<TeamPick>; 2],
    /// The run's player's side: P2's once a challenger has taken ARCADE over (0x2A9878 +0x29).
    pub side: usize,
    /// P2's pad leads as the left player's: it chose a mode whose run only the left side plays.
    /// shortcut: PRACTICE, TRAINING and TEKKEN FORCE; upgrade by playing them on P2's side as the original
    pub second: bool,
    /// The sides a player chooses on, on a run's select ([`choosing`]).
    seats: [bool; 2],
    /// A pad in P2's port (the prompt's words).
    pub p2_pad: bool,
    /// A blocked pick remains editable. Show which slot needs another outfit.
    costume_notice: Option<(usize, u32)>,
    /// No one at P2's pads (the last step's).
    cpu: bool,
    /// The front end's own random numbers (the ladder's picks), moved each step.
    seed: u32,
    /// The wins of the VS session (P1, P2, draws).
    wins: [u32; 3],
    /// The side that won the VS session's last match and its wins in a row (0x35A460, gp-0x5310).
    pub streak: (usize, u32),
    /// The fight UI's document (`t4/ui/hud.json`: the banners' font for the VS screen's title).
    pub hud: Value,
    /// A movie to play now (`t4/video/NN`; taken by the app), then this front end again.
    pub movie: Option<usize>,
    /// The title's moving background.
    bg: Option<crate::movie::Movie>,
    /// The boot's namco logo (frames shown), before the opening.
    boot: u32,
    /// The records scene's end took the boot's logo last (gp-0x61FC, 0 at boot): the demo is next.
    attract_demo: bool,
    /// The attract demo's song: the first of its two (sound state +0x1E), turned each demo.
    demo_turn: bool,
    /// The run over: MODE SELECT's item after its records, and the arena behind them (None: the last fight's).
    pub after_run: (usize, Option<usize>),
    /// MODE SELECT's row, kept while the modes play.
    row: usize,
    /// PRACTICE's pause menu while open, and its settings (they stay for the session).
    pub pause: Option<Pause>,
    /// The fight pause's row, kept for its next opening (0x35A7A0+0x38; RETURN TO MODE SELECT's goes back to the first).
    pause_at: usize,
    pub practice: [usize; 5],
    pub training: Training,
    /// THEATER's command list under way (0x210000: a page set, a movie) and its cell to come back to.
    theater: Option<(usize, std::collections::VecDeque<Show>)>,
    /// THEATER's MUSIC page.
    jukebox: Jukebox,
    /// TAG BRAWL's setup done (taken by the app), 3P's and 4P's pads (the app's, each step) and their last.
    pub brawl: Option<crate::tagrun::TagSetup>,
    pub online: bool,
    pub replays: bool,
    pub more: [Pad; 2],
    more_prev: [Pad; 2],
    /// EXTRA FIGHTERS' fighters (the app's, from the Tekken Tag Tournament pack; none: no such row nor page).
    pub extras: Vec<ExtraFighter>,
}

/// THEATER's MUSIC page (update 0x2116F8, its list 0x2145C8): the cursor over the songs and EXIT after them, the list's
/// first row, the song playing (0x211500), the frames since it was picked, how long up or down has been held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Jukebox {
    open: bool,
    cursor: usize,
    top: usize,
    playing: Option<usize>,
    age: u32,
    held: u32,
}

/// The songs MUSIC's list shows at once, 24 lines apart.
const SONG_ROWS: usize = 11;

impl Jukebox {
    /// Up or down (`step`; `fresh` just pressed, else held: again after 20 frames, then every 4, 0x1977D0, but not round
    /// the list's end), over `songs` rows and EXIT; did the cursor move?
    fn turn(&mut self, step: Option<bool>, fresh: bool, songs: usize) -> bool {
        let Some(down) = step else {
            self.held = 0;
            return false;
        };
        self.held = if fresh { 1 } else { self.held + 1 };
        let end = self.cursor == if down { songs } else { 0 };
        if !fresh && (end || self.held < 20 || !self.held.is_multiple_of(4)) {
            return false;
        }
        self.cursor = match (down, end) {
            (true, true) => 0,
            (false, true) => songs,
            (true, false) => self.cursor + 1,
            (false, false) => self.cursor - 1,
        };
        // (EXIT, under the list, leaves the list at its end)
        let last = self.cursor.min(songs.saturating_sub(1));
        self.top = self.top.clamp((last + 1).saturating_sub(SONG_ROWS), last);
        true
    }
}

/// A row of a THEATER cell: its kind, the story whose ending opens it (-1: open) and what it shows.
type TheaterRow = (u8, i64, Vec<Show>);

/// THEATER's 20 cells from front.json's `theater_cells`.
fn theater_cells(doc: &Value) -> Vec<Vec<TheaterRow>> {
    let show = |v: &Value| {
        let n = v[1].as_u64()? as usize;
        match v[0].as_u64()? {
            0 | 1 => Some(Show::Pages(n)),
            2 => Some(Show::Movie(n)),
            // (0x198EB8: the fight's set-up turns the number over)
            3 if n < 2 => Some(Show::Embu(1 - n)),
            _ => None,
        }
    };
    let row = |v: &Value| {
        let shows: Vec<Show> = v[2].as_array()?.iter().filter_map(show).collect();
        (!shows.is_empty()).then_some((v[0].as_u64()? as u8, v[1].as_i64()?, shows))
    };
    doc["theater_cells"].as_array().into_iter().flatten().map(|c| c.as_array().into_iter().flatten().filter_map(row).collect()).collect()
}

/// What THEATER's command list shows next: a page set (0 / 1), a movie (2), an EMBU (3).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Show {
    Pages(usize),
    Movie(usize),
    Embu(usize),
}

/// A fight's pause menu (PRACTICE's FREESTYLE has rows of its own): its row, and the COMMAND LIST page (the rows' names
/// and commands, the top row shown) when open.
pub struct Pause {
    cursor: usize,
    frame: u32,
    /// The COMMAND LIST's rows (name, command as drawn: 0xF0 xx its pictures) and P1's roster index (its face and name).
    rows: Vec<(String, String)>,
    roster: Option<usize>,
    /// The dummy's rows DEFENCE can play, its roster index and each row's number in its move list.
    pub dummy: (Vec<(String, String)>, Option<usize>, Vec<usize>),
    /// P1's rows' numbers in its move list, those with a demonstration.
    pub demos: Vec<Option<usize>>,
    /// Its own combos' rows, after the others (PRACTICE: which are recorded), and their instructions open.
    pub combos: Option<[bool; COMBOS]>,
    told: bool,
    list: Option<usize>,
    /// Its rows (PRACTICE's [`ALL_ROWS`], [`CPU_ROWS`] and [`DEFENCE_ROWS`], else [`FIGHT_ROWS`], [`FORCE_PAUSE`] or [`TRAINING_ROWS`]).
    shown: &'static [usize],
    /// The mode, for its colours.
    mode: Mode,
    /// Frames of its intro gone ([`PAUSE_INTRO`]: over; again after a page).
    intro: u32,
    /// RETURN TO MODE SELECT's question, PRACTICE's CHARACTER SELECT's too (Some(true): YES picked).
    ask: Option<bool>,
    /// TEKKEN FORCE's HOW TO PLAY page open.
    how: bool,
    /// CONTROLLER SETUP's page open: each player's row (SETTINGS, VIBRATION, DEFAULT, EXIT) and DEFAULT's question
    /// (Some(true): YES picked).
    setup: Option<[(usize, Option<bool>); 2]>,
}

/// CONTROLLER SETUP's buttons in the page's order (nodes 1401-1408: L2, L1, R2, R1, triangle, square, circle, cross)
/// and a button's commands in the order right steps through them (PCSX2 t4eng30 shots/cyc: (OFF), RP+LK, LP+RK, RP+RK,
/// LP+LK, LK+RK, LP+RP, RK, LK, RP, LP; buttons 1-4 LP, RP, LK, RK), each with its picture (file 1400's 33-43).
const SETUP_BUTTONS: [PadButton; 8] = [PadButton::L2, PadButton::L1, PadButton::R2, PadButton::R1, PadButton::North, PadButton::West, PadButton::East, PadButton::South];
const SETUP_COMMANDS: [(u8, i32); 11] = [(0, 33), (6, 41), (9, 40), (10, 42), (5, 39), (12, 43), (3, 38), (8, 36), (4, 37), (2, 34), (1, 35)];
/// CONTROLLER SETUP's help lines (OPTIONS', file 9) by row: SETTINGS, VIBRATION off / on, DEFAULT, its question NO /
/// YES, EXIT (the pause's).
const SETUP_HELP: [usize; 7] = [37, 39, 38, 40, 41, 42, 128];

/// CONTROLLER SETUP's frame (the fight pause's page and OPTIONS'): each player's panel by its own pad (`prev` the last
/// frame's); whether it was left, and its sound.
fn setup_step(controls: &mut Controls, held: &[Vec<PadButton>; 2], setup: &mut [(usize, Option<bool>); 2], pads: [Pad; 2], prev: [Pad; 2]) -> (bool, Option<u16>) {
    let mut se = None;
    let mut exit = false;
    for (k, (row, ask)) in setup.iter_mut().enumerate() {
        let hit = |f: fn(&Pad) -> bool| f(&pads[k]) && !f(&prev[k]);
        let (ok, back, start) = (hit(|p| p.buttons & 1 != 0), hit(|p| p.buttons & 4 != 0), hit(|p| p.start));
        let (up, down, left, right) = (hit(|p| p.up), hit(|p| p.down), hit(|p| p.left), hit(|p| p.right));
        let pad = &mut controls.pads[k];
        match (*row, *ask) {
            (_, Some(yes)) if left || right => {
                *ask = Some(!yes);
                se = Some(11);
            }
            (_, Some(yes)) if ok || back => {
                if yes && ok {
                    *pad = Default::default();
                }
                *ask = None;
                se = Some(if yes && ok { 10 } else { 8 });
            }
            (_, Some(_)) => {}
            _ if up || down => {
                *row = (*row + if up { 3 } else { 1 }) % 4;
                se = Some(11);
            }
            // SETTINGS: the button held steps through its commands
            // shortcut: a gamepad's buttons only (a keyboard changes its keys in OPTION > KEYBOARD);
            // upgrade with KEY CONFIGURATION's keyboard lists
            (0, None) if left || right => {
                let held = held.get(k).map_or(&[][..], Vec::as_slice);
                if let Some(&b) = SETUP_BUTTONS.iter().find(|b| held.contains(b)) {
                    let at = SETUP_COMMANDS.iter().position(|c| pad.command(b) == Command::Buttons(c.0)).unwrap_or(0);
                    let n = SETUP_COMMANDS.len();
                    let c = SETUP_COMMANDS[(at + if right { 1 } else { n - 1 }) % n].0;
                    pad.set(b, if c == 0 { Command::None } else { Command::Buttons(c) });
                    se = Some(11);
                }
            }
            (1, None) if left || right => {
                pad.vibration = !pad.vibration;
                se = Some(11);
            }
            (2, None) if ok => {
                *ask = Some(false);
                se = Some(10);
            }
            (3, None) if ok => exit = true,
            _ if start || back => exit = true,
            _ => {}
        }
    }
    (exit, if exit { Some(8) } else { se })
}

/// PRACTICE's mode and its two other modes' settings (0x2AFC78).
#[derive(Clone, Debug)]
pub struct Training {
    /// +0x280: 0 FREESTYLE, 1 VS CPU TRAINING, 2 DEFENSIVE TRAINING.
    pub mode: usize,
    /// CPU LEVEL (+0x2D8) and INTERVAL (+0x2C8).
    pub level: usize,
    pub interval: usize,
    /// The rows of the dummy's move list DEFENCE plays (+0x328).
    pub picked: Vec<usize>,
}

impl Default for Training {
    fn default() -> Self {
        Self { mode: 0, level: 1, interval: 1, picked: Vec::new() }
    }
}

impl Training {
    /// A fight of PRACTICE begins (0x1AC770): FREESTYLE, nothing picked; CPU LEVEL stays.
    pub fn begin(&mut self) {
        *self = Self { level: self.level, ..Self::default() };
    }

    /// VS CPU's CPU (0x1AC3E8): CPU LEVEL's difficulty and stage.
    pub fn cpu(&self) -> tekken_sim::t4::cpu::Level {
        let (difficulty, stage) = [(0, 3), (1, 2), (1, 5), (2, 5), (3, 7)][self.level.min(4)];
        tekken_sim::t4::cpu::Level { mode: Mode::Practice.number(), difficulty, stage }
    }
}

impl Pause {
    /// The personal combo at the COMMAND LIST's row `row`: which, and whether it is recorded.
    fn combo_at(&self, row: usize) -> Option<(usize, bool)> {
        let k = row.checked_sub(self.rows.len().checked_sub(COMBOS)?)?;
        Some((k, *self.combos?.get(k)?))
    }

    /// `character`'s own combos' rows, as `kept` in the save.
    pub fn show_combos(&mut self, kept: &[Combo], character: u16) {
        if self.combos.is_some() {
            self.rows.truncate(self.rows.len() - COMBOS);
        }
        let of = |k: usize| kept.iter().find(|c| c.character == character && c.slot == k);
        self.rows.extend((0..COMBOS).map(|k| (format!("Personal Combo {}", k + 1), of(k).map_or("Not registered".into(), Combo::date))));
        self.combos = Some(std::array::from_fn(|k| of(k).is_some()));
    }
}

/// What the pause menu chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    CharacterSelect,
    ModeSelect,
    /// The COMMAND LIST's row (its number in the move list) to demonstrate: the menu stays for its return.
    Demo(usize),
    /// One of the player's own combos to play or to record, as [`PauseAction::Demo`].
    Play(usize),
    Record(usize),
}

/// FREESTYLE's rows' separators (nodes 100 + k) and the settings' rows (TRAINING DUMMY, COUNTER ATTACK, COMMAND
/// CAPTURE, ATTACK DATA, HIT ANALYSIS: their value nodes 500 + k), each value's picture and help line (file 11).
const PAUSE_ROWS: usize = 10;
const ALL_ROWS: [usize; PAUSE_ROWS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
/// TRAINING's pause (PCSX2 t4eng27 r10: CANCEL, COMMAND LIST, CONTROLLER SETUP, RETURN TO MODE SELECT; 10 is CONTROLLER
/// SETUP), drawn by the fight pause's layout (file 1400): its rows' pictures and help lines (file 10).
const TRAINING_ROWS: [usize; 4] = [1, 2, 10, 9];
/// The fights' against the CPU (0x1A9610's variant 0: DIFFICULTY LEVEL is 11) and TEKKEN FORCE's (1: HOW TO PLAY, 12);
/// two players', TIME ATTACK's, SURVIVAL's and TAG BRAWL's (2) are TRAINING's.
const FIGHT_ROWS: [usize; 5] = [1, 2, 11, 10, 9];
const FORCE_PAUSE: [usize; 5] = [1, 12, 2, 10, 9];
/// A fight's pause row: its picture and help line.
const FIGHT_LOOK: [(usize, i32, usize); 6] = [(1, 3, 0), (2, 4, 1), (11, 5, 2), (10, 6, 7), (9, 7, 8), (12, 8, 9)];
/// DIFFICULTY LEVEL's pictures, EASY to ULTRA HARD.
const DIFFICULTY_PICS: [i32; 5] = [11, 10, 12, 13, 14];
/// The pause's intro (0x273578, FREESTYLE's 0x2700C8): the bars grow over 6 frames, the rows come by 16, no input before its end.
const PAUSE_INTRO: u32 = 17;
/// RETURN TO MODE SELECT's square, YES / NO not picked.
const GREY: [f32; 3] = [0.314; 3];
/// PRACTICE's modes (+0x280) besides FREESTYLE: VS CPU TRAINING (0x2E1C18) and DEFENSIVE TRAINING (0x2E1C38), the other
/// rows' places left empty; row 3 is CPU LEVEL and INTERVAL in them.
const CPU_ROWS: [usize; 8] = [0, 1, 2, 3, 6, 7, 8, 9];
const DEFENCE_ROWS: [usize; 9] = [0, 1, 2, 3, 4, 6, 7, 8, 9];
const PRACTICE_ROWS: [&[usize]; 3] = [&ALL_ROWS, &CPU_ROWS, &DEFENCE_ROWS];
const SETTING_ROWS: [usize; 5] = [3, 4, 5, 6, 7];
const VALUES: [&[(i32, usize)]; 5] = [
    &[(18, 3), (20, 4), (21, 5), (22, 6), (23, 7), (24, 8), (25, 9), (26, 10), (27, 11), (28, 12), (29, 13)],
    &[(19, 14), (30, 50)],
    &[(19, 15), (30, 51)],
    &[(19, 16), (31, 17), (32, 18)],
    &[(19, 19), (30, 52)],
];
/// CPU LEVEL's and INTERVAL's, as [`VALUES`]; the MEDIUM (1) and NORMAL (1) of each are green.
const LEVELS: [(i32, usize); 5] = [(33, 25), (34, 26), (35, 27), (36, 28), (37, 29)];
const INTERVALS: [(i32, usize); 3] = [(40, 39), (39, 40), (38, 41)];
/// COUNTER ATTACK's, ATTACK DATA's and HIT ANALYSIS's help lines in VS CPU TRAINING and DEFENSIVE TRAINING (0x26F408, 0x26F53C).
const MODE_HELP: [[&[usize]; 3]; 2] = [[&[], &[30, 31, 32], &[33, 53]], [&[42, 54], &[43, 44, 45], &[46, 55]]];
/// The other rows' help lines in each mode: MODE SELECT, CANCEL, COMMAND LIST, CHARACTER SELECT, RETURN TO MODE SELECT.
const ROW_HELP: [[usize; 5]; 3] = [[0, 1, 2, 20, 21], [22, 23, 24, 34, 35], [36, 37, 38, 34, 48]];
/// CHARACTER SELECT's and RETURN's question: its help lines (NO first), its YES and NO nodes.
/// MEMORY CARD's messages (0x22F780, file 15's 8, 9, 12, 13, 21-23, 30) in the order LOAD and SAVE go through them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CardMsg {
    Load,
    Loading,
    Loaded,
    NoData,
    SaveNew,
    Overwrite,
    Saving,
    Saved,
    /// The box shrinking to its middle.
    Close,
}

/// The sounds of a card's work done and failed (0x10A9, 0x10A8).
const CARD_DONE: u16 = 169;
const CARD_FAIL: u16 = 168;

impl CardMsg {
    /// Its text and the box's colour (the table 0x321DB0; alpha of 0x80).
    /// shortcut: English in every pack; the disc's five languages with file 15 in the converter
    fn look(self) -> (&'static str, [f32; 4]) {
        const ASK: [f32; 4] = [32.0, 48.0, 160.0, 64.0];
        const WORK: [f32; 4] = [152.0, 152.0, 0.0, 64.0];
        match self {
            CardMsg::Load => ("Load Tekken 4 System Data?", ASK),
            CardMsg::Loading => ("Loading Tekken 4 System Data.\nDo not turn power off or remove Memory Card (PS2).", WORK),
            CardMsg::Loaded => ("Load complete.", ASK),
            CardMsg::NoData => ("Memory Card (PS2) found in MEMORY CARD slot 1\ndoes not contain Tekken 4 System Data.", [176.0, 64.0, 0.0, 64.0]),
            CardMsg::SaveNew => ("Save new Tekken 4 System Data\nin Memory Card (PS2) in MEMORY CARD slot 1?", ASK),
            CardMsg::Overwrite => ("Overwrite Tekken 4 System Data\nin Memory Card (PS2) in MEMORY CARD slot 1?", ASK),
            CardMsg::Saving => ("Saving Tekken 4 System Data.\nDo not turn power off or remove Memory Card (PS2).", WORK),
            CardMsg::Saved => ("Save complete.", ASK),
            CardMsg::Close => ("", [0.0; 4]),
        }
    }

    fn asks(self) -> bool {
        matches!(self, CardMsg::Load | CardMsg::SaveNew | CardMsg::Overwrite)
    }
}

/// MEMORY CARD's box: its message, the one it grows from over 8 frames (0x1ED108; `t` left), the frames it has stood
/// and the answer (NO first).
#[derive(Clone, Debug)]
struct CardAsk {
    msg: CardMsg,
    from: CardMsg,
    t: u32,
    stood: u32,
    yes: bool,
}

impl CardAsk {
    fn new(msg: CardMsg) -> Self {
        CardAsk { msg, from: CardMsg::Close, t: 8, stood: 0, yes: false }
    }

    /// A frame with P1's left, right and any button: whether the box is gone, and the message just reached.
    fn step(&mut self, left: bool, right: bool, press: bool, se: &mut Vec<u16>) -> (bool, Option<CardMsg>) {
        if self.t > 0 {
            self.t -= 1;
            return (self.t == 0 && self.msg == CardMsg::Close, None);
        }
        self.stood += 1;
        let next = match self.msg {
            m if m.asks() => {
                if press {
                    // (0x1ED8E8: 8 on YES, 30 on NO)
                    se.push(if self.yes { 8 } else { 30 });
                    match m {
                        _ if !self.yes => CardMsg::Close,
                        CardMsg::Load => CardMsg::Loading,
                        _ => CardMsg::Saving,
                    }
                } else {
                    if left != right && left != self.yes {
                        self.yes = left;
                        se.push(11);
                    }
                    return (false, None);
                }
            }
            // shortcut: the PS2 holds these as long as its card works; ours is written at once
            CardMsg::Loading | CardMsg::Saving if self.stood >= 60 => {
                se.push(CARD_DONE);
                if self.msg == CardMsg::Loading {
                    CardMsg::Loaded
                } else {
                    CardMsg::Saved
                }
            }
            // (0x22FB60: 60 frames)
            CardMsg::Loaded | CardMsg::Saved if self.stood >= 60 => CardMsg::Close,
            CardMsg::NoData if press => CardMsg::Close,
            _ => return (false, None),
        };
        *self = CardAsk { from: self.msg, ..CardAsk::new(next) };
        (false, Some(next))
    }

    /// The box (x, y, width, height) and its colour now (0x1ED3E8: from y 200, 24 wider than its widest line, 24 a line
    /// and 16; a question a line more), between the last message's and this one's while it grows.
    fn now(&self, width: impl Fn(&str) -> f32) -> ([f32; 4], [f32; 4]) {
        let end = |m: CardMsg| {
            let (text, colour) = m.look();
            let w = text.lines().map(&width).fold(0.0, f32::max) + 24.0;
            let h = 24.0 * (text.lines().count() + usize::from(m.asks())) as f32 + 16.0;
            ([320.0 - (w / 2.0).floor(), 200.0, w, h], colour)
        };
        // (a closed box: nothing at the middle of the other; opening, at its top)
        let shut = |m: CardMsg, y: f32| if m == CardMsg::Close { ([320.0, y, 0.0, 0.0], [0.0; 4]) } else { end(m) };
        let (to, from) = (shut(self.msg, 200.0 + end(self.from).0[3] / 2.0), shut(self.from, 200.0));
        let k = 1.0 - self.t as f32 / 8.0;
        let mix = |a: [f32; 4], b: [f32; 4]| [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * k);
        (mix(from.0, to.0), mix(from.1, to.1))
    }
}

const PRACTICE_ASK: [([usize; 2], [i32; 2]); 2] = [([58, 59], [526, 527]), ([60, 61], [528, 529])];
/// The values' colours (0x26E550's): the first one of each setting green, the others orange.
const VALUE: [f32; 4] = [0.0, 0.784, 0.0, 0.4];
const ALTERED: [f32; 4] = [0.784, 0.251, 0.0, 0.8];
const LIST_ROWS: usize = 4;

/// Subtract picture `file` (a PNG) times `k` over `rect`, which egui's own blends cannot.
fn subtract(painter: &egui::Painter, rect: egui::Rect, file: &Path, k: f32) {
    thread_local! {
        static SENT: std::cell::RefCell<HashMap<std::path::PathBuf, u32>> = std::cell::RefCell::default();
    }
    let id = SENT.with_borrow_mut(|sent| {
        let next = sent.len() as u32;
        *sent.entry(file.to_path_buf()).or_insert_with(|| {
            match art::load_png(file) {
                Ok(image) => {
                    let texels: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                    kumite_sdk::mixed(next, image.resolution().map(|n| n as u32), &texels);
                }
                Err(e) => log::warn!("{}: {e:#}", file.display()),
            }
            next
        })
    });
    if k > 0.0 {
        kumite_sdk::egui::mixed(painter, rect, id, kumite_sdk::Mix::Subtract(k));
    }
}

impl Front {
    /// Where the CPU's parameters are read from (0x1C30E8): the game's mode ([`Mode::number`]), the GAME DIFFICULTY and the
    /// match up the ladder (+0x30), or the ladder's own level (SURVIVAL by its wins, TEAM BATTLE by its battle +0x44).
    pub fn cpu_level(&self, mode: Mode) -> tekken_sim::t4::cpu::Level {
        // (the PS2's VS BATTLE needs two pads (0x30D4C8): its CPU against one, and TAG BRAWL's, are OpenKumite's; they
        // play ARCADE's last stage at the GAME DIFFICULTY, not its first fight's, which waits 300-400 frames an attack)
        let first = if mode == Mode::Vs { 7 } else { 0 };
        let mode = mode.number();
        let (difficulty, stage) = self.ladder.as_ref().map_or((self.progress.difficulty, first), |l| l.level.unwrap_or((self.progress.difficulty, l.at)));
        tekken_sim::t4::cpu::Level { mode, difficulty, stage }
    }

    /// The front end of the pack under the game root `root` (MODE SELECT first) with the save's progress; None without its
    /// front.json.
    pub fn load(root: &Path, progress: Option<&Progress>) -> Option<Front> {
        let doc: Value = tekken_sim::data::load(&root.join("t4/front/front.json")).map_err(|e| log::warn!("Tekken 4's front end: {e:#}")).ok()?;
        let s = |k: &str| doc[k].as_str().unwrap_or_default().to_string();
        let manifest: Value = ["t4/manifest.json", "../../t4/manifest.json"].iter().find_map(|f| tekken_sim::data::load(&root.join(f)).ok()).unwrap_or_default();
        let fighters = ROSTER.iter().map(|name| manifest["fighters"].as_array()?.iter().find(|f| f["name"].as_str() == Some(name))?["id"].as_u64().map(|i| i as usize)).collect::<Vec<_>>();
        let fighters = if fighters.iter().all(Option::is_none) { Self::fighters_on_disk(root) } else { fighters };
        // (a roster that is another costume of its block, Lee, Panda, Eddy, Miharu: its block's pack fighter)
        let fighters: Vec<Option<usize>> = (0..fighters.len()).map(|r| fighters[r].or_else(|| (0..fighters.len()).filter(|&o| BLOCK.get(o) == BLOCK.get(r)).find_map(|o| fighters[o]))).collect();
        let a = Assets {
            root: root.to_path_buf(),
            frame: Layout::load(root, &s("frame")),
            mode: Layout::load(root, &s("mode_select")),
            select: Layout::load(root, &s("vs_select")),
            arcade: Layout::load(root, &s("arcade_select")),
            practice: Layout::load(root, &s("practice_select")),
            survival: Layout::load(root, &s("survival_select")),
            team: Layout::load(root, &s("team_select")),
            training: Layout::load(root, &s("training")),
            freestyle: Layout::load(root, &s("freestyle")),
            theater: Layout::load(root, &s("theater")),
            practice_messages: doc["practice_messages"].as_array().map(|m| m.iter().map(|s| s.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default(),
            pause: Layout::load(root, &s("pause")),
            records: Layout::load(root, &s("records")),
            options: ["options", "game_options", "sound_options", "controller", "display", "memory_card"].map(|n| Layout::load(root, &s(n))),
            pause_messages: doc["pause_messages"].as_array().map(|m| m.iter().map(|s| s.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default(),
            force_messages: doc["force_messages"].as_array().map(|m| m.iter().map(|s| s.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default(),
            options_messages: doc["options_messages"].as_array().map(|m| m.iter().map(|s| s.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default(),
            command_messages: doc["command_messages"].as_array().map(|m| m.iter().map(|s| s.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default(),
            font: doc["font"].clone(),
            font7: doc["font7"].clone(),
            font8: doc.get("font8").unwrap_or(&doc["font"]).clone(),
            cells: theater_cells(&doc),
            songs: doc["theater_songs"].as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_str()?.to_string(), song_track(root, &r[1])?))).collect(),
            messages: doc["messages"].as_array().map(|m| m.iter().map(|s| s.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default(),
            vs: doc["vs"].clone(),
            music: doc["music"].clone(),
            se: tekken_sim::data::load(&root.join("t4/sound/se.json")).unwrap_or_default(),
            title: files(&doc["title"]),
            demo: files(&doc["demo"]),
            story: tekken_sim::data::load(&root.join("t4/story/story.json")).map_err(|e| log::warn!("Tekken 4's STORY BATTLE: {e:#}")).unwrap_or_default(),
            movies: tekken_sim::data::load(&root.join("t4/video/movies.json")).unwrap_or_default(),
            ending: tekken_sim::data::load(&root.join("t4/force/ending.json")).map_err(|e| log::warn!("TEKKEN FORCE's ending: {e:#}")).unwrap_or_default(),
        };
        let mut f = Front {
            wide: true,
            a,
            screen: Screen::Mode { cursor: 0, frame: 0, open: 6, phase: 0.0, idle: 0, leave: None, pics: vec![(0, 2, 0)], diff: None },
            prev: [Pad::default(); 2],
            open: opened(&fighters, progress.map_or(0, |p| p.earned)),
            fighters,
            progress: progress.cloned().unwrap_or_default().upgraded(),
            saved: None,
            disk: progress.cloned().unwrap_or_default(),
            on_disk: progress.is_some(),
            save_now: false,
            ladder: None,
            last_stage: if kumite_fs::exists(&root.join(format!("t4/stage_{FINAL_STAGE:02}.glb"))) { FINAL_STAGE } else { HON_MARU },
            force: None,
            team_pick: [None, None],
            side: 0,
            second: false,
            seats: [true, false],
            p2_pad: false,
            costume_notice: None,
            cpu: false,
            seed: 0x1234_5678,
            picked: None,
            done: None,
            sounds: Vec::new(),
            controls: Controls::default(),
            select: false,
            held: Default::default(),
            music: None,
            music_new: false,
            wins: [0; 3],
            streak: (0, 0),
            hud: tekken_sim::data::load(&root.join("t4/ui/hud.json")).unwrap_or_default(),
            movie: None,
            bg: None,
            boot: 0,
            attract_demo: false,
            demo_turn: false,
            row: 0,
            after_run: (4, None),
            pause: None,
            pause_at: 0,
            practice: [0, 0, 0, 1, 0],
            training: Training::default(),
            theater: None,
            jukebox: Jukebox::default(),
            brawl: None,
            online: false,
            replays: false,
            more: [Pad::default(); 2],
            more_prev: [Pad::default(); 2],
            extras: Vec::new(),
        };
        f.mode_select();
        if progress.is_none()
            && let Screen::Mode { diff, .. } = &mut f.screen
        {
            *diff = Some(1);
        }
        Some(f)
    }

    /// The fighters by their files when the manifest is not beside the root: the roster's own order of the move lists'
    /// names (`t4/fighters/NN.json` `name`).
    fn fighters_on_disk(root: &Path) -> Vec<Option<usize>> {
        let names: Vec<(usize, String)> = (0..32)
            .filter_map(|i| {
                let v: Value = tekken_sim::data::load(&root.join(format!("t4/fighters/{i:02}.json"))).ok()?;
                Some((i, v["name"].as_str()?.to_string()))
            })
            .collect();
        ROSTER.iter().map(|n| names.iter().find(|(_, m)| m == n).map(|(i, _)| *i)).collect()
    }

    /// Back to MODE SELECT, the cursor where it was left (+0x36E988: cleared at power on only).
    pub fn mode_select(&mut self) {
        self.mode_select_at(self.row);
    }

    /// MODE SELECT's rows: THEATER the tenth once open (0x1EC820: the save's +0x75), or with everything unlocked.
    fn theater_open(&self) -> bool {
        self.progress.theater || crate::save::unlock_all_characters()
    }

    fn mode_rows(&self) -> usize {
        if self.theater_open() {
            10
        } else {
            9
        }
    }

    /// The combos recorded in PRACTICE's COMMAND LIST.
    pub fn combos(&self) -> &[Combo] {
        &self.progress.combos
    }

    /// A combo recorded: in the save, and in the list open.
    pub fn keep_combo(&mut self, combo: Combo) {
        let who = combo.character;
        self.progress.keep_combo(combo);
        self.saved = Some(self.progress.clone());
        if let Some(p) = self.pause.as_mut() {
            p.show_combos(&self.progress.combos, who);
        }
    }

    /// The progress to write now, if any: a change with MEMORY CARD's AUTO SAVE on, or its SAVE DATA.
    pub fn written(&mut self) -> Option<Progress> {
        let changed = self.saved.take().is_some();
        if !(std::mem::take(&mut self.save_now) || changed && self.progress.options.auto_save) {
            return None;
        }
        self.disk = self.progress.clone();
        self.on_disk = true;
        Some(self.disk.clone())
    }

    /// The rounds to win and each round's clock GAME OPTIONS set for `mode` (None: the mode's own).
    /// shortcut: every mode but SURVIVAL, TEAM BATTLE and TRAINING takes them; upgrade once traced per mode
    pub fn game_rules(&self, mode: Mode) -> Option<(u32, u32)> {
        let o = &self.progress.options;
        let secs = ROUND_TIMES.get(o.time).copied().unwrap_or(60);
        (!matches!(mode, Mode::Survival | Mode::Team | Mode::Training | Mode::Practice)).then_some((o.rounds.clamp(1, 5), secs.saturating_mul(60)))
    }

    /// SOUND OPTIONS' BGM and SE VOLUME (0..1) and SPEAKER OUTPUT's MONO.
    /// (The driver's own steps are even: 0x31DC40 to 0x68, 0x31DC70 to 0x80.)
    pub fn volumes(&self) -> (f32, f32, bool) {
        let o = &self.progress.options;
        (o.bgm.min(10) as f32 / 10.0, o.se.min(10) as f32 / 10.0, o.mono)
    }

    /// GUARD DAMAGE in `mode` (0x1DDB80: the save's +3 for every mode but TIME ATTACK, SURVIVAL and TEKKEN FORCE, 5 / 6 / 9,
    /// which set 0x197C28(0)).
    pub fn guard_damage(&self, mode: Mode) -> bool {
        self.progress.options.guard_damage && !matches!(mode, Mode::TimeAttack | Mode::Survival)
    }

    /// TAG BRAWL stores one button per distinct outfit on each portrait.
    /// Kuma's second model belongs to Panda. Lee and Violet have two each.
    pub fn brawl_roster(&self) -> crate::menu::Roster {
        let characters = (0..ROSTER.len())
            // (Combot once: roster 16 is its second row)
            .filter(|&r| self.fighters.get(r).copied().flatten().is_some() && self.open & 1 << r != 0 && !ROSTER[..r].contains(&ROSTER[r]))
            .map(|r| {
                let costumes = match r {
                    10 => vec![1],    // Kuma
                    21 => vec![2, 4], // Violet
                    _ if button_of(r) != 1 => vec![usize::from(button_of(r))],
                    _ => vec![1, 3],
                };
                crate::menu::Character { id: r, name: ROSTER[r].to_uppercase(), costumes, extra: false, prefix: String::new(), face: None }
            })
            // (EXTRA FIGHTERS, one costume each)
            .chain(self.extra_rosters(Mode::Vs).zip(&self.extras).map(|(id, e)| crate::menu::Character {
                id,
                name: e.name.clone(),
                costumes: vec![1],
                extra: false,
                prefix: String::new(),
                face: Some(e.face.clone()),
            }))
            .collect();
        crate::menu::Roster { characters, ..Default::default() }
    }

    /// The pack's fighter of TAG BRAWL roster index `c`'s character.
    pub fn brawl_fighter(&self, roster: &crate::menu::Roster, c: usize) -> Option<usize> {
        let id = roster.characters.get(c)?.id;
        let extra = || self.extras.get(id.checked_sub(EXTRA_ROSTER)?).map(|e| tekken::t4::TTT + e.record);
        self.fighters.get(id).copied().flatten().or_else(extra)
    }

    /// TAG BRAWL's match from its setup: the main fight's choice (slots 1 and 3, each team's first, on one of VS's
    /// arenas at random, its locked STATUE and HON-MARU among them), each slot's pack fighter and costume button.
    pub fn brawl_match(&self, setup: &crate::tagrun::TagSetup) -> Option<(Choice, [usize; 4], [u8; 4])> {
        let roster = self.brawl_roster();
        let ids = setup.slots.map(|s| self.brawl_fighter(&roster, s.character));
        let ids = [ids[0]?, ids[1]?, ids[2]?, ids[3]?];
        let rosters = setup.slots.map(|s| roster.characters.get(s.character).map_or(0, |c| c.id));
        let buttons = setup.slots.map(|s| roster.characters.get(s.character)?.costumes.get(s.costume).copied().map(|b| b as u8));
        let buttons = [buttons[0]?, buttons[1]?, buttons[2]?, buttons[3]?];
        let st = STAGES.iter().map(|s| s.0).nth(self.seed as usize % STAGES.len()).unwrap_or(0);
        let choice = Choice { mode: Mode::Vs, rosters: [rosters[0], rosters[2]], fighters: [ids[0], ids[2]], buttons: [buttons[0], buttons[2]], stage: 200 + st, area: None };
        Some((choice, ids, buttons))
    }

    /// TAG BRAWL's setup again with the last match's picks.
    pub fn brawl_again(&mut self, setup: crate::tagrun::TagSetup) {
        let roster = self.brawl_roster();
        self.screen = Screen::Brawl(Box::new(crate::tagrun::TagSelect::with(setup, &roster)));
        self.bg = None;
        self.select_music();
    }

    /// Keep both keyboard layouts available to P1 until P2 takes a slot with START.
    pub fn brawl_p2(&self) -> bool {
        matches!(&self.screen, Screen::Brawl(t) if t.slots.iter().any(|s| s.player == Some(1)))
    }

    /// TAG BRAWL's screens a step (true: one is up): its modes' list (1P's), then the setup's keys by player, 1P's and
    /// 2P's from `pads`, 3P's and 4P's from [`Front::more`] (a press each: the directions, START, buttons 1, 2 and 4 a
    /// pick, button 3 back as the menus' cross).
    fn step_brawl(&mut self, pads: [Pad; 2], prev: [Pad; 2]) -> bool {
        use crate::menu::{Key, Outcome};
        let all = [pads[0], pads[1], self.more[0], self.more[1]];
        let was = [prev[0], prev[1], self.more_prev[0], self.more_prev[1]];
        self.more_prev = self.more;
        let hit = |k: usize, f: &dyn Fn(&Pad) -> bool| f(&all[k]) && !f(&was[k]);
        if let Screen::BrawlModes { cursor, frame } = self.screen {
            let frame = frame + 1;
            self.screen = Screen::BrawlModes { cursor, frame };
            if hit(0, &|p| p.up) || hit(0, &|p| p.down) {
                self.screen = Screen::BrawlModes { cursor: 1 - cursor, frame };
                self.se(11);
            } else if hit(0, &|p| p.buttons & 4 != 0) {
                self.se(9);
                self.mode_select_at(BRAWL_ITEM);
            } else if frame > 15 && hit(0, &|p| p.buttons & 1 != 0 || p.start) {
                self.se(10);
                let roster = self.brawl_roster();
                self.screen = Screen::Brawl(Box::new(crate::tagrun::TagSelect::new(&roster, self.progress.difficulty, self.seed, BRAWL_MODES[cursor])));
                self.select_music();
            }
            return true;
        }
        let roster = self.brawl_roster();
        let Screen::Brawl(t) = &mut self.screen else { return false };
        t.tick();
        let (mut out, mut se) = (Outcome::None, Vec::new());
        for p in 0..4 {
            let keys = [
                (Key::Up, hit(p, &|q| q.up)),
                (Key::Down, hit(p, &|q| q.down)),
                (Key::Left, hit(p, &|q| q.left)),
                (Key::Right, hit(p, &|q| q.right)),
                (Key::Start, hit(p, &|q| q.start)),
                (Key::Button(0), hit(p, &|q| q.buttons & 1 != 0)),
                (Key::Button(2), hit(p, &|q| q.buttons & 2 != 0)),
                (Key::Button(3), hit(p, &|q| q.buttons & 8 != 0)),
                (Key::Back, hit(p, &|q| q.buttons & 4 != 0)),
            ];
            for (key, _) in keys.into_iter().filter(|k| k.1) {
                let Some(result) = t.key_exact(p, key, &roster) else {
                    self.costume_notice = Some((p, 90));
                    continue;
                };
                if self.costume_notice.is_some_and(|(player, _)| player == p) {
                    self.costume_notice = None;
                }
                // (VS select's SE: the cursor's 8, a pick's, a join's and back's 9)
                se.push(if matches!(key, Key::Up | Key::Down | Key::Left | Key::Right) { 8 } else { 9 });
                match result {
                    Outcome::None => {}
                    o => out = o,
                }
            }
        }
        let quit = BRAWL_MODES.iter().position(|&m| m == t.mode).unwrap_or(0);
        se.into_iter().for_each(|id| self.se(id));
        match out {
            Outcome::StartTag(setup) => self.brawl = Some(setup),
            Outcome::Quit => {
                self.screen = Screen::BrawlModes { cursor: quit, frame: 16 };
                (self.music, self.music_new) = (None, true);
            }
            _ => {}
        }
        true
    }

    /// Game data and touch settings are available on the title and MODE SELECT,
    /// including the difficulty prompt on a fresh save.
    pub fn at_title(&self) -> bool {
        self.boot >= BOOT && matches!(self.screen, Screen::Title { .. } | Screen::Mode { leave: None, .. })
    }

    fn mode_select_at(&mut self, cursor: usize) {
        // (0x1E1390: a mode entered from here starts a new streak)
        (self.streak, self.side, self.second) = ((0, 0), 0, false);
        self.row = cursor;
        self.screen = Screen::Mode { cursor, frame: 0, open: 6, phase: 0.0, idle: 0, leave: None, pics: vec![(cursor, 2, 0)], diff: None };
        (self.music, self.music_new, self.bg) = (None, true, None);
    }

    /// The title, its movie looping (none where the pack has no IPU movies: the pictures on black).
    fn title(&mut self) {
        (self.side, self.second) = (0, false);
        self.screen = Screen::Title { frame: 0 };
        self.bg = crate::movie::Movie::load(&self.a.root.join("t4/front"), TITLE_MOVIE).map_err(|e| log::warn!("Tekken 4's title: {e:#}")).ok();
        if let Some(m) = self.bg.as_mut() {
            (m.looped, m.across) = (true, self.wide);
        }
        (self.music, self.music_new) = (None, true);
    }

    /// The attract demo (PCSX2: its VS screen, then the CPU on both sides, two fighters and an arena drawn at random from the
    /// open ones).
    fn demo(&mut self) {
        let open: Vec<usize> = CELL_ROSTER.iter().flatten().copied().filter(|&r| self.open & 1 << r != 0 && self.fighters.get(r).copied().flatten().is_some()).collect();
        let (a, b) = (self.rand(open.len()), self.rand(open.len()));
        let rosters = [open.get(a).copied().unwrap_or(0), open.get(b).copied().unwrap_or(0)];
        let fighters = rosters.map(|r| self.fighters.get(r).copied().flatten().unwrap_or(0));
        let st = STAGES[self.rand(OPEN_STAGES)].0;
        self.demo_turn = !self.demo_turn;
        // (its VS screen first: PCSX2, Get Ready for the Next Battle)
        let area = Some(self.rand(AREAS.get(st).copied().unwrap_or(1)));
        self.picked = Some(Choice { mode: Mode::Demo, rosters, fighters, buttons: [1, 2], stage: 200 + st, area });
        self.screen = Screen::Vs { rosters, frame: 0, leave: None };
        self.bg = None;
    }

    /// Did the last step change the music?
    pub fn music_changed(&self) -> bool {
        self.music_new
    }

    /// After a match: VS and PRACTICE the select again (`winner` its side, None a draw); ARCADE won the ladder's next
    /// match, lost CONTINUE?.
    pub fn after_match(&mut self, mode: Mode, winner: Option<usize>, last: [usize; 2]) {
        // (the demo over: the title again; a button pressed in it: MODE SELECT, by the app)
        if mode == Mode::Demo {
            return self.title();
        }
        if matches!(mode, Mode::Embu(_)) {
            return self.theater_next();
        }
        if mode == Mode::Story && winner == Some(self.side) {
            // (0x1E99F8: the last fight won, 0x1EC7E0 opens THEATER, the save's +0x75, and the first time +0x38 asks for
            // MODE SELECT's notice; PCSX2 t4eng34, the bytes set at that win, before the ending)
            if self.ladder.as_ref().is_some_and(|l| l.at + 1 >= l.fights.len()) && !self.progress.theater {
                (self.progress.theater, self.progress.notice) = (true, true);
                self.saved = Some(self.progress.clone());
            }
            return self.story_next();
        }
        // SURVIVAL: won, the next fight; lost, RESULTS (0x1E9D78: the run into the records)
        if mode == Mode::Survival {
            match self.ladder.as_ref().map(|l| l.player).filter(|_| winner == Some(self.side)) {
                Some(_) => {
                    let fights = self.ladder.as_ref().map(|l| l.fights.clone()).unwrap_or_default();
                    let next = self.survival_fight(&fights);
                    if let Some(l) = self.ladder.as_mut() {
                        l.fights.push(next);
                        l.at += 1;
                    }
                    self.survival_level();
                    self.arcade_vs();
                }
                None => {
                    if let Some(l) = self.ladder.take() {
                        let place = self.progress.survival_record(l.player, l.at as u32);
                        if place.is_some() {
                            self.saved = Some(self.progress.clone());
                        }
                        self.after_run = (4, None);
                        self.screen = Screen::Results { player: l.player, wins: l.at, time: l.time, place, frame: 0 };
                        self.play("results");
                    } else {
                        self.mode_select();
                    }
                }
            }
            return;
        }
        // TEAM BATTLE (0x1E9540): the loser's next member comes (both on a draw); a team all beaten, RESULTS
        if mode == Mode::Team {
            let Some(l) = self.ladder.as_mut() else { return self.mode_select() };
            let opp = l.fights.get(l.at).map_or(0, |f| f.0);
            let Some(t) = l.team.as_mut() else { return self.mode_select() };
            // (the battles and RESULTS' teams as they stand on the screen, left first)
            let mut pair = [l.player, opp];
            pair.rotate_left(self.side);
            t.battles.push((pair[0], pair[1], winner));
            if winner != Some(self.side) {
                t.beaten += 1;
            }
            if winner != Some(1 - self.side) {
                l.at += 1;
            }
            if t.beaten >= t.members.len() || l.at >= l.fights.len() {
                let mut teams = [t.members.clone(), l.fights.iter().map(|f| f.0).collect()];
                teams.rotate_left(self.side);
                self.screen = Screen::TeamResults { teams, battles: t.battles.clone(), frame: 0, scroll: (0, 0), leave: None };
                self.play("results");
                self.ladder = None;
                return;
            }
            l.player = t.members[t.beaten];
            self.team_level();
            return self.arcade_vs();
        }
        if mode.ladder() {
            // a challenger's match (0x1E8DD8): the run's player wins, the ladder goes on where it was; the challenger does,
            // a new one on their side
            if let Some(r) = self.ladder.as_mut().and_then(|l| l.rival.take()) {
                if winner == Some(1 - self.side) {
                    self.side = 1 - self.side;
                    let mut ladder = self.new_ladder(mode, r.roster);
                    ladder.player_button = r.button;
                    self.ladder = Some(ladder);
                }
                return self.arcade_vs();
            }
            match self.ladder.as_mut() {
                Some(l) if winner == Some(self.side) && l.at + 1 < l.fights.len() => {
                    l.at += 1;
                    self.arcade_vs();
                }
                // the ladder cleared (0x1E8E98 / 0x1E8FC8): the character's first clear opens the next fighter
                // and TIME ATTACK shows its RESULTS, ARCADE its champion (scene 9), the records scene after both
                Some(l) if winner == Some(self.side) => {
                    let (player, time, timed) = (l.player, l.time, l.mode == Mode::TimeAttack);
                    let rows: Vec<_> = l.fights.iter().zip(std::mem::take(&mut l.splits)).map(|(f, (rounds, again))| StageTime { opponent: f.0, rounds, again }).collect();
                    self.ladder = None;
                    let total = rows.iter().flat_map(|r| &r.rounds).sum::<u32>().min(TIME_CAP);
                    let place = if timed { self.progress.record(player, total) } else { None };
                    if self.progress.clear(player) || place.is_some() {
                        self.open = opened(&self.fighters, self.progress.earned);
                        self.saved = Some(self.progress.clone());
                    }
                    if timed {
                        self.after_run = (10, None);
                        self.screen = Screen::TimeResults { player, rows, total, place, frame: 0, leave: None };
                        self.play("results");
                    } else {
                        // (0x1FE00C: the records over one of the eleven stages)
                        self.after_run = (1, Some(200 + self.rand(11)));
                        self.screen = Screen::Champion { time, frame: 0 };
                    }
                }
                _ => {
                    // (CONTINUE?'s song, 0x1E05A8)
                    self.screen = Screen::Continue { count: CONTINUE, over: None };
                    (self.music, self.music_new) = (self.song("continue"), true);
                }
            }
            return;
        }
        if mode == Mode::Vs {
            self.wins[winner.unwrap_or(2)] += 1;
            self.streak = streak(self.streak, winner);
        }
        self.select_again(mode, last);
    }

    /// The select with the last match's fighters under the cursors.
    pub fn select_again(&mut self, mode: Mode, last: [usize; 2]) {
        let cell = |r: usize| r.checked_sub(EXTRA_ROSTER).map_or_else(|| CELL_ROSTER.iter().position(|&c| c == Some(r)).unwrap_or(9), |i| 20 + i);
        self.select(mode, [cell(last[0]), cell(last[1])]);
    }

    /// Recreate the same boss and costumes for every peer and for a replay
    /// starting at a later stage, without advancing the offline random sequence.
    pub(crate) fn online_force(&mut self, seed: u32, fighter: usize, button: u8, stage: usize) -> Choice {
        let saved = self.seed;
        self.seed = seed;
        let choice = self.force_begin(fighter, button, stage);
        self.seed = saved;
        self.force = None;
        choice
    }

    /// TEKKEN FORCE's run begun by fighter `fighter` (costume `button`) from stage `stage` (0 the first): its pick, the
    /// first stage's boss drawn (0x1E33B0).
    pub fn force_begin(&mut self, fighter: usize, button: u8, stage: usize) -> Choice {
        let boss = FORCE_POOL[self.rand(FORCE_POOL.len())];
        let player = self.roster(fighter);
        // (`--force`'s run from the front end just loaded: its boot as past)
        self.boot = BOOT;
        let stage = stage.min(FORCE_STAGES.len() - 1);
        // (the stages skipped by `--force-stage` as 0 on ALL STAGE CLEAR)
        // (each boss's costume at the mode's start, 0x1E7A48: a draw below its count (0x20E888), then the next ones
        // round till its mask has it, at least once)
        // shortcut: the counts as the pack's offered costumes plus Jin's two unoffered (0x1E32C0's not read); upgrade
        // with its table
        let mut costumes = [0; 4];
        for (k, (s, mask)) in FORCE_STAGES.iter().zip(FORCE_MASKS).enumerate() {
            let n = match s.1.unwrap_or(boss) {
                7 | 9 | 15 => 4,
                8 => 3,
                _ => 2,
            };
            let mut c = self.rand(n);
            loop {
                c = (c + 1) % n;
                if mask >> c & 1 != 0 {
                    break;
                }
            }
            costumes[k] = c;
        }
        let r = ForceRun { player, fighter, button, stage, totals: vec![0; stage], score: 0, boss, costumes, players: 1, seats: [0, 1, 2, 3], cast: vec![] };
        let c = self.force_choice(&r);
        self.force = Some(r);
        c
    }

    /// The pack's fighter of roster index `r` (EXTRA FIGHTERS': [`crate::rules::t4::TTT`] + its record).
    fn fighter_of(&self, r: usize) -> usize {
        let extra = || self.extras.get(r.checked_sub(EXTRA_ROSTER)?).map(|e| tekken::t4::TTT + e.record);
        self.fighters.get(r).copied().flatten().or_else(extra).unwrap_or(0)
    }

    /// EXTRA FIGHTERS' roster indexes when on in `mode` (the ladders' CPU draws them with the cast).
    fn extra_rosters(&self, mode: Mode) -> std::ops::Range<usize> {
        EXTRA_ROSTER..EXTRA_ROSTER + if extras_on(&self.progress, mode) { self.extras.len() } else { 0 }
    }

    /// The roster index of the pack's fighter `fighter`.
    pub(crate) fn roster(&self, fighter: usize) -> usize {
        self.fighters.iter().position(|&f| f == Some(fighter)).unwrap_or(0)
    }

    /// The pick of run `r`'s stage: P1 against the stage's boss on its arena.
    fn force_choice(&self, r: &ForceRun) -> Choice {
        let (arena, boss) = FORCE_STAGES.get(r.stage).copied().unwrap_or(FORCE_STAGES[0]);
        let boss = boss.unwrap_or(r.boss);
        // (the button [`crate::rules::t4::costume`] turns into the drawn costume: Violet's four turned by two)
        let button = match (boss == 15, r.costumes.get(r.stage).copied().unwrap_or(0)) {
            (false, 0) => 1,
            (false, _) => 3,
            (true, 0) => 2,
            (true, _) => 4,
        };
        Choice { mode: Mode::Force, rosters: [r.player, self.roster(boss)], fighters: [r.fighter, boss], buttons: [r.button, button], stage: 200 + arena, area: None }
    }

    /// TEKKEN FORCE's stage over (the app's, after its K.O.), `score` its score: cleared, its bonuses onto it (the
    /// seconds left x 100, the health's percent x 100, the items' points: PCSX2 t4force1 91 s 9100, 231 of 264 8700) and
    /// STAGE n CLEAR; lost, CONTINUE?.
    pub fn force_over(&mut self, cleared: bool, score: u32, (frames_left, health, full, taken): (u32, i32, i32, [u32; 5])) {
        let Some(r) = self.force.as_mut() else { return };
        if !cleared {
            r.score = score;
            self.screen = Screen::Continue { count: CONTINUE, over: None };
            (self.music, self.music_new) = (self.song("continue"), true);
            return;
        }
        let (new, left) = force_bonus(score, (frames_left, health, full, taken));
        r.totals.push(new.saturating_sub(r.score));
        r.score = new;
        self.screen = Screen::ForceClear { stage: r.stage, left, got: [0; 7], base: score, state: 1, frame: 0 };
    }

    /// TEKKEN FORCE's stage cleared: its CAST, the move that felled its boss (0x263B88) and its fallen soldiers (0x263938).
    pub fn force_cast(&mut self, by: Option<String>, fallen: Vec<(String, Option<String>)>) {
        let Some(r) = self.force.as_ref() else { return };
        let boss = FORCE_STAGES.get(r.stage).and_then(|s| s.1).unwrap_or(r.boss);
        let name = ROSTER.get(self.roster(boss)).map_or(String::new(), |n| n.to_string());
        let Some(r) = self.force.as_mut() else { return };
        r.cast.resize(r.stage + 1, Default::default());
        if let Some(c) = r.cast.get_mut(r.stage) {
            *c = (name, by, fallen);
        }
    }

    /// The ending's roll (0x263F90's state 6): the table's lines, at its CAST (kind 5) each stage's heading, boss and the
    /// move that felled it, then each stage's fallen with their moves (a blank line after each ten and between stages),
    /// STARRING and 1P's name. (kind, text, gap)
    fn force_roll(&self) -> Vec<(u16, String, u16)> {
        let e = &self.a.ending;
        let Some(r) = self.force.as_ref() else { return vec![] };
        let line = |k: u16, t: &str, gap: u16| (k, t.to_string(), gap);
        let by = |m: &Option<String>| m.clone().unwrap_or_else(|| e.no_move.clone());
        let stage = |s: usize| e.stages.get(s).cloned().unwrap_or_default();
        let mut roll = vec![];
        for (kind, text, _, gap) in &e.credits {
            match kind {
                6 => break,
                5 => {
                    for s in 0..4 {
                        let (boss, move_by) = r.cast.get(s).filter(|c| !c.0.is_empty()).map_or((e.not_fought.clone(), e.no_move.clone()), |c| (c.0.clone(), by(&c.1)));
                        roll.extend([(4, stage(s), 32), (4, boss, 24), (4, move_by, 80)]);
                    }
                    for s in 0..4 {
                        roll.push((4, stage(s), 32));
                        let fallen = r.cast.get(s).map_or(&[][..], |c| &c.2[..]);
                        if fallen.is_empty() {
                            roll.push(line(0, &e.not_fought, 32));
                            continue;
                        }
                        for (k, (name, m)) in fallen.iter().enumerate() {
                            roll.extend([line(0, name, 20), (1, by(m), 20)]);
                            if (k + 1) % 10 == 0 {
                                roll.push(line(0, "", 48));
                            }
                        }
                        if s < 3 {
                            roll.push(line(0, "", 64));
                        }
                    }
                    roll.extend([line(0, "", 288), line(4, &e.starring, 34), line(4, ROSTER.get(r.player).copied().unwrap_or_default(), 34)]);
                }
                &k => roll.push(line(k, text, *gap)),
            }
        }
        roll
    }

    /// The ending's scene wanted (0x263E38 at its start: 0x260970).
    pub fn force_ending(&self) -> Option<&tekken::t4::force::Ending> {
        matches!(self.screen, Screen::ForceEnd { .. }).then_some(&self.a.ending)
    }

    /// The row of `roster`'s best on TEKKEN FORCE's records page.
    fn force_place(&self, roster: usize) -> Option<usize> {
        let face = BLOCK.get(roster).and_then(|&b| BLOCK_FACE.get(b as usize)).copied();
        self.record_rows(FORCE_ROWS, roster, None).iter().position(|r| r.0 == face)
    }

    /// STAGE n CLEAR's item icons shown now: each row's kind and row.
    pub fn force_icons(&self) -> Vec<(u16, usize)> {
        let Screen::ForceClear { left, got, state: state @ ..=13, .. } = self.screen else { return vec![] };
        let all = std::array::from_fn(|k| left[k] + got[k]);
        force_rows(got, all).enumerate().filter(|&(row, _)| (row as u8) + 6 <= state).map(|(row, (kind, _))| (kind as u16, row)).collect()
    }

    /// The HUD's score and clock under STAGE n CLEAR: the score with the bonuses counted so far, the seconds still to
    /// count (0x2649E8 adds each count's points to +0x1780 and takes 60 frames off the clock a second counted).
    pub fn force_clear_hud(&self) -> Option<(u32, u32)> {
        // (state 14: the next stage's fight under way, its own clock and score)
        let Screen::ForceClear { left, got, base, state: ..=13, .. } = self.screen else { return None };
        Some(((base + got.iter().zip(FORCE_POINTS).map(|(n, p)| n * p).sum::<u32>()).min(999_999), left[0] * 60))
    }

    /// GAME OVER's end (0x1E04B0): TEKKEN FORCE's score among its records, then the records scene in every mode (0x1FE318:
    /// from TIME ATTACK's page, a placed score from its own) over the last arena, a drawn one if past the eleven (0x1FDFF4).
    fn game_over(&mut self) {
        (self.music, self.music_new) = (None, true);
        let drawn = Some(200 + self.rand(11));
        if let Some((player, score)) = self.force.as_ref().map(|r| (r.player, r.score)) {
            self.ladder = None;
            if self.progress.force_record(player, score) {
                self.saved = Some(self.progress.clone());
                return self.force_records(self.force_place(player));
            }
            self.force = None;
            self.after_run = (item("TEKKEN FORCE"), drawn);
        } else {
            let run = self.ladder.take();
            let past = run.as_ref().and_then(|l| l.fights.get(l.at)).is_some_and(|f| f.1 > 10);
            let name = match run.map(|l| l.mode) {
                Some(Mode::Story) => "STORY BATTLE",
                Some(Mode::TimeAttack) => "TIME ATTACK",
                _ => "ARCADE",
            };
            self.after_run = (item(name), drawn.filter(|_| past));
        }
        self.screen = Screen::Records { player: 0, place: None, entry: None, page: 0, t: 0, frame: 0 };
    }

    fn force_records(&mut self, place: Option<usize>) {
        self.after_run = (item("TEKKEN FORCE"), Some(200 + self.rand(11)));
        let player = self.force.take().map_or(0, |r| r.player);
        let entry = place.map(|_| Entry::new(RECORD_ENTRY_FRAMES));
        self.screen = Screen::Records { player, place, entry, page: FORCE_PAGE, t: 0, frame: 0 };
    }

    /// TEKKEN FORCE's name line (0x262850): `name` in the help font from the pen at `at` (640 x 448).
    /// `end`: the name ends at `at` (0x261D40's mode 1: 1P on the right, its +0x19D set), else starts there.
    pub fn draw_force_name(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, name: &str, at: [f32; 2], end: bool) {
        let x = if end { at[0] - self.text_width(name) } else { at[0] };
        font_text(painter, v, art, &self.a.root, &self.a.font, name, (x, at[1]), 1.0, 7, |_, _, _| 0.0);
    }

    /// The short, uppercase boss label shown over the opponent in Force.
    pub fn fighter_name(&self, fighter: usize) -> Option<&'static str> {
        RECORD_FACES.get(*BLOCK_FACE.get(fighter)?).copied()
    }

    /// The score TEKKEN FORCE's stage starts from and the players in (co-op).
    pub fn force_carry(&self) -> (u32, usize) {
        self.force.as_ref().map_or((0, 1), |r| (r.score, r.players))
    }

    /// A match over (0x1E8E30 / 0x1E9298 / 0x1E92E4: the save's +0x34 counters by 0x1EADD8, 0x1EB020 CHARACTER USAGE's
    /// sum of all but the wins): its loser's count up, both on a draw.
    /// shortcut: 0x1EAEB8's lone count (0x1E96A8) is left out; upgrade from its caller's mode
    pub fn count_usage(&mut self, mode: Mode, winner: Option<usize>, rosters: [usize; 2]) {
        if matches!(mode, Mode::Demo | Mode::Practice | Mode::Training) {
            return;
        }
        let losers = match winner {
            Some(w) => [rosters.get(1 ^ w).copied(), None],
            None => rosters.map(Some),
        };
        for b in losers.into_iter().flatten().filter_map(|r| BLOCK.get(r)) {
            let b = *b as usize;
            if self.progress.usage.len() <= b {
                self.progress.usage.resize(b + 1, 0);
            }
            self.progress.usage[b] = self.progress.usage[b].saturating_add(1);
        }
        self.saved = Some(self.progress.clone());
    }

    /// START in a fight: the pause menu of `mode` over it frozen (0x1A92C0; `cpu`: a side is the CPU's); `rows`: the
    /// COMMAND LIST (name, command) of the fighter `roster`.
    pub fn open_pause(&mut self, rows: Vec<(String, String)>, roster: Option<usize>, mode: Mode, cpu: bool) {
        let shown: &'static [usize] = match mode {
            Mode::Practice => PRACTICE_ROWS[self.training.mode],
            Mode::Force => &FORCE_PAUSE,
            Mode::Training | Mode::TimeAttack | Mode::Survival => &TRAINING_ROWS,
            _ if cpu => &FIGHT_ROWS,
            _ => &TRAINING_ROWS,
        };
        // (0x1A9610: the row kept but for the last one; FREESTYLE's is MODE SELECT)
        let at = if mode == Mode::Practice || self.pause_at + 1 >= shown.len() { 0 } else { self.pause_at };
        self.pause = Some(Pause {
            cursor: shown[at],
            frame: 0,
            rows,
            roster,
            dummy: Default::default(),
            demos: Vec::new(),
            combos: None,
            told: false,
            list: None,
            shown,
            setup: None,
            mode,
            intro: 0,
            ask: None,
            how: false,
        });
        // (the START that opened it is held)
        self.prev = [Pad { start: true, ..Pad::default() }; 2];
        self.sounds.clear();
        self.se(8);
    }

    /// DEFENSIVE TRAINING with nothing picked yet: where to pick (file 11's line 49).
    pub fn pick_moves(&self) -> Option<&str> {
        self.training.picked.is_empty().then(|| self.a.practice_messages.get(49).map_or("", String::as_str))
    }

    /// RETURN TO MODE SELECT from a pause (0x1DE220): the run given up.
    pub fn quit_run(&mut self) {
        (self.ladder, self.force) = (None, None);
        self.mode_select();
    }

    /// TRAINING's drill done by P1 (`roster`) in `frames` (0x24F108): RESULTS, a placed time's name entry first.
    pub fn training_done(&mut self, roster: usize, frames: u32) {
        let place = self.progress.training_record(roster, frames);
        if place.is_some() {
            self.saved = Some(self.progress.clone());
        }
        let entry = place.map(|_| Entry::new(ENTRY_FRAMES));
        self.screen = Screen::TrainingResults { player: roster, time: frames, place, entry, frame: 0 };
        self.play("results");
        self.pause = None;
    }

    /// TRAINING's RESULTS (file 1397's page 448 below its select, PCSX2 t4eng28): the purple bars and RESULTS, four rows
    /// 69 apart: the rank (2011-2013 by row), the portrait in its frame over its name (2020-2022), the time mm:ss:cc
    /// (2040-2047), the initials (2050); the letter being set underlined, the count beside it; the drill's time big at the
    /// bottom (2700-2708 in the box 7), START EXIT left of it once named.
    #[allow(clippy::too_many_arguments)]
    fn draw_training_results(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, (player, time_done): (usize, u32), place: Option<usize>, entry: Option<&Entry>, frame: u32) {
        let a = &self.a;
        let l = &a.training;
        let fr = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.frame, id, look);
        // (over the arena dimmed by 76 of 128, TRAINING still top right; in over 12 frames, the bars opening over 6 and
        // then the logo: 0x24FA10, 0x24D680, 0x24D8D8)
        let shown = (frame as f32 / RESULTS_IN as f32).min(1.0);
        let open = (frame as f32 / 6.0).min(1.0);
        fill(painter, v, [0, 0, 0], 76.0 / 128.0 * shown);
        for id in [2, 3, 4] {
            fr(id, Look { sy: Some(open), color: (id == 3).then_some(Mode::Training.scheme()[1]), wide: self.wide, ..Look::default() });
        }
        if open == 1.0 {
            fr(6, Look::default());
        }
        label_mid(painter, v, art, &a.root, &self.hud, "TRAINING", 480.0);
        let mut faded = painter.clone();
        faded.multiply_opacity(shown);
        let painter = &faded;
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, Look { dy: look.dy - 448.0, ..look });
        let pic = |id: i32| l.nodes.get(&id).map(|n| n.image);
        s(2005, Look::default());
        s(7, Look::default());
        let records = self.progress.training_of(player);
        let cell = CELL_ROSTER.iter().position(|&c| c == Some(player)).unwrap_or(9);
        let face = BLOCK.get(player).and_then(|&b| BLOCK_FACE.get(b as usize)).copied().unwrap_or(8);
        let clock = |f: u32| {
            let f = f.min(99 * 3600 + 59 * 60 + 59);
            let (m, sec, cs) = (f / 3600, f / 60 % 60, f % 60 * 100 / 60);
            [m / 10, m % 10, sec / 10, sec % 10, cs / 10, cs % 10]
        };
        for (k, (time, name)) in records.iter().enumerate() {
            let dy = 69.0 * k as f32;
            s(2000 + 100 * k as i32, Look::default());
            for id in 11..14 {
                s(2000 + 100 * k as i32 + id, Look::default());
            }
            s(2020, Look { dy, ..Look::default() });
            // (the portraits by the select's cells, the plates as the records page's 7 on, KUMA's first)
            s(2021, Look { dy, image: Some(5 + cell as i32), ..Look::default() });
            s(2022, Look { dy, image: Some(if face == 0 { 32 } else { face_plate(face) + 7 }), ..Look::default() });
            s(2030, Look { dy, ..Look::default() });
            // (the time's digits at 2047, 2046 | 2045, 2044 | 2043, 2042 from the left, its colons 2041 / 2040)
            // (the small digits: 0 the time nodes' own, 1-9 2500-2508's)
            let small = |d: u32| if d == 0 { pic(2042) } else { pic(2499 + d as i32) };
            for (d, id) in clock(*time).into_iter().zip([2047, 2046, 2045, 2044, 2043, 2042]) {
                s(id, Look { dy, image: small(d), ..Look::default() });
            }
            s(2041, Look { dy, ..Look::default() });
            s(2040, Look { dy, ..Look::default() });
            let shown = match (entry, place) {
                (Some(e), Some(p)) if p == k => e.shown(),
                _ => name.clone(),
            };
            // (the initials: the rank's letters 2600-2625, the digits the time's)
            for (j, c) in shown.chars().enumerate().take(3) {
                let image = if c.is_ascii_uppercase() { pic(2600 + c as i32 - 'A' as i32) } else { c.to_digit(10).and_then(small) };
                if image.is_some() {
                    s(2050, Look { dx: 24.0 * j as f32, dy, image, ..Look::default() });
                } else {
                    // (no picture of the page's own)
                    let [r, g, b, _] = INITIALS_BLUE.map(|k| (k * 510.0) as u8);
                    glyphs(painter, v, art, &a.root, &self.hud, &c.to_string(), 24, (Some(532.0 + 24.0 * j as f32), 134.0 + dy), 0.7, Color32::from_rgb(r, g, b));
                }
            }
            if let (Some(e), Some(p)) = (entry, place)
                && p == k
                && frame >= RESULTS_IN
            {
                // (0x24F8AC: the count right of the letters, the records' `_` under the one being set, its light going
                // round in 60 frames)
                let [x0, y0, _, y1] = shifted(l, 2050, [0.0, dy - 448.0]);
                self.text(painter, v, art, &format!("{:02}", e.left / 60), x0 + 74.0, y1 - 20.0);
                let light = ((frame as f32 * std::f32::consts::PI / 30.0).sin() + 1.0) / 2.0;
                let x = x0 - 4.0 + 24.0 * (e.letters.len() - 1) as f32;
                big_text(painter, v, art, &a.root, &self.hud, "_", 2, (x, y0), 21, light);
            }
        }
        // the drill's time big at the bottom right
        let time = place.and_then(|p| records.get(p)).map_or(time_done, |r| r.0);
        for (d, id) in clock(time).into_iter().zip([2708, 2707, 2706, 2705, 2704, 2703]) {
            s(id, Look { image: pic(2800 + d as i32), ..Look::default() });
        }
        s(2701, Look::default());
        s(2700, Look::default());
        if entry.is_none() && frame % 80 < 60 {
            self.text(painter, v, art, "\u{f0}v EXIT", 134.0, 391.0);
        }
    }

    /// The pause menu's step: up / down the rows, left / right the settings, a button the row's own, START back.
    pub fn step_pause(&mut self, pads: [Pad; 2]) -> Option<PauseAction> {
        let prev = self.prev;
        let hit = |f: fn(&Pad) -> bool| f(&pads[0]) && !f(&prev[0]);
        let (cross, start) = (hit(|p| p.buttons & 4 != 0), hit(|p| p.start));
        let (up, down, left, right) = (hit(|p| p.up), hit(|p| p.down), hit(|p| p.left), hit(|p| p.right));
        self.prev = pads;
        self.sounds.clear();
        let mut se = None;
        let mut out = None;
        // (0x1A9ED4: any of the four)
        let face = hit(|p| p.buttons & 0xF != 0);
        let triangle = hit(|p| p.buttons & 2 != 0);
        if let Some(p) = self.pause.as_mut() {
            p.frame += 1;
            let ready = p.intro >= PAUSE_INTRO;
            let practice = p.mode == Mode::Practice;
            let defence = practice && self.training.mode == 2;
            if p.list.is_none() && p.setup.is_none() {
                p.intro = (p.intro + 1).min(PAUSE_INTRO);
            }
            if start && p.setup.is_none() {
                // (0x1AA018: over from any page but CONTROLLER SETUP)
                (out, se) = (Some(PauseAction::Resume), Some(8));
            } else if let Some(setup) = p.setup.as_mut() {
                let (exit, sound) = setup_step(&mut self.controls, &self.held, setup, pads, prev);
                se = sound;
                if exit {
                    (p.setup, p.intro) = (None, 0);
                }
            } else if p.how {
                if face {
                    (p.how, p.intro, se) = (false, 0, Some(8));
                }
            } else if p.told {
                if triangle {
                    (p.told, se) = (false, Some(8));
                }
            } else {
                let combo = p.list.filter(|_| !defence).and_then(|t| p.combo_at(t));
                match p.list.as_mut() {
                    // the COMMAND LIST page: up / down a row, left / right four, a button or START back to the menu
                    Some(top) => {
                        let last = if defence { p.dummy.0.len() } else { p.rows.len() }.saturating_sub(1);
                        // (left / right a page of four)
                        if up || down || left || right {
                            *top = if up {
                                top.saturating_sub(1)
                            } else if down {
                                (*top + 1).min(last)
                            } else if left {
                                top.saturating_sub(LIST_ROWS)
                            } else {
                                (*top + LIST_ROWS).min(last)
                            };
                            se = Some(11);
                        } else if cross && defence {
                            // (0x1AB7A0: the move picked, or no more)
                            if let Some(&id) = p.dummy.2.get(*top).filter(|_| !pads[0].left && !pads[0].right) {
                                let picked = &mut self.training.picked;
                                se = Some(match picked.iter().position(|&i| i == id) {
                                    Some(at) => {
                                        picked.remove(at);
                                        0xA8
                                    }
                                    None => {
                                        picked.push(id);
                                        0xA9
                                    }
                                });
                            }
                        } else if let Some(&Some(row)) = p.demos.get(*top).filter(|_| cross && practice && !pads[0].left && !pads[0].right) {
                            // (0x1AB580)
                            (out, se) = (Some(PauseAction::Demo(row)), Some(9));
                        } else if let Some((slot, kept)) = combo.filter(|_| !pads[0].left && !pads[0].right && (self.select || cross || triangle)) {
                            // (0x1AB91C)
                            if self.select {
                                out = Some(PauseAction::Record(slot));
                            } else if triangle {
                                (p.told, se) = (true, Some(8));
                            } else if kept {
                                (out, se) = (Some(PauseAction::Play(slot)), Some(9));
                            }
                        } else if face && !(cross && practice && !p.demos.is_empty()) {
                            // (0x1ABA80: cross never closes PRACTICE's list)
                            (p.list, p.intro) = (None, 0);
                            se = Some(8);
                        }
                    }
                    None if !ready => {}
                    None if up || down => {
                        let (n, at) = (p.shown.len(), p.shown.iter().position(|&r| r == p.cursor).unwrap_or(0));
                        (p.cursor, p.frame, p.ask) = (p.shown[(at + if up { n - 1 } else { 1 }) % n], 0, None);
                        se = Some(11);
                    }
                    None => match (p.cursor, p.ask) {
                        (_, Some(yes)) if left && !yes || right && yes => (p.ask, se) = (Some(left), Some(11)),
                        (8, Some(true)) if face => (out, se) = (Some(PauseAction::CharacterSelect), Some(8)),
                        (_, Some(true)) if face => (out, se) = (Some(PauseAction::ModeSelect), Some(8)),
                        (_, Some(false)) if face => (p.ask, se) = (None, Some(11)),
                        // (0x1A9A40: the GAME DIFFICULTY itself, the CPU's at once)
                        (11, _) if left || right => {
                            self.progress.difficulty = (self.progress.difficulty + if left { 4 } else { 1 }) % 5;
                            self.saved = Some(self.progress.clone());
                            se = Some(8);
                        }
                        (1, _) if face => (out, se) = (Some(PauseAction::Resume), Some(8)),
                        (2, _) if face => (p.list, se) = (Some(0), Some(8)),
                        (12, _) if face => (p.how, p.intro, se) = (true, 0, Some(8)),
                        (10, _) if face => (p.setup, se) = (Some([(0, None); 2]), Some(8)),
                        (8 | 9, None) if face => (p.ask, se) = (Some(false), Some(11)),
                        // (0x1BEA10)
                        (0, _) if practice && (left || right) => {
                            self.training.mode = (self.training.mode + if left { 2 } else { 1 }) % 3;
                            (p.shown, se) = (PRACTICE_ROWS[self.training.mode], Some(11));
                        }
                        (row, _) if practice && (left || right) => {
                            if let Some(k) = SETTING_ROWS.iter().position(|&r| r == row) {
                                let (value, n) = match (k, self.training.mode) {
                                    (0, 1) => (&mut self.training.level, LEVELS.len()),
                                    (0, 2) => (&mut self.training.interval, INTERVALS.len()),
                                    _ => (&mut self.practice[k], VALUES[k].len()),
                                };
                                *value = (*value + if left { n - 1 } else { 1 }) % n;
                                se = Some(8);
                            }
                        }
                        _ => {}
                    },
                }
            }
        }
        if let Some(id) = se {
            self.se(id);
        }
        if out.is_some_and(|o| !matches!(o, PauseAction::Demo(_) | PauseAction::Play(_) | PauseAction::Record(_)))
            && let Some(p) = self.pause.take()
            && p.mode != Mode::Practice
        {
            self.pause_at = p.shown.iter().position(|&r| r == p.cursor).unwrap_or(0);
        }
        out
    }

    /// The pause menu over the frozen fight (PCSX2: the arena dimmed, the frame's bars and logo, FREESTYLE's rows with
    /// the cursor's arrow and pulsing bar, the settings' values in green, the row's help line).
    pub fn draw_pause(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        let Some(p) = &self.pause else { return };
        let a = &self.a;
        let s = |l: &Layout, id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        fill(painter, v, [0, 0, 0], 76.0 / 128.0);
        let page = p.list.is_some() || p.setup.is_some();
        let grown = if page { 1.0 } else { p.intro.min(6) as f32 / 6.0 };
        for id in [2, 3, 4, 6].into_iter().filter(|&id| id != 6 || page || p.intro >= PAUSE_INTRO) {
            s(&a.frame, id, Look { color: (id == 3).then_some(p.mode.scheme()[1]), sy: (id != 6).then_some(grown), ..Look::default() });
        }
        if p.told {
            return self.draw_told(painter, v, art);
        }
        if let Some(cursor) = p.list {
            return self.draw_command_list(painter, v, art, p, cursor);
        }
        if let Some(setup) = &p.setup {
            return self.draw_setup(painter, v, art, setup, p.frame, Some(p.mode));
        }
        if p.mode != Mode::Practice {
            return self.draw_fight_pause(painter, v, art, p, grown);
        }
        let l = &a.freestyle;
        // (0x2700C8: the title in from x -204 to -68 and the help's box grown over 8 frames, a row a frame from the 6th, its line
        // from the bottom up, the rest at the end)
        let come = p.intro.min(8) as f32 / 8.0;
        // (the other modes' titles and row 3's labels stand off the screen till they replace FREESTYLE's)
        let mode = self.training.mode;
        let put = |id: i32, place: i32, dx: f32, look: Look| {
            let ([x, y], [px, py]) = (centre(l, id), centre(l, place));
            s(l, id, Look { dx: px - x + dx, dy: py - y, ..look });
        };
        let label = |r: usize| if r == 3 { [203, 210, 211][mode] } else { 200 + r as i32 };
        let dx = -204.0 + 136.0 * come - l.nodes.get(&5).map_or(0.0, |n| n.m[3][0]);
        put([5, 11, 12][mode], 5, dx, Look::default());
        s(l, 7, Look { sy: Some(come), ..Look::default() });
        if p.intro < PAUSE_INTRO {
            for i in 0..p.shown.len().min(p.intro.saturating_sub(6) as usize) {
                s(l, 100 + p.shown[p.shown.len() - 1 - i] as i32, Look::default());
                let r = p.shown[i];
                put(label(r), 200 + r as i32, 0.0, Look { color: Some(NORM), ..Look::default() });
            }
            return;
        }
        let pulse = ((p.frame as f32 * std::f32::consts::PI / 40.0).cos() + 1.0) / 2.0;
        let sep_y = |r: usize| l.nodes.get(&(100 + r as i32)).map_or(0.0, |n| n.m[3][1]);
        if let Some(hl) = l.nodes.get(&110) {
            s(l, 110, Look { dy: -(sep_y(p.cursor) + 3.0) + hl.m[3][1], alpha: Some(pulse), ..Look::default() });
        }
        for &r in p.shown {
            s(l, 100 + r as i32, Look::default());
            put(label(r), 200 + r as i32, 0.0, Look { color: Some(if r == p.cursor { SEL } else { NORM }), ..Look::default() });
        }
        for (k, b) in [1, 2, 8, 9].iter().enumerate() {
            s(l, 400 + k as i32, Look { alpha: Some(if *b == p.cursor { 1.0 } else { 0.6 }), ..Look::default() });
        }
        // (a row with its square has no arrow: PCSX2 t4eng27)
        if let Some(arrow) = l.nodes.get(&300).filter(|_| SETTING_ROWS.contains(&p.cursor)) {
            s(l, 300, Look { dy: -(sep_y(p.cursor) + 11.0) + arrow.m[3][1], ..Look::default() });
        }
        let mut help = [0, 1, 2, 8, 9].iter().position(|&r| r == p.cursor).map_or(0, |k| ROW_HELP[mode][k]);
        for (k, &row) in SETTING_ROWS.iter().enumerate().filter(|(_, r)| p.shown.contains(r)) {
            let (values, value, first): (&[(i32, usize)], _, _) = match (k, mode) {
                (0, 1) => (&LEVELS, self.training.level, 1),
                (0, 2) => (&INTERVALS, self.training.interval, 1),
                // (ATTACK DATA's is the health bars')
                _ => (VALUES[k], self.practice[k], usize::from(k == 3)),
            };
            let value = value.min(values.len() - 1);
            let (pic, line) = values[value];
            s(l, 500 + k as i32, Look { image: Some(pic), color: Some(if value == first { VALUE } else { ALTERED }), ..Look::default() });
            if row == p.cursor {
                help = if mode > 0 && k > 0 { MODE_HELP[mode - 1][[0, 0, 0, 1, 2][k]].get(value).copied().unwrap_or(line) } else { line };
            }
        }
        if let (Some(yes), Some((lines, nodes))) = (p.ask, p.cursor.checked_sub(8).and_then(|k| PRACTICE_ASK.get(k))) {
            help = lines[usize::from(yes)];
            for (id, on) in nodes.iter().zip([yes, !yes]) {
                s(l, *id, Look { color: Some(if on { SEL } else { [0.5, 0.5, 0.5, 0.25] }), ..Look::default() });
            }
        }
        // (its box 24 lower than MODE SELECT's: PCSX2)
        self.text(painter, v, art, a.practice_messages.get(help).map_or("", String::as_str), 36.0, 361.0);
    }

    /// The fights' pause menu (file 1400; 0x271468, its intro 0x273578): the title in from the left and the help's box
    /// grown over 6 frames, the rows by the 16th, then each row's square in the mode's colour (RETURN TO MODE SELECT's
    /// grey), DIFFICULTY LEVEL's value and arrow in its place, the cursor's pulsing bar, YES / NO on RETURN's row
    /// (0x27CF28) and the row's help line. TEKKEN FORCE's HOW TO PLAY page is 896 lower in the same file.
    fn draw_fight_pause(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, p: &Pause, grown: f32) {
        let a = &self.a;
        let l = &a.pause;
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        let node = |id: i32| l.nodes.get(&id).map_or([0.0; 2], |n| [n.m[3][0], n.m[3][1]]);
        let ready = p.intro >= PAUSE_INTRO;
        let pulse = ((p.frame as f32 * std::f32::consts::PI / 40.0).cos() + 1.0) / 2.0;
        // (0x273AB8, 0x273C40: from x -204 to -68)
        let dx = -204.0 + 136.0 * grown - node(5)[0];
        if p.how {
            let down = 896.0;
            s(3005, Look { dx, dy: -down, ..Look::default() });
            s(3007, Look { dy: -down, sy: Some(grown), ..Look::default() });
            let come = p.intro.min(16) as f32 / 16.0;
            for id in [3410, 3100, 3101, 3102, 3103] {
                s(id, Look { dy: -down, alpha: Some(come), ..Look::default() });
            }
            for id in [3402, 3404] {
                s(id, Look { dy: -down, alpha: Some(if ready { pulse } else { come }), ..Look::default() });
            }
            if ready {
                for (text, x, y) in a.force_messages.iter().zip([(336.0, 156.0), (36.0, 293.0)]).map(|(t, at)| (t, at.0, at.1)) {
                    self.text(painter, v, art, text, x, y);
                }
            }
            return;
        }
        s(5, Look { dx, ..Look::default() });
        s(7, Look { sy: Some(grown), ..Look::default() });
        let n = p.shown.len();
        let rows = if ready { n } else { (n as u32 * p.intro.saturating_sub(6) / 10).min(n as u32) as usize };
        let [r, g, b, _] = p.mode.scheme()[2];
        let at = p.shown.iter().position(|&r| r == p.cursor).unwrap_or(0) as i32;
        if ready {
            s(110, Look { dy: node(110)[1] - node(100 + at)[1] - 5.0, color: Some([r, g, b, 0.3]), alpha: Some(pulse), ..Look::default() });
        }
        for (i, &row) in p.shown.iter().enumerate().take(rows) {
            // (the lines from the bottom up)
            s(100 + (n - 1 - i) as i32, Look::default());
            let i = i as i32;
            let here = ready && row == p.cursor;
            let look = FIGHT_LOOK.iter().find(|x| x.0 == row);
            s(200 + i, Look { image: look.map(|x| x.1), color: Some(if here { SEL } else { NORM }), ..Look::default() });
            // (the first row's square on each row)
            if ready && row != 11 {
                let [r, g, b] = if row == 9 { GREY } else { [r, g, b] };
                s(400, Look { dy: node(200)[1] - node(200 + i)[1], color: Some([r, g, b, if here { 0.5 } else { 0.3 }]), ..Look::default() });
            }
        }
        if !ready {
            return;
        }
        let difficulty = self.progress.difficulty.min(4);
        if p.shown.contains(&11) {
            let color = if difficulty == 1 { [0.0, 0.784, 0.0, 0.4] } else { [0.781, 0.25, 0.0, 0.8] };
            s(500, Look { image: Some(DIFFICULTY_PICS[difficulty]), color: Some(color), ..Look::default() });
            if p.cursor == 11 {
                s(300, Look::default());
            }
        }
        if let Some(yes) = p.ask {
            let y = node(200 + at)[1];
            for (id, x, on) in [(1510, 190.0, yes), (1511, 238.0, !yes)] {
                let color = if on { [0.781, 0.376, 0.0, 0.5] } else { [GREY[0], GREY[1], GREY[2], 0.3] };
                s(id, Look { dx: x - node(id)[0], dy: node(id)[1] - y, color: Some(color), ..Look::default() });
            }
        }
        let help = match p.ask {
            Some(yes) => 10 + usize::from(yes),
            None => FIGHT_LOOK.iter().find(|x| x.0 == p.cursor).map_or(0, |x| x.2) + if p.cursor == 11 { difficulty } else { 0 },
        };
        self.text(painter, v, art, a.pause_messages.get(help).map_or("", String::as_str), 36.0, 361.0);
    }

    /// CONTROLLER SETUP (the fight pause's page 448 below, file 1400; PCSX2 t4eng30 shots c2-c13, d0-d4): its title, a
    /// panel a player (1P nodes 1xxx, 2P 2xxx): the eight buttons and each one's command, the rows SETTINGS,
    /// VIBRATION (OFF green, ON orange), DEFAULT (green; its YES / NO asked), EXIT with its square, the cursor's arrow
    /// and pulsing bar in the mode's colour, the box split in two with each player's help line.
    /// OPTIONS' (`paused` None) is file 1406's page: the same nodes on the screen, its pictures 12 before the pause's, P1's rows
    /// 1200-1203 and EXIT's help OPTIONS' (PCSX2 t4eng33 m_p).
    fn draw_setup(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, setup: &[(usize, Option<bool>); 2], frame: u32, paused: Option<Mode>) {
        let a = &self.a;
        let options = paused.is_none();
        let (l, page, shift) = if options { (&a.options[3], 0.0, 12) } else { (&a.pause, 448.0, 0) };
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, Look { dy: look.dy - page, image: look.image.map(|k| k - shift), ..look });
        for id in [1005, 1007, 1008] {
            s(id, Look::default());
        }
        let pulse = ((frame as f32 * std::f32::consts::PI / 40.0).cos() + 1.0) / 2.0;
        for (k, &(row, ask)) in setup.iter().enumerate() {
            let n = 1000 * (k as i32 + 1);
            let pad = &self.controls.pads[k];
            let dy = 24.0 * row as f32;
            s(n + 400, Look::default());
            // (OPTIONS': the commands' bars and the pad, its button lit while held, where the pause names the buttons)
            if options {
                (411..419).chain([410]).for_each(|id| s(n + id, Look::default()));
            }
            for (i, &b) in SETUP_BUTTONS.iter().enumerate() {
                let held = row == 0 && self.held.get(k).is_some_and(|h| h.contains(&b));
                if !options || held {
                    s(n + 401 + i as i32, Look::default());
                }
                let pic = SETUP_COMMANDS.iter().find(|c| pad.command(b) == Command::Buttons(c.0)).map_or(33, |c| c.1);
                s(n + 601 + i as i32, Look { image: Some(pic), color: Some(if held { SEL } else { NORM }), ..Look::default() });
            }
            for i in 0..4 {
                s(n + 100 + i, Look::default());
            }
            let bar = paused.map(|m| m.scheme()[2]).map(|[r, g, b, _]| [r, g, b, 0.3]);
            s(n + 110, Look { dy, color: bar, alpha: Some(pulse), ..Look::default() });
            s(n + 300, Look { dy, ..Look::default() });
            // (P1's rows are nodes 1200, 1201, 1203, 1204; P2's 2200-2203)
            let rows = if k == 0 && !options { [200, 201, 203, 204] } else { [200, 201, 202, 203] };
            for (i, id) in rows.into_iter().enumerate() {
                // (DEFAULT stays in its own green)
                s(n + id, Look { color: (i == row && i != 2).then_some(SEL), ..Look::default() });
            }
            s(n + 500, Look { image: Some(if pad.vibration { 30 } else { 29 }), color: Some(if pad.vibration { SEL } else { VALUE }), ..Look::default() });
            if let Some(yes) = ask {
                s(n + 510, Look { color: Some(if yes { SEL } else { NORM }), ..Look::default() });
                s(n + 511, Look { color: Some(if yes { NORM } else { SEL }), ..Look::default() });
            }
            s(n + 409, Look { color: options.then_some([0.0, 0.0, 0.784, 0.5]), alpha: Some(if row == 3 { 1.0 } else { 0.6 }), ..Look::default() });
            let help = match (row, ask) {
                (2, Some(yes)) => SETUP_HELP[4 + usize::from(yes)],
                (1, _) => SETUP_HELP[1 + usize::from(pad.vibration)],
                (2, _) => SETUP_HELP[3],
                (3, _) if options => 43,
                (3, _) => SETUP_HELP[6],
                _ => SETUP_HELP[0],
            };
            self.text(painter, v, art, a.options_messages.get(help).map_or("", String::as_str), 36.0 + 288.0 * k as f32, 361.0);
        }
    }

    /// The COMMAND LIST page (0x1AB240 / 0x24BAA8 / 0x24C6F0, entry 18's nodes): its title, the counter (the cursor's row
    /// in orange, the count in white: the frame's digit pictures), P1's face in its frame and name, four rows 78 apart
    /// from y 80 (the name from (196, y + 2), the command's pictures ending at (596, y + 75)), the cursor's row brighter,
    /// the cursor riding the third row with one row more below, the help line.
    /// shortcut: the panel's colours and the separators are by eye on PCSX2 (t4eng10's), the name plate is the HUD's;
    /// upgrade from 0x24C6F0's draw
    fn draw_command_list(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, p: &Pause, cursor: usize) {
        let a = &self.a;
        let f = &a.frame;
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, f, id, look);
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32, c: Color32| painter.rect_filled(egui::Rect::from_min_max(at(v, x0, y0), at(v, x1, y1)), 0.0, c);
        s(6, Look::default());
        s(5, Look::default());
        // (the panel, red as P1's)
        // (PCSX2's pictures of one screen with the cursor on and off a row: one red at three strengths, the row's name
        // even, the rest from nothing at the left)
        let red = |a: f32| Color32::from_rgba_unmultiplied(255, 80, 78, (a * 255.0) as u8);
        rect(24.0, 80.0, 616.3, 391.5, red(0.22));
        let defence = p.mode == Mode::Practice && self.training.mode == 2;
        let (rows, roster) = if defence { (&p.dummy.0, p.dummy.1) } else { (&p.rows, p.roster) };
        let n = rows.len();
        let picked = |k: usize| p.dummy.2.get(k).is_some_and(|id| self.training.picked.contains(id));
        let top = cursor.saturating_sub(2).min(n.saturating_sub(LIST_ROWS));
        for (k, (name, cmd)) in rows.iter().enumerate().skip(top).take(LIST_ROWS) {
            let y = 80.0 + 78.0 * (k - top) as f32;
            if k == cursor {
                rect(176.0, y - 0.2, 616.3, y + 23.6, red(0.24));
                let ([x0, x1], [y0, y1]) = ([184.0, 616.3].map(|x| at(v, x, 0.0).x), [y + 23.6, y + 77.6].map(|y| at(v, 0.0, y).y));
                let mut mesh = Mesh::default();
                [(x0, y0, 0.0), (x1, y0, 0.46), (x0, y1, 0.0), (x1, y1, 0.46)].into_iter().for_each(|(x, y, a)| mesh.colored_vertex(Pos2::new(x, y), red(a)));
                mesh.indices.extend([0, 1, 2, 1, 3, 2]);
                painter.add(egui::Shape::mesh(mesh));
            }
            if k + 1 < (top + LIST_ROWS).min(n) {
                rect(184.0, y + 77.8, 608.0, y + 79.1, Color32::from_rgba_unmultiplied(230, 230, 230, 150));
            }
            // (DEFENCE: a move not picked in grey, 0x24C214)
            let dim = defence && !picked(k);
            let write = |msg: &str, x: f32, y: f32, colour: usize| {
                font_text(painter, v, art, &a.root, &a.font, msg, (x, y), 1.0, if dim { colour } else { 7 }, |code, x, y| self.icon(painter, v, art, code, x, y, 1));
            };
            write(name, 196.0, y + 2.0, 11);
            write(cmd, 596.0 - self.command_width(cmd), y + 54.5, 10);
        }
        // the counter: the cursor's row and the count, three digits each
        s(330, Look::default());
        let digit = |d: usize| if d == 0 { 12 } else { 13 + d as i32 };
        for (k, id) in [333, 332, 331].into_iter().enumerate() {
            s(id, Look { image: Some(digit((cursor + 1).min(n) / 10usize.pow(2 - k as u32) % 10)), ..Look::default() });
        }
        s(337, Look::default());
        for (k, id) in [336, 335, 334].into_iter().enumerate() {
            s(id, Look { image: Some(digit(n / 10usize.pow(2 - k as u32) % 10)), ..Look::default() });
        }
        // P1's face (the VS select's cell picture) in its frame, its name plate under it
        if let Some(cell) = roster.and_then(|r| CELL_ROSTER.iter().position(|&c| c == Some(r))) {
            s(200, Look::default());
            if let Some(n) = f.nodes.get(&201) {
                let (x, y) = (320.0 + n.m[3][0], 224.0 - n.m[3][1]);
                sprite_picture(painter, v, art, &a.root, &a.select, 3 + cell as i32, [x - 28.0, y - 25.5, x + 28.0, y + 25.5]);
            }
        }
        if let Some(plate) = roster.and_then(|r| self.hud["plate_of_roster"][r].as_u64()).and_then(|k| self.hud["plates"][k as usize]["file"].as_str()) {
            quad(painter, v, art, &a.root, Some((plate, [128.0, 18.0])), [[40.0, 195.0], [168.0, 195.0], [40.0, 213.0], [168.0, 213.0]], [0.0, 0.0, 128.0, 18.0], [128.0; 3], 1.0, "alpha");
        }
        s(7, Look::default());
        if let Some((_, kept)) = p.combo_at(cursor).filter(|_| !defence) {
            // (PCSX2: against the right)
            let help = a.command_messages.get(if kept { 1 } else { 2 }).map_or("", String::as_str);
            return self.text(painter, v, art, help, 568.0 - self.command_width(help), 403.0);
        }
        // (0x24D15C: Demo where there is one, else "When character is facing right")
        let help = if defence { a.practice_messages.get(56 + usize::from(picked(cursor))) } else { a.command_messages.get(if p.demos.get(cursor).is_some_and(Option::is_some) { 0 } else { 3 }) };
        let help = help.map_or("", String::as_str);
        self.text(painter, v, art, help, 320.0 - self.command_width(help) / 2.0, 403.0);
    }

    /// The personal combos' instructions (0x270988: message 18, its last line in the bar below).
    fn draw_told(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        for id in [6, 5, 7] {
            sprite(painter, v, art, &self.a.root, &self.a.frame, id, Look::default());
        }
        let Some((text, back)) = self.a.messages.get(18).and_then(|m| m.rsplit_once('\n')) else { return };
        // (its heading's square, a character the font's pictures lack, and lines 24 apart: PCSX2)
        for (k, line) in text.lines().enumerate() {
            let y = 114.0 + 24.0 * k as f32;
            match line.strip_prefix("\u{81}\u{a1} ") {
                Some(line) => {
                    painter.rect_filled(egui::Rect::from_min_max(at(v, 123.0, y + 3.6), at(v, 137.0, y + 17.6)), 0.0, Color32::from_gray(224));
                    self.text(painter, v, art, line, 147.5, y);
                }
                None => self.text(painter, v, art, line, 122.0, y),
            }
        }
        self.text(painter, v, art, back, 428.0, 403.0);
    }

    /// TRAINING's row to do and a demonstration's (0x24B208, PCSX2): a red box at the bottom with two of `rows` at most, a
    /// chain's first, a line between them; each its name at its top left, its command's pictures at its bottom right. A
    /// demonstration's `played` (its inputs' frames, the frame it is at) lights the pictures done and scrolls the rows.
    pub fn draw_drill(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, rows: &[(String, String)], played: Option<(&[u16], usize)>) {
        let shown = rows.len().min(2) as f32;
        let y0 = 424.0 - 78.0 * shown;
        let area = egui::Rect::from_min_max(at(v, 100.0, y0), at(v, 540.0, 424.0));
        // (measured on PCSX2: 0.75 of the picture behind, 56, 20 and 22 added)
        painter.rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(224, 80, 88, 64));
        if shown > 1.0 {
            let line = egui::Rect::from_min_max(at(v, 108.0, 344.5), at(v, 532.0, 346.5));
            painter.rect_filled(line, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90));
        }
        let painter = &painter.with_clip_rect(area.intersect(painter.clip_rect()));
        let counts: Vec<usize> = rows.iter().map(|r| inputs(&r.1)).collect();
        let top = played.map_or(0.0, |(done, at)| panel_top(&counts, done, at));
        for (k, (name, command)) in rows.iter().enumerate() {
            let y = y0 + 78.0 * (k as f32 - top);
            if y <= y0 - 78.0 || y >= 424.0 {
                continue;
            }
            self.text(painter, v, art, name, 122.0, y + 4.0);
            let before = counts[..k].iter().sum::<usize>();
            let styles = played.map(|(done, at)| input_styles(command, before, done_by(done, at)));
            let mut styles = styles.iter().flatten();
            let a = &self.a;
            font_text(painter, v, art, &a.root, &a.font, command, (522.0 - self.command_width(command), y + 52.0), 1.0, 7, |code, x, y| {
                self.icon(painter, v, art, code, x, y, styles.next().copied().unwrap_or(1))
            });
        }
    }

    /// A command's width: its pictures' advances (0xF0 xx) and its glyphs'.
    fn command_width(&self, cmd: &str) -> f32 {
        let f = &self.a.font;
        let mut w = 0.0;
        let mut it = cmd.chars();
        while let Some(c) = it.next() {
            w += if u32::from(c) == 0xF0 {
                let code = it.next().map_or(0, u32::from);
                let Some(t) = icon_kind(code) else { continue };
                f["icon_sizes"][t][0].as_f64().unwrap_or(0.0) as f32
            } else if c == ' ' {
                8.0
            } else {
                f["advance"][u32::from(c) as usize].as_f64().unwrap_or(0.0) as f32
            };
        }
        w
    }

    /// A run's end as if just played (`--screen t4front --variant`): 1 TIME ATTACK's by Kazuya, 2 ARCADE's, 3 TEAM BATTLE's
    /// of PCSX2's recording (Paul, Christie, Law and King against Steve, Marduk, Jin and Heihachi).
    pub(crate) fn show_ending(&mut self, which: u32) {
        self.boot = BOOT;
        if which == 3 {
            let teams = [[18, 3, 12, 9], [0, 1, 6, 5]].map(|t| t.to_vec());
            let battles = vec![(18, 0, Some(1)), (3, 0, Some(1)), (12, 0, Some(1)), (9, 0, Some(0)), (9, 1, Some(1))];
            self.screen = Screen::TeamResults { teams, battles, frame: 0, scroll: (0, 0), leave: None };
            return;
        }
        if which == 4 {
            return self.training_done(8, 3342);
        }
        if which == 6 {
            self.force_begin(14, 1, 0);
            return self.force_over(true, 11541, (91 * 60 + 30, 231, 264, [30, 7, 4, 0, 0]));
        }
        if which == 5 {
            self.screen = Screen::Results { player: 8, wins: 1, time: 1860, place: Some(0), frame: 0 };
            return;
        }
        let mode = if which == 1 { Mode::TimeAttack } else { Mode::Arcade };
        let l = self.new_ladder(mode, 8);
        let n = l.fights.len();
        self.ladder = Some(l);
        for k in 0..n {
            self.add_time(if k == 0 { &[96, 1] } else { &[1, 1] }, Some(0), [100, 0]);
            self.after_match(mode, Some(0), [8, 0]);
        }
    }

    /// Is this screen drawn over the lost match (CONTINUE?, GAME OVER: PCSX2, the loser in its lose move)?
    pub fn over_fight(&self) -> bool {
        matches!(self.screen, Screen::Continue { .. } | Screen::TrainingResults { .. } | Screen::Challenger { .. } | Screen::ForceClear { .. } | Screen::ForceAll { .. } | Screen::ForceEnd { .. })
    }

    /// A match's fought frames (each round's) to its run's total: ARCADE's and TIME ATTACK's lost ones once their stage is
    /// won; the health carried over: SURVIVAL's player's, TEAM BATTLE's winner's by [`team_carry`], the loser's
    /// next member full.
    pub fn add_time(&mut self, rounds: &[u32], winner: Option<usize>, health: [i32; 2]) {
        // (a challenger's match counts for no one's run)
        let Some(l) = self.ladder.as_mut().filter(|l| l.rival.is_none()) else { return };
        let frames: u32 = rounds.iter().sum();
        match l.mode {
            // (SURVIVAL: the lost fight's too, PCSX2 t4eng27: TOTAL 00:00:29 after a 6 s win and a 24 s loss)
            Mode::Survival | Mode::Team => l.time += frames,
            Mode::Arcade | Mode::TimeAttack if winner == Some(self.side) => {
                let mut split = rounds.to_vec();
                if let Some(first) = split.first_mut() {
                    *first += l.lost;
                }
                l.splits.push((split.into_iter().map(hundredths).collect(), l.lost > 0));
                l.time += frames + std::mem::take(&mut l.lost);
            }
            Mode::Arcade | Mode::TimeAttack => l.lost += frames,
            _ if winner == Some(self.side) => l.time += frames,
            _ => {}
        }
        l.carry = match l.mode {
            Mode::Survival => {
                let full = l.mode.full_exact();
                [0, 1].map(|k| (k == self.side).then(|| survival_carry(exact(l.carry[k].unwrap_or(full), health[k]), full, frames)))
            }
            Mode::Team => [0, 1].map(|k| (winner == Some(k)).then(|| team_next_health(l.carry[k], health[k]))),
            _ => [None; 2],
        };
    }

    /// Each side's health at the fight's start, when carried over (SURVIVAL, TEAM BATTLE).
    pub fn carry(&self) -> [Option<i32>; 2] {
        self.ladder.as_ref().map_or([None; 2], |l| l.carry.map(|h| h.map(whole)))
    }

    /// TEAM BATTLE's marks under the bars (PCSX2 t4eng27: a box a member, lit for each battle the side won): each side's
    /// battles won and the team's size.
    pub fn team_marks(&self) -> Option<([u32; 2], u32)> {
        let l = self.ladder.as_ref()?;
        let t = l.team.as_ref()?;
        let won = |k: usize| t.battles.iter().filter(|b| b.2 == Some(k)).count() as u32;
        Some(([won(0), won(1)], t.members.len() as u32))
    }

    /// SURVIVAL's wins so far (its HUD's WINS: n), None in the other modes.
    pub fn survival(&self) -> Option<usize> {
        self.ladder.as_ref().filter(|l| l.mode == Mode::Survival).map(|l| l.at)
    }

    /// SURVIVAL's place in the records with `wins` (its HUD's 1ST, +0x4C), None in the other modes or below them.
    pub fn survival_rank(&self, wins: usize) -> Option<usize> {
        self.ladder.as_ref().filter(|l| l.mode == Mode::Survival).and_then(|l| self.progress.survival_place(l.player, wins as u32))
    }

    /// SURVIVAL's next opponent and stage after `fights` (all won): the stage (0x1E88E8) of stages 0-5 (0-9 after four
    /// wins), not one of the last four, drawn from the ones played at most twice more than the least played (sorted by
    /// plays, stable); the opponent's block (0x1E86F8) of the ten first blocks (all 19 after seven wins), not one of the
    /// last four, drawn from the least beaten (after 20 wins up to four more), its costume at random.
    /// shortcut: a block's costumes are its roster entries the pack has (the open ones first), not 0x1E7A00's checks
    fn survival_fight(&mut self, fights: &[(usize, usize)]) -> (usize, usize) {
        let wins = fights.len();
        let recent = &fights[wins.saturating_sub(4)..];
        let draw = |me: &mut Self, mut c: Vec<(usize, usize)>, more: usize| {
            c.sort_by_key(|e| e.1);
            let n = c.iter().filter(|e| e.1 <= c.first().map_or(0, |f| f.1) + more).count();
            c.get(me.rand(n)).map(|e| e.0)
        };
        let stages = if wins > 3 { 10 } else { 6 };
        let c = (0..stages).filter(|s| !recent.iter().any(|f| f.1 == *s)).map(|s| (s, fights.iter().filter(|f| f.1 == s).count())).collect();
        let st = draw(self, c, 2).unwrap_or(0);
        // (EXTRA FIGHTERS: each a block of its own past the cast's 19, drawn from the start)
        let extras = self.extra_rosters(Mode::Survival);
        let block_of = |r: usize| BLOCK.get(r).map(|&b| b as usize).or_else(|| Some(19 + r.checked_sub(EXTRA_ROSTER)?));
        let rosters = |me: &Self, b: usize| {
            (0..ROSTER.len()).chain(extras.clone()).filter(|&r| block_of(r) == Some(b) && (r >= EXTRA_ROSTER || me.fighters.get(r).copied().flatten().is_some())).collect::<Vec<_>>()
        };
        const FIRST: u32 = 0x341DB;
        let c = (0..19 + extras.len())
            .filter(|&b| (wins > 7 || b >= 19 || FIRST & 1 << b != 0) && !rosters(self, b).is_empty() && !recent.iter().any(|f| block_of(f.0) == Some(b)))
            .map(|b| (b, fights.iter().filter(|f| block_of(f.0) == Some(b)).count()))
            .collect();
        let more = if wins >= 20 { 4 } else { 0 };
        let opp = draw(self, c, more).map_or(0, |b| {
            let all = rosters(self, b);
            let open: Vec<usize> = all.iter().copied().filter(|&r| r >= EXTRA_ROSTER || self.open & 1 << r != 0).collect();
            let pick = if open.is_empty() { &all } else { &open };
            let k = self.rand(pick.len());
            pick.get(k).copied().unwrap_or(0)
        });
        (opp, st)
    }

    /// SURVIVAL's CPU for the fight now ([`SURVIVAL_CPU`] by the wins).
    fn survival_level(&mut self) {
        let wins = self.ladder.as_ref().map_or(0, |l| l.at as u32);
        let &(_, d, lo, hi) = SURVIVAL_CPU.iter().find(|r| wins <= r.0).unwrap_or(&SURVIVAL_CPU[SURVIVAL_CPU.len() - 1]);
        let d = if self.rand(2) == 1 { d } else { d.min(1) };
        let st = lo + self.rand(hi + 1 - lo);
        if let Some(l) = self.ladder.as_mut() {
            l.level = Some((d, st));
        }
    }

    /// TEAM BATTLE's ladder for P1's `members` against P2's `rival` team, else the CPU's as many, drawn from the open
    /// characters, one character once; each battle on a stage at random.
    /// shortcut: the CPU team's and the stages' draws are not traced (PCSX2 t4eng27: Marduk and King for a team of two);
    /// upgrade from the select's scene code
    fn new_team(&mut self, members: Vec<usize>, rival: Option<Vec<usize>>) -> Ladder {
        let mut pool: Vec<usize> =
            CELL_ROSTER.iter().flatten().copied().filter(|&r| self.open & 1 << r != 0 && self.fighters.get(r).copied().flatten().is_some()).chain(self.extra_rosters(Mode::Team)).collect();
        let two = rival.is_some();
        if !two {
            // A CPU team draws from the remaining fighters. A player may
            // have reserved both outfits of one fighter on their own team.
            pool.retain(|&r| !members.iter().any(|&m| self.fighter_of(m) == self.fighter_of(r)));
        }
        let fights = match rival {
            Some(r) => r.into_iter().map(|opp| (opp, STAGES[self.rand(OPEN_STAGES)].0)).collect(),
            None => (0..members.len())
                .map(|_| {
                    let k = self.rand(pool.len());
                    let opp = if pool.is_empty() { members[0] } else { pool.remove(k) };
                    (opp, STAGES[self.rand(OPEN_STAGES)].0)
                })
                .collect(),
        };
        let team = Team { members: members.clone(), buttons: Default::default(), beaten: 0, battles: Vec::new(), two };
        Ladder {
            mode: Mode::Team,
            player: members[0],
            player_button: button_of(members[0]),
            fights,
            at: 0,
            time: 0,
            lost: 0,
            splits: Vec::new(),
            carry: [None; 2],
            level: None,
            story: None,
            team: Some(team),
            rival: None,
        }
    }

    /// ARCADE and TEAM BATTLE against the CPU (0x2A987D): the other side's START in a fight (PCSX2 t4eng28 j0-j1: A NEW
    /// CHALLENGER!! over it, then both sides' select, each TEAM's size P1's so far); false elsewhere.
    pub fn challenger(&mut self) -> bool {
        self.sounds.clear();
        if self.ladder.as_ref().is_some_and(|l| l.mode == Mode::Arcade && l.rival.is_none()) {
            self.seats = [true; 2];
            self.screen = Screen::Challenger { frame: 0 };
            self.play("challenger");
            self.se(10);
            return true;
        }
        let Some(n) = self.ladder.as_ref().and_then(|l| l.team.as_ref()).filter(|t| !t.two).map(|t| t.members.len()) else { return false };
        self.ladder = None;
        self.screen = Screen::Challenger { frame: 0 };
        self.play("challenger");
        self.team_pick = [0, 1].map(|_| Some(TeamPick { count: n, counted: false, picks: Vec::new() }));
        self.se(10);
        true
    }

    /// A NEW CHALLENGER!! over the battle.
    pub fn challenging(&self) -> bool {
        matches!(self.screen, Screen::Challenger { .. })
    }

    /// The records page's frames so far while one shows (GREATEST SURVIVORS: a stage's fly-through behind it, PCSX2
    /// t4eng28 y1-y8).
    pub fn flyby(&self) -> Option<u32> {
        match self.screen {
            Screen::Records { frame, .. } => Some(frame),
            _ => None,
        }
    }

    /// A challenger's match: ARCADE's or TEAM BATTLE's between two players.
    pub fn two_players(&self) -> bool {
        self.ladder.as_ref().is_some_and(|l| l.rival.is_some() || l.team.as_ref().is_some_and(|t| t.two))
    }

    /// Does a player hold P2's pad here (a run on P2's side, a challenger's match or its select)?
    pub fn p2_plays(&self) -> bool {
        self.side == 1 || self.second || self.two_players() || matches!(&self.screen, Screen::Select { mode, .. } if mode.ladder() && choosing(*mode, self.seats, &self.team_pick)[1])
    }

    /// TEAM BATTLE's CPU for the battle now (0x1E9420, one human: +0x44 = the difficulty + 2 + rand(4), one more for the
    /// CPU's second-last member and three for its last, at most 7).
    fn team_level(&mut self) {
        let d = self.progress.difficulty;
        let st = d + 2 + self.rand(4);
        let Some(l) = self.ladder.as_mut() else { return };
        let n = l.fights.len();
        let st = st
            + if l.at + 2 == n {
                1
            } else if l.at + 1 == n {
                3
            } else {
                0
            };
        l.level = Some((d, st.min(7)));
    }

    /// TIME ATTACK's line over the fight (PCSX2): the stage, whether it is the last, and the total so far.
    /// STORY BATTLE's too (PCSX2 t4eng11: its stage, the total and STORY BATTLE), and ARCADE's (PCSX2 t4eng31).
    pub fn time_attack(&self) -> Option<((usize, bool), u32, Option<&'static str>)> {
        let label = |m: Mode| match m {
            Mode::TimeAttack => Some(Some("TIME ATTACK")),
            Mode::Story => Some(Some("STORY BATTLE")),
            // (ARCADE: P2's side the prompt, [`join_prompt`])
            Mode::Arcade => Some(None),
            _ => None,
        };
        // (0x1EB6B8: with two players neither side's)
        self.ladder.as_ref().filter(|l| l.rival.is_none()).and_then(|l| Some(((l.at + 1, l.at + 1 == l.fights.len()), l.time + l.lost, label(l.mode)?)))
    }

    /// The line over P2's side during CONTINUE? (PCSX2: PLEASE WAIT in ARCADE, the mode's name in STORY BATTLE).
    pub fn continue_label(&self) -> Option<&'static str> {
        (matches!(self.screen, Screen::Continue { .. }) && self.force.is_none()).then(|| if self.ladder.as_ref().is_some_and(|l| l.mode == Mode::Story) { "STORY BATTLE" } else { "PLEASE WAIT" })
    }

    /// A number below `n` from the front end's seed (a 32-bit LCG).
    fn rand(&mut self, n: usize) -> usize {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.seed >> 16) as usize % n.max(1)
    }

    /// A new ARCADE ladder for `player` (0x1E7240): seven opponents drawn from the roster the pack has (not the player,
    /// not the boss), each match's stage from its list not played yet, the boss last.
    fn new_ladder(&mut self, mode: Mode, player: usize) -> Ladder {
        let mut pool: Vec<usize> =
            CELL_ROSTER.iter().flatten().copied().filter(|&r| r != BOSS && self.fighters.get(r).copied().flatten().is_some()).chain(self.extra_rosters(mode)).filter(|&r| r != player).collect();
        let mut fights = Vec::new();
        for list in LADDER {
            let open: Vec<usize> = list.iter().copied().filter(|st| !fights.iter().any(|f: &(usize, usize)| f.1 == *st)).collect();
            let st = open.get(self.rand(open.len())).copied().unwrap_or(list[0]);
            let k = self.rand(pool.len());
            let opp = if pool.is_empty() { player } else { pool.remove(k) };
            fights.push((opp, st));
        }
        let boss = if self.fighters.get(BOSS).copied().flatten().is_some() { BOSS } else { player };
        fights.push((boss, self.last_stage));
        if mode == Mode::Survival {
            fights = vec![self.survival_fight(&[])];
        }
        Ladder { mode, player, player_button: button_of(player), fights, at: 0, time: 0, lost: 0, splits: Vec::new(), carry: [None; 2], level: None, story: None, team: None, rival: None }
    }

    /// The VS screen of the ladder's match now (STAGE n, FINAL STAGE).
    fn arcade_vs(&mut self) {
        let Some(l) = self.ladder.as_ref() else { return self.mode_select() };
        let Some(&(opp, st)) = l.fights.get(l.at) else { return self.mode_select() };
        // (a challenger's match on the arena the ladder is at)
        // shortcut: its area is drawn anew as each fight's (the original's not traced); upgrade by keeping the last one's
        let (opp, opp_button) = l.rival.map_or_else(|| (opp, button_of(opp)), |r| (r.roster, r.button));
        let mut rosters = [l.player, opp];
        let mode = l.mode;
        let mut buttons = match &l.team {
            Some(t) => [t.buttons[0].get(t.beaten).copied().unwrap_or_else(|| button_of(l.player)), t.buttons[1].get(l.at).copied().unwrap_or_else(|| button_of(opp))],
            None => [l.player_button, opp_button],
        };
        if self.side == 1 {
            rosters.swap(0, 1);
            buttons.swap(0, 1);
        }
        let fighters = rosters.map(|r| self.fighter_of(r));
        let area = Some(self.rand(AREAS.get(st).copied().unwrap_or(1)));
        self.picked = Some(Choice { mode, rosters, fighters, buttons, stage: 200 + st, area });
        self.screen = Screen::Vs { rosters, frame: 0, leave: None };
        (self.music, self.music_new) = (None, true);
        self.se(0xD4);
        self.se(0xD5);
    }

    /// A STORY BATTLE for `player` (0x2B8E60 by the slot's story index, 0x30E100 + 0x14): each fight's opponent its
    /// record's (block, costume mask) or a block drawn at random from the ones not met yet (not the player's, the boss's
    /// or the record's excluded ones), its stage the record's or ARCADE's ladder's; the last fight the boss on the final
    /// stage unless the record says otherwise.
    /// shortcut: the record's costumes (the player's and the opponents' masks) are left out: the first costume each
    fn new_story(&mut self, player: usize) -> Ladder {
        let st = self.a.story.clone();
        let num = |v: &Value| v.as_u64().map(|n| n as usize);
        let me = self.fighters.get(player).copied().flatten().unwrap_or(0);
        let index = num(&st["story_of_slot"][4 * me]).unwrap_or(0);
        let rec = &st["stories"][index];
        let list = |k: &str| rec[k].as_array().cloned().unwrap_or_default();
        let scripts: Vec<Vec<u8>> = list("scripts").iter().map(|s| s.as_array().map(|b| b.iter().filter_map(|x| x.as_u64().map(|x| x as u8)).collect()).unwrap_or_default()).collect();
        // (a block's character: its first slot / 4, then its roster index)
        let fighters = self.fighters.clone();
        let roster_of_block = |b: usize| -> Option<usize> {
            let c = num(&st["blocks"][b][0])? / 4;
            fighters.iter().position(|f| *f == Some(c))
        };
        let boss_block = num(&st["boss_block"]).unwrap_or(13);
        let fixed = |k: &str, fight: usize| list(k).iter().find(|e| num(&e[0]) == Some(fight)).cloned();
        let excluded: Vec<usize> = list("excluded").iter().filter_map(num).collect();
        let mut pool: Vec<usize> = (0..19).filter(|&b| b != boss_block && !excluded.contains(&b) && roster_of_block(b).is_some_and(|r| r != player)).collect();
        pool.retain(|&b| roster_of_block(b) != Some(player));
        let n = scripts.len().max(1);
        let mut fights = Vec::new();
        for f in 0..n {
            let last = f + 1 == n;
            let opp = match fixed("opponents", f) {
                Some(e) => num(&e[1]).and_then(roster_of_block),
                None if last => roster_of_block(boss_block),
                None => {
                    let k = self.rand(pool.len());
                    (!pool.is_empty()).then(|| pool.remove(k)).and_then(roster_of_block)
                }
            };
            let stage = match fixed("stages", f) {
                Some(e) => num(&e[1]).filter(|&s| s != FINAL_STAGE).unwrap_or(self.last_stage),
                None if last => self.last_stage,
                None => {
                    let list = LADDER.get(f % LADDER.len()).copied().unwrap_or(&[0]);
                    let open: Vec<usize> = list.iter().copied().filter(|st| !fights.iter().any(|x: &(usize, usize)| x.1 == *st)).collect();
                    open.get(self.rand(open.len())).copied().unwrap_or(list[0])
                }
            };
            fights.push((opp.unwrap_or(player), stage));
        }
        let story = Story { scripts, pages: list("pages").iter().filter_map(num).collect(), movies: list("movies").iter().filter_map(num).collect(), step: 0 };
        Ladder {
            mode: Mode::Story,
            player,
            player_button: button_of(player),
            fights,
            at: 0,
            time: 0,
            lost: 0,
            splits: Vec::new(),
            carry: [None; 2],
            level: None,
            story: Some(story),
            team: None,
            rival: None,
        }
    }

    /// STORY BATTLE's next step (0x1E5xxx's script): a page set, the VS screen and the fight, a movie; past this fight's
    /// script the next fight's; past the last the story is over (a clear as ARCADE's), MODE SELECT.
    fn story_next(&mut self) {
        if self.theater.is_some() {
            return self.theater_next();
        }
        let Some(l) = self.ladder.as_mut() else { return self.mode_select() };
        let Some(st) = l.story.as_mut() else { return self.mode_select() };
        loop {
            let Some(script) = st.scripts.get(l.at) else {
                let player = l.player;
                self.ladder = None;
                self.progress.story_clear(player);
                self.open = opened(&self.fighters, self.progress.earned);
                self.saved = Some(self.progress.clone());
                return self.mode_select();
            };
            let Some(&op) = script.get(st.step) else {
                (l.at, st.step) = (l.at + 1, 0);
                continue;
            };
            st.step += 1;
            match op {
                0x19 => {
                    let Some(set) = st.pages.pop_front() else { continue };
                    self.screen = Screen::Pages { set, sub: 0, frame: 0 };
                    let bgm = self.a.story["pages"][set]["bgm"].as_u64().unwrap_or(40);
                    self.music = self.a.story["music"][bgm.to_string()].as_str().map(|f| Track::plain(&self.a.root.join(f), true));
                    self.music_new = true;
                    self.page_voice(set, 0);
                    return;
                }
                0x04 => return self.arcade_vs(),
                0x1D => {
                    let Some(m) = st.movies.pop_front() else { continue };
                    self.movie = Some(m);
                    if self.progress.movies & 1 << m == 0 {
                        self.progress.movies |= 1 << m;
                        self.saved = Some(self.progress.clone());
                    }
                    self.screen = Screen::StoryStep;
                    (self.music, self.music_new) = (None, true);
                    return;
                }
                _ => {}
            }
        }
    }

    /// Page set `set`'s narration of sub-page `sub`, if it has one.
    fn page_voice(&mut self, set: usize, sub: usize) {
        if let Some(f) = self.a.story["pages"][set]["voice"][sub].as_str() {
            self.sounds.push(Sound { file: self.a.root.join(f), volume: 1.0, speed: 1.0, voice: None, loop_at: None });
        }
    }

    /// A page's frames: each line in its 150-frame slot (fading in over 50), the first blank line 75 more, then 30 frames
    /// after its narration (300 without), then its fade out (0x249B50..).
    fn page_frames(&self, set: usize, sub: usize) -> (Vec<u32>, u32) {
        let t = &self.a.story["timing"];
        let n = |k: &str, d: u64| t[k].as_u64().unwrap_or(d) as u32;
        let (fade, line, blank) = (n("fade", 90), n("line", 150), n("blank", 75));
        let text = self.a.story["pages"][set]["text"][sub].as_str().unwrap_or("");
        let mut at = fade;
        let mut starts = Vec::new();
        let mut blanked = false;
        for l in text.split('\n') {
            starts.push(at);
            if l.trim().is_empty() {
                if !blanked && !starts.is_empty() {
                    at += blank;
                    blanked = true;
                }
            } else {
                at += line;
                blanked = false;
            }
        }
        // (the narration's length from its FLAC's STREAMINFO: samples / rate)
        let voice = self.a.story["pages"][set]["voice"][sub].as_str().and_then(|f| kumite_fs::read(&self.a.root.join(f)).ok()).and_then(|b| {
            let si = b.get(18..26)?;
            let rate = (u32::from(si[0]) << 12) | (u32::from(si[1]) << 4) | (u32::from(si[2]) >> 4);
            let samples = (u64::from(si[3] & 0xF) << 32) | u64::from(u32::from_be_bytes([si[4], si[5], si[6], si[7]]));
            (rate > 0).then(|| (samples * 60 / u64::from(rate)) as u32)
        });
        let end = match voice {
            Some(v) => at.max(fade + v) + n("after_voice", 30),
            None => at + n("no_voice", 300),
        };
        (starts, end)
    }

    /// THEATER's cell `c` (PAL 0x313AA0, front.json's `theater_cells`): its rows by button, each its kind (0 prologue,
    /// 1 epilogue, 2 movie, 3 EMBU), whether it is open (an epilogue once one of its movies was seen, or with everything
    /// unlocked; else dim, 0x2104F0) and what it shows in turn.
    fn theater_rows(&self, c: usize) -> Vec<(u8, bool, &[Show])> {
        let seen = |shows: &[Show]| shows.iter().any(|s| matches!(s, Show::Movie(m) if self.progress.movies & 1 << m != 0));
        let open = |row: &TheaterRow| row.1 < 0 || crate::save::unlock_all_characters() || seen(&row.2);
        self.a.cells.get(c).into_iter().flatten().map(|row| (row.0, open(row), &row.2[..])).collect()
    }

    /// THEATER's next show of its command list (0x210000), else THEATER again at its cell.
    fn theater_next(&mut self) {
        let Some((cell, q)) = self.theater.as_mut() else { return self.mode_select() };
        match q.pop_front() {
            Some(Show::Pages(set)) => {
                self.screen = Screen::Pages { set, sub: 0, frame: 0 };
                let bgm = self.a.story["pages"][set]["bgm"].as_u64().unwrap_or(40);
                self.music = self.a.story["music"][bgm.to_string()].as_str().map(|f| Track::plain(&self.a.root.join(f), true));
                self.music_new = true;
                self.page_voice(set, 0);
            }
            Some(Show::Movie(m)) => {
                self.movie = Some(m);
                self.screen = Screen::StoryStep;
                (self.music, self.music_new) = (None, true);
            }
            Some(Show::Embu(n)) => {
                // (0x1E7570: slot 38, a Jin, against slot 93, a model of nothing, in arena 16; THEATER behind it, should it
                // not start)
                self.screen = Screen::Theater { row: 0, cell: Some(*cell), open: 0, frame: 0 };
                let jin = crate::rules::t4::embu::JIN;
                let roster = self.fighters.iter().position(|&f| f == Some(jin)).unwrap_or(0);
                self.done = Some(Choice { mode: Mode::Embu(n), rosters: [roster; 2], fighters: [jin; 2], buttons: [1, 2], stage: 200 + crate::rules::t4::embu::ARENA, area: None });
            }
            None => {
                self.screen = Screen::Theater { row: 0, cell: Some(*cell), open: 0, frame: 0 };
                self.theater = None;
                (self.music, self.music_new) = (None, true);
            }
        }
    }

    /// A frame of THEATER's MUSIC page (0x211500): a song played, stopped, or back to the left menu (which stops it).
    /// shortcut: a song without a loop leaves the disc turning at its end; upgrade: the player's end told to the front.
    fn step_jukebox(&mut self, step: Option<bool>, fresh: bool, play: bool, stop: bool, back: bool) {
        self.jukebox.age = self.jukebox.age.saturating_add(1);
        if self.jukebox.turn(step, fresh, self.a.songs.len()) {
            self.se(11);
        }
        let song = self.a.songs.get(self.jukebox.cursor).map(|s| s.1.clone());
        let exit = play && song.is_none();
        if back || exit {
            self.se(8);
            self.jukebox = if exit { Jukebox::default() } else { Jukebox { open: false, ..self.jukebox } };
            self.stop_song();
        } else if play {
            (self.jukebox.playing, self.jukebox.age) = (Some(self.jukebox.cursor), 0);
            (self.music, self.music_new) = (song, true);
        } else if stop {
            self.stop_song();
        }
    }

    /// THEATER's song stopped (0x211470).
    fn stop_song(&mut self) {
        self.jukebox.playing = None;
        (self.music, self.music_new) = (None, true);
    }

    /// The subtitles of movie `m` (`t4/video/movies.json`): (first picture, one past the last, layout flags, text).
    pub fn subtitles(&self, m: usize) -> Vec<(u32, u32, u16, String)> {
        let Some(doc) = self.a.movies.as_array().and_then(|d| d.iter().find(|x| x["movie"].as_u64() == Some(m as u64))) else { return Vec::new() };
        let n = |v: &Value| v.as_u64().unwrap_or(0);
        doc["subtitles"].as_array().into_iter().flatten().map(|c| (n(&c["start"]) as u32, n(&c["end"]) as u32, n(&c["flags"]) as u16, c["text"].as_str().unwrap_or("").to_string())).collect()
    }

    /// Whether `mode`'s select is the flat one (scene 7): VS and TEAM BATTLE's, the others' with GAME OPTIONS' QUICK
    /// SELECT (0x1DE1D0: scene 7, not 6; PCSX2 t4eng34 q*).
    fn flat_select(&self, mode: Mode) -> bool {
        matches!(mode, Mode::Vs | Mode::Team) || self.progress.options.quick
    }

    fn select(&mut self, mode: Mode, cells: [usize; 2]) {
        // (a held cell of EXTRA FIGHTERS' page with the page gone: the start's)
        let extras = if extras_on(&self.progress, mode) { self.extras.len() } else { 0 };
        let cells = std::array::from_fn(|k| if cells[k] < 20 + extras { cells[k] } else { [9, 10][k] });
        self.costume_notice = None;
        // (the announcer as it opens, by the mode: 0x225D60)
        self.se(match mode {
            Mode::Practice | Mode::Training => 0x119,
            Mode::Force => 0x11A,
            _ => 0x118,
        });
        self.screen = Screen::Select { mode, sides: Box::new(cells.map(|cell| Side { cell, ..Side::default() })), stage: None, frame: 0, exit: None };
        self.team_pick = [0, 1].map(|k| (mode == Mode::Team && k == self.side).then(TeamPick::new));
        self.seats = [self.side == 0, self.side == 1];
        // (the 3D select's sky: file 246's IPU movie)
        self.bg = (!self.flat_select(mode)).then(|| crate::movie::Movie::load(&self.a.root.join("t4/front"), SKY_MOVIE).map_err(|e| log::warn!("Tekken 4's select sky: {e:#}")).ok()).flatten();
        if let Some(m) = self.bg.as_mut() {
            m.looped = true;
        }
        self.select_music();
    }

    /// The select's music (VS's; TAG BRAWL's setup too): song 0, SELECT 1P (both selects' set-ups, 0x1E4FA8 and
    /// 0x1E70A4, call 0x223838 with 0 unless +0x8C).
    fn select_music(&mut self) {
        self.music = self.a.music["select_1p"]["file"].as_str().map(|f| Track::plain(&self.a.root.join(f), true));
        self.music_new = true;
    }

    /// Song `key` of the pack's music (front.json): its file, back to its loop point at its end where it has one.
    pub fn song(&self, key: &str) -> Option<Track> {
        song_track(&self.a.root, &self.a.music[key])
    }

    /// Song `key` from now on; without it (a pack before it had it) the music stays.
    fn play(&mut self, key: &str) {
        if let Some(t) = self.song(key) {
            (self.music, self.music_new) = (Some(t), true);
        }
    }

    /// A match's song where it is not simply its arena's: the attract demo's two in turn (0x198EB8), STATUE's one of its
    /// pool at random, an EMBU's by its number (0x223038).
    pub fn fight_song(&self, stage: usize, mode: Option<Mode>) -> Option<Track> {
        match mode {
            Some(Mode::Demo) => return self.song(if self.demo_turn { "demo_1" } else { "demo_2" }),
            Some(Mode::Embu(n)) => return self.song(if n == 0 { "demo_2" } else { "demo_1" }),
            _ => {}
        }
        let pool: Vec<&String> = self.a.music.as_object()?.keys().filter(|k| k.starts_with("statue_")).collect();
        let key = pool.get(self.seed as usize % pool.len().max(1)).filter(|_| stage == 200 + STATUE)?;
        self.song(key)
    }

    /// The select's cursors as it opens (0x1E5278): the last picks with CHARACTER SELECT CURSOR's HOLD, else cells 9 / 10.
    fn first_cells(&self) -> [usize; 2] {
        self.progress.cells.filter(|_| self.progress.options.cursor_hold).unwrap_or([9, 10])
    }

    fn se(&mut self, id: u16) {
        if let Some((f, v)) = self.a.se.get(&id.to_string()) {
            self.sounds.push(Sound { file: self.a.root.join(f), volume: *v, speed: 1.0, voice: None, loop_at: None });
        }
    }

    /// The pages before a run, either player's: the title, MODE SELECT, TAG BRAWL's modes, THEATER, OPTIONS.
    fn shared_page(&self) -> bool {
        matches!(
            self.screen,
            Screen::Title { .. }
                | Screen::Mode { .. }
                | Screen::BrawlModes { .. }
                | Screen::Theater { .. }
                | Screen::Options { .. }
                | Screen::Rankings { .. }
                | Screen::Display { .. }
                | Screen::Card { .. }
        )
    }

    /// One frame with the two pads; `cpu`: no one at P2's (it takes P1's choice's steps with P1).
    pub fn step(&mut self, pads: [Pad; 2], cpu: bool) {
        self.cpu = cpu;
        self.sounds.clear();
        self.music_new = false;
        // (a run on P2's side: P2's pad leads its screens, the select's sides keep their own)
        let raw = pads;
        let mut pads = pads;
        if self.second || self.side == 1 && !matches!(self.screen, Screen::Select { .. }) {
            pads.swap(0, 1);
            self.prev.swap(0, 1);
        }
        // (0x1E0FEC..0x1E125C: the title, MODE SELECT and its pages take either pad; CONTROLLER SETUP a panel a player)
        let chose = |p: &Pad| p.buttons & 1 != 0 || p.start;
        let by_p2 = chose(&pads[1]) && !chose(&self.prev[1]) && (!chose(&pads[0]) || chose(&self.prev[0]));
        let demo = matches!(self.screen, Screen::Vs { .. }) && self.picked.as_ref().is_some_and(|c| c.mode == Mode::Demo);
        if demo || self.shared_page() {
            pads[0] = crate::controls::merge(pads[0], pads[1]);
            self.prev[0] = crate::controls::merge(self.prev[0], self.prev[1]);
        }
        self.costume_notice = self.costume_notice.and_then(|(p, n)| n.checked_sub(1).map(|n| (p, n)));
        let hit = |k: usize, f: fn(&Pad) -> bool| f(&pads[k]) && !f(&self.prev[k]);
        let ok = [0, 1].map(|k| hit(k, |p| p.buttons & 1 != 0 || p.start));
        let alt = [0, 1].map(|k| hit(k, |p| p.buttons & 2 != 0));
        let rk = [0, 1].map(|k| hit(k, |p| p.buttons & 8 != 0));
        let up = [0, 1].map(|k| hit(k, |p| p.up));
        let down = [0, 1].map(|k| hit(k, |p| p.down));
        let left = [0, 1].map(|k| hit(k, |p| p.left));
        let right = [0, 1].map(|k| hit(k, |p| p.right));
        let back = [0, 1].map(|k| hit(k, |p| p.buttons & 4 != 0));
        let starts = [0, 1].map(|k| hit(k, |p| p.start));
        let start = starts[0];
        let face = hit(0, |p| p.buttons & 0xF != 0);
        // (the PS2's own buttons where a page names them: square 1, triangle 2, cross 4, circle 8)
        let (square, triangle, cross, circle) = (hit(0, |p| p.buttons & 1 != 0), hit(0, |p| p.buttons & 2 != 0), hit(0, |p| p.buttons & 4 != 0), hit(0, |p| p.buttons & 8 != 0));
        let prev = self.prev;
        let ranking = match self.screen {
            Screen::Rankings { heading, by, .. } => self.ranking_rows(heading, by),
            _ => vec![],
        };
        // (THEATER's rows by button as its panel draws them: circle, cross, triangle, square)
        let pressed = [8u8, 4, 2, 1].iter().position(|&b| pads[0].buttons & b != 0 && self.prev[0].buttons & b == 0);
        self.seed = self.seed.wrapping_add(1);
        let ok = if cpu { [ok[0], ok[0]] } else { ok };
        self.prev = raw;
        // (the boot's namco logo, then the opening)
        if self.boot < BOOT {
            self.boot += 1;
            if self.boot == BOOT {
                self.movie = Some(OPENING);
            }
            return;
        }
        if self.step_brawl(pads, prev) {
            return;
        }
        let mut se = vec![];
        if let Some(m) = self.bg.as_mut() {
            m.tick();
        }
        // (the attract demo's VS screen: START or a button to MODE SELECT)
        if matches!(self.screen, Screen::Vs { .. }) && self.picked.as_ref().is_some_and(|c| c.mode == Mode::Demo) && (ok[0] || start) {
            self.picked = None;
            return self.mode_select();
        }
        // STORY BATTLE's pages (0x249B50..): circle held twenty times as fast, START skips the set
        if let Screen::Pages { set, sub, frame, .. } = self.screen {
            let fast = pads[0].buttons & 1 != 0;
            let fade = self.a.story["timing"]["fade"].as_u64().unwrap_or(90) as u32;
            let (_, end) = self.page_frames(set, sub);
            let count = self.a.story["pages"][set]["count"].as_u64().unwrap_or(1) as usize;
            let frame = frame + if fast { 20 } else { 1 };
            if start {
                return self.story_next();
            }
            if frame >= end + fade {
                if sub + 1 < count {
                    self.screen = Screen::Pages { set, sub: sub + 1, frame: 0 };
                    self.page_voice(set, sub + 1);
                    return;
                }
                return self.story_next();
            }
            self.screen = Screen::Pages { set, sub, frame };
            return;
        }
        if matches!(self.screen, Screen::StoryStep) {
            return self.story_next();
        }
        // THEATER (theater.js's 0x213518): the left menu's rows up / down; MOVIE opens the grid, EXIT or cross back to
        // MODE SELECT; in the grid the cursor moves over the 4 x 5 cells (left of the first column back to the menu), a
        // button plays its row's command list
        if let Screen::Theater { row, cell, open, frame } = self.screen {
            let (open, frame) = (open.saturating_sub(1), frame + 1);
            if self.jukebox.open {
                let (fresh, held) = (up[0] || down[0], pads[0].up || pads[0].down);
                self.step_jukebox(held.then_some(pads[0].down), fresh, ok[0] || circle, triangle, back[0]);
                self.screen = Screen::Theater { row, cell, open, frame };
                return;
            }
            let (row, cell) = match cell {
                None if up[0] || down[0] => {
                    self.se(11);
                    ((row + if up[0] { 3 } else { 1 }) % 4, None)
                }
                None if (ok[0] || right[0]) && row == 0 => {
                    self.se(8);
                    (row, Some(RANDOM_CELL))
                }
                None if (ok[0] || right[0]) && row == 1 && !self.a.songs.is_empty() => {
                    self.se(8);
                    self.jukebox.open = true;
                    (row, None)
                }
                None if back[0] || ok[0] && row == 3 => {
                    self.se(8);
                    return self.mode_select_at(THEATER_ITEM);
                }
                // (REPLAY: OpenKumite's saved matches; closed, MODE SELECT's THEATER again)
                None if ok[0] && row == 2 => {
                    self.replays = true;
                    self.se(8);
                    (row, None)
                }
                None if ok[0] => {
                    self.se(8);
                    (row, None)
                }
                Some(c) if left[0] && c % 4 == 0 || start => {
                    self.se(8);
                    (row, None)
                }
                Some(c) if up[0] || down[0] || left[0] || right[0] => {
                    let to = if up[0] {
                        (c + 16) % 20
                    } else if down[0] {
                        (c + 4) % 20
                    } else if left[0] {
                        c - 1
                    } else {
                        c - c % 4 + (c % 4 + 1).min(3)
                    };
                    if to != c {
                        self.se(11);
                    }
                    (row, Some(to))
                }
                Some(c) => {
                    if let Some(shows) = pressed.and_then(|k| self.theater_rows(c).get(k).filter(|r| r.1).map(|r| r.2.to_vec())) {
                        self.se(9);
                        self.theater = Some((c, shows.into()));
                        return self.theater_next();
                    }
                    (row, Some(c))
                }
                None => (row, None),
            };
            self.screen = Screen::Theater { row, cell, open, frame };
            return;
        }
        let mode_rows = self.mode_rows();
        // (the records page's rows, for its timing)
        let rows = match self.screen {
            Screen::Records { player, place, page, .. } => self.record_rows(scene_rows(page), player, place).len(),
            _ => 0,
        };
        match &mut self.screen {
            Screen::Mode { cursor, frame, open, phase, idle, leave, pics, diff } => {
                // (0x24CF44 / 0x27D6FC: the open counter and the rows' delays; the pulse pi / 40 a frame)
                *frame += 1;
                *open = open.saturating_sub(1);
                *phase += std::f32::consts::PI / 40.0;
                if *phase > std::f32::consts::PI {
                    *phase -= std::f32::consts::TAU;
                }
                *idle += 1;
                for p in pics.iter_mut() {
                    p.2 += 1;
                }
                pics.retain(|p| p.1 != 0 || p.2 <= 8);
                for p in pics.iter_mut().filter(|p| p.1 == 1 && p.2 >= 10) {
                    p.1 = 2;
                }
                if let Some(n) = leave {
                    *n += 1;
                    if *n >= 30 {
                        self.ladder = None;
                        let mode = match ITEMS[*cursor].0 {
                            "STORY BATTLE" => Mode::Story,
                            "ARCADE" => Mode::Arcade,
                            "TIME ATTACK" => Mode::TimeAttack,
                            "PRACTICE" => Mode::Practice,
                            "TRAINING" => Mode::Training,
                            "SURVIVAL" => Mode::Survival,
                            "TEAM BATTLE" => Mode::Team,
                            "TEKKEN FORCE" => Mode::Force,
                            _ => Mode::Vs,
                        };
                        self.select(mode, self.first_cells());
                    }
                    return;
                }
                // the first boot's prompt (0x27D8B0): up / down the row, a button sets it, then the list opens
                if let Some(d) = diff {
                    if (up[0] || down[0]) && *frame > 15 {
                        *d = (*d + if down[0] { 1 } else { 4 }) % 5;
                        *phase = 0.0;
                        se.push(11);
                    } else if ok[0] && *frame > 15 {
                        self.progress.difficulty = *d;
                        self.saved = Some(self.progress.clone());
                        (*diff, *frame, *open, *phase, *idle) = (None, 0, 6, 0.0, 0);
                        se.push(8);
                    }
                    se.into_iter().for_each(|id| self.se(id));
                    return;
                }
                // (+0x38's notice over the list (message 16) till START, PCSX2 t4eng34)
                if self.progress.notice {
                    if start {
                        self.progress.notice = false;
                        self.saved = Some(self.progress.clone());
                        *idle = 0;
                        se.push(8);
                    }
                    se.into_iter().for_each(|id| self.se(id));
                    return;
                }
                if *idle >= IDLE + IDLE_FADE {
                    return self.title();
                }
                let mv = |c: usize, d: isize| -> usize {
                    let row = mode_row(c);
                    (row as isize + d).rem_euclid(mode_rows as isize) as usize
                };
                let to = if up[0] {
                    Some(mv(*cursor, -1))
                } else if down[0] {
                    Some(mv(*cursor, 1))
                } else if right[0] && *cursor == 1 {
                    Some(TIME_ATTACK_ITEM)
                } else if left[0] && *cursor == TIME_ATTACK_ITEM {
                    Some(1)
                } else if right[0] && (2..=4).contains(cursor) {
                    Some(BRAWL_ITEM + *cursor - 2)
                } else if left[0] && *cursor >= BRAWL_ITEM {
                    Some(mode_row(*cursor))
                } else {
                    None
                };
                if let Some(c) = to.filter(|&c| c != *cursor) {
                    pics.iter_mut().for_each(|p| (p.1, p.2) = (0, 0));
                    pics.push((c, 1, 0));
                    (*cursor, *phase, *idle) = (c, 0.0, 0);
                    self.row = c;
                    se.push(11);
                } else if ok[0] && *frame > 15 {
                    // (the modes this front end plays; the others stay)
                    if matches!(*cursor, ONLINE_ITEM | REPLAYS_ITEM) {
                        self.online = *cursor == ONLINE_ITEM;
                        self.replays = *cursor == REPLAYS_ITEM;
                        self.se(10);
                        return;
                    }
                    if *cursor == BRAWL_ITEM {
                        se.push(10);
                        self.screen = Screen::BrawlModes { cursor: 0, frame: 0 };
                        se.into_iter().for_each(|id| self.se(id));
                        return;
                    }
                    if matches!(ITEMS[*cursor].0, "OPTIONS" | "THEATER") {
                        se.push(10);
                        self.screen =
                            if *cursor == THEATER_ITEM { Screen::Theater { row: 0, cell: None, open: 6, frame: 0 } } else { Screen::Options { page: 0, cursor: 0, open: 6, frame: 0, ask: None } };
                        se.into_iter().for_each(|id| self.se(id));
                        return;
                    }
                    let story = ITEMS[*cursor].0 == "STORY BATTLE" && !self.a.story["stories"].is_null();
                    if story || matches!(ITEMS[*cursor].0, "ARCADE" | "TIME ATTACK" | "VS BATTLE" | "TEAM BATTLE" | "PRACTICE" | "TRAINING" | "SURVIVAL" | "TEKKEN FORCE") {
                        se.push(10);
                        *leave = Some(0);
                        // (0x1E1248: the pad that chose is the run's player, P2's on the right)
                        match ITEMS[*cursor].0 {
                            _ if !by_p2 => {}
                            "STORY BATTLE" | "ARCADE" | "TIME ATTACK" | "TEAM BATTLE" | "SURVIVAL" => self.side = 1,
                            "VS BATTLE" => {}
                            _ => self.second = true,
                        }
                    } else {
                        se.push(8);
                    }
                }
            }
            Screen::Select { mode, sides, stage, frame, exit } => {
                *frame += 1;
                // (the count of 30 at 0: a cell and a costume are taken for whoever has not, 0x1E3BC0)
                let out = *frame >= 36 + 1800 - 59;
                let stages = stages_open(self.progress.stages);
                if let Some(n) = exit {
                    *n += 1;
                    if *n >= 47 && mode.ladder() {
                        // (a continue keeps the ladder's place with the new pick)
                        let Some(pick) = sides[self.side].pick else { return };
                        let (mode, player) = (*mode, pick.roster);
                        let rival = sides[1 - self.side].pick.filter(|_| mode == Mode::Arcade);
                        match self.ladder.as_mut() {
                            Some(l) => (l.player, l.player_button) = (player, pick.button),
                            None if mode == Mode::Team => {
                                // (the run's player's team first, whichever side it is on)
                                let picks = [self.side, 1 - self.side].map(|k| self.team_pick[k].take().map(|t| t.picks));
                                let [members, rival] = picks.each_ref().map(|t| t.as_ref().map(|t| t.iter().map(|p| p.roster).collect()));
                                let two = rival.is_some();
                                let mut ladder = self.new_team(members.unwrap_or_else(|| vec![player]), rival);
                                if let Some(team) = &mut ladder.team {
                                    team.buttons = picks.map(|t| t.into_iter().flatten().map(|p| p.button).collect());
                                }
                                self.ladder = Some(ladder);
                                if !two {
                                    self.team_level();
                                }
                            }
                            None if mode == Mode::Story => {
                                let mut ladder = self.new_story(player);
                                ladder.player_button = pick.button;
                                self.ladder = Some(ladder);
                                return self.story_next();
                            }
                            None => {
                                let mut ladder = self.new_ladder(mode, player);
                                ladder.player_button = pick.button;
                                self.ladder = Some(ladder);
                                if mode == Mode::Survival {
                                    self.survival_level();
                                }
                            }
                        }
                        if let Some(l) = self.ladder.as_mut() {
                            l.rival = rival;
                        }
                        self.arcade_vs();
                        return;
                    }
                    if *n >= 47 {
                        let picks = sides.map(|s| s.pick.unwrap_or_else(|| LocalPick::new(roster_of(&self.fighters, self.open, s.cell, *frame), 1)));
                        let rosters = picks.map(|p| p.roster);
                        let st = STAGES[stage.map_or(0, |s| shown_stage(s.i, *frame, &stages))].0;
                        let buttons = picks.map(|p| p.button);
                        let extra = |r: usize| self.extras.get(r.checked_sub(EXTRA_ROSTER)?).map(|e| tekken::t4::TTT + e.record);
                        let fighters = rosters.map(|r| self.fighters.get(r).copied().flatten().or_else(|| extra(r)).unwrap_or(0));
                        self.picked = Some(Choice { mode: *mode, rosters, fighters, buttons, stage: 200 + st, area: stage.map(|s| s.area) });
                        // (TEKKEN FORCE: its run from the first stage)
                        if *mode == Mode::Force {
                            self.picked = Some(self.force_begin(fighters[0], buttons[0], 0));
                        }
                        // (the select's music on, faded out over its first 120 frames: 0x1E509C)
                        self.screen = Screen::Vs { rosters, frame: 0, leave: None };
                        se.extend([0xD4, 0xD5]);
                    }
                    return;
                }
                let on = choosing(*mode, self.seats, &self.team_pick);
                // (0x1E4984: the other side's START joins ARCADE's and TEAM BATTLE's select, choosing from the next frame)
                if let Some(k) = (0..2).find(|&k| matches!(mode, Mode::Arcade | Mode::Team) && !on[k] && starts[k] && *frame > 36) {
                    self.seats[k] = true;
                    if *mode == Mode::Team {
                        self.team_pick[k] = Some(TeamPick::new());
                    }
                    let cell = self.progress.cells.filter(|_| self.progress.options.cursor_hold).map(|c| c[k]).filter(|&c| c < 20).unwrap_or([9, 10][k]);
                    sides[k] = Side { cell, ..Side::default() };
                    se.extend([10, 8]);
                }
                // TEAM BATTLE (PCSX2 t4eng27; both sides after A NEW CHALLENGER!!, t4eng28 j2-j6): left / right the team's
                // size, a button sets it; then each member in turn, its slot lit, till the team is whole
                let two = on == [true; 2];
                let mut held = [false; 2];
                for k in (0..2).filter(|&k| on[k]) {
                    let Some(t) = self.team_pick[k].as_mut().filter(|_| *mode == Mode::Team) else { continue };
                    if !t.counted {
                        held[k] = true;
                        if (left[k] || right[k]) && *frame > 36 {
                            t.count = (t.count + if right[k] { 1 } else { 7 } - 1) % 8 + 1;
                            se.push(8);
                        } else if ok[k] && *frame > 36 {
                            t.counted = true;
                            sides[k].since = 0;
                            se.push(9);
                        } else if back[k] && !two {
                            se.push(9);
                            se.into_iter().for_each(|id| self.se(id));
                            self.mode_select();
                            // (back at once whole: its header and rows do not come in again, PCSX2 t4eng7)
                            if let Screen::Mode { open, frame, .. } = &mut self.screen {
                                (*open, *frame) = (0, 60);
                            }
                            return;
                        }
                        continue;
                    }
                    if back[k] && t.picks.pop().is_some() {
                        held[k] = true;
                        sides[k] = Side { cell: sides[k].cell, look: sides[k].look, ..Side::default() };
                        self.costume_notice = None;
                        se.push(9);
                    }
                }
                // (ARCADE and PRACTICE: no handicap, no session's wins)
                let after_pick = if *mode == Mode::Vs { 1 } else { 2 };
                // PRACTICE / TRAINING (one path at 0x1E44B8 for modes 7 / 8; PCSX2 t4eng28 shots t0 / t1): P1 picks the CPU's too, once its own is
                // set, the CPU's cursor starting on P1's pick
                let by_p1 = matches!(mode, Mode::Practice | Mode::Training);
                let extras = if extras_on(&self.progress, *mode) { self.extras.len() } else { 0 };
                let p1 = |a: [bool; 2]| if by_p1 { [a[0]; 2] } else { a };
                let (up, down, left, right, ok, alt, rk, back) = (p1(up), p1(down), p1(left), p1(right), p1(ok), p1(alt), p1(rk), p1(back));
                for k in (0..2).filter(|&k| on[k] && !held[k]) {
                    if k == 1 && by_p1 && (sides[0].phase < 2 || sides[0].since == 0) {
                        sides[1] = Side { cell: sides[0].cell, ..Side::default() };
                        continue;
                    }
                    let other = sides[1 - k].pick;
                    let s = &mut sides[k];
                    s.since += 1;
                    match s.phase {
                        0 if *frame > 36 => {
                            // (one step on the 4 x 5 grid, wrapping; a locked cell is passed over in the same direction; EXTRA
                            // FIGHTERS: left of the first column and right of the last the other page, cells 20 on)
                            let step = |cell: usize| {
                                let (page, c, r) = (cell / 20 * 20, cell % 4, cell % 20 / 4);
                                let other = if extras > 0 { 20 - page } else { page };
                                if up[k] {
                                    page + c + (r + 4) % 5 * 4
                                } else if down[k] {
                                    page + c + (r + 1) % 5 * 4
                                } else if left[k] {
                                    (if c == 0 { other } else { page }) + (c + 3) % 4 + r * 4
                                } else {
                                    (if c == 3 { other } else { page }) + (c + 1) % 4 + r * 4
                                }
                            };
                            let to = (up[k] || down[k] || left[k] || right[k]).then(|| {
                                let mut t = step(s.cell);
                                while (locked(self.open, t) || t >= 20 + extras) && t != s.cell {
                                    t = step(t);
                                }
                                t
                            });
                            if let Some(t) = to.filter(|&t| t != s.cell) {
                                s.cell = t;
                                se.push(8);
                            }
                            if out || to.is_none() && (ok[k] || alt[k] || rk[k]) {
                                // (RP / RK: a [`DRESSED`] roster on its cell)
                                let button = if alt[k] {
                                    2
                                } else if rk[k] {
                                    4
                                } else {
                                    1
                                };
                                let roster = roster_of(&self.fighters, self.open, s.cell, *frame);
                                let mut pick = if out { LocalPick::random(roster, self.open, self.seed.wrapping_add(k as u32 * 256)) } else { LocalPick::new(roster, button).within(self.open) };
                                // An unattended VS opponent needs a usable pick even if
                                // the two saved cursors open on the same fighter.
                                if cpu && *mode == Mode::Vs && k == 1 && other == Some(pick) {
                                    if roster >= EXTRA_ROSTER {
                                        s.cell = 10;
                                    }
                                    pick = LocalPick::new(roster_of(&self.fighters, self.open, s.cell, *frame), 4);
                                }
                                // (the costume already on the screen: the next one; an imported fighter has one only)
                                let others: Vec<LocalPick> = if *mode == Mode::Team { self.team_pick.iter().flatten().flat_map(|t| t.picks.clone()).collect() } else { other.into_iter().collect() };
                                for o in &others {
                                    if *o == pick {
                                        pick = pick.next(self.open);
                                    }
                                }
                                if others.contains(&pick) {
                                    self.costume_notice = Some((k, 90));
                                    continue;
                                }
                                if self.costume_notice.is_some_and(|(p, _)| p == k) {
                                    self.costume_notice = None;
                                }
                                if let Some(t) = self.team_pick[k].as_mut().filter(|_| *mode == Mode::Team) {
                                    t.picks.push(pick);
                                    if t.picks.len() < t.count {
                                        s.since = 0;
                                        se.push(9);
                                        continue;
                                    }
                                }
                                s.pick = Some(pick);
                                (s.phase, s.since) = (after_pick, 0);
                                self.progress.cells.get_or_insert([9, 10])[k] = s.cell;
                                se.push(9);
                            }
                        }
                        1 if ok[k] => {
                            (s.phase, s.since) = (2, 0);
                            se.push(9);
                        }
                        1 | 2 if back[k] && stage.is_none_or(|s| !s.set) => {
                            *stage = None;
                            (s.phase, s.since) = (s.phase - 1, 0);
                            if s.phase == 0 {
                                s.pick = None;
                                self.costume_notice = None;
                            }
                            se.push(9);
                        }
                        _ => {}
                    }
                }
                let looks = [on[0], on[1] && !(by_p1 && sides[0].phase < 2)];
                for (_, s) in sides.iter_mut().enumerate().filter(|(k, _)| looks[*k]) {
                    let roster = s.pick.map_or_else(|| roster_of(&self.fighters, self.open, s.cell, *frame), |p| p.roster);
                    s.look.step(*frame, roster, s.cell == RANDOM_CELL, s.pick.is_some());
                }
                // (the PS2 leaves once the fighters are read from the disc, 0x202E10: the 3D select's flash is over by then)
                let flash = if *mode == Mode::Team || self.progress.options.quick { 0 } else { 60 };
                if mode.solo() && sides.iter().zip(on).all(|(s, on)| !on || s.phase == 2 && s.since >= flash) && exit.is_none() {
                    *exit = Some(0);
                }
                // both done: the VS session's last loser (else P1; 0x197BF8) picks the stage (left / right) and its area (up
                // / down), then the screen fades out
                if !mode.solo() && sides.iter().all(|s| s.phase == 2) {
                    let p = picker(*mode, self.streak, cpu);
                    match stage {
                        None => *stage = Some(StagePick { i: RANDOM_STAGE, area: 0, set: false, wipe: None }),
                        Some(st) if !st.set => {
                            st.wipe = st.wipe.map(|(a, b, w, n)| (a, b, w, n + 1)).filter(|w| w.3 < 12);
                            let (was, area) = (st.i, st.area);
                            let areas = STAGES.get(was).map_or(1, |s| AREAS[s.0]);
                            let mut way = None;
                            if left[p] || right[p] {
                                let at = stages.iter().position(|&i| i == was).unwrap_or(stages.len());
                                let n = stages.len() + 1;
                                st.i = stages.get((at + if right[p] { 1 } else { n - 1 }) % n).copied().unwrap_or(RANDOM_STAGE);
                                st.area = 0;
                                way = Some(if right[p] { Way::Left } else { Way::Right });
                                se.push(8);
                            } else if (up[p] && area > 0) || (down[p] && area + 1 < areas) {
                                st.area = if up[p] { area - 1 } else { area + 1 };
                                way = Some(if up[p] { Way::Down } else { Way::Up });
                                se.push(8);
                            }
                            if let Some(w) = way {
                                st.wipe = (was != RANDOM_STAGE && st.i != RANDOM_STAGE).then_some((was, area, w, 0));
                            }
                            if out || way.is_none() && ok[p] {
                                // (RANDOM: the name it shows, an area of it at random)
                                if st.i == RANDOM_STAGE {
                                    st.i = shown_stage(st.i, *frame, &stages);
                                    st.area = (self.seed >> 8) as usize % AREAS[STAGES[st.i].0];
                                }
                                (st.set, st.wipe) = (true, None);
                                se.push(9);
                            }
                        }
                        Some(_) => {
                            if sides[0].since > 60 || exit.is_none() {
                                *exit = Some(0);
                            }
                        }
                    }
                }
            }
            Screen::Title { frame } => {
                *frame += 1;
                if ok[0] || start {
                    se.push(10);
                    self.mode_select();
                } else if *frame >= TITLE {
                    self.demo();
                }
            }
            // (handled above)
            Screen::Pages { .. } | Screen::StoryStep => {}
            Screen::Theater { .. } => {}
            Screen::Options { page, cursor, open, frame, ask } => {
                *frame += 1;
                *open = open.saturating_sub(1);
                let n = OPTION_ROWS[*page];
                // (EXTRA FIGHTERS: GAME OPTIONS' row after EXIT, the cursor's last)
                let rows = n + usize::from(*page == 1 && !self.extras.is_empty());
                if let Some(yes) = ask {
                    // (DEFAULT's question: left / right YES or NO, a button answers)
                    if left[0] || right[0] {
                        *yes = !*yes;
                        se.push(11);
                    } else if ok[0] || back[0] {
                        if *yes && ok[0] {
                            option_defaults(&mut self.progress, *page);
                        }
                        *ask = None;
                        se.push(8);
                    }
                } else if up[0] || down[0] {
                    *cursor = (*cursor + if up[0] { rows - 1 } else { 1 }) % rows;
                    se.push(11);
                } else if (left[0] || right[0]) && *page > 0 {
                    if option_change(&mut self.progress, *page, *cursor, if right[0] { 1 } else { -1 }) {
                        se.push(11);
                    }
                } else if back[0] || ok[0] && *cursor == n - 1 {
                    se.push(8);
                    if *page == 0 {
                        se.into_iter().for_each(|id| self.se(id));
                        return self.mode_select_at(8);
                    }
                    self.saved = Some(self.progress.clone());
                    *cursor = *page - 1;
                    (*page, *open, *frame) = (0, 6, 0);
                } else if ok[0] && *page == 0 && *cursor < 2 {
                    se.push(10);
                    *page = *cursor + 1;
                    (*cursor, *open, *frame) = (0, 6, 0);
                } else if ok[0] && *page > 0 && *cursor == n - 2 {
                    *ask = Some(false);
                    se.push(10);
                } else if ok[0] && *page == 0 {
                    se.push(10);
                    self.screen = match *cursor {
                        2 => Screen::Controller { setup: [(0, None); 2], frame: 0 },
                        3 => Screen::Rankings { heading: 0, cursor: 0, top: 0, by: None },
                        4 => Screen::Display { help: 49 },
                        _ => Screen::Card { cursor: 0, frame: 0, ask: None },
                    };
                }
            }
            Screen::Controller { setup, frame } => {
                *frame += 1;
                let (exit, sound) = setup_step(&mut self.controls, &self.held, setup, pads, prev);
                se.extend(sound);
                if exit {
                    self.screen = Screen::Options { page: 0, cursor: 2, open: 6, frame: 0, ask: None };
                }
            }
            // (left / right the heading, up / down the cursor's row, cross one character's records and back, triangle out)
            Screen::Rankings { heading, cursor, top, by } => {
                let n = ranking.len();
                if left[0] || right[0] {
                    *heading = (*heading + if right[0] { 1 } else { RANKINGS.len() - 1 }) % RANKINGS.len();
                    (*cursor, *top, *by) = (0, 0, None);
                    se.push(11);
                } else if (up[0] && *cursor > 0) || (down[0] && *cursor + 1 < n) {
                    *cursor = if up[0] { *cursor - 1 } else { *cursor + 1 };
                    *top = (*top).clamp((*cursor + 1).saturating_sub(RANKING_ROWS), *cursor);
                    se.push(11);
                } else if cross && RANKINGS[*heading].5.is_some() {
                    *by = match *by {
                        Some(_) => None,
                        None => ranking.get(*cursor).and_then(|r| r.0).and_then(|f| BLOCK_FACE.iter().position(|&x| x == f)).map(|b| b as u32),
                    };
                    (*cursor, *top) = (0, 0);
                    se.push(10);
                } else if triangle {
                    se.push(8);
                    self.screen = Screen::Options { page: 0, cursor: 3, open: 6, frame: 0, ask: None };
                }
            }
            // (arrows the screen's place, square SOFT / SHARP, triangle all back, circle sets and leaves)
            Screen::Display { help } => {
                let o = &mut self.progress.options;
                let d = [i32::from(right[0]) - i32::from(left[0]), i32::from(down[0]) - i32::from(up[0])];
                if d != [0, 0] {
                    for k in 0..2 {
                        o.display[k] = (o.display[k] + 2 * d[k]).clamp(-DISPLAY_REACH[k], DISPLAY_REACH[k]);
                    }
                    *help = 125;
                    se.push(11);
                } else if square {
                    o.soft = !o.soft;
                    *help = if o.soft { 51 } else { 50 };
                    se.push(11);
                } else if triangle {
                    (o.soft, o.display) = (true, [0, 0]);
                    *help = 124;
                    se.push(10);
                } else if circle || start {
                    se.push(8);
                    self.saved = Some(self.progress.clone());
                    self.screen = Screen::Options { page: 0, cursor: 4, open: 6, frame: 0, ask: None };
                }
            }
            Screen::Card { cursor, frame, ask } => {
                *frame += 1;
                if let Some(a) = ask {
                    let (over, act) = a.step(left[0], right[0], ok[0] || back[0], &mut se);
                    match act {
                        Some(CardMsg::Loaded) => self.progress = self.disk.clone(),
                        Some(CardMsg::Saved) => self.save_now = true,
                        _ => {}
                    }
                    if over {
                        *ask = None;
                    }
                } else if up[0] || down[0] {
                    *cursor = (*cursor + if up[0] { 3 } else { 1 }) % 4;
                    se.push(11);
                } else if (left[0] || right[0]) && *cursor == 2 {
                    self.progress.options.auto_save = !self.progress.options.auto_save;
                    se.push(11);
                } else if ok[0] && *cursor == 0 {
                    // LOAD DATA: the progress as last written
                    let msg = if self.on_disk { CardMsg::Load } else { CardMsg::NoData };
                    se.push(10);
                    if msg == CardMsg::NoData {
                        se.push(CARD_FAIL);
                    }
                    *ask = Some(CardAsk::new(msg));
                } else if ok[0] && *cursor == 1 {
                    se.push(10);
                    *ask = Some(CardAsk::new(if self.on_disk { CardMsg::Overwrite } else { CardMsg::SaveNew }));
                } else if back[0] || ok[0] && *cursor == 3 {
                    se.push(8);
                    self.saved = Some(self.progress.clone());
                    self.screen = Screen::Options { page: 0, cursor: 5, open: 6, frame: 0, ask: None };
                }
            }
            // (stepped by step_brawl)
            Screen::BrawlModes { .. } | Screen::Brawl(_) => {}
            Screen::TrainingResults { player, place, entry, frame, .. } => {
                *frame += 1;
                // (the name entry, once the page is in: left / right the letter, a button sets it, the third or the count's
                // end the name)
                let ready = *frame > RESULTS_IN;
                if let Some(e) = entry {
                    if ready && let Some(name) = e.step((left[0], right[0], ok[0] && !start), &mut se) {
                        let (r, p) = (*player, place.unwrap_or(0));
                        *entry = None;
                        self.progress.name_training(r, p, name);
                        self.saved = Some(self.progress.clone());
                    }
                } else if start && ready {
                    se.push(10);
                    self.mode_select();
                }
            }
            // (SURVIVAL's RESULTS: the records scene next, a placed run's from its GREATEST SURVIVORS: PCSX2 t4eng28 /
            // t4eng32)
            Screen::Results { player, place, .. } if start => {
                se.push(10);
                let entry = place.map(|_| Entry::new(RECORD_ENTRY_FRAMES));
                self.screen = Screen::Records { player: *player, place: *place, entry, page: usize::from(place.is_some()), t: 0, frame: 0 };
                (self.music, self.music_new) = (None, true);
            }
            // (0x1FCC70: a page waits for the scene's fade in, scrolls, holds and fades; a placed run's waits for its name
            // entry instead; START to MODE SELECT on SURVIVAL, PCSX2 t4eng32; the scene over, the attract demo)
            Screen::Records { player, place, entry, page, t, frame } => {
                *frame += 1;
                if let Some(e) = entry {
                    // (once the page is in, 0x1FE190's state 2)
                    if *frame > RECORDS_FADE
                        && let Some(name) = e.step((left[0], right[0], ok[0] && !start), &mut se)
                    {
                        let (r, p) = (*player, place.unwrap_or(0));
                        *entry = None;
                        match *page {
                            FORCE_PAGE => self.progress.name_force(r, name),
                            0 => self.progress.name_time(r, p, name),
                            _ => self.progress.name_survivor(r, p, name),
                        }
                        self.saved = Some(self.progress.clone());
                    }
                } else if start {
                    se.push(10);
                    self.mode_select_at(self.after_run.0);
                } else if *page >= RECORD_PAGES.len() {
                    *t += 1;
                    // (0x1FE2D4 takes turns: scene 5, the boot's namco and opening then the title (0x196F60(5)), or the
                    // demo (0x1DDB80); PCSX2 t4eng33)
                    if *t >= RECORDS_FADE {
                        self.attract_demo = !self.attract_demo;
                        if self.attract_demo {
                            self.boot = 0;
                            self.title();
                        } else {
                            self.demo();
                        }
                    }
                } else if *frame > RECORDS_FADE {
                    *t += 1;
                    if *t >= record_end(rows, place.is_some()) {
                        // (TEKKEN FORCE's page after its run alone)
                        let next = if *page + 1 == FORCE_PAGE { RECORD_PAGES.len() } else { *page + 1 };
                        (*page, *t, *place) = (next, 0, None);
                    }
                }
            }
            Screen::Results { frame, .. } => *frame += 1,
            Screen::TimeResults { player, rows, place, frame, leave, .. } => {
                *frame += 1;
                if let Some(n) = leave {
                    *n += 1;
                    if *n >= 30 {
                        let entry = place.map(|_| Entry::new(RECORD_ENTRY_FRAMES));
                        self.screen = Screen::Records { player: *player, place: *place, entry, page: 0, t: 0, frame: 0 };
                        (self.music, self.music_new) = (None, true);
                    }
                } else if start && time_total(*frame, rows.len() as u32) == Some(60) {
                    se.push(10);
                    *leave = Some(0);
                }
            }
            Screen::Champion { frame, .. } => {
                *frame += 1;
                if (start || ok[0]) && *frame < CHAMPION - CHAMPION_FADE {
                    *frame = CHAMPION - CHAMPION_FADE;
                }
                if *frame >= CHAMPION {
                    self.screen = Screen::Records { player: 0, place: None, entry: None, page: 0, t: 0, frame: 0 };
                }
            }
            Screen::TeamResults { battles, frame, scroll, leave, .. } => {
                if let Some(n) = leave {
                    *n += 1;
                    if *n >= 10 {
                        self.mode_select_at(3);
                    }
                } else {
                    let (n, was) = (battles.len(), team_entry(*frame, battles.len()).0);
                    *frame += 1;
                    let cur = team_entry(*frame, n).0;
                    if cur > was {
                        se.push(9);
                    }
                    if cur == n {
                        if up[0] && n as i32 + scroll.0 >= 4 {
                            *scroll = (scroll.0 - 1, scroll.1 + 72);
                            se.push(8);
                        }
                        if down[0] && scroll.0 < 0 {
                            *scroll = (scroll.0 + 1, scroll.1 - 72);
                            se.push(8);
                        }
                        scroll.1 -= scroll.1.signum() * ((scroll.1.abs() + 3) / 3).min(scroll.1.abs());
                        if start {
                            se.push(10);
                            *leave = Some(0);
                        }
                    }
                }
            }
            Screen::Challenger { frame } => {
                *frame += 1;
                if *frame >= 150 {
                    let (picks, seats, mut cells) = (std::mem::take(&mut self.team_pick), self.seats, self.first_cells());
                    let run = self.ladder.as_ref().map(|l| l.player);
                    // (0x1E52F8: the run's player's cursor on its fighter)
                    if let Some(c) = run.filter(|_| seats == [true; 2]).and_then(|r| CELL_ROSTER.iter().position(|&c| c == Some(r))) {
                        cells[self.side] = c;
                    }
                    self.select(if run.is_some() { Mode::Arcade } else { Mode::Team }, cells);
                    (self.team_pick, self.seats) = (picks, seats);
                }
            }
            // (0x2649E8's states: 1 / 2 the camera's 66 and 20 frames, 3 STAGE n CLEAR 32, 4.. 10 a count a frame of the
            // seconds left, the life percent and each item kind, 11 frames after each; 11 the TOTAL's 12; 12 ADVANCE TO
            // THE NEXT STAGE 302 or START; 13 the fade's 10; START from 3 to 11 counts all at once (14))
            Screen::ForceClear { stage, left, got, state, frame, .. } => {
                let mut next = false;
                let wait = |frame: &mut u32, n: u32| {
                    *frame += 1;
                    *frame > n + 1
                };
                if (3..=11).contains(state) && start {
                    for k in 0..7 {
                        got[k] += std::mem::take(&mut left[k]);
                    }
                    (*state, *frame) = (12, 0);
                } else {
                    match *state {
                        1 if wait(frame, 0x40) => (*state, *frame) = (2, 20),
                        2 => {
                            *frame = frame.saturating_sub(1);
                            if *frame == 0 {
                                *state = 3;
                            }
                        }
                        3 | 11 if wait(frame, if *state == 3 { 30 } else { 10 }) => (*state, *frame) = (*state + 1, 0),
                        4..=10 => {
                            let k = usize::from(*state - 4);
                            if left[k] > 0 {
                                if left[k] % 2 == 1 {
                                    se.push(0xB7);
                                }
                                left[k] -= 1;
                                got[k] += 1;
                            } else if wait(frame, 10) {
                                (*state, *frame) = (*state + 1, 0);
                            }
                        }
                        12 if *frame < 301 && !start => *frame += 1,
                        // (the last stage's: on to ALL STAGE CLEAR at once)
                        12 if *stage + 1 >= FORCE_STAGES.len() => (next, *state) = (true, 14),
                        12 => (*state, *frame) = (13, 10),
                        13 => {
                            *frame = frame.saturating_sub(1);
                            if *frame == 0 {
                                (next, *state) = (true, 14);
                            }
                        }
                        _ => {}
                    }
                }
                if next {
                    if let Some(r) = self.force.as_mut() {
                        r.stage += 1;
                    }
                    match self.force.as_ref() {
                        // (the next stage's card: the VS screen in mode 9, 0x1FA498)
                        Some(r) if r.stage < FORCE_STAGES.len() => {
                            let c = self.force_choice(r);
                            (self.music, self.music_new) = (None, true);
                            self.screen = Screen::Vs { rosters: c.rosters, frame: 0, leave: None };
                            self.picked = Some(c);
                            se.extend([0xD4, 0xD5]);
                        }
                        Some(r) => {
                            let (player, score) = (r.player, r.score);
                            let place = self.progress.force_record(player, score).then(|| self.force_place(player)).flatten();
                            self.progress.stages |= 1 << HON_MARU;
                            self.saved = Some(self.progress.clone());
                            self.screen = Screen::ForceAll { place, frame: 0, leave: None };
                        }
                        None => self.mode_select(),
                    }
                }
            }
            Screen::ForceAll { place, frame, leave } => {
                // (START: all the lines at once, then on)
                match leave {
                    Some(n) => *n += 1,
                    None if start && (31..FORCE_TOTAL).contains(frame) => *frame = FORCE_TOTAL,
                    None if start && *frame >= FORCE_TOTAL || *frame >= FORCE_ALL_FRAMES => *leave = Some(0),
                    None => {
                        *frame += 1;
                        if *frame <= FORCE_TOTAL && *frame % FORCE_LINE == 31 {
                            se.push(9);
                        }
                    }
                }
                if leave.is_some_and(|n| n >= FORCE_LEAVE) {
                    // (0x263E38: the ending, its song STAFF ROLL, 0x223838(0x12))
                    let place = *place;
                    // The US pack and older packs have no ending scene. Preserve the
                    // score and go straight to records instead of playing empty credits.
                    if self.a.ending.credits.is_empty() || self.a.ending.soldiers.len() != 6 || self.a.ending.speed <= 0.0 {
                        self.force_records(place);
                        return;
                    }
                    self.screen = Screen::ForceEnd { place, state: 1, count: 0, roll: self.force_roll(), next: 0, lines: vec![], gap: 0.0, dim: 0, black: (0, 0, false) };
                    self.music = self.a.music["staff_roll"]["file"].as_str().map(|f| Track::plain(&self.a.root.join(f), false));
                    self.music_new = true;
                }
            }
            // (0x263F90's states: 1 a frame, the black up over 61; 2 / 3 the dedication 61 and 181 frames, then black over
            // 62; 4 61 frames, 5 56; 6 the scene's black away over 900 frames, the roll's lines rising till the table's
            // end; 7 up to 7200 frames; START in 6 / 7 or 7200 frames: black over 63 and the music out, 8 60 frames)
            Screen::ForceEnd { place, state, count, roll, next, lines, gap, dim, black } => {
                // (0x2659C0: the lines up `speed` a frame, still once the table's done and its last gap run out; freed
                // past y -24)
                let speed = self.a.ending.speed;
                if *state >= 6 && !(*state >= 7 && *gap <= 0.0) {
                    lines.iter_mut().for_each(|l| l.1 -= speed);
                    *gap -= speed;
                }
                lines.retain(|l| l.1 >= -24.0);
                *dim += u32::from(*state >= 6);
                black.0 += 1;
                match *state {
                    1 => (*state, *count, *black) = (2, 60, (0, 61, false)),
                    2 if *count > 0 => *count -= 1,
                    2 => (*state, *count) = (3, 180),
                    3..=5 => {
                        *count -= 1;
                        if *count < 0 {
                            match *state {
                                3 => (*state, *count, *black) = (4, 60, (0, 62, true)),
                                4 => (*state, *count) = (5, 55),
                                _ => (*state, *count, *dim) = (6, 0, 0),
                            }
                        }
                    }
                    6 if *gap <= 0.0 => match roll.get(*next) {
                        Some((kind, text, g)) => {
                            // (0x263F08: x by kind)
                            let w = text_width(&self.a.font, text);
                            let x = match kind {
                                1 => 64.0,
                                2 => 304.0,
                                3 => 608.0 - w,
                                4 => ((640.0 - w) / 2.0).floor(),
                                _ => 48.0,
                            };
                            lines.push((x, 472.0, text.clone()));
                            (*next, *gap) = (*next + 1, f32::from(*g));
                        }
                        None => (*state, *count) = (7, 0),
                    },
                    7 => *count += 1,
                    8 if *count > 1 => *count -= 1,
                    8 => {
                        let place = *place;
                        self.force_records(place);
                        return;
                    }
                    _ => {}
                }
                if (6..=7).contains(state) && (start || *count > 7200) {
                    (*state, *count, *black) = (8, 60, (0, 63, true));
                }
            }
            Screen::Continue { count, over } => match over {
                Some(n) => {
                    *n += 1;
                    if *n > GAME_OVER {
                        self.game_over();
                    }
                }
                // (TEKKEN FORCE: the stage again from a score of 0, PCSX2 t4force1)
                None if start && self.force.is_some() => {
                    se.push(10);
                    if let Some(r) = self.force.as_mut() {
                        r.score = 0;
                    }
                    self.done = self.force.as_ref().map(|r| self.force_choice(r));
                }
                None if start => {
                    se.push(10);
                    let cell = |r: usize| CELL_ROSTER.iter().position(|&c| c == Some(r)).unwrap_or(9);
                    let (mode, player) = self.ladder.as_ref().map_or((Mode::Arcade, 0), |l| (l.mode, l.player));
                    let mut cells = [9, 10];
                    cells[self.side] = cell(player);
                    self.select(mode, cells);
                }
                // (0x1DE570: the other side's START during ARCADE's count: the ladder goes on as theirs, the loser out)
                None if starts[1] && self.ladder.as_ref().is_some_and(|l| l.mode == Mode::Arcade) => {
                    se.push(10);
                    self.side = 1 - self.side;
                    self.seats = [self.side == 0, self.side == 1];
                    self.screen = Screen::Challenger { frame: 0 };
                    self.play("challenger");
                }
                None => {
                    // (a face button skips a second once at or below 769)
                    if face && *count <= 769 {
                        *count = *count / 110 * 110;
                    }
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        *over = Some(0);
                        // (GAME OVER's song, 0x1E0460)
                        (self.music, self.music_new) = (self.song("game_over"), true);
                    }
                }
            },
            Screen::Vs { frame, leave, .. } => {
                // (scene 4: the animation's 106 frames, at least 180 (START after the animation), black over 16 and 15)
                *frame += 1;
                if leave.is_none() && *frame >= 106 && (*frame >= 180 || ok[0]) {
                    *leave = Some(0);
                }
                if let Some(n) = leave {
                    *n += 1;
                    if *n > VS_LEAVE {
                        self.done = self.picked.take();
                    }
                }
            }
        }
        se.into_iter().for_each(|id| self.se(id));
    }

    /// The frames the music fades out over, while it does (0x2238C8): the select's over its VS screen (0x1E509C, 120);
    /// TEKKEN FORCE's stage song at STAGE n CLEAR's fade (0x2649E8's state 13, 10), ALL STAGE CLEAR's last 30 frames
    /// (state 0x16) and the ending's from its state 8 (60); RESULTS' as they are left (0x266758, 0x267AAC).
    pub fn music_out(&self) -> Option<u32> {
        match self.screen {
            // (over once the fight is on: its arena's song is not the select's)
            Screen::Vs { leave, .. } if self.music.is_some() && leave.is_none_or(|n| n <= VS_LEAVE) => Some(120),
            Screen::ForceClear { state: 13, .. } => Some(10),
            Screen::TeamResults { leave: Some(_), .. } => Some(10),
            Screen::TimeResults { leave: Some(_), .. } => Some(30),
            Screen::ForceAll { leave: Some(_), .. } => Some(30),
            Screen::ForceEnd { state: 8, .. } => Some(60),
            _ => None,
        }
    }

    /// Is a fight wanted (the VS screen's end)?
    pub fn take(&mut self) -> Option<Choice> {
        self.done.take()
    }

    /// This frame's picture.
    pub fn draw(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        // (the PS2's 4:3 screen: what lies past it, the 3D select's turned portraits, is not shown; SCREEN WIDE: the window)
        let screen = egui::Rect::from_min_max(at(v, 0.0, 0.0), at(v, 640.0, 448.0));
        let painter = &painter.with_clip_rect(if self.wide { painter.ctx().content_rect() } else { screen });
        // (CONTINUE? and GAME OVER over the lost match's scene, the records over their fly-through)
        if !self.over_fight() && self.flyby().is_none() {
            fill(painter, v, [0, 0, 0], 1.0);
        }
        // (the boot's namco in red at its own size where PCSX2 shows it, fading in and out over 20 frames)
        if self.boot < BOOT {
            let k = (self.boot.min(BOOT - self.boot) as f32 / 20.0).min(1.0);
            if let Some((tex, _)) = self.a.title.get(1).and_then(|f| art.pic_linear(&self.a.root.join(f).to_string_lossy())) {
                let r = egui::Rect::from_min_max(at(v, 232.0, 210.0), at(v, 448.0, 239.0));
                let c = |x: f32| (x * k) as u8;
                painter.image(tex.id(), r, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_rgba_unmultiplied(c(181.0), c(34.0), c(37.0), c(255.0)));
            }
            return;
        }
        match &self.screen {
            Screen::Mode { .. } => self.draw_mode(painter, v, art),
            Screen::Select { .. } => self.draw_select(painter, v, art),
            Screen::Vs { .. } => self.draw_vs(painter, v, art),
            Screen::Continue { .. } | Screen::StoryStep | Screen::Challenger { .. } => {}
            Screen::ForceClear { stage, left, got, state, frame, .. } => self.draw_force_clear(painter, v, art, *stage, (*left, *got), (*state, *frame)),
            Screen::ForceAll { place, frame, leave } => self.draw_force_all(painter, v, art, *place, *frame, *leave),
            Screen::ForceEnd { state, lines, dim, black, .. } => self.draw_force_end(painter, v, art, *state, lines, *dim, *black),
            Screen::Results { player, wins, time, place, frame } => self.draw_results(painter, v, art, *player, (*wins, *time), *place, *frame),
            Screen::TeamResults { teams, battles, frame, scroll, leave } => self.draw_team_results(painter, v, art, teams, battles, (*frame, *scroll, *leave)),
            Screen::TimeResults { rows, total, frame, leave, .. } => self.draw_time_results(painter, v, art, rows, *total, *frame, *leave),
            Screen::Champion { time, frame } => self.draw_champion(painter, v, art, *time, *frame),
            Screen::TrainingResults { player, time, place, entry, frame } => self.draw_training_results(painter, v, art, (*player, *time), *place, entry.as_ref(), *frame),
            Screen::Records { player, place, entry, page, t, frame } => self.draw_records(painter, v, art, (*player, *place, entry.as_ref()), *page, *t, *frame),
            Screen::Title { .. } => self.draw_title(painter, v, art),
            Screen::Pages { .. } => self.draw_pages(painter, v, art),
            Screen::Theater { row, cell, open, frame } => self.draw_theater(painter, v, art, *row, *cell, *open, *frame),
            Screen::Options { page, cursor, open, frame, ask } => self.draw_options(painter, v, art, *page, *cursor, (*open, *frame), *ask),
            Screen::Controller { setup, frame } => {
                self.draw_menu_frame(painter, v, art, &self.a.options[3], 0, [OPTIONS_SMOKE, OPTIONS_BAR]);
                self.draw_setup(painter, v, art, setup, *frame, None);
            }
            Screen::Rankings { heading, cursor, top, by } => self.draw_rankings(painter, v, art, *heading, (*cursor, *top), *by),
            Screen::Display { help } => self.draw_display(painter, v, art, *help),
            Screen::Card { cursor, frame, ask } => self.draw_card(painter, v, art, *cursor, *frame, ask.as_ref()),
            Screen::BrawlModes { cursor, .. } => self.draw_brawl_modes(painter, v, art, *cursor),
            Screen::Brawl(t) => self.draw_brawl(painter, v, art, t),
        }
        if let (Some((p, _)), Screen::Select { mode, stage: None, exit: None, .. }) = (self.costume_notice, &self.screen) {
            let seat = if p == 1 && matches!(mode, Mode::Practice | Mode::Training) {
                "CPU"
            } else if p == 0 {
                "1P"
            } else {
                "2P"
            };
            let msg = format!("{seat}   COSTUME TAKEN   CHOOSE ANOTHER");
            let w = self.text_width(&msg) / 2.0;
            painter.rect_filled(egui::Rect::from_min_max(at(v, 310.0 - w, 416.0), at(v, 330.0 + w, 446.0)), 2.0, Color32::from_black_alpha(235));
            self.text(painter, v, art, &msg, 320.0 - w, 419.0);
        }
        // (MODE SELECT left alone fades out to the title)
        if let Screen::Mode { idle, diff: None, leave: None, .. } = &self.screen {
            fill(painter, v, [0, 0, 0], idle.saturating_sub(IDLE) as f32 / IDLE_FADE as f32);
        }
    }

    /// THEATER (theater.js's 0x213930, grid module 0x27F9A8): the frame (smoke, bars, logo, the title sliding in), the left
    /// menu (separators, labels, the cursor's bar pulsing pi / 40 a frame and its arrow), the grid's 20 cells (dim while the
    /// menu has the cursor), the cursor's ring (80 x 80, additive, turning pi / 32 and breathing 4 px), and the right
    /// panel: the cell's picture and its rows' labels.
    #[allow(clippy::too_many_arguments)]
    fn draw_theater(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, row: usize, cell: Option<usize>, open: u32, frame: u32) {
        const SEL_DIM: [f32; 4] = [0.39, 0.1875, 0.0, 0.5];
        const DIM: [f32; 4] = [0.25, 0.25, 0.25, 0.5];
        const ROW_Y: [f32; 4] = [96.0, 120.0, 144.0, 168.0];
        let a = &self.a;
        let s = |l: &Layout, id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        let t = |id: i32, look: Look| s(&a.theater, id, look);
        let k = 1.0 - open as f32 / 6.0;
        s(&a.frame, 0, Look { color: Some(SMOKE), wide: self.wide, ..Look::default() });
        s(&a.frame, 1, Look { color: Some(SMOKE), wide: self.wide, ..Look::default() });
        for id in [2, 3, 4] {
            s(&a.frame, id, Look { sy: Some(k), color: (id == 3).then_some(BAR), wide: self.wide, ..Look::default() });
        }
        if open == 0 {
            s(&a.frame, 6, Look::default());
        }
        let title_x = a.theater.nodes.get(&5).map_or(0.0, |n| n.m[3][0]);
        t(5, Look { dx: title_x * k - 204.0 * (1.0 - k) - title_x, ..Look::default() });
        // the left menu
        let menu = cell.is_none() && !self.jukebox.open;
        let pulse = ((frame as f32 * std::f32::consts::PI / 40.0).cos() + 1.0) / 2.0;
        for r in 0..4 {
            t(1010 + r as i32, Look::default());
            let c = match (r == row, menu) {
                (true, true) => SEL,
                (true, false) => SEL_DIM,
                (false, true) => NORM,
                (false, false) => DIM,
            };
            t(1020 + r as i32, Look { color: Some(c), ..Look::default() });
        }
        if let (true, Some(sep)) = (menu, a.theater.nodes.get(&(1010 + row as i32))) {
            let y = sep.m[3][1];
            if let Some(hl) = a.theater.nodes.get(&1000) {
                t(1000, Look { dy: hl.m[3][1] - (y + 5.0), alpha: Some(0.3 + 0.7 * pulse), ..Look::default() });
            }
            if let (Some(ar), true) = (a.theater.nodes.get(&1001), row != 3) {
                t(1001, Look { dy: ar.m[3][1] - (y + 10.0), ..Look::default() });
            }
        }
        t(2051, Look { alpha: Some(if row == 3 { 2.0 } else { 1.0 }), ..Look::default() });
        if row == 1 {
            self.draw_jukebox(painter, v, art, pulse);
        }
        if row != 0 {
            return;
        }
        // the grid
        let dim = if menu { 0.5 } else { 1.0 };
        for c in 0..20 {
            t(100 + c, Look { alpha: Some(dim), ..Look::default() });
            let col = if menu {
                DIM
            } else if Some(c as usize) == cell && c as usize != RANDOM_CELL {
                [0.656, 0.656, 0.656, 0.5]
            } else {
                NORM
            };
            t(120 + c, Look { color: Some(col), ..Look::default() });
        }
        t(1060, Look::default());
        t(1061, Look { color: Some(NORM), ..Look::default() });
        let Some(c) = cell else { return };
        if let Some(ring) = a.theater.nodes.get(&160).and_then(|n| usize::try_from(n.image).ok()).and_then(|i| a.theater.pictures.get(i)) {
            let f = frame as f32;
            let (cx, cy, r) = (236.0 + 56.0 * (c % 4) as f32, 118.0 + 57.0 * (c / 4) as f32, 40.0 + 4.0 * (f * std::f32::consts::PI / 24.0).sin());
            let (sn, cs) = (f * std::f32::consts::PI / 32.0).sin_cos();
            let pt = |x: f32, y: f32| [cx + x * cs - y * sn, cy + x * sn + y * cs];
            quad(painter, v, art, &a.root, Some((&ring.file, ring.size)), [pt(-r, -r), pt(r, -r), pt(-r, r), pt(r, r)], [0.0, 0.0, 80.0, 80.0], [128.0, 64.0, 64.0], 1.0, "additive");
        }
        // the right panel: the cell's picture on node 203, then its rows
        t(202, Look { alpha: Some(dim), ..Look::default() });
        if let (Some(pic), Some(panel)) = (a.theater.nodes.get(&(120 + c as i32)), a.theater.nodes.get(&203)) {
            let mut n = panel.clone();
            n.image = pic.image;
            for (q, p) in n.verts.iter_mut().zip(pic.verts) {
                (q.u, q.v) = (p.u, p.v);
            }
            let l = Layout { nodes: std::iter::once((n.id, n)).collect(), pictures: a.theater.pictures.clone() };
            sprite(painter, v, art, &a.root, &l, 203, Look { alpha: Some(dim), ..Look::default() });
        }
        let top = |id: i32| a.theater.nodes.get(&id).map_or(0.0, |n| n.verts.iter().map(|c| 224.0 - (c.x * n.m[0][1] + c.y * n.m[1][1] + n.m[3][1])).fold(f32::MAX, f32::min));
        let (mut pro, mut epi) = (0, 0);
        for (r, (kind, open, _)) in self.theater_rows(c).iter().enumerate() {
            let lit = if *open { dim } else { dim / 2.0 };
            let at = |id: i32| t(id, Look { dy: ROW_Y[r] - top(id), alpha: Some(lit), ..Look::default() });
            at(1030 + r as i32);
            if c == RANDOM_CELL {
                at(1040 + r as i32);
                continue;
            }
            match kind {
                0 => {
                    at(if pro > 0 { 2034 } else { 2030 });
                    at(1054 + pro);
                    pro += 1;
                }
                1 => {
                    at(if epi > 0 { 2035 } else { 2031 });
                    at(1056 + epi);
                    epi += 1;
                }
                _ => {}
            }
        }
    }

    /// THEATER's MUSIC page (0x211110; its nodes set 448 lines up at the set-up, 0x212ED0), dim while the menu has the
    /// cursor: the list, the cursor's bar pulsing as `pulse`, EXIT, the buttons' PLAY and STOP, the player's lamps and
    /// disc, and the song playing coming in from the right.
    fn draw_jukebox(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, pulse: f32) {
        const SEL_DIM: [f32; 4] = [0.392, 0.188, 0.0, 0.5];
        const DIM: [f32; 4] = [0.25, 0.25, 0.25, 0.5];
        const UP: f32 = -448.0;
        let (a, j) = (&self.a, self.jukebox);
        if a.songs.is_empty() {
            return;
        }
        let lit = if j.open { 1.0 } else { 0.5 };
        let (norm, sel) = if j.open { (NORM, SEL) } else { (DIM, SEL_DIM) };
        let t = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.theater, id, Look { dy: look.dy + UP, ..look });
        let on_exit = j.cursor >= a.songs.len();
        for r in 0..SONG_ROWS {
            t(1080 + r as i32, Look::default());
            t(2040 + r as i32, Look { alpha: Some(if j.top + r == j.cursor { 2.0 * lit } else { lit }), ..Look::default() });
        }
        t(1062, Look::default());
        t(1063, Look { color: Some(if on_exit { sel } else { norm }), ..Look::default() });
        let line = if on_exit { 1062 } else { 1080 + (j.cursor - j.top) as i32 };
        if let (true, Some(l), Some(bar)) = (j.open, a.theater.nodes.get(&line), a.theater.nodes.get(&1070)) {
            t(1070, Look { dy: bar.m[3][1] - (l.m[3][1] + 5.0), alpha: Some(0.3 + 0.7 * pulse), ..Look::default() });
        }
        for id in [1038, 1039, 2032, 2033] {
            t(id, Look { color: Some(norm), ..Look::default() });
        }
        // the lamps: PLAY's triangle and STOP's square, unlit under the lit one
        let at = |id: i32| a.theater.nodes.get(&id).map(|n| ([320.0 + n.m[3][0], 224.0 - (n.m[3][1] - UP)], n.verts[0].rgba));
        if let Some(([x, y], c)) = at(2002) {
            let tri = [[x - 9.0, y + 12.0], [x - 9.0, y - 12.0], [x + 11.0, y], [x + 11.0, y]];
            quad(painter, v, art, &a.root, None, tri, [0.0; 4], [c[0], c[1], c[2]].map(|k| k * 256.0), c[3] * 2.0, "additive");
        }
        t(2004, Look::default());
        t(if j.playing.is_some() { 2003 } else { 2005 }, Look::default());
        // the disc (file 1402's node 2000, a square of four corners), 12 degrees a frame, and its blue quarter's 48
        let turn = if j.playing.is_some() { j.age as f32 } else { 0.0 };
        if let (Some(([x, y], _)), Some(disc)) = (at(2000), a.theater.pictures.get(2)) {
            let spun = |corners: [[f32; 2]; 4], step: f32| {
                let (sn, cs) = (turn * step).to_radians().sin_cos();
                corners.map(|[cx, cy]| [x + cx * cs - cy * sn, y + cx * sn + cy * cs])
            };
            let whole = spun([[-12.0, -12.0], [12.0, -12.0], [-12.0, 12.0], [12.0, 12.0]], 12.0);
            quad(painter, v, art, &a.root, Some((&disc.file, disc.size)), whole, [0.0, 0.0, 24.0, 24.0], [norm[0] * 256.0; 3], 1.0, "additive");
            if let (true, Some((_, c))) = (j.playing.is_some(), at(2001)) {
                let quarter = spun([[0.0, -12.0], [12.0, -12.0], [0.0, 0.0], [12.0, 0.0]], 48.0);
                quad(painter, v, art, &a.root, Some((&disc.file, disc.size)), quarter, [12.0, 0.0, 24.0, 12.0], [c[0], c[1], c[2]].map(|k| k * 256.0), 1.0, "additive");
            }
        }
        // the names in font 8, colour 7, the cursor's 16, and the song playing in 2, a space (8 pixels) nearer a frame
        let mut screen = painter.clone();
        screen.set_clip_rect(egui::Rect::from_min_max(self::at(v, 0.0, 0.0), self::at(v, 640.0, 448.0)));
        let text = |msg: &str, x: f32, y: f32, colour: usize| font_text(&screen, v, art, &a.root, &a.font8, msg, (x, y), lit, colour, |_, _, _| 0.0);
        for (r, (k, (name, _))) in a.songs.iter().enumerate().skip(j.top).take(SONG_ROWS).enumerate() {
            text(name, 226.0, 97.0 + 24.0 * r as f32, if k == j.cursor { 16 } else { 7 });
        }
        if let (Some((name, _)), true) = (j.playing.and_then(|k| a.songs.get(k)), j.age > 0) {
            text(&format!("Play -- {name} --"), 206.0 + 8.0 * 56u32.saturating_sub(j.age) as f32, 97.0 + 24.0 * SONG_ROWS as f32, 2);
        }
    }

    /// STORY BATTLE's page (0x249B50..): its picture over the whole screen fading in and out over 90 frames, its lines
    /// centred on x 320 from y 32, 30 apart, each fading in over 50 frames of its slot.
    fn draw_pages(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        let Screen::Pages { set, sub, frame, .. } = self.screen else { return };
        let t = &self.a.story["timing"];
        let n = |k: &str, d: u64| t[k].as_u64().unwrap_or(d) as f32;
        let (fade, line_fade) = (n("fade", 90), n("line_fade", 50));
        let (starts, end) = self.page_frames(set, sub);
        let f = frame as f32;
        let shown = (f / fade).min(1.0).min(1.0 - (f - end as f32) / fade).clamp(0.0, 1.0);
        let page = &self.a.story["pages"][set];
        // (a wide window: the picture across it, its top and bottom cut, the bar to its sides)
        let k = if self.wide { stretch(painter, v) } else { 1.0 };
        let (x0, x1, y0, y1) = (320.0 - 320.0 * k, 320.0 + 320.0 * k, 224.0 - 224.0 * k, 224.0 + 224.0 * k);
        if let Some(file) = page["pictures"][sub].as_str() {
            quad(painter, v, art, &self.a.root, Some((file, [640.0, 448.0])), [[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [0.0, 0.0, 640.0, 448.0], [128.0; 3], shown, "alpha");
        }
        // the bar (its pictures after the sub-pages'): circle NEXT, brighter over 20 frames once the page's lines are in,
        // START SKIP (PCSX2 t4eng11, by eye: a dark band over the bottom)
        let pic = |k: usize, x: f32, w: f32, a: f32| {
            let f = format!("t4/story/bar_{k:02}.png");
            quad(painter, v, art, &self.a.root, Some((&f, [w, 24.0])), [[x, 401.0], [x + w, 401.0], [x, 425.0], [x + w, 425.0]], [0.0, 0.0, w, 24.0], [128.0; 3], a * shown, "alpha");
        };
        painter.rect_filled(egui::Rect::from_min_max(at(v, x0, 400.0), at(v, x1, 426.0)), 0.0, Color32::from_black_alpha((110.0 * shown) as u8));
        let last = starts.last().copied().unwrap_or(0) as f32 + n("line", 150);
        let next = 0.45 + 0.55 * ((f - last) / n("next", 20)).clamp(0.0, 1.0);
        pic(0, 400.0, 24.0, next);
        pic(1, 426.0, 64.0, next);
        self.text_at(painter, v, art, "START", 559.0 - self.text_width("START") - 4.0, 405.0, shown);
        pic(3, 559.0, 64.0, 1.0);
        let text = page["text"][sub].as_str().unwrap_or("");
        for (i, (l, &at)) in text.split('\n').zip(&starts).enumerate() {
            let a = ((f - at as f32) / line_fade).clamp(0.0, 1.0) * shown;
            if a <= 0.0 || l.trim().is_empty() {
                continue;
            }
            // (its font 7; the help font in a pack from before it had that)
            let font = if self.a.font7.is_null() { &self.a.font } else { &self.a.font7 };
            let x = 320.0 - text_width(font, l) / 2.0;
            font_text(painter, v, art, &self.a.root, font, l, (x, n("y", 32) + n("pitch", 30) * i as f32), a, 7, |_, _, _| 0.0);
        }
    }

    /// The title (PCSX2): the IPU movie over the whole screen, PRESS P1 START BUTTON (the glyph font at about half its type
    /// 2, its grey tinted yellow), namco in red and the copyright in white (file 1388's 4-bit pictures as masks, their colours by eye), all
    /// fading in and out.
    fn draw_title(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        let Screen::Title { frame } = self.screen else { return };
        if let Some(m) = &self.bg {
            m.draw(painter.ctx(), painter, v.rect);
        }
        // (48 frames of 64, PCSX2 t4eng7)
        if frame & 0x30 != 0 {
            glyphs(painter, v, art, &self.a.root, &self.hud, "PRESS P1 START BUTTON", 23, (None, 327.0), 14.0 / 27.0, art::additive(text_colour(6)));
        }
        // (namco's 216 x 29 and the copyright's 544 x 13 where PCSX2 shows their letters)
        for (k, rgb, q) in [(1, [182, 11, 14], [240.0, 355.6, 416.7, 375.9]), (4, [255, 255, 255], [48.0, 400.0, 592.0, 413.0])] {
            let Some((tex, _)) = self.a.title.get(k).and_then(|f| art.pic_linear(&self.a.root.join(f).to_string_lossy())) else { continue };
            let r = egui::Rect::from_min_max(at(v, q[0], q[1]), at(v, q[2], q[3]));
            painter.image(tex.id(), r, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        }
        let shade = if frame < TITLE_IN { 1.0 - frame as f32 / TITLE_IN as f32 } else { (frame + TITLE_OUT).saturating_sub(TITLE) as f32 / TITLE_OUT as f32 };
        fill(painter, v, [0, 0, 0], shade);
    }

    /// The attract demo's lines, `frame` frames in: the sides' prompts (0x1E3470), GAME OVER and the page over it.
    pub fn draw_demo(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, frame: u32, fought: u32) {
        for (k, x) in JOIN_X.into_iter().enumerate() {
            if let Some(text) = join_prompt(frame, k == 0 || self.p2_pad, k) {
                label_mid(painter, v, art, &self.a.root, &self.hud, text, x);
            }
        }
        let (over, page) = demo_page(fought);
        big_text(painter, v, art, &self.a.root, &self.hud, "GAME OVER", 2, (198.0, 209.0), 16, over / 2.0);
        for (k, (([x, y], _, rgb), a)) in DEMO_PAGE.into_iter().zip(page).enumerate().filter(|p| p.1 .1 > 0.0) {
            let own = self.a.demo.get(k);
            let rgb = if own.is_some() { [255; 3] } else { rgb };
            let Some((tex, [w, h])) = own.or(self.a.title.get(k)).and_then(|f| art.pic_linear(&self.a.root.join(f).to_string_lossy())) else { continue };
            let (w, h) = (w as f32 / 2.0, h as f32 / 2.0);
            let [r, g, b] = rgb.map(|c| (f32::from(c) * a) as u8);
            let place = egui::Rect::from_min_max(at(v, x - w, y - h), at(v, x + w, y + h));
            painter.image(tex.id(), place, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), art::additive(Color32::from_rgb(r, g, b)));
        }
    }

    /// The replay notice (message 16 on a navy box from (32, 100) to (608, 420), lines 23 apart from (71, 116), the ones
    /// marked 0x03 centred; PCSX2 t4eng34 e2, by eye).
    fn draw_notice(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        painter.rect_filled(egui::Rect::from_min_max(at(v, 32.0, 100.0), at(v, 608.0, 420.0)), 0.0, Color32::from_rgb(14, 14, 100));
        let msg = self.a.messages.get(16).map_or("", String::as_str);
        for (k, line) in msg.split('\n').enumerate() {
            let x = if line.contains('\u{3}') { 320.0 - self.text_width(line.trim()) / 2.0 } else { 71.0 };
            self.text(painter, v, art, line, x, 116.0 + 23.0 * k as f32);
        }
    }

    fn draw_mode(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        let Screen::Mode { cursor, frame, open, phase, leave, pics, diff, .. } = &self.screen else { return };
        let a = &self.a;
        let s = |l: &Layout, id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        self.draw_menu_frame(painter, v, art, &a.mode, *open, [SMOKE, BAR]);
        let pulse = (phase.cos() + 1.0) / 2.0;
        if let Some(d) = diff {
            self.draw_difficulty(painter, v, art, *d, *frame, pulse);
            return;
        }
        if self.progress.notice {
            return self.draw_notice(painter, v, art);
        }
        // 0x27D310 the list: each row after its delay (2 i frames), the cursor's bar pulsing
        let row = mode_row(*cursor);
        let cnt = |i: isize| 2 * i as i32 - *frame as i32;
        let n = self.mode_rows() as isize + 1;
        if let Some(hl) = a.mode.nodes.get(&110) {
            s(&a.mode, 110, Look { dy: -(124.0 - 24.0 * row as f32) + hl.m[3][1], alpha: Some(pulse), ..Look::default() });
        }
        for (i, it) in ITEMS.iter().enumerate().filter(|(i, _)| *i != THEATER_ITEM || n > 10) {
            let [sep, label, bullet, _] = it.3;
            if sep >= 0 && cnt(n - (i as isize + 2)) <= 0 {
                s(&a.mode, sep, Look::default());
            }
            if bullet >= 0 && cnt(n - 2) <= 0 {
                s(&a.mode, bullet, Look { alpha: Some(if i == row { 1.0 } else { 0.6 }), ..Look::default() });
            }
            if label >= 0 && cnt(if label == 211 { 1 } else { 0 }) <= 0 {
                s(&a.mode, label, Look { color: Some(if i == *cursor { SEL } else { NORM }), ..Look::default() });
            }
            if label == 201 && cnt(1) <= 0 {
                s(&a.mode, 210, Look::default());
                s(&a.mode, 410, Look { color: Some(if i == row { SEL } else { NORM }), ..Look::default() });
                // (OpenKumite's TAG BRAWL beside VS BATTLE as TIME ATTACK beside ARCADE: its slash a row down, its name
                // in the banners' font)
                for item in [BRAWL_ITEM, ONLINE_ITEM, REPLAYS_ITEM] {
                    let dy = (item - BRAWL_ITEM) as f32 * BRAWL_DY;
                    let dx = if item == ONLINE_ITEM {
                        39.0
                    } else if item == BRAWL_ITEM {
                        7.0
                    } else {
                        0.0
                    };
                    s(&a.mode, 210, Look { dx, dy: BRAWL_DY + dy, ..Look::default() });
                    let tint = if *cursor == item { SEL } else { NORM }.map(|c| (c * 2.0 * 255.0).min(255.0) as u8);
                    glyphs(
                        painter,
                        v,
                        art,
                        &a.root,
                        &self.hud,
                        ITEMS[item].0,
                        23,
                        (Some(BRAWL_X + if item == ONLINE_ITEM { 30.0 } else { 0.0 }), BRAWL_Y + dy),
                        0.52,
                        Color32::from_rgb(tint[0], tint[1], tint[2]),
                    );
                }
            }
        }
        // 0x27C550 the pictures: the old one dims out, the new one slides in (its edges and texels together)
        s(&a.mode, 512, Look::default());
        for &(i, st, k) in pics.iter().filter(|p| p.1 == 0).chain(pics.iter().filter(|p| p.1 != 0)) {
            let Some(node) = a.mode.nodes.get(&ITEMS[i].3[3]) else { continue };
            let alpha = if st == 0 {
                if k <= 1 {
                    1.0
                } else {
                    1.0 - (k - 1) as f32 / 16.0
                }
            } else {
                1.0
            };
            if st == 1 && k == 0 {
                continue;
            }
            let ease = |k: f32| (1.0 - (std::f32::consts::PI * k / 8.0).cos()) / 2.0;
            let off = if st == 1 && k > 2 {
                142.0 * (1.0 - ease((k - 2).min(8) as f32))
            } else if st == 1 {
                142.0
            } else {
                0.0
            };
            let mut n2 = node.clone();
            // (down: the picture comes up from below)
            n2.verts[1].y -= off;
            n2.verts[0].v -= off;
            let l = Layout { nodes: std::iter::once((n2.id, n2)).collect(), pictures: a.mode.pictures.clone() };
            sprite(painter, v, art, &a.root, &l, node.id, Look { alpha: Some(alpha), ..Look::default() });
        }
        s(&a.mode, 510, Look::default());
        if (0..11).all(|i| cnt(i) <= 0) {
            self.text(
                painter,
                v,
                art,
                match *cursor {
                    ONLINE_ITEM => "Play VS, Team Battle or Tekken Force online.",
                    REPLAYS_ITEM => "Watch saved matches.",
                    _ => a.messages.get(ITEMS[*cursor].2).map_or("", String::as_str),
                },
                36.0,
                338.0,
            );
        }
        if leave.is_some_and(|n| n >= 30 - PAGE_BLACK) {
            fill(painter, v, [0, 0, 0], 1.0);
        }
    }

    /// TAG BRAWL's modes (OpenKumite's own): MODE SELECT's frame, the rows in the banners' font, the cursor's orange.
    fn draw_brawl_modes(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, cursor: usize) {
        self.draw_menu_frame(painter, v, art, &Layout::default(), 0, [SMOKE, BAR]);
        glyphs(painter, v, art, &self.a.root, &self.hud, "TAG BRAWL", 23, (None, 120.0), 0.9, Color32::WHITE);
        for (i, name) in ["TWO ON TWO", "FREE FOR ALL"].into_iter().enumerate() {
            let c = if i == cursor { Color32::from_rgb(255, 192, 0) } else { Color32::from_gray(200) };
            glyphs(painter, v, art, &self.a.root, &self.hud, name, 23, (None, 200.0 + 50.0 * i as f32), 0.7, c);
        }
    }

    /// TAG BRAWL's setup in Tekken 4's look (Tekken 3's layout, [`crate::tagrun::TagSelect`]): the select's smoke and
    /// bars, each slot's portrait framed in its team's colour (the select's red and blue), name plate, costume and who
    /// plays it; the grid's tiles below, the players' cursors in their colours.
    fn draw_brawl(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, t: &crate::tagrun::TagSelect) {
        use crate::tagrun::{Cursor, TagMode, PLAYER_COLOURS};
        let root = &self.a.root;
        self.draw_menu_frame(painter, v, art, &Layout::default(), 0, [Mode::Vs.scheme()[0], Mode::Vs.scheme()[1]]);
        let roster = self.brawl_roster();
        let img = |c: usize| roster.characters.get(c).and_then(|ch| ROSTER_IMG.get(ch.id)).copied().unwrap_or(24);
        // (EXTRA FIGHTERS: their own pictures, the name in the glyph font)
        let extra = |c: usize| self.extras.get(roster.characters.get(c)?.id.checked_sub(EXTRA_ROSTER)?);
        let rect = |x: f32, y: f32, w: f32, h: f32| egui::Rect::from_min_max(at(v, x, y), at(v, x + w, y + h));
        let full = egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let pic = |file: String, r: egui::Rect, c: Color32| {
            if let Some((tex, _)) = art.pic_linear(&root.join(file).to_string_lossy()) {
                painter.image(tex.id(), r, full, c);
            }
        };
        let frame = |r: egui::Rect, c: Color32| painter.rect_stroke(r, 0.0, egui::Stroke::new(2.0, c), egui::StrokeKind::Outside);
        let blink = t.frame & 0x10 != 0;
        let title = format!("TAG BRAWL  {}", if t.mode == TagMode::Free { "FREE FOR ALL" } else { "TWO ON TWO" });
        glyphs(painter, v, art, root, &self.hud, &title, 23, (Some(200.0), 52.0), 0.55, Color32::WHITE);
        let teams = t.mode.teams();
        let team_col = |k: usize| match (t.mode, teams[k]) {
            (TagMode::Free, n) => [Color32::from_rgb(200, 50, 50), Color32::from_rgb(50, 70, 200), Color32::from_rgb(40, 170, 70), Color32::from_rgb(200, 170, 40)][n.min(3)],
            (_, 0) => Color32::from_rgb(200, 50, 50),
            _ => Color32::from_rgb(50, 70, 200),
        };
        // the slots: portrait (the select's 244 x 306 at 0.42), name plate, costume, player
        for (k, slot) in t.slots.iter().enumerate() {
            let x = 22.0 + 156.0 * k as f32;
            let r = rect(x, SLOT_Y, 102.0, 128.0);
            painter.rect_filled(r, 0.0, team_col(k).gamma_multiply(0.35));
            let guest = extra(slot.character);
            pic(guest.map_or_else(|| format!("t4/front/portraits_{:02}.png", img(slot.character)), |e| e.portrait.clone()), r, Color32::WHITE);
            frame(r, team_col(k));
            if k == t.current {
                frame(rect(x - 4.0, SLOT_Y - 4.0, 110.0, 136.0), Color32::from_rgb(0xF0, 0xC0, 0x20));
            }
            if t.cursor == Cursor::Slot(k) && blink {
                frame(rect(x - 7.0, SLOT_Y - 7.0, 116.0, 142.0), Color32::WHITE);
            }
            match guest {
                Some(e) => glyphs(painter, v, art, root, &self.hud, &e.name, 23, (Some(x + 51.0), SLOT_Y + 141.0), 0.4, Color32::WHITE),
                None => pic(format!("t4/front/f240_{:02}.png", img(slot.character)), rect(x - 10.0, SLOT_Y + 134.0, 122.0, 15.0), Color32::WHITE),
            }
            self.text(painter, v, art, &format!("COSTUME {}", slot.costume + 1), x + 51.0 - self.text_width(&format!("COSTUME {}", slot.costume + 1)) / 2.0, SLOT_Y + 154.0);
            let who = slot.player.map_or("CPU".to_string(), |p| format!("{}P", p + 1));
            let c = slot.player.map_or(Color32::from_gray(170), |p| PLAYER_COLOURS[p.min(3)]);
            glyphs(painter, v, art, root, &self.hud, &who, 23, (Some(x + 51.0), SLOT_Y + 186.0), 0.55, c);
        }
        if t.mode != TagMode::Free {
            glyphs(painter, v, art, root, &self.hud, "VS", 23, (None, SLOT_Y + 64.0), 0.7, Color32::from_rgb(255, 192, 0));
        }
        // the grid: the select's tiles (48 x 50 in the frame 54 x 56, additive), its columns as the cursor moves
        // (smaller once its rows pass the hint's line: the whole roster's three)
        let cols = t.cols().max(1);
        let k = (140.0 / (t.faces.len().div_ceil(cols) as f32 * 60.0)).min(1.0);
        let (cw, ch) = (58.0 * k, 60.0 * k);
        let x0 = 320.0 - cw * cols.min(t.faces.len()) as f32 / 2.0;
        let place = |f: usize| (x0 + cw * (f % cols) as f32, SLOT_Y + 212.0 + ch * (f / cols) as f32);
        for (f, &c) in t.faces.iter().enumerate() {
            let (x, y) = place(f);
            pic("t4/front/f241_26.png".into(), rect(x, y, 54.0 * k, 56.0 * k), crate::art::additive(Color32::from_gray(160)));
            pic(extra(c).map_or_else(|| format!("t4/front/f241_{:02}.png", img(c)), |e| e.face.clone()), rect(x + 3.0 * k, y + 3.0 * k, 48.0 * k, 50.0 * k), Color32::WHITE);
        }
        let mut cursors: Vec<(usize, Cursor)> = vec![(0, t.cursor)];
        cursors.extend((1..4).filter_map(|p| Some((p, t.guests[p]?))).filter(|&(p, _)| t.seat_of(p).is_some()));
        for (p, c) in cursors {
            let col = if blink || p > 0 { PLAYER_COLOURS[p] } else { PLAYER_COLOURS[p].gamma_multiply(0.6) };
            if let Cursor::Face(f) = c {
                let (x, y) = place(f);
                let d = p as f32 * 2.0;
                frame(rect(x + d, y + d, 54.0 * k - 2.0 * d, 56.0 * k - 2.0 * d), col);
                self.text(painter, v, art, &format!("{}P", p + 1), x + 4.0, y + 2.0 + 12.0 * p as f32);
            }
        }
        let hint = match (self.costume_notice, t.cursor) {
            (Some((player, _)), _) => format!("{}P   COSTUME TAKEN   CHOOSE ANOTHER", player + 1),
            (None, Cursor::Face(_)) => format!("PICK FOR SLOT {}   START: FIGHT   2P-4P: START TO JOIN", t.current + 1),
            (None, Cursor::Slot(_)) => "BUTTON: CPU / 1P / 2P / 3P / 4P   START: FIGHT".to_string(),
        };
        self.text(painter, v, art, &hint, 320.0 - self.text_width(&hint) / 2.0, 428.0);
    }

    /// A menu's frame (MODE SELECT's, OPTIONS', the flat selects'): 0x24CC60 the smoke, 0x24CDE8 the bars and the logo; the open counter
    /// scales the bars and the layout's help box (node 7) and slides its title (node 5) in.
    fn draw_menu_frame(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, l: &Layout, open: u32, [smoke, bar]: [[f32; 4]; 2]) {
        let a = &self.a;
        let s = |l: &Layout, id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        let f22 = open as f32 / 6.0;
        let f21 = 1.0 - f22;
        s(&a.frame, 0, Look { color: Some(smoke), wide: self.wide, ..Look::default() });
        s(&a.frame, 1, Look { color: Some(smoke), wide: self.wide, ..Look::default() });
        for id in [2, 3, 4] {
            s(&a.frame, id, Look { sy: Some(f21), color: (id == 3).then_some(bar), wide: self.wide, ..Look::default() });
        }
        if open == 0 {
            s(&a.frame, 6, Look::default());
        }
        let title_x = l.nodes.get(&5).map_or(0.0, |n| n.m[3][0]);
        // (OPTIONS and its pages: the title ends 4 right of their layout's place, the help box is 64 high at y -168 on all,
        // 0x279E04-0x279E64: MEMORY CARD's layout has it higher)
        let own = a.options.iter().any(|o| std::ptr::eq(o, l));
        let (dy, high) = l.nodes.get(&7).filter(|_| own).map_or((0.0, 1.0), |n| (n.m[3][1] + 168.0, 8.0 / n.m[1][1]));
        s(l, 7, Look { dy, sy: Some(f21 * high), ..Look::default() });
        let end = if own { -68.0 } else { title_x };
        // (TIME ATTACK's select: its picture is node 9's, a node the code places, at ARCADE's)
        let image = matches!(self.screen, Screen::Select { mode: Mode::TimeAttack, .. }).then(|| l.nodes.get(&9).map(|n| n.image)).flatten();
        s(l, 5, Look { image, dx: end * f21 - 204.0 * f22 - title_x, ..Look::default() });
    }

    /// OPTIONS (file 1403: its rows, bullets and help lines 0..6) and GAME OPTIONS / SOUND OPTIONS (1404 / 1405: the
    /// cursor's arrow, each row's value in green, changed ones in gold, the help line of the value): the cursor's
    /// label orange, its bar pulsing (pi / 40 a frame, as MODE SELECT's).
    #[allow(clippy::too_many_arguments)]
    fn draw_options(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, page: usize, cursor: usize, (open, frame): (u32, u32), ask: Option<bool>) {
        let a = &self.a;
        let Some(l) = a.options.get(page) else { return };
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        self.draw_menu_frame(painter, v, art, l, open, [OPTIONS_SMOKE, OPTIONS_BAR]);
        let pulse = ((frame as f32 * std::f32::consts::PI / 40.0).cos() + 1.0) / 2.0;
        s(110, Look { dy: 24.0 * cursor as f32, alpha: Some(pulse), ..Look::default() });
        let n = OPTION_ROWS[page] as i32;
        for i in 0..n {
            s(100 + i, Look::default());
            let label = l.nodes.get(&(200 + i)).map(|x| x.verts[0].rgba);
            s(200 + i, Look { color: if i as usize == cursor { Some(SEL) } else { label }, ..Look::default() });
            if page == 0 {
                s(400 + i, Look::default());
            }
        }
        if page > 0 {
            s(300, Look { dy: 24.0 * cursor as f32, ..Look::default() });
            s(400, Look::default());
        }
        let (p, d) = (&self.progress, Options::default());
        let o = &p.options;
        let value = |id: i32, image: i32, changed: bool| s(id, Look { image: Some(image), color: changed.then_some(CHANGED), ..Look::default() });
        let digit = |k: u32| GAME_DIGIT_PICS.get(k as usize).copied().unwrap_or(14);
        // (SOUND OPTIONS' digits: pictures 17 and 18 the 0 and 1, 9.. the 2..9)
        let sound_digit = |k: u32| if k < 2 { 17 + k as i32 } else { 7 + k as i32 };
        let help = match page {
            1 => {
                value(500, GAME_DIFFICULTY_PICS.get(p.difficulty).copied().unwrap_or(12), p.difficulty != DIFFICULTY_DEFAULT);
                value(510, digit(o.rounds), o.rounds != d.rounds);
                // shortcut: the infinity's pictures (1404's 33 and 34, an O each) by eye; upgrade from 0x27F0E0's table
                let (tens, units) = match ROUND_TIMES.get(o.time) {
                    Some(&t) if t < 100 => (digit(t / 10), digit(t % 10)),
                    _ => (33, 34),
                };
                value(521, tens, o.time != d.time);
                value(520, units, o.time != d.time);
                value(530, if o.guard_damage { 24 } else { 16 }, o.guard_damage != d.guard_damage);
                value(540, if o.cursor_hold { 25 } else { 17 }, o.cursor_hold != d.cursor_hold);
                value(550, if o.quick { 24 } else { 16 }, o.quick != d.quick);
                [7 + p.difficulty.min(4), 11 + o.rounds.clamp(1, 5) as usize, 17 + o.time.min(5), 23 + usize::from(o.guard_damage), 25 + usize::from(o.cursor_hold), 27 + usize::from(o.quick), 29, 30]
                    .get(cursor)
                    .copied()
            }
            2 => {
                value(700, if o.mono { 20 } else { 19 }, o.mono != d.mono);
                for (id, vol, def) in [(610, o.bgm, d.bgm), (620, o.se, d.se)] {
                    if vol >= 10 {
                        value(id + 1, sound_digit(vol / 10), vol != def);
                    }
                    value(id, sound_digit(vol % 10), vol != def);
                }
                let volume = |vol: u32, ten: usize, first: usize| if vol >= 10 { ten } else { first + 9 - vol.min(9) as usize };
                [31 + usize::from(o.mono), volume(o.bgm, 33, 59), volume(o.se, 34, 69), 35, 36].get(cursor).copied()
            }
            _ => Some(cursor),
        };
        // EXTRA FIGHTERS (OpenKumite's own): a row under EXIT, its line and label as the rows' ([`label_text`]), its value
        // GUARD DAMAGE's OFF / ON pictures at QUICK SELECT's place three rows down
        let own = page == 1 && !self.extras.is_empty();
        if own && open == 0 {
            let row = 24.0 * (EXTRA_ROW - 7) as f32;
            s(107, Look { dy: row, ..Look::default() });
            let [x, y, _, _] = corners(l, 207);
            let label = l.nodes.get(&207).map_or(NORM, |x| x.verts[0].rgba);
            label_text(painter, v, art, &a.root, &a.records.pictures, "EXTRA FIGHTERS", (x, y + row), if cursor == EXTRA_ROW { SEL } else { label });
            s(
                550,
                Look { dy: 24.0 * (EXTRA_ROW - 5) as f32, image: Some(if o.extra_fighters { 24 } else { 16 }), color: (o.extra_fighters != d.extra_fighters).then_some(CHANGED), ..Look::default() },
            );
        }
        let help = if own && cursor == EXTRA_ROW && ask.is_none() { None } else { help };
        let help = match ask {
            Some(yes) => {
                let [y, no] = if page == 1 { [560, 561] } else { [710, 711] };
                s(y, Look { color: Some(if yes { SEL } else { NORM }), ..Look::default() });
                s(no, Look { color: Some(if yes { NORM } else { SEL }), ..Look::default() });
                Some(if page == 1 { 57 } else { 79 } + usize::from(yes))
            }
            None => help,
        };
        if open == 0 && own && cursor == EXTRA_ROW && ask.is_none() {
            self.text(painter, v, art, "Tekken Tag Tournament's fighters on a second page.", 36.0, 361.0);
        } else if open == 0 {
            self.text(painter, v, art, help.and_then(|k| a.options_messages.get(k)).map_or("", String::as_str), 36.0, 361.0);
        }
    }

    /// The first boot's SET GAME DIFFICULTY (0x27D8B0, menu.js): the layout's rows 0x32D910 (separator, 3 pips, label)
    /// drawn 448 lower in the view, the cursor's bar pulsing, each part after its delay, then the row's help text.
    fn draw_difficulty(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, d: usize, frame: u32, pulse: f32) {
        const ROWS: [[i32; 5]; 5] = [[1010, 1020, 1021, 1022, 1001], [1011, 1023, 1024, 1025, 1002], [1012, 1026, 1027, 1028, 1003], [1013, 1029, 1030, 1031, 1004], [1014, 1032, 1033, 1034, 1005]];
        let a = &self.a;
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.mode, id, Look { dy: look.dy - 448.0, ..look });
        let cnt = |i: i32| 2 * i - frame as i32;
        if let Some(hl) = a.mode.nodes.get(&1015) {
            s(1015, Look { dy: hl.m[3][1] + 396.0 + 24.0 * d as f32, alpha: Some(pulse), ..Look::default() });
        }
        s(1000, Look::default());
        for (i, r) in ROWS.iter().enumerate() {
            if cnt(4 - i as i32) <= 0 {
                s(r[0], Look::default());
            }
            if cnt(4) <= 0 {
                for &pip in &r[1..4] {
                    s(pip, Look { alpha: Some(if i == d { 1.0 } else { 0.6 }), ..Look::default() });
                }
            }
            if cnt(i as i32) <= 0 {
                s(r[4], Look { color: Some(if i == d { SEL } else { NORM }), ..Look::default() });
            }
        }
        if (0..11).all(|i| cnt(i) <= 0) {
            self.text(painter, v, art, a.messages.get(11 + d).map_or("", String::as_str), 36.0, 338.0);
        }
    }

    /// Help text `msg` in font 6 (0x234CA8 / 0x2350E0's pen: colour 7, 20-pixel lines, icons 0xF0 xx from file 7).
    fn text(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, msg: &str, x0: f32, y0: f32) {
        self.text_at(painter, v, art, msg, x0, y0, 1.0);
    }

    /// `side`'s move names (0x1AAD98): its rows' names in the help font from x 50, P2's up to x 590, y 328 - (120 - frames
    /// left) / 2, alpha (frames left - 1) x 254 / 120 within 127 of 128.
    pub fn draw_said<'a>(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, side: usize, said: impl Iterator<Item = (u32, &'a str)>) {
        for (n, name) in said {
            let y = (328 - (120 - n as i32) / 2) as f32;
            let alpha = ((n as i32 - 1) * 254 / 120).min(127) as f32 / 128.0;
            let x = if side == 0 { 50.0 } else { 590.0 - self.text_width(name) };
            self.text_at(painter, v, art, name, x, y, alpha);
        }
    }

    /// The width of a line of the help font's text (its glyphs' advances, a space 8).
    pub(crate) fn text_width(&self, line: &str) -> f32 {
        text_width(&self.a.font, line)
    }

    /// [`Self::text`] at `alpha`.
    #[allow(clippy::too_many_arguments)]
    fn text_at(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, msg: &str, x0: f32, y0: f32, alpha: f32) {
        font_text(painter, v, art, &self.a.root, &self.a.font, msg, (x0, y0), alpha, 7, |code, x, y| self.icon(painter, v, art, code, x, y, 1));
    }

    /// Icon `code` (0xF0 xx: a pad's buttons and directions, 0x1DC7E8) at the pen (x, y) from file 7's pictures by the
    /// size tables 0x30DE30 (advance, height, u / v size, u / v offset in 1/16) in [`ICON_LIGHT`]'s `style`; its advance.
    #[allow(clippy::too_many_arguments)]
    fn icon(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, code: u32, x: f32, y: f32, style: usize) -> f32 {
        let f = &self.a.font;
        let Some(t) = icon_kind(code) else { return 0.0 };
        let sz: Vec<f32> = (0..6).map(|k| f["icon_sizes"][t][k].as_f64().unwrap_or(0.0) as f32).collect();
        let [adv, h, uw, vh, uo, vo] = [sz[0], sz[1], sz[2], sz[3], sz[4], sz[5]];
        let cut = |pic: usize, sub: u32| (pic, if uo != 0.0 { uo / 16.0 } else { (sub & 3) as f32 * uw }, if vo != 0.0 { vo / 16.0 } else { (sub >> 2) as f32 * vh });
        let layers = match code {
            0x40..=0x4F => vec![cut(0, code - 0x40)],
            0x54 => vec![cut(1, 0)],
            0x55..=0x63 => vec![cut(1, 0), cut(2, code - 0x55)],
            0x64..=0x67 => vec![cut(3, code - 0x64)],
            _ => vec![cut(4, code.saturating_sub(0x74))],
        };
        let (dx, dy) = (1.0 - ((uw - adv) as i32 >> 1) as f32, -2.0 + ((vh - h) as i32 >> 1) as f32);
        for (pic, u, w) in layers {
            let p = &f["icons"][pic];
            let (Some(file), Some(pw), Some(ph)) = (p["file"].as_str(), p["size"][0].as_f64(), p["size"][1].as_f64()) else { continue };
            let (x0, y0) = (x + dx, y + dy);
            quad(
                painter,
                v,
                art,
                &self.a.root,
                Some((file, [pw as f32, ph as f32])),
                [[x0, y0], [x0 + uw, y0], [x0, y0 + vh], [x0 + uw, y0 + vh]],
                [u, w, u + uw, w + vh],
                [ICON_LIGHT[style][t]; 3],
                1.0,
                "alpha",
            );
        }
        adv
    }

    /// SURVIVAL's RESULTS (0x26CD40, mode 6; file 1395's page 448 below its select): the frame, RESULTS, the panels, the
    /// character's picture, n WINS, a placed run's rank (0x26D710: 1ST .. 20TH; NEW RECORD and YOU ARE THE GREATEST
    /// SURVIVOR at 1ST, YOU ARE THE nTH GREATEST SURVIVOR below) or YOU NEED MORE PRACTICE, TOTAL and START EXIT.
    /// shortcut: n WINS's and START EXIT's places and START EXIT's blink are PCSX2's picture's (t4eng25's end/), not 0x249438's
    #[allow(clippy::too_many_arguments)]
    fn draw_results(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, player: usize, (wins, time): (usize, u32), place: Option<usize>, frame: u32) {
        let a = &self.a;
        let l = &a.survival;
        let fr = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.frame, id, look);
        fr(0, Look { color: Some(Mode::Survival.scheme()[0]), wide: self.wide, ..Look::default() });
        fr(1, Look { color: Some(Mode::Survival.scheme()[0]), wide: self.wide, ..Look::default() });
        for id in [2, 3, 4] {
            fr(id, Look { color: (id == 3).then_some(Mode::Survival.scheme()[1]), wide: self.wide, ..Look::default() });
        }
        fr(6, Look::default());
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, Look { dy: look.dy - 448.0, ..look });
        // (a node's picture: the one of the node standing for it, as 0x2371C8 copies)
        let pic = |id: i32| l.nodes.get(&id).map(|n| n.image);
        let at = |id: i32, x: f32, image: Option<i32>| s(id, Look { dx: x - l.nodes.get(&id).map_or(x, |n| n.m[3][0]), image, ..Look::default() });
        for id in [3005, 3007, 3010, 3020, 4030, 4031, 4032] {
            s(id, Look::default());
        }
        // (EXTRA FIGHTERS: its own face)
        match player.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i)) {
            Some(e) => picture(painter, v, art, &a.root, &e.face, shifted(l, 3201, [0.0, -448.0]), 128.0),
            None => {
                let cell = CELL_ROSTER.iter().position(|&c| c == Some(player)).unwrap_or(9);
                s(3201, Look { image: Some(3 + cell as i32), ..Look::default() });
            }
        }
        // TOTAL: hours, minutes, seconds (units first; PCSX2 t4eng27: 00:00:29 after 30 s of fights), each a digit
        // node's picture (0x3114D0: 0 is 4040's)
        let digit = |d: u32| pic([4040, 1071, 1072, 1073, 1074, 1075, 1076, 1077, 1078, 1079][d as usize % 10]);
        let t = [time / 60 % 60, time / 3600 % 60, (time / 216_000).min(99)];
        for (k, id) in (4040..4046).enumerate() {
            let n = t[k / 2];
            s(id, Look { image: digit(if k % 2 == 0 { n % 10 } else { n / 10 }), ..Look::default() });
        }
        // n WINS (the small letters W I N S, the digits' units at the panel's right; its nodes' places 69 right, WIN
        // in the last three: PCSX2 t4eng25 end/, t4eng28 y0)
        let small = |d: usize| pic([2045, 2500, 2501, 2502, 2503, 2504, 2505, 2506, 2507, 2508][d % 10]);
        let mut n = wins;
        for k in 0..3 {
            if k == 0 || n != 0 {
                s(2045, Look { dx: 142.0 - 252.0 - 22.0 * k as f32, image: small(n), ..Look::default() });
            }
            n /= 10;
        }
        let letters = if wins == 1 { &[2040, 2041, 2042][..] } else { &[2040, 2041, 2042, 2043][..] };
        for (k, &id) in letters.iter().enumerate() {
            let x = [184.0, 201.0, 217.0, 238.0][k + 4 - letters.len()];
            s(id, Look { dx: x - l.nodes.get(&id).map_or(0.0, |n| n.m[3][0]), ..Look::default() });
        }
        // a placed run's rank at the panel's left (nodes 2010-2013: PCSX2 t4eng27's "1 ST"), its suffix's letters the
        // alphabet's (2600 A .. 2625 Z)
        let rank = place.map(|p| {
            let r = p + 1;
            let suffix = match r {
                1 => [2618, 2619],
                2 => [2613, 2603],
                3 => [2617, 2603],
                _ => [2619, 2607],
            };
            if r >= 10 {
                s(2010, Look { image: digit(r as u32 / 10), ..Look::default() });
            }
            s(2011, Look { image: digit(r as u32 % 10), ..Look::default() });
            s(2012, Look { image: pic(suffix[0]), ..Look::default() });
            s(2013, Look { image: pic(suffix[1]), ..Look::default() });
            (r / 10, r % 10, suffix)
        });
        match (place, rank) {
            // (0x26DC10: 1ST: no rank in the line, its halves at -156 and 100, NEW RECORD)
            (Some(0), _) => {
                s(2030, Look::default());
                at(4010, -156.0, None);
                at(4011, 100.0, None);
            }
            (Some(_), Some((tens, units, suffix))) => {
                let xs = if tens == 0 { [-94.0, -71.0, -45.0, -23.0] } else { [-86.0, -63.0, -37.0, -15.0] };
                if tens != 0 {
                    at(4020, xs[0], digit(tens as u32));
                }
                at(4021, xs[1], digit(units as u32));
                at(4023, xs[2], pic(suffix[0]));
                at(4024, xs[3], pic(suffix[1]));
                at(4010, -204.0, None);
                at(4011, 148.0, None);
            }
            _ => s(4012, Look::default()),
        }
        if frame % 80 < 60 {
            self.text(painter, v, art, "\u{f0}v EXIT", 134.0, 391.0);
        }
    }

    /// TEAM BATTLE's select (file 1394, PCSX2 t4eng27): the team's slots on the left (a slot a member, the one to pick
    /// lit, a picked one its portrait); while its size is set, the row 1-8 (the size in orange) and "n PLAYERS ON TEAM"
    /// in blue.
    /// A side's team (`k`: P2's nodes 10 or 20 on, its lines 432 right).
    #[allow(clippy::too_many_arguments)]
    fn draw_team_pick(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, t: &TeamPick, side: Side, k: usize, frame: u32) {
        let l = &self.a.team;
        let (o, ox) = (20 * k as i32, 432.0 * k as f32);
        let s = |id: i32, look: Look| sprite(painter, v, art, &self.a.root, l, id, look);
        // (the cells' pictures 4 + cell here, one past VS BATTLE's)
        for n in 0..t.count {
            let lit = t.counted && n == t.picks.len() && side.phase == 0;
            let c = if lit { 0.9 } else { 0.5 };
            s(211 + o / 2 + n as i32, Look { color: Some([c, c, c, 0.5]), ..Look::default() });
            if let Some(cell) = t.picks.get(n).and_then(|p| CELL_ROSTER.iter().position(|&c| c == Some(p.roster))) {
                s(231 + o / 2 + n as i32, Look { image: Some(4 + cell as i32), ..Look::default() });
            }
        }
        if t.counted {
            return;
        }
        // (the digits' pictures: 1-7 are 104-110, 8 is 100)
        let digit = |n: usize| if n == 8 { 100 } else { 103 + n as i32 };
        (1260..1263).for_each(|id| s(id + o, Look::default()));
        for n in 1..=8 {
            let color = (n == t.count).then_some([0.78, 0.38, 0.0, 0.5]);
            s(1270 + o + n as i32, Look { color, ..Look::default() });
        }
        let blink = if frame % 64 < 48 { 1.0 } else { 0.5 };
        let blue = Look { color: Some(TEAM_BLUE), alpha: Some(blink), ..Look::default() };
        let x = |id: i32| l.nodes.get(&id).map_or(0.0, |n| n.m[3][0]);
        let y = |id: i32| l.nodes.get(&id).map_or(0.0, |n| n.m[3][1]);
        s(1200 + o / 2, Look { image: Some(digit(t.count)), ..blue });
        s(1201, Look { dx: ox - 216.0 - x(1201), dy: y(1201) + 137.0, ..blue });
        if t.count > 1 {
            s(1202 + o / 2, blue);
        }
        s(1203, Look { dx: ox - 216.0 - x(1203), dy: y(1203) + 155.0, ..blue });
    }

    /// A records page's rows (0x1FDA68): portrait, value, name. TIME ATTACK's and GREATEST SURVIVORS' each open
    /// character's best (the blocks 0x1E3168 lets, in block order, sorted by 0x22BF50 keeping ties' order), CHARACTER
    /// USAGE's each used or open character's share (0x1EBB80: per mille of all, 0x1EAD60), TRAINING's (3, OPTIONS >
    /// RECORDS) each open character's fastest drill; a placed run's its character's 20 SURVIVAL records.
    fn record_rows(&self, page: usize, player: usize, place: Option<usize>) -> Vec<(Option<usize>, String, String)> {
        let p = &self.progress;
        let initials = |b: u32| INITIALS.get(b as usize).copied().unwrap_or("AAA").to_string();
        if place.is_some() && page <= 1 {
            let face = ROSTER.get(player).and_then(|n| RECORD_FACES.iter().position(|f| n.split(' ').any(|w| w.eq_ignore_ascii_case(f))));
            let b = BLOCK.get(player).copied().unwrap_or(0);
            if page == 0 {
                return p.times_of(b).into_iter().enumerate().map(|(r, t)| (face, clock_text(t), name_of(&p.time_names, b, r))).collect();
            }
            let records = p.survival_of(b);
            return records.iter().enumerate().map(|(r, w)| (face, format!("{w:>3}WIN"), p.survivor(player, r))).collect();
        }
        let open = |b: u32| BLOCK.iter().enumerate().any(|(r, &rb)| rb == b && self.open & 1 << r != 0 && self.fighters.get(r).copied().flatten().is_some());
        let used = |b: u32| p.usage.get(b as usize).copied().unwrap_or(0);
        let total: u32 = p.usage.iter().take(INITIALS.len()).sum();
        let mut rows: Vec<(i64, u32, String, String)> = (0..INITIALS.len() as u32)
            .filter(|&b| open(b) || page == 2 && used(b) > 0)
            .map(|b| match page {
                0 => {
                    let t = p.times_of(b).first().copied().unwrap_or(TIME_FRESH);
                    (i64::from(t), b, clock_text(t), name_of(&p.time_names, b, 0))
                }
                1 => {
                    let w = p.survival_of(b).first().copied().unwrap_or(0);
                    (-i64::from(w), b, format!("{w:>3}WINS"), name_of(&p.survival_names, b, 0))
                }
                3 => {
                    let r = BLOCK.iter().position(|&x| x == b).unwrap_or(0);
                    let (f, name) = p.training_of(r).into_iter().next().unwrap_or_default();
                    (i64::from(f), b, frames_clock(f), name)
                }
                FORCE_ROWS => {
                    let (score, name) = p.force.iter().find(|r| r.0 == b).map_or((FORCE_FRESH, initials(b)), |r| (r.1, r.2.clone()));
                    (-i64::from(score), b, score.to_string(), name)
                }
                _ => {
                    let share = if total == 0 { 0 } else { u64::from(used(b)) * 1000 / u64::from(total) };
                    (-i64::from(used(b)), b, format!("{}.{}%", share / 10, share % 10), String::new())
                }
            })
            .collect();
        rows.sort_by_key(|r| r.0);
        rows.into_iter().map(|(_, b, value, name)| (BLOCK_FACE.get(b as usize).copied(), value, name)).collect()
    }

    /// OPTIONS > RECORDS' rows under `heading` ([`RANKINGS`]): all characters' bests, or block `by`'s own records.
    fn ranking_rows(&self, heading: usize, by: Option<u32>) -> Vec<(Option<usize>, String, String)> {
        let page = RANKINGS.get(heading).map_or(2, |h| h.1);
        let Some(b) = by else {
            let mut rows = self.record_rows(page, 0, None);
            for (face, value, name) in &mut rows {
                match page {
                    1 => *value = value.replace("WINS", " WINS"),
                    // (the matches beside the share)
                    2 => {
                        let used = face.and_then(|f| BLOCK_FACE.iter().position(|&x| x == f)).and_then(|b| self.progress.usage.get(b)).unwrap_or(&0);
                        *name = std::mem::replace(value, used.to_string());
                    }
                    FORCE_ROWS => *value = format!("{value:0>6}"),
                    _ => {}
                }
            }
            return rows;
        };
        let (p, r) = (&self.progress, BLOCK.iter().position(|&x| x == b).unwrap_or(0));
        let face = BLOCK_FACE.get(b as usize).copied();
        match page {
            0 => p.times_of(b).into_iter().enumerate().map(|(k, t)| (face, clock_text(t), name_of(&p.time_names, b, k))).collect(),
            1 => p.survival_of(b).into_iter().enumerate().map(|(k, w)| (face, format!("{w} WINS"), p.survivor(r, k))).collect(),
            _ => p.training_of(r).into_iter().map(|(f, name)| (face, frames_clock(f), name)).collect(),
        }
    }

    /// OPTIONS > RECORDS (file 1409's page, PCSX2 t4eng34 r4): the heading's title, four rows 69 apart (the rank, the
    /// portrait in its frame over the name plate, the cursor's bracket, the value, the name), the arrows, the help line
    /// naming the cursor's character.
    fn draw_rankings(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, heading: usize, (cursor, top): (usize, usize), by: Option<u32>) {
        let a = &self.a;
        let Some(&(title, page, end, [r, g, b], all, by_help)) = RANKINGS.get(heading) else { return };
        // (the page's nodes sit 2560 left of the screen)
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.records, id, Look { dx: look.dx + 2560.0, ..look });
        self.draw_menu_frame(painter, v, art, &a.records, 0, [OPTIONS_SMOKE, OPTIONS_BAR]);
        s(7, Look::default());
        s(5, Look { image: Some(title), ..Look::default() });
        let rows = self.ranking_rows(heading, by);
        // (each row's own nodes, 2000 + 100 x its index: its rank's pictures, underline, portrait; scrolled up by the top)
        let dy = -RANKING_GAP * top as f32;
        for (k, (face, value, name)) in rows.iter().enumerate().skip(top).take(RANKING_ROWS) {
            let n = 2000 + 100 * k as i32;
            for id in [10, 11, 12, 13] {
                s(n + id, Look { dy, ..Look::default() });
            }
            // (its underline from x 50 on PCSX2, the node's own 40)
            s(n + 30, Look { dy, cut: Some(-550.0 / 560.0), ..Look::default() });
            if let Some(f) = *face {
                s(n + 20, Look { dy, ..Look::default() });
                s(n + 21, Look { dy, image: Some(2 + f as i32), ..Look::default() });
                s(n + 22, Look { dy, image: Some(face_plate(f)), color: Some([r, if page == 1 { 0.44 } else { g }, b, 0.5]), ..Look::default() });
            }
            if k == cursor {
                s(2023, Look { dy: RANKING_GAP * (k - top) as f32, ..Look::default() });
            }
            // (the page's glyphs, each node 2040's quad: a value's grey as its node, a name's 24 apart from 532)
            let glyph = |c: char, x: f32, color: Option<[f32; 4]>| {
                let Some((pic, _)) = records_char(c) else { return };
                s(2040, Look { dx: x - 420.0, dy: RANKING_GAP * (k - top) as f32, image: Some(pic), color, ..Look::default() });
            };
            let written = |text: &str, end: f32, color: Option<[f32; 4]>| {
                let mut at: Option<(f32, f32)> = None;
                for c in text.trim().chars().rev() {
                    let w = records_char(c).map_or(13.0, |g| g.1);
                    let x = at.map_or(end, |(x, pw)| x - (pw + w) / 2.0);
                    glyph(c, x, color);
                    at = Some((x, w));
                }
            };
            let tint = Some([r, g, b, 0.4]);
            written(&value.replace(['\'', '"'], ":"), end, None);
            if page == 2 {
                written(name, 580.0, tint);
            } else {
                name.chars().enumerate().for_each(|(i, c)| glyph(c, 532.0 + 24.0 * i as f32, tint));
            }
        }
        (10000..10004).for_each(|id| s(id, Look::default()));
        // (the help names the cursor's character, OPTIONS' 101 + its block, inside the line's brackets)
        let help = a.options_messages.get(if by.is_some() { by_help.unwrap_or(all) } else { all }).map_or("", String::as_str);
        let block = by.or_else(|| rows.get(cursor).and_then(|r| r.0).and_then(|f| BLOCK_FACE.iter().position(|&x| x == f)).map(|b| b as u32));
        let name = block.and_then(|b| a.options_messages.get(101 + b as usize)).and_then(|n| n.split('\u{3}').nth(1)).unwrap_or_default();
        // (0x10: a pixel)
        let pad = "\u{10}".repeat(((HELP_NAME - self.text_width(name)) / 2.0).max(0.0) as usize);
        self.text(painter, v, art, &help.replacen("(\n", &format!("({pad}{name}{pad}).\n"), 1), 36.0, 361.0);
    }

    /// ADJUST DISPLAY (file 1407, PCSX2 t4eng34 d1): the frame lines and cross, the buttons' labels (DEFAULT, SOFT or
    /// SHARP, SET & EXIT), the help line; the whole page at the screen's place set.
    /// shortcut: the place moves this page only (the PS2 moves its whole picture; OpenKumite fits it to the window),
    /// SOFT / SHARP is kept but filters nothing; upgrade with the renderer's viewport
    fn draw_display(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, help: usize) {
        let (a, o) = (&self.a, &self.progress.options);
        let k = v.rect.width() / 640.0;
        let v = &art::Screen { rect: v.rect.translate(egui::vec2(o.display[0] as f32 * k, o.display[1] as f32 * k)), wide: v.wide };
        let l = &a.options[4];
        self.draw_menu_frame(painter, v, art, l, 0, [OPTIONS_SMOKE, OPTIONS_BAR]);
        for id in (100..107).chain(200..203).chain(300..303).chain([if o.soft { 304 } else { 303 }]) {
            sprite(painter, v, art, &a.root, l, id, Look::default());
        }
        self.text(painter, v, art, a.options_messages.get(help).map_or("", String::as_str), 36.0, 361.0);
    }

    /// MEMORY CARD (PS2) (file 1408, PCSX2 t4eng34 m0): the rows (the cursor's orange, its bar pulsing), the bullets of
    /// LOAD DATA, SAVE DATA and EXIT, AUTO SAVE's value and arrow, the row's help line.
    fn draw_card(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, cursor: usize, frame: u32, ask: Option<&CardAsk>) {
        let a = &self.a;
        let l = &a.options[5];
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, look);
        self.draw_menu_frame(painter, v, art, l, 0, [OPTIONS_SMOKE, OPTIONS_BAR]);
        let pulse = ((frame as f32 * std::f32::consts::PI / 40.0).cos() + 1.0) / 2.0;
        s(110, Look { dy: 24.0 * cursor as f32, alpha: Some(pulse), ..Look::default() });
        for i in 0..4 {
            s(100 + i, Look::default());
            let label = l.nodes.get(&(200 + i)).map(|x| x.verts[0].rgba);
            s(200 + i, Look { color: if i as usize == cursor { Some(SEL) } else { label }, ..Look::default() });
        }
        for id in 400..403 {
            s(id, Look::default());
        }
        if cursor == 2 {
            s(300, Look::default());
        }
        let on = self.progress.options.auto_save;
        // (0x278634: ON orange, OFF green)
        s(600, Look { image: Some(if on { 8 } else { 9 }), color: on.then_some(ALTERED), ..Look::default() });
        let help = [52, 53, if on { 54 } else { 55 }, 56].get(cursor).copied().unwrap_or(56);
        self.text(painter, v, art, a.options_messages.get(help).map_or("", String::as_str), 36.0, 361.0);
        let Some(ask) = ask else { return };
        let ([x, y, w, h], [r, g, b, alpha]) = ask.now(|line| self.text_width(line));
        quad(painter, v, art, &a.root, None, [[x, y], [x + w, y], [x, y + h], [x + w, y + h]], [0.0; 4], [r / 2.0, g / 2.0, b / 2.0], alpha / 128.0, "alpha");
        if ask.t > 0 {
            return;
        }
        let (text, _) = ask.msg.look();
        let mut y = y + 10.0;
        for line in text.lines() {
            self.text(painter, v, art, line, 320.0 - (self.text_width(line) / 2.0).floor(), y);
            y += 24.0;
        }
        if ask.msg.asks() {
            // (0x1ED5D4: YES, an arrow to the chosen one, NO; the chosen one's colour 6, the other's 11)
            let part = |text: &str, x: f32, colour: usize| {
                font_text(painter, v, art, &a.root, &a.font, text, (x, y), 1.0, colour, |code, x, y| self.icon(painter, v, art, code, x, y, 1));
            };
            let arrow = a.font["icon_sizes"][1][0].as_f64().unwrap_or(0.0) as f32 + 8.0;
            let (yes, no) = (self.text_width("YES"), self.text_width("NO"));
            let x = 320.0 - ((yes + arrow + no + 24.0) / 2.0).floor();
            part("YES", x, if ask.yes { 6 } else { 11 });
            part(if ask.yes { "\u{F0}K " } else { " \u{F0}L" }, x + yes, 7);
            part("NO", x + yes + arrow, if ask.yes { 11 } else { 6 });
        }
    }

    /// The records scene's header (0x1FC508) at opacity `alpha`: file 528's band 0 additive, bar `bar` subtracted at 0.7
    /// of it (gp-0x7784), the swoosh 8 at 0xCC / 256 of its size additive at 0.7, its own logo 1, title `title` additive (GS
    /// dump t4eng33); TEKKEN FORCE's page has [`Self::force_header`].
    fn draw_scene_header(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, (title, bar): (usize, usize), alpha: f32) {
        let mut p = painter.clone();
        p.multiply_opacity(alpha);
        let sprite = |k: usize, (x, y): (f32, f32), scale: f32, strength: f32, blend: &str| {
            let f = format!("t4/front/f528_{k:02}.png");
            let Some((_, [w, h])) = art.pic_linear(&self.a.root.join(&f).to_string_lossy()) else { return };
            let (w, h) = (w as f32, h as f32);
            let (x0, y0, x1, y1) = (x - (w * scale / 2.0).floor(), y - (h * scale / 2.0).floor(), x + (w * scale / 2.0).floor(), y + (h * scale / 2.0).floor());
            // (a wide window: the screen-wide bands stretched to its sides)
            let k = if self.wide && w >= 640.0 { stretch(painter, v) } else { 1.0 };
            let (x0, x1) = (320.0 + (x0 - 320.0) * k, 320.0 + (x1 - 320.0) * k);
            if blend == "subtract" {
                subtract(painter, egui::Rect::from_min_max(at(v, x0, y0), at(v, x1, y1)), &self.a.root.join(&f), strength * alpha);
            } else {
                quad(&p, v, art, &self.a.root, Some((&f, [w, h])), [[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [0.0, 0.0, w, h], [128.0; 3], strength, blend);
            }
        };
        sprite(0, (320.0, 57.0), 1.0, 1.0, "additive");
        sprite(bar, (320.0, 32.0), 1.0, 0.68, "subtract");
        sprite(8, (240.0, 52.0), 204.0 / 256.0, 0.68, "additive");
        sprite(1, (551.0, 42.0), 1.0, 1.0, "alpha");
        sprite(title, (208.0, 36.0), 1.0, 1.0, "additive");
    }

    /// The clear screens' header: MODE SELECT's bars and logo in its purple `dy` lower, the records page's title.
    fn force_header(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, dy: f32) {
        for id in [2, 3, 4, 6] {
            let bar = id != 6;
            sprite(painter, v, art, &self.a.root, &self.a.frame, id, Look { dy, color: (id == 3).then_some(Mode::Force.scheme()[1]), wide: bar && self.wide, ..Look::default() });
        }
        sprite(painter, v, art, &self.a.root, &self.a.records, 5, Look { dx: 2560.0, dy, image: Some(134), ..Look::default() });
    }

    /// TEKKEN FORCE's STAGE n CLEAR over the stage (PCSX2 t4force1 clear1): the header, the banner
    /// font at half size a line a second, ADVANCE TO THE NEXT STAGE going
    /// round in colours.
    fn draw_force_clear(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, stage: usize, (left, got): ([u32; 7], [u32; 7]), (state, frame): (u8, u32)) {
        self.force_header(painter, v, art, -4.0);
        let all = std::array::from_fn(|k| left[k] + got[k]);
        let total = got.iter().zip(FORCE_POINTS).map(|(n, p)| n * p).sum::<u32>();
        // In co-op keep the advance prompt beside the title, clear of the extra players' gauges.
        let coop = self.force.as_ref().is_some_and(|r| r.players > 1);
        let mut lines = vec![(4, format!("TIME BONUS: {}", got[0] * FORCE_POINTS[0]), 169.0, 136.0), (5, format!("LIFE BONUS: {}", got[1] * FORCE_POINTS[1]), 169.0, 159.0)];
        // (each item's row 28 apart from y 187.5)
        lines.extend(force_rows(got, all).enumerate().map(|(row, (k, n))| (6 + row as u8, format!("X {n:>2} = {}", n * FORCE_POINTS[2 + k]), 280.0, 187.5 + 28.1 * row as f32)));
        lines.push((11, format!("TOTAL: {total}"), 240.0, 327.6));
        if state >= 3 {
            self.force_title(painter, v, art, &format!("STAGE {} CLEAR", stage + 1), (if coop { 36.0 } else { 112.0 }, 104.6), 1);
        }
        for (from, line, x, y) in &lines {
            if state >= *from {
                self.force_line(painter, v, art, line, (*x, *y), Color32::WHITE);
            }
        }
        // (ADVANCE in text colour (frame / 2) % 8, 0x2649E8)
        if state > 11 && stage + 1 < FORCE_STAGES.len() {
            let at = if coop { (254.0, 104.6) } else { (180.0, 361.0) };
            self.force_line(painter, v, art, "ADVANCE TO THE NEXT STAGE", at, text_colour((frame / 2 % 8) as u8));
        }
    }

    /// TEKKEN FORCE's ALL STAGE CLEAR (PCSX2 t4force1): the header, each stage's total, the score, NEW RECORD! or
    /// RANK IN! when placed.
    fn draw_force_all(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, place: Option<usize>, frame: u32, leave: Option<u32>) {
        self.force_header(painter, v, art, -4.0);
        let Some(r) = self.force.as_ref() else { return };
        // (its title, then the lines under it)
        let Some(shown) = ((frame + 1) / FORCE_LINE).checked_sub(1).map(|n| n as usize) else { return };
        self.force_title(painter, v, art, "ALL STAGE CLEAR", (112.0, 104.6), 3);
        for (k, t) in r.totals.iter().enumerate().take(shown) {
            self.force_line(painter, v, art, &format!("STAGE {}: {t}", k + 1), (182.2, 144.0 + 40.0 * k as f32), Color32::WHITE);
        }
        if shown > r.totals.len() {
            self.force_title(painter, v, art, &format!("TOTAL SCORE: {}", r.score), (224.0, 305.0), 1);
            // (0x264F54: the best in NEW RECORD!, another place RANK IN!, in ADVANCE's colours)
            if let Some(place) = place {
                let (text, x) = if place == 0 { ("NEW RECORD!", 322.0) } else { ("RANK IN!", 364.0) };
                self.force_line(painter, v, art, text, (x, 344.4), text_colour((frame / 2 % 8) as u8));
            }
        }
        fill(painter, v, [0, 0, 0], leave.map_or(0.0, |n| (n as f32 / 33.0).min(1.0)));
    }

    /// TEKKEN FORCE's ending (0x263F90): the black under the text (0x252338 128 till state 6, then 0x252270's 900 frames
    /// away), the dedication (0x263E78: help font, colour 7, centred at y 190 and 210) in states 2-4, the roll's lines
    /// ("%F%H%V%C%s": font 6, colour 7), the black over all (0x2517C8 / 0x251768, gone at its count's end).
    #[allow(clippy::too_many_arguments)]
    fn draw_force_end(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, state: u8, lines: &[(f32, f32, String)], dim: u32, (k, n, to_black): (u32, u32, bool)) {
        fill(painter, v, [0, 0, 0], if state < 6 { 1.0 } else { 1.0 - (dim as f32 / 900.0).min(1.0) });
        if (2..=4).contains(&state) {
            for (line, y) in self.a.ending.dedication.iter().zip([190.0, 210.0]) {
                self.text_at(painter, v, art, line, ((640.0 - self.text_width(line)) / 2.0).floor(), y, 1.0);
            }
        }
        for (x, y, text) in lines {
            self.text_at(painter, v, art, text, *x, *y, 1.0);
        }
        let t = (k as f32 / n.max(1) as f32).min(1.0);
        if k < n {
            fill(painter, v, [0, 0, 0], if to_black { t } else { 1.0 - t });
        }
    }

    /// [`Self::force_line`] in white over its shadow in text colour `shadow`, 2 right and down (0x264AC4).
    fn force_title(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, text: &str, (x, y): (f32, f32), shadow: u8) {
        self.force_line(painter, v, art, text, (x + 2.0, y + 2.0), text_colour(shadow));
        self.force_line(painter, v, art, text, (x, y), text_colour(7));
    }

    /// A line of TEKKEN FORCE's clear screens: the banner font at half size (13.9 a glyph, PCSX2 t4force1) from `x`,
    /// its middle at `y`.
    fn force_line(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, text: &str, (x, y): (f32, f32), tint: Color32) {
        const SCALE: f32 = 0.515;
        let mid = x + text.chars().count() as f32 * 27.0 * SCALE / 2.0;
        glyphs(painter, v, art, &self.a.root, &self.hud, text, 24, (Some(mid), y), SCALE, tint);
    }

    /// The records scene's page (file 1409's, PCSX2 t4eng28 y1 / t4eng32): the frame with its bar, the title, each row
    /// (0x1FB500 sprite kind 9: file 528's band, additive, 32 high under it; the rank big and its suffix teal, the
    /// portrait in its teal frame and name, the value red edged yellow, the initials big grey, the one being entered
    /// white), the scene's fade.
    fn draw_records(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, (player, place, entry): (usize, Option<usize>, Option<&Entry>), page: usize, t: u32, frame: u32) {
        let a = &self.a;
        let (title, bar) = RECORD_PAGES.get(page).copied().unwrap_or(RECORD_PAGES[2]);
        let rows = self.record_rows(scene_rows(page), player, place);
        let (scroll, alpha) = record_look(rows.len(), place, t, frame);
        let mut p = painter.clone();
        p.multiply_opacity(alpha);
        if page < RECORD_PAGES.len() {
            if page == FORCE_PAGE {
                // (the clear screens' header at MODE SELECT's height: 0x1FC640)
                self.force_header(&p, v, art, 0.0);
            } else {
                self.draw_scene_header(painter, v, art, (title, bar), alpha);
            }
        }
        if page < RECORD_PAGES.len() {
            // (a row hidden under the header: its rows' Z under an invisible quad over y 0..78, GS dump t4eng33)
            let p = p.with_clip_rect(egui::Rect::from_min_max(at(v, 0.0, 78.0), at(v, 640.0, 448.0)));
            let mut text = vec![];
            // (a share "n.d%" per mille)
            let permille = |v: &str| v.trim_end_matches('%').replace('.', "").parse::<u32>().unwrap_or(0);
            let top = rows.first().map_or(0, |r| permille(&r.1));
            for (k, (face, value, name)) in rows.iter().enumerate() {
                // (the row's centre: 0x39D5A8 +0xC in 1/16 pixel, 1200 a row)
                let y = (k as f32 * 1200.0 - scroll) / 16.0 + 30.0;
                if !(-40.0..490.0).contains(&y) {
                    continue;
                }
                quad(
                    &p,
                    v,
                    art,
                    &a.root,
                    Some(("t4/front/f528_09.png", [640.0, 32.0])),
                    [[0.0, y + 4.0], [640.0, y + 4.0], [0.0, y + 36.0], [640.0, y + 36.0]],
                    [0.0, 0.0, 640.0, 32.0],
                    [128.0; 3],
                    1.0,
                    "additive",
                );
                if let Some(f) = *face {
                    // (0x1FD3D0: the frame added, the portrait 48 x 50 of its first 47.5 x 49.5 texels, the fight's name plate)
                    let picture = |file: &str, size: [f32; 2], [x0, y0, x1, y1]: [f32; 4], [u, w]: [f32; 2], blend: &str| {
                        quad(&p, v, art, &a.root, Some((file, size)), [[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [0.0, 0.0, u, w], [128.0; 3], 1.0, blend);
                    };
                    if let Some(b) = a.records.pictures.get(53) {
                        picture(&b.file, b.size, [175.0, y - 27.5, 229.0, y + 25.5], b.size, "additive");
                    }
                    if let Some(b) = a.records.pictures.get(2 + f) {
                        picture(&b.file, b.size, [178.0, y - 25.0, 226.0, y + 25.0], [47.5, 49.5], "alpha");
                    }
                    if let Some((left, file)) = FACE_NAME.get(f).and_then(|&n| Some((NAME_LEFT.get(n)?, self.hud["plates"][n]["file"].as_str()?))) {
                        let x = 237.0 - left;
                        picture(file, [128.0, 18.0], [x - 64.0, y + 19.0, x + 64.0, y + 37.0], [128.0, 18.0], "alpha");
                    }
                }
                let at = |text: String, palette: usize, kind: u32, x: f32, y: f32| tekken::t4::Banner { text, palette, kind, x: Some(x), y, s0: 1.0, hold: 1000, age: 8 };
                let rank = rank_label(k);
                let (n, suffix) = rank.trim().split_at(rank.trim().len() - 2);
                // (the name being set: none till the page is in, its letters white, an arrow orange)
                let typed = entry.filter(|_| Some(k) == place).map(|e| if frame > RECORDS_FADE { e.shown() } else { String::new() });
                let palette = typed.as_ref().map_or(16, |_| 24);
                let mut name = typed.unwrap_or_else(|| name.clone());
                if name.ends_with(['<', '>']) && palette == 24 {
                    let n = name.len() - 1;
                    text.push(at(name.split_off(n), 21, 3, 468.0 + 52.0 * n as f32, y - 31.0));
                }
                // (0x1FD238's places, a glyph half its cell's free width to the right; font 4's digits at 23 and 56)
                for (c, x) in n.chars().rev().zip([56.0, 23.0]) {
                    big_text(&p, v, art, &a.root, &self.hud, c.encode_utf8(&mut [0; 4]), 4, (x, y - 20.5), 19, 1.0);
                }
                text.extend([at(suffix.to_string(), 19, 2, 106.5, y - 2.5), at(name, palette, 3, 468.0, y - 31.0)]);
                let mut piece = |t: &str, x: f32| text.push(at(t.to_string(), 20, 2, x, y - 13.5));
                match value.split(['\'', '"', '.']).collect::<Vec<_>>()[..] {
                    [m, s, c] => [(m, 254.5), ("'", 299.5), (s, 316.5), ("\"", 366.5), (c, 387.5)].into_iter().for_each(|(t, x)| piece(t, x)),
                    [_, _] => {
                        let share = permille(value);
                        let shown = share.min(usage_count(k, rows.len(), t));
                        // (its bar 0x1FD880: a box of three Gouraud quads added, white at the front's top left corner, its
                        // width 186 x the count / the top row's share, the block's colour 0x32CA40)
                        let w = (shown * 186).checked_div(top).map_or(0.0, |w| w.min(186) as f32);
                        let rgb = face.and_then(|f| BLOCK_FACE.iter().position(|&x| x == f)).and_then(|b| BAR_COLOURS.get(b)).copied().unwrap_or([128; 3]);
                        let (c, white) = (art::additive(Color32::from_rgb(rgb[0], rgb[1], rgb[2])), art::additive(Color32::WHITE));
                        let (l, m) = (620.0 - w, 604.0 - w);
                        let mut mesh = Mesh::default();
                        for q in [
                            [([m, y - 22.0], c), ([604.0, y - 22.0], c), ([l, y - 14.0], white), ([620.0, y - 14.0], c)],
                            [([m, y - 22.0], c), ([l, y - 14.0], white), ([m, y + 18.0], c), ([l, y + 26.0], c)],
                            [([l, y - 14.0], white), ([620.0, y - 14.0], c), ([l, y + 26.0], c), ([620.0, y + 26.0], c)],
                        ] {
                            let i = mesh.vertices.len() as u32;
                            mesh.vertices.extend(q.map(|(pt, color)| Vertex { pos: crate::t4front::at(v, pt[0], pt[1]), uv: egui::epaint::WHITE_UV, color }));
                            mesh.indices.extend([0, 1, 2, 1, 3, 2].map(|j| i + j));
                        }
                        p.add(mesh);
                        let (n, d) = ((shown / 10).to_string(), format!("{}%", shown % 10));
                        [(n.as_str(), 322.5 - 27.0 * n.len() as f32), (".", 316.5), (d.as_str(), 337.5)].into_iter().for_each(|(t, x)| piece(t, x));
                    }
                    // (TEKKEN FORCE's score in seven places)
                    _ if page == FORCE_PAGE => piece(&format!("{value:>7}"), 254.5),
                    _ => piece(value, 254.5),
                }
            }
            crate::hud::t4_banners(&p, v, art, &a.root, &self.hud, &text);
            // the count beside the entry's row, the `_` under the letter being set, its light going round in 60 frames
            if let (Some(e), Some(r), Some(t)) = (entry, place, frame.checked_sub(RECORDS_FADE + 1)) {
                let y = (r as f32 * 1200.0 - scroll) / 16.0 + 30.0;
                glyphs(painter, v, art, &a.root, &self.hud, &format!("{:02}", e.left / 60), 23, (Some(450.0), y + 29.6), 14.0 / 27.0, art::additive(text_colour(7)));
                let mut p = p.clone();
                p.multiply_opacity(((t as f32 * std::f32::consts::PI / 30.0).sin() + 1.0) / 2.0);
                let x = 468.0 + 52.0 * (e.letters.len() - 1) as f32;
                let under = tekken::t4::Banner { text: "_".into(), palette: 21, kind: 3, x: Some(x), y: y - 19.0, s0: 1.0, hold: 1000, age: 8 };
                crate::hud::t4_banners(&p, v, art, &a.root, &self.hud, &[under]);
            }
        }
        // (the scene's fade in from black and out to it)
        let fade = if page < RECORD_PAGES.len() { 1.0 - frame as f32 / RECORDS_FADE as f32 } else { t as f32 / RECORDS_FADE as f32 };
        fill(painter, v, [0, 0, 0], fade);
    }

    /// TIME ATTACK's RESULTS (file 1392's page below the arcade select, 0x2678B8 / 0x267900, PCSX2): a box a stage with its
    /// opponent, its three rounds and their sum, each rolling before it settles, then TOTAL counted up and START EXIT.
    fn draw_time_results(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, rows: &[StageTime], total: u32, frame: u32, leave: Option<u32>) {
        let a = &self.a;
        let l = &a.arcade;
        let fr = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.frame, id, look);
        fr(0, Look { color: Some(Mode::TimeAttack.scheme()[0]), wide: self.wide, ..Look::default() });
        fr(1, Look { color: Some(Mode::TimeAttack.scheme()[0]), wide: self.wide, ..Look::default() });
        for id in [2, 3, 4] {
            fr(id, Look { color: (id == 3).then_some(Mode::TimeAttack.scheme()[1]), wide: self.wide, ..Look::default() });
        }
        fr(6, Look::default());
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, Look { dy: look.dy - 448.0, ..look });
        let pic = |id: i32| l.nodes.get(&id).map(|n| n.image);
        // (mm:ss:cc on six digit nodes from `id`, units first, in the pictures of `zero` and `one`'s on)
        let clock = |id: i32, cs: u32, (zero, one): (i32, i32), color: Option<[f32; 4]>| {
            let n = [cs % 100, cs / 100 % 60, cs / 6000];
            for k in 0..6 {
                let d = if k % 2 == 0 { n[k / 2] % 10 } else { n[k / 2] / 10 % 10 };
                s(id + k as i32, Look { image: pic(if d == 0 { zero } else { one - 1 + d as i32 }), color, ..Look::default() });
            }
        };
        s(2010, Look::default());
        for id in [2011, 2012, 2013, 2014] {
            s(id, Look::default());
        }
        for (k, row) in rows.iter().take(8).enumerate() {
            let b = 2050 + 50 * k as i32;
            for id in [0, 2, 3, 4] {
                s(b + id, Look::default());
            }
            let Some((piece, rolls)) = time_pieces(frame, k as u32) else { continue };
            match row.opponent.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i)) {
                Some(e) => {
                    let ([x0, y0, x1, y1], d) = (shifted(l, b, [0.0, -448.0]), FRAME_EDGE);
                    picture(painter, v, art, &a.root, &e.face, [x0 + d, y0 + d, x1 - d, y1 - d], 128.0);
                }
                None => {
                    let cell = CELL_ROSTER.iter().position(|&c| c == Some(row.opponent)).unwrap_or(9);
                    s(b + 1, Look { image: Some(4 + cell as i32), ..Look::default() });
                }
            }
            // (the piece coming in: its time by a new random share each frame)
            let roll = |i: u32, cs: u32| if rolls && i == piece { cs * (frame.wrapping_mul(2_654_435_761) >> 22) / 1024 } else { cs };
            let red = row.again.then_some([0.5, 0.0625, 0.0, 0.5]);
            for (r, &cs) in row.rounds.iter().take(3).enumerate().take(piece as usize + 1) {
                let o = b + 13 + 9 * r as i32;
                for id in [0, 1, 2] {
                    s(o + id, Look { color: red, ..Look::default() });
                }
                clock(o + 3, roll(r as u32, cs), (2066, 1061), red);
            }
            if piece == 3 {
                s(b + 5, Look::default());
                s(b + 6, Look::default());
                clock(b + 7, roll(3, row.rounds.iter().sum::<u32>().min(TIME_CAP)), (2066, 1061), None);
            }
        }
        if let Some(n) = time_total(frame, rows.len() as u32) {
            clock(2015, (u64::from(total) * u64::from(n) / 60) as u32, (2015, 1071), None);
            if n == 60 && frame % 80 < 60 {
                self.text(painter, v, art, "\u{f0}v EXIT", 134.0, 391.0);
            }
        }
        let fade = (1.0 - frame as f32 / 30.0).max(leave.map_or(0.0, |n| n as f32 / 30.0));
        fill(painter, v, [0, 0, 0], fade);
    }

    /// ARCADE cleared (0x1EBC98): YOU ARE / THE / CHAMPION!, RESULT and the run's time, each in turn flashing white, over
    /// Tekken 4's logo in a storm (file 531).
    fn draw_champion(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, time: u32, frame: u32) {
        let root = &self.a.root;
        quad(painter, v, art, root, Some(("t4/front/f531_00.png", [640.0, 448.0])), [[0.0, 0.0], [640.0, 0.0], [0.0, 448.0], [640.0, 448.0]], [0.0, 0.0, 640.0, 448.0], [128.0; 3], 1.0, "opaque");
        let clock = frames_clock(time);
        // (the alphas 0xFF and 0xC0 of the GS's 0x80 = 1 take the glyph past its own colour, away from the picture's: a
        // tint and light added, by the recording; RESULT's 0x7F)
        let (words, time_tint) = ((Color32::from_rgb(255, 237, 115), Some(Color32::from_rgb(76, 30, 0))), (Color32::WHITE, Some(Color32::from_gray(40))));
        for (from, text, y, kind, palette, (tint, light)) in [
            (20, "YOU ARE", 64.0, 3, 18, words),
            (40, "THE", 134.0, 3, 18, words),
            (60, "CHAMPION!", 204.0, 3, 18, words),
            (80, "RESULT", 290.0, 2, 5, (Color32::WHITE, None)),
            (80, clock.as_str(), 340.0, 3, 16, time_tint),
        ] {
            let Some(t) = frame.checked_sub(from) else { continue };
            let line = |palette: usize| tekken::t4::Banner { text: text.into(), palette, kind, x: None, y, s0: 1.0, hold: 1000, age: 8 };
            let times = if light.is_some() { 2 } else { 1 };
            crate::hud::t4_banners_tinted(painter, v, art, root, &self.hud, &vec![line(palette); times], tint);
            if let Some(light) = light {
                crate::hud::t4_banners_tinted(painter, v, art, root, &self.hud, &[line(palette)], art::additive(light));
            }
            let mut p = painter.clone();
            p.multiply_opacity((255.0 - 4.0 * t as f32).max(0.0) / 255.0);
            crate::hud::t4_banners(&p, v, art, root, &self.hud, &[line(24)]);
        }
        fill(painter, v, [0, 0, 0], (frame as f32 - (CHAMPION - CHAMPION_FADE) as f32).max(0.0) / CHAMPION_FADE as f32);
    }

    /// TEAM BATTLE's RESULTS (file 1394's page below its select, 0x266D70): RESULTS, a row a battle rising in turn, its
    /// sides sliding in (a winner's portrait staying at the lowest row, its column up to the battle it came in), each
    /// team's portraits numbered, the battles each side won big in red and blue, LOSER / WINNER over them, DRAW and the
    /// draws.
    #[allow(clippy::too_many_arguments)]
    fn draw_team_results(
        &self,
        painter: &egui::Painter,
        v: &art::Screen,
        art: &Art,
        teams: &[Vec<usize>; 2],
        battles: &[(usize, usize, Option<usize>)],
        (frame, scroll, leave): (u32, (i32, i32), Option<u32>),
    ) {
        let a = &self.a;
        let l = &a.team;
        let fr = |id: i32, look: Look| sprite(painter, v, art, &a.root, &a.frame, id, look);
        fr(0, Look { color: Some(Mode::Team.scheme()[0]), wide: self.wide, ..Look::default() });
        fr(1, Look { color: Some(Mode::Team.scheme()[0]), wide: self.wide, ..Look::default() });
        for id in [2, 3, 4] {
            fr(id, Look { color: (id == 3).then_some(Mode::Team.scheme()[1]), wide: self.wide, ..Look::default() });
        }
        fr(6, Look::default());
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, Look { dy: look.dy - 448.0, ..look });
        // (EXTRA FIGHTERS: its own face, its name in the glyph font)
        let extra = |r: usize| r.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i));
        s(2010, Look::default());
        let cell = |r: usize| CELL_ROSTER.iter().position(|&c| c == Some(r)).unwrap_or(9);
        let name = |r: usize| {
            let c = cell(r);
            31 + if c > 8 { c - 1 } else { c } as i32
        };
        // the small digits 0-9 (pictures 115, 104-110, 100, 116) and the big ones (79, 91-99), DRAW's (81, 82-90)
        let small = |n: usize| [115, 104, 105, 106, 107, 108, 109, 110, 100, 116][n % 10];
        let big = |n: u32| if n.is_multiple_of(10) { 79 } else { 90 + (n % 10) as i32 };
        // (0x32F240's colours: a beaten member's portrait and its frame, the sides' WIN / LOSE)
        const BEATEN: [f32; 4] = [0.25, 0.25, 0.25, 0.4];
        const BEATEN_FRAME: [f32; 4] = [0.781, 0.0, 0.0, 0.5];
        const SIDE: [[f32; 4]; 2] = [[0.627, 0.157, 0.157, 0.5], [0.157, 0.157, 0.627, 0.5]];
        let portrait = |p: &egui::Painter, (id, back): (i32, i32), r: usize, beaten: bool, [dx, dy]: [f32; 2]| {
            let look = Look { dx, dy: dy - 448.0, ..Look::default() };
            sprite(p, v, art, &a.root, l, back, Look { color: beaten.then_some(BEATEN_FRAME), ..look });
            match extra(r) {
                Some(e) => {
                    let ([x0, y0, x1, y1], d) = (shifted(l, back, [dx, dy - 448.0]), FRAME_EDGE);
                    picture(p, v, art, &a.root, &e.face, [x0 + d, y0 + d, x1 - d, y1 - d], if beaten { 64.0 } else { 128.0 });
                }
                None => sprite(p, v, art, &a.root, l, id, Look { image: Some(4 + cell(r) as i32), color: beaten.then_some(BEATEN), ..look }),
            }
        };
        // (nodes 2011-2014's red and blue boxes, 178 and 64 wide, 64 high; their texels' v is garbage in the layout, so
        // drawn plain, clear towards the screen's edge; PCSX2's brightness)
        let panel = |p: &egui::Painter, side: usize, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], dx: f32, outer: f32| {
            let c = |a: f32| if side == 0 { Color32::from_rgba_unmultiplied(161, 48, 48, (a * 255.0) as u8) } else { Color32::from_rgba_unmultiplied(48, 48, 161, (a * 255.0) as u8) };
            let x = |x: f32| if side == 0 { x + dx } else { 640.0 - x + dx };
            let mut m = Mesh::default();
            for (px, py, a) in [(x0, y0, outer), (x1, y0, PANEL), (x0, y1, outer), (x1, y1, PANEL)] {
                m.vertices.push(Vertex { pos: at(v, x(px), py), uv: egui::epaint::WHITE_UV, color: c(a) });
            }
            m.indices.extend([0, 1, 2, 1, 3, 2]);
            p.add(m);
        };
        let n = battles.len();
        let (cur, c) = team_entry(frame, n);
        let p = painter.with_clip_rect(painter.clip_rect().intersect(egui::Rect::from_min_max(at(v, 0.0, 88.0), at(v, 640.0, 296.0))));
        for (k, &(p1, p2, w)) in battles.iter().enumerate().take(cur + 1) {
            let up = team_row(k, frame, n, scroll);
            // (the entering row's sides 249 away, in over the last 20 frames)
            let slide = if k == cur { 249 * 20u32.saturating_sub(c.saturating_sub(28)) / 20 } else { 0 } as f32;
            let dy = -up as f32;
            let row = |id: i32, dx: f32, image: Option<i32>, color: Option<[f32; 4]>| sprite(&p, v, art, &a.root, l, id, Look { dx, dy: dy - 448.0, image, color, ..Look::default() });
            if (-71..217).contains(&up) {
                row(3000, 0.0, None, None);
                row(3002, 0.0, Some(small((k + 1) / 10)), None);
                row(3001, 0.0, Some(small(k + 1)), None);
            }
            for (side, r) in [p1, p2].into_iter().enumerate() {
                let o = side as i32;
                let dx = if side == 0 { -slide } else { slide };
                let stayed = k > 0 && battles.get(k - 1).is_some_and(|b| b.2 == Some(side));
                let won = k < cur && w == Some(side);
                if !stayed {
                    panel(&p, side, [0.0, 178.0], [232.0 + dy, 296.0 + dy], dx, PANEL / 2.0);
                }
                match extra(r) {
                    Some(e) => glyphs(&p, v, art, &a.root, &self.hud, &e.name, 23, (Some([104.0, 536.0][side] + dx), 252.0 + dy), 0.5, Color32::WHITE),
                    None => row(2015 + o, dx, Some(name(r)), None),
                }
                if k < cur {
                    // (WIN, LOSE or DRAW)
                    let image = if w.is_none() { l.nodes.get(&1044).map(|n| n.image) } else { Some(if won { 112 } else { 113 }) };
                    row(2017 + o, 0.0, image, Some(SIDE[side]));
                }
                if won && k + 1 < n {
                    // (0x266A58: its column down to the next row, or to the portrait waiting at the lowest)
                    let h = if k + 1 == cur { up as f32 } else { 72.0 };
                    panel(&p, side, [178.0, 242.0], [232.0 + dy, 232.0 + dy + h], 0.0, PANEL);
                } else {
                    // (a winner's portrait waits at the lowest row for its next battle)
                    let [dx, dy] = if k == cur && stayed { [0.0; 2] } else { [dx, dy] };
                    panel(&p, side, [178.0, 242.0], [232.0 + dy, 296.0 + dy], dx, PANEL);
                    portrait(&p, [(2038, 2028), (2058, 2048)][side], r, k < cur && !won, [dx, dy]);
                }
            }
        }
        // each team's portraits, numbered: the beaten ones dark, the next one's number orange
        let seen = &battles[..cur];
        let won = |k: usize| seen.iter().filter(|b| b.2 == Some(k)).count() as u32;
        let beaten = |k: usize| seen.iter().filter(|b| b.2 != Some(k)).count();
        for (side, team) in teams.iter().enumerate() {
            for (k, &r) in team.iter().take(8).enumerate() {
                let o = 20 * side as i32 + k as i32;
                portrait(painter, (2030 + o, 2020 + o), r, k < beaten(side), [0.0; 2]);
                let color = match k.cmp(&beaten(side)) {
                    std::cmp::Ordering::Less => Some(BEATEN),
                    std::cmp::Ordering::Equal => Some([0.781, 0.375, 0.0, 0.4]),
                    std::cmp::Ordering::Greater => None,
                };
                s(2060 + 10 * side as i32 + k as i32, Look { color, ..Look::default() });
            }
        }
        for (id, n) in [(1041, won(0) / 10), (1040, won(0)), (1043, won(1) / 10), (1042, won(1))] {
            s(id, Look { image: Some(big(n)), ..Look::default() });
        }
        let draws = seen.iter().filter(|b| b.2.is_none()).count();
        s(1044, Look::default());
        for (id, n) in [(1046, draws / 10), (1045, draws)] {
            s(id, Look { image: Some(81 + (n % 10) as i32), ..Look::default() });
        }
        // LOSER red and WINNER blue over the portraits once all are in (0x266280: the side with more members left), DRAW
        if cur == n {
            let left = [0, 1].map(|k| teams[k].len().saturating_sub(beaten(k)));
            let line = |text: &str, palette: usize, x: Option<f32>, y: f32| tekken::t4::Banner {
                text: text.into(),
                palette,
                kind: 2,
                x: x.map(|x| x + 2.0 - text.len() as f32 * 13.5),
                y,
                s0: 1.0,
                hold: 1000,
                age: 8,
            };
            let lines = match left[0].cmp(&left[1]) {
                std::cmp::Ordering::Less => vec![line("LOSER", 17, Some(128.0), 346.0), line("WINNER", 6, Some(512.0), 346.0)],
                std::cmp::Ordering::Greater => vec![line("WINNER", 17, Some(128.0), 346.0), line("LOSER", 6, Some(512.0), 346.0)],
                std::cmp::Ordering::Equal => vec![line("DRAW", 13, None, 310.0)],
            };
            crate::hud::t4_banners(painter, v, art, &a.root, &self.hud, &lines);
        }
        fill(painter, v, [0, 0, 0], (1.0 - frame as f32 / 10.0).max(leave.map_or(0.0, |n| n as f32 / 10.0)));
    }

    fn draw_select(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        let Screen::Select { mode, sides, stage, frame, exit } = &self.screen else { return };
        // (ARCADE, TIME ATTACK and PRACTICE: scene 6's 3D select on PCSX2)
        if !self.flat_select(*mode) {
            self.draw_select3d(painter, v, art, *mode, sides, *frame, *exit);
            if let Some(st) = stage {
                self.draw_stage_panel(painter, v, art, *st, *frame, exit.map_or(1.0, |e| (1.0 - e as f32 / 30.0).max(0.0)));
            }
            return;
        }
        let a = &self.a;
        let l = match mode {
            Mode::Vs | Mode::Demo | Mode::Embu(_) => &a.select,
            Mode::Team => &a.team,
            Mode::Arcade | Mode::TimeAttack | Mode::Story | Mode::Survival | Mode::Force => &a.arcade,
            Mode::Practice | Mode::Training => &a.practice,
        };
        // (the pictures' numbers past the title: VS BATTLE's, ARCADE's and PRACTICE's one more)
        let o = l.nodes.get(&120).map_or(3, |n| n.image) - 3;
        let s = |id: i32, look: Look| sprite(painter, v, art, &a.root, l, id, Look { image: look.image.map(|i| i + o), ..look });
        let on = choosing(*mode, self.seats, &self.team_pick);
        let shown = || sides.iter().enumerate().filter(|(k, _)| on[*k]);
        let [smoke, bar, _] = mode.scheme();
        self.draw_menu_frame(painter, v, art, l, 6u32.saturating_sub(*frame), [smoke, bar]);
        for (k, t) in self.team_pick.iter().enumerate().filter(|_| *mode == Mode::Team) {
            if let Some(t) = t {
                self.draw_team_pick(painter, v, art, t, sides[k], k, *frame);
            }
        }
        // the grid: frames (additive) and pictures, a cell under a choosing cursor lighter (EXTRA FIGHTERS: the page of
        // the first side still choosing, cells 20 on its second's, their faces)
        // shortcut: one page shown, the other side's cursor hidden while on the other; upgrade to a grid a side
        let page = grid_page(sides, on);
        for k in 0..20 {
            s(100 + k, Look::default());
            let lit = shown().any(|(_, sd)| sd.cell == page + k as usize && sd.phase == 0);
            let c = if lit { 0.66 } else { 0.5 };
            if page > 0 {
                if let Some(e) = self.extras.get(k as usize) {
                    picture(painter, v, art, &a.root, &e.face, corners(l, 120 + k), 256.0 * c);
                }
                continue;
            }
            let image = locked(self.open, k as usize).then_some(LOCKED_PICTURE);
            s(120 + k, Look { image, color: Some([c, c, c, 0.5]), ..Look::default() });
        }
        let cell_at = |id: i32| l.nodes.get(&id).map(|n| [n.m[3][0], n.m[3][1]]).unwrap_or_default();
        // (TEAM BATTLE: the member picked last, its name and SELECTED till the next pick; while its size is set, neither)
        for (k, sd) in shown() {
            let team = self.team_pick[k].as_ref().filter(|_| *mode == Mode::Team);
            let (picked, counting) = (team.and_then(|t| t.picks.last().map(|p| p.roster)), team.is_some_and(|t| !t.counted));
            let image = 3 + sd.cell as i32;
            // the side's picture and name (its cell's picture; the names 30.. in the roster's cell order; EXTRA FIGHTERS'
            // face and name in the glyph font)
            s([200, 202][k], Look::default());
            match sd.cell.checked_sub(20).and_then(|i| self.extras.get(i)) {
                Some(e) => {
                    picture(painter, v, art, &a.root, &e.face, corners(l, [201, 203][k]), 128.0);
                    let [x, y] = centre(l, [260, 261][k]);
                    glyphs(painter, v, art, &a.root, &self.hud, &e.name, 23, (Some(x), y), 0.5, Color32::WHITE);
                }
                None => s([201, 203][k], Look { image: Some(image), ..Look::default() }),
            }
            let cell = picked.and_then(|r| CELL_ROSTER.iter().position(|&c| c == Some(r))).unwrap_or(sd.cell);
            let name = CELL_ROSTER.get(cell).copied().flatten().map(|_| 30 + if cell > 8 { cell - 1 } else { cell } as i32);
            if let Some(n) = name.filter(|_| !counting) {
                s([260, 261][k], Look { image: Some(n), ..Look::default() });
            }
            // the cursor's ring over its cell and its 1P / 2P, while choosing
            if sd.phase == 0 && *frame > 36 && !counting && sd.cell / 20 * 20 == page {
                let cell = 120 + (sd.cell % 20) as i32;
                let [cx, cy] = cell_at(cell);
                let spin = *frame as f32 * 5.625_f32.to_radians() + k as f32;
                self.ring(painter, v, art, centre(l, cell), spin, k);
                // (1P's label over the first cell, 2P's under the second: moved with the cursor's cell)
                let [ox, oy] = cell_at(120 + k as i32);
                s([161, 163][k], Look { dx: cx - ox, dy: -(cy - oy), ..Look::default() });
            }
            // the side's line: SELECT YOUR CHARACTER (blinking), SET HANDICAP, then the stage's
            let blink = ((*frame as f32 * std::f32::consts::TAU / 64.0).cos() + 1.0) / 2.0 * 0.6 + 0.4;
            let (dx, base) = (if k == 0 { 0.0 } else { 432.0 }, 300);
            match (sd.phase, *stage) {
                _ if counting => {}
                (0, _) if picked.is_some() => s(300, Look { dx, image: Some(59), ..Look::default() }),
                (0, _) => {
                    s(base + 20 * k as i32, Look { alpha: Some(blink), ..Look::default() });
                    s(base + 1 + 20 * k as i32, Look { alpha: Some(blink), ..Look::default() });
                }
                (1, _) => s(300, Look { dx, image: Some(58), ..Look::default() }),
                (_, Some(StagePick { set: false, .. })) => s(300, Look { dx, image: Some(if k == picker(*mode, self.streak, self.cpu) { 56 } else { 57 }), ..Look::default() }),
                // (TEAM BATTLE's second player: its team set, SELECTED as P1's)
                _ if team.is_some() => s(300, Look { dx, image: Some(59), ..Look::default() }),
                _ => s(300, Look { dx, image: Some(if k == 0 { 59 } else { 57 }), ..Look::default() }),
            }
            // the handicap's bar and its 100 %: the frame, the cyan bar (picture 81) whole, over it the red one (80, its
            // texel 0 at the inner end, the green end outer) for 2 / 3 from the inner end (PCSX2: red to the cyan's
            // edge, no green; the nodes' depths -99, -98, -97 in turn)
            if sd.phase >= 1 && *mode == Mode::Vs {
                let o = 20 * k as i32;
                s(1000 + o, Look::default());
                s(1002 + o, Look::default());
                s(1001 + o, Look { cut: Some(if k == 0 { -2.0 / 3.0 } else { 2.0 / 3.0 }), ..Look::default() });
                for (id, image) in [(1003, 82), (1004, 82), (1005, 86), (1006, 83)] {
                    s(id + o, Look { image: Some(image), ..Look::default() });
                }
            }
        }
        // the stage's name, its area, its arrow and line, the picker's side (P2's nodes 20 on)
        if let Some(pick) = stage {
            let st = STAGES[shown_stage(pick.i, *frame, &stages_open(self.progress.stages))];
            let o = 20 * picker(*mode, self.streak, self.cpu) as i32;
            s(400 + o, Look::default());
            s(401 + o, Look::default());
            s(403 + o, Look { image: Some(st.1), ..Look::default() });
            if pick.i != RANDOM_STAGE && AREAS[st.0] > 1 {
                s(404 + o, Look { image: Some([64, 77, 78][pick.area]), ..Look::default() });
            }
            s(402 + o, Look::default());
        }
        self.draw_join(painter, v, art, *mode, *frame);
        let black = exit.is_some_and(|n| n >= 47 - SELECT_BLACK);
        if black && *mode != Mode::Vs {
            fill(painter, v, [0, 0, 0], 1.0);
        }
        if *mode != Mode::Vs {
            return;
        }
        // the session's wins: P1's (red) and P2's (blue) big digits, DRAW and its small ones
        let digit = |n: u32, big: bool| {
            if n == 0 {
                if big {
                    84
                } else {
                    82
                }
            } else if big {
                94 + n as i32
            } else {
                85 + n as i32
            }
        };
        let w = self.wins.map(|w| w.min(99));
        for (id, n) in [(1041, w[0] / 10), (1040, w[0] % 10), (1043, w[1] / 10), (1042, w[1] % 10)] {
            s(id, Look { image: Some(digit(n, true)), ..Look::default() });
        }
        s(1044, Look::default());
        for (id, n) in [(1046, w[2] / 10), (1045, w[2] % 10)] {
            s(id, Look { image: Some(digit(n, false)), ..Look::default() });
        }
        if black {
            fill(painter, v, [0, 0, 0], 1.0);
        }
    }

    /// ARCADE's and TEAM BATTLE's selects over the side no one chooses on (0x1E9F10 at x 140 + 340 a side, y 4; PCSX2
    /// t4eng8 a0-a3): [`join_prompt`].
    fn draw_join(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, mode: Mode, frame: u32) {
        let on = choosing(mode, self.seats, &self.team_pick);
        let Some(k) = (0..2).find(|&k| matches!(mode, Mode::Arcade | Mode::Team) && !on[k] && frame > 36) else { return };
        if let Some(text) = join_prompt(frame, k == 0 || self.p2_pad, k) {
            label_mid(painter, v, art, &self.a.root, &self.hud, text, JOIN_X[k]);
        }
    }

    /// A cursor's ring (picture 0, 80 x 80, additive) about the cell's centre, turning.
    /// Scene 6's 3D select (t4conv's select.js from 0x1F7288 / 0x1E4A68, checked against PCSX2: ARCADE, PRACTICE): file
    /// 246's IPU sky, the floor band, the sides' portraits on their turned planes (file 247), the grid's tiles on its tilted
    /// plane (file 241), the cursor's ring, the name bars (3D boxes of file 239's 10 / 11, the plates of file 240), CHOOSE
    /// YOUR FIGHTER and the timer, all through the projection 0x1D5EE0.
    /// A new portrait fades over the last one and a new bar turns in as the last turns out, 12 frames ([`SideLook`]).
    #[allow(clippy::too_many_arguments)]
    fn draw_select3d(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, mode: Mode, sides: &[Side; 2], f: u32, exit: Option<u32>) {
        let root = &self.a.root;
        let ease = |k: f32, n: f32| (1.0 - (std::f32::consts::PI * k.clamp(0.0, n) / n).cos()) / 2.0;
        let fe = f as f32;
        let ex = exit.map(|e| ease(e as f32, 30.0));
        let fade_out = 1.0 - ex.unwrap_or(0.0);
        // a textured quad of four 640 x 448 points (TL, TR, BL, BR), its texels [u0, v0, u1, v1] (select.js's; None:
        // the whole picture), the GS's colour (128 = 1) and blend
        let draw = |file: String, q: [[f32; 2]; 4], uv: Option<[f32; 4]>, rgb: [f32; 3], alpha: f32, add: bool| {
            let Some((tex, [w, h])) = art.pic_linear(&root.join(&file).to_string_lossy()) else { return };
            let uv = uv.map_or([0.0, 0.0, 1.0, 1.0], |t| [t[0] / w as f32, t[1] / h as f32, t[2] / w as f32, t[3] / h as f32]);
            // (over 128 the GS brightens, a vertex's colour cannot: the rest is added over it)
            let more = rgb.map(|k| (k - 128.0).max(0.0));
            for (rgb, add) in [(rgb, add), (more, true)].into_iter().take(if more == [0.0; 3] { 1 } else { 2 }) {
                let c = |k: f32| (k / 128.0 * 255.0).clamp(0.0, 255.0) as u8;
                let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
                let color = if add {
                    let k = alpha.clamp(0.0, 1.0);
                    art::additive(Color32::from_rgb((c(rgb[0]) as f32 * k) as u8, (c(rgb[1]) as f32 * k) as u8, (c(rgb[2]) as f32 * k) as u8))
                } else {
                    Color32::from_rgba_unmultiplied(c(rgb[0]), c(rgb[1]), c(rgb[2]), a)
                };
                let mut m = Mesh::with_texture(tex.id());
                for (p, t) in q.iter().zip([[uv[0], uv[1]], [uv[2], uv[1]], [uv[0], uv[3]], [uv[2], uv[3]]]) {
                    m.vertices.push(Vertex { pos: at(v, p[0], p[1]), uv: Pos2::new(t[0], t[1]), color });
                }
                m.indices.extend([0, 1, 2, 1, 3, 2]);
                painter.add(m);
            }
        };
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| [[x0, y0], [x1, y0], [x0, y1], [x1, y1]];
        let grey = [128.0; 3];
        // (SCREEN WIDE: the sky, the strip and the floor out to the window's sides)
        let wide = if self.wide { (painter.clip_rect().width() / v.rect.width()).max(1.0) } else { 1.0 };
        let (left, right) = (320.0 - 320.0 * wide, 320.0 + 320.0 * wide);
        // the sky: 240 x 176 scaled 2.664 about the middle, brightening over 30 frames, nearing on the exit
        if let Some(m) = &self.bg {
            let k = (2.664 + 0.125 * exit.unwrap_or(0) as f32) * wide;
            let (hw, hh) = (120.0 * k, 88.0 * k);
            let sub = painter.with_clip_rect(egui::Rect::from_min_max(at(v, left, 0.0), at(v, right, 448.0)));
            m.draw(painter.ctx(), &sub, egui::Rect::from_min_max(at(v, 320.0 - hw, 224.0 - hh), at(v, 320.0 + hw, 224.0 + hh)));
            fill(painter, v, [0, 0, 0], 1.0 - ease(fe, 30.0));
        }
        let drop = 160.0 * ex.unwrap_or(0.0);
        // the gradient strip (clear to black) and the floor band 110:5
        let mut g = Mesh::default();
        for (p, a) in rect(left, 263.0 + drop, right, 327.0 + drop).iter().zip([0, 0, 255, 255]) {
            g.vertices.push(Vertex { pos: at(v, p[0], p[1]), uv: egui::epaint::WHITE_UV, color: Color32::from_rgba_unmultiplied(0, 0, 0, a) });
        }
        g.indices.extend([0, 1, 2, 1, 3, 2]);
        painter.add(g);
        draw("t4/front/f239_05.png".into(), rect(left, 294.0 + drop, right, 448.0 + drop), None, grey, 1.0, false);
        // (PRACTICE / TRAINING: the CPU's side once P1's own is set)
        let mut on = choosing(mode, self.seats, &self.team_pick);
        on[1] &= !matches!(mode, Mode::Practice | Mode::Training) || sides[0].phase == 2;
        let shown = || sides.iter().enumerate().filter(|(k, _)| on[*k]);
        // the portraits (244 x 306 at z 750, turned): sliding in over the first 30 frames, out on the exit; ARCADE's
        // other side its frame alone (PCSX2)
        for (k, sd) in sides.iter().enumerate() {
            let side = if k == 1 { 1.0 } else { -1.0 };
            let (mut x, mut z) = (207.0 * side, 750.0);
            if f < 30 {
                let e = ease(fe, 30.0);
                (x, z) = (207.0 * side * e, 1250.0 - 500.0 * e);
            }
            if let Some(e) = ex {
                x = side * (207.0 + 320.0 * e);
            }
            let m = obj_zyx([0.0, if k == 1 { -3.534_282_7 } else { -BAR_YAW }, 0.0], [x, -43.0, z]);
            let q = quad3(244.0, 306.0).map(|p| project(xf(&m, p)));
            let (now, was, n) = sd.look.portrait;
            let new = ease(n as f32, 12.0);
            for (r, a) in [(was, 1.0 - new), (now, if was.is_some() || n < 12 { new } else { 1.0 })] {
                let Some(r) = r.filter(|_| on[k] && a > 0.0) else { continue };
                // (EXTRA FIGHTERS: its own portrait, plain)
                if let Some(e) = r.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i)) {
                    draw(e.portrait.clone(), q, None, grey, a, false);
                    continue;
                }
                let img = ROSTER_IMG.get(r).copied().unwrap_or(0);
                // (P2's own pictures of three, drawn mirrored)
                let (img, flip) = match (k, img) {
                    (1, 14) => (24, true),
                    (1, 18) => (25, true),
                    (1, 12) => (26, true),
                    _ => (img, false),
                };
                let uv = if flip { [244.0, 0.5, 0.5, 306.0] } else { [0.5, 0.5, 244.0, 306.0] };
                draw(format!("t4/front/portraits_{img:02}.png"), q, Some(uv), grey, a, false);
            }
            if now.is_some_and(|r| r >= EXTRA_ROSTER) {
                continue;
            }
            let tint = now.filter(|_| on[k]).and_then(|r| SELECT_TINT.get(*ROSTER_IMG.get(r)?)).copied().unwrap_or([128.0; 3]);
            draw("t4/front/portraits_27.png".into(), q, Some([0.5, 0.5, 244.0, 306.0]), tint, ease(fe + 1.0, 30.0), true);
        }
        let page = grid_page(sides, on);
        // the grid's tiles (the frame 112:26 additive, the picture), scaled in from twice their size from frame 20
        let tk = fe - 20.0;
        if tk >= 0.0 {
            let (scale, alpha) = (2.0 - ease(tk, 16.0), ease(tk, 16.0) * fade_out);
            // (EXTRA FIGHTERS' page: `grid_page`)
            for c in 0..20 {
                draw("t4/front/f241_26.png".into(), tile(c, 54.0 * scale, 56.0 * scale), Some([0.5, 0.5, 54.0, 56.0]), grey, alpha, true);
                let lit = shown().any(|(_, sd)| sd.cell == page + c && sd.phase == 0);
                let flash = shown().filter(|(_, sd)| sd.cell == page + c).filter_map(|(_, sd)| sd.look.flash.filter(|&n| n < 60)).min();
                let col = flash.map_or(if lit { 168.0 } else { 128.0 }, |n| 192.0 + 64.0 * (3.0 * n as f32).to_radians().cos());
                let face = |file: String, uv: Option<[f32; 4]>| draw(file, tile(c, 48.0 * scale, 50.0 * scale), uv, [col; 3], alpha, false);
                if page > 0 {
                    if let Some(e) = self.extras.get(c) {
                        face(e.face.clone(), None);
                    }
                    continue;
                }
                let img = match CELL_ROSTER.get(c).copied().flatten() {
                    None => 25,
                    Some(r) if self.open & 1 << r == 0 => 24,
                    Some(r) => ROSTER_IMG.get(r).copied().unwrap_or(24),
                };
                face(format!("t4/front/f241_{img:02}.png"), Some([0.5, 0.5, 48.0, 50.0]));
            }
        }
        // the cursors' rings (72 breathing by 4, turning 5.625 degrees a frame) and their 1P / CPU marks
        let rings = f >= 36 && exit.is_none();
        for (k, sd) in shown().filter(|(_, sd)| rings && sd.phase == 0 && sd.cell / 20 * 20 == page) {
            let size = 72.0 + 4.0 * ((fe * 7.5).to_radians().sin() - 1.0);
            let spin = (fe * 5.625 + 60.0 * k as f32).to_radians();
            let [cx, cy] = cell_pos(sd.cell % 20);
            let m = mul4(&obj_zyx([0.0, 0.0, spin], [cx, cy, 0.0]), &grid());
            draw("t4/front/f239_00.png".into(), quad3(size, size).map(|p| project(xf(&m, p))), Some([0.5, 0.5, 72.0, 72.0]), RING_COL[k], 1.0, true);
            let c = project(xf(&mul4(&translate([cx, cy, 0.0]), &grid()), [0.0; 3]));
            let (mark, dy, w) = match k {
                0 => (8, -22.0, 40.0),
                _ if matches!(mode, Mode::Practice | Mode::Training) => (14, 22.0, 56.0),
                _ => (9, 22.0, 40.0),
            };
            draw(format!("t4/front/f239_{mark:02}.png"), rect(c[0] - w / 2.0, c[1] + dy - 9.5, c[0] + w / 2.0, c[1] + dy + 9.5), Some([0.0, 0.0, w, 19.0]), grey, 1.0, false);
        }
        // the name bars: 3D boxes turned 22.5 degrees, their gloss and shadow, then the name plates (file 240)
        if f >= 24 {
            let turn = 30.0f32.to_radians();
            let bars = shown().flat_map(|(k, sd)| {
                let (now, was, n) = sd.look.bar;
                let e = ease(n as f32, 12.0);
                [(k, was.filter(|_| n < 12), BAR_YAW + turn * e, 1.0 - e), (k, now, BAR_YAW - turn * (1.0 - e), e)]
            });
            for (k, r, yaw, a) in bars {
                let Some(r) = r else { continue };
                // (EXTRA FIGHTERS: Xiaoyu's purple bar, its name in the glyph font where the plate goes)
                // shortcut: no name plate picture of its own; upgrade when the converter writes one
                let extra = r.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i));
                let Some(img) = extra.map_or_else(|| ROSTER_IMG.get(r).copied(), |_| ROSTER_IMG.get(19).copied()) else { continue };
                let side = if k == 1 { -1.0 } else { 1.0 };
                let m = mul4(&translate([228.0 * side, 0.0, 0.0]), &obj_xyz([0.049_087, yaw * side, 0.0], [-432.0 * side, 172.0, 800.0]));
                let tint = SELECT_TINT.get(img).copied().unwrap_or(grey);
                let a = a * fade_out;
                for (n, fc) in FACES.iter().enumerate() {
                    let q = fc.map(|i| project(xf(&m, BOX[i])));
                    draw(format!("t4/front/f239_{}.png", if n == 0 || n == 5 { 10 } else { 11 }), q, Some([0.5, 0.5, 303.0, 38.0]), tint, a, false);
                }
                draw("t4/front/f239_12.png".into(), GLOSS.map(|p| project(xf(&m, p))), Some([0.5, 0.5, 303.0, 38.0]), tint, 0.3 * a, false);
                draw("t4/front/f239_13.png".into(), SHADOW.map(|p| project(xf(&m, p))), Some([0.5, 0.5, 166.0, 44.0]), grey, 0.75 * a, false);
                let plate = PLATE.map(|p| project(xf(&m, p)));
                match extra {
                    Some(e) => {
                        let [x, y] = plate.iter().fold([0.0; 2], |c, p| [c[0] + p[0] / 4.0, c[1] + p[1] / 4.0]);
                        glyphs(painter, v, art, root, &self.hud, &e.name, 23, (Some(x), y), 0.6, Color32::from_white_alpha((255.0 * a) as u8));
                    }
                    None => draw(format!("t4/front/f240_{img:02}.png"), plate, Some([0.5, 0.5, 183.0, 22.0]), grey, a, false),
                }
            }
        }
        // the HUD: the flare, CHOOSE YOUR FIGHTER and its bar fading in from frame 14
        let hud = if f >= 14 { ease(fe - 14.0, 30.0) * fade_out } else { 0.0 };
        if hud > 0.0 {
            draw("t4/front/f239_04.png".into(), rect(left, 0.0, right, 151.0), None, grey, 0.7 * hud, true);
            draw("t4/front/f239_07.png".into(), rect(116.0, 0.5, 524.0, 55.5), None, grey, hud, true);
            draw("t4/front/f239_06.png".into(), rect(left, 0.0, right, 56.0), None, grey, hud, true);
        }
        self.draw_join(painter, v, art, mode, f);
        // the timer: its shadow growing in, the seconds in the glyph font, mirrored faintly under
        let ps = ease(fe, 30.0);
        if ps > 0.0 {
            draw("t4/front/f239_13.png".into(), rect(320.0 - 84.0 * ps, 416.0 - 22.5 * ps, 320.0 + 84.0 * ps, 416.0 + 22.5 * ps), Some([0.0, 0.0, 168.0, 45.0]), grey, fade_out, false);
        }
        let g = &self.hud["banners"]["glyphs"];
        if let (true, Some(sheet)) = (f >= 30, g["palettes"][24].as_str()) {
            let secs = (1800u32.saturating_sub(f.saturating_sub(36)) / 60).min(99);
            for (k, d) in [secs / 10, secs % 10].into_iter().enumerate() {
                let i = 0x30 + d - 0x20;
                let (u, w) = ((i % 6) as f32 * 60.0, (i / 6) as f32 * 61.0);
                let x = 268.0 + 52.0 * k as f32;
                draw(sheet.to_string(), rect(x, 356.0, x + 60.0, 417.0), Some([u, w, u + 60.0, w + 61.0]), grey, fade_out, false);
                // (its reflection upside down, cut at the screen's foot)
                draw(sheet.to_string(), rect(x, 416.0, x + 60.0, 448.0), Some([u, w + 61.0, u + 60.0, w + 29.0]), grey, 0.35 * fade_out, false);
            }
        }
        if let Some(n) = exit {
            fill(painter, v, [0, 0, 0], n as f32 / 47.0);
        }
    }

    /// Scene 6's stage panel (PRACTICE; select.js's from file 113: P1 the picker) on its screen quads (the 3D panel
    /// projected): the glow, the area's preview (the last one sliding off it for 12 frames), its name and area's letter,
    /// the arrows pulsing over 32 frames, up / down against left / right (held once picked); RANDOM the stages in turn, a
    /// frame each.
    fn draw_stage_panel(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, pick: StagePick, frame: u32, alpha: f32) {
        type Q = [[f32; 2]; 4];
        const GLOW: Q = [[39.3, 277.2], [229.1, 298.7], [2.7, 403.7], [198.9, 442.0]];
        const PREVIEW: Q = [[41.9, 280.0], [226.1, 301.2], [6.8, 401.7], [197.0, 438.5]];
        const NAME: Q = [[44.5, 384.4], [165.2, 405.9], [39.0, 404.1], [160.4, 427.3]];
        const LETTER: Q = [[146.7, 399.6], [172.4, 404.2], [140.4, 426.5], [166.3, 431.5]];
        const LEFT: Q = [[14.3, 311.5], [46.2, 315.8], [-0.7, 362.4], [31.6, 367.9]];
        const RIGHT: Q = [[200.8, 336.9], [240.7, 342.4], [188.2, 394.4], [228.7, 401.3]];
        const UP: Q = [[119.9, 278.8], [143.4, 281.4], [116.0, 294.1], [139.6, 296.8]];
        const DOWN: Q = [[86.0, 410.9], [110.3, 415.4], [81.7, 427.7], [106.0, 432.6]];
        let (st, _, letter) = STAGES[shown_stage(pick.i, frame, &stages_open(self.progress.stages))];
        let part = |file: String, q: Q, [w, h]: [f32; 2], uv: [f32; 4], a: f32, blend: &str| quad(painter, v, art, &self.a.root, Some((&file, [w, h])), q, uv, [128.0; 3], a * alpha, blend);
        let pic = |file: String, q: Q, w: f32, h: f32, a: f32, blend: &str| part(file, q, [w, h], [0.0, 0.0, w, h], a, blend);
        pic("pictures/t4/select_panel_00.png".into(), GLOW, 256.0, 150.0, 1.0, "additive");
        pic(format!("pictures/t4/select_{st:02}_{}.png", pick.area), PREVIEW, 250.0, 144.0, 1.0, "alpha");
        let areas = pick.i != RANDOM_STAGE && AREAS[st] > 1;
        if let Some((i, area, way, n)) = pick.wipe {
            let t = (1.0 - (std::f32::consts::PI * n as f32 / 12.0).cos()) / 2.0;
            // (what is left of it on the preview, and the part of its picture there)
            let ([u0, u1, v0, v1], uv) = match way {
                Way::Left => ([0.0, 1.0 - t, 0.0, 1.0], [250.0 * t, 0.0, 250.0, 144.0]),
                Way::Right => ([t, 1.0, 0.0, 1.0], [0.0, 0.0, 250.0 * (1.0 - t), 144.0]),
                Way::Up => ([0.0, 1.0, 0.0, 1.0 - t], [0.0, 144.0 * t, 250.0, 144.0]),
                Way::Down => ([0.0, 1.0, t, 1.0], [0.0, 0.0, 250.0, 144.0 * (1.0 - t)]),
            };
            let mix = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let at = |u: f32, v: f32| mix(mix(PREVIEW[0], PREVIEW[1], u), mix(PREVIEW[2], PREVIEW[3], u), v);
            part(format!("pictures/t4/select_{:02}_{area}.png", STAGES[i].0), [at(u0, v0), at(u1, v0), at(u0, v1), at(u1, v1)], [250.0, 144.0], uv, 1.0, "alpha");
        } else {
            pic(format!("pictures/t4/name_{st:02}.png"), NAME, 160.0, 22.0, 1.0, "alpha");
            if areas {
                let (dx, dy) = ((NAME[1][0] - NAME[0][0]) / 160.0 * letter, (NAME[1][1] - NAME[0][1]) / 160.0 * letter);
                pic(format!("pictures/t4/select_panel_{}.png", 35 + pick.area), LETTER.map(|[x, y]| [x + dx, y + dy]), 32.0, 28.0, 1.0, "alpha");
            }
        }
        let t = if pick.set { 0.0 } else { 2.0 * std::f32::consts::PI * frame as f32 / 32.0 };
        let pulse = |s: f32| ((1.0 + s) / 2.0 + 0.25).min(1.0);
        let (a, b) = (pulse(t.sin()), pulse(-t.sin()));
        pic("pictures/t4/select_panel_38.png".into(), LEFT, 48.0, 61.0, a, "additive");
        // (the right arrow: the left one mirrored; the up one the down one turned over, each while there is an area that way)
        part("pictures/t4/select_panel_38.png".into(), RIGHT, [48.0, 61.0], [48.0, 0.0, 0.0, 61.0], a, "additive");
        if areas && pick.area > 0 {
            part("pictures/t4/select_panel_39.png".into(), UP, [32.0, 18.0], [0.0, 18.0, 32.0, 0.0], b, "additive");
        }
        if areas && pick.area + 1 < AREAS[st] {
            pic("pictures/t4/select_panel_39.png".into(), DOWN, 32.0, 18.0, b, "additive");
        }
    }

    fn ring(&self, painter: &egui::Painter, v: &art::Screen, art: &Art, cell: [f32; 2], spin: f32, k: usize) {
        let Some(pic) = self.a.select.pictures.first() else { return };
        let c = cell;
        let (s, co) = spin.sin_cos();
        let q = [[-40.0f32, -40.0f32], [40.0, -40.0], [-40.0, 40.0], [40.0, 40.0]].map(|[x, y]| [c[0] + x * co - y * s, c[1] + x * s + y * co]);
        let rgb = if k == 0 { [192.0, 64.0, 64.0] } else { [64.0, 64.0, 192.0] };
        quad(painter, v, art, &self.a.root, Some((&pic.file, pic.size)), q, [0.0, 0.0, 80.0, 80.0], rgb, 1.0, "additive");
    }

    fn draw_vs(&self, painter: &egui::Painter, v: &art::Screen, art: &Art) {
        let Screen::Vs { rosters, frame, .. } = &self.screen else { return };
        let f = *frame as f32;
        let d = &self.a.vs;
        let ease = |a: f32, n: f32| {
            if f <= a {
                0.0
            } else if f >= a + n {
                1.0
            } else {
                (1.0 - (std::f32::consts::PI * (f - a) / n).cos()) / 2.0
            }
        };
        let lin = |a: f32, n: f32| ((f - a) / n).clamp(0.0, 1.0);
        let pic = |k: usize| -> Option<(String, [f32; 2])> {
            let p = &d["pictures"][k];
            Some((p["file"].as_str()?.to_string(), [p["size"][0].as_f64()? as f32, p["size"][1].as_f64()? as f32]))
        };
        // (a wide window: the screen-wide bands stretched to its sides)
        let wide = if self.wide { stretch(painter, v) } else { 1.0 };
        // 0x24F450: a picture centred at (x, y), scaled, blended
        let spr = |k: usize, x: f32, y: f32, sx: f32, a: f32, blend: &str, flip_v: bool| {
            let Some((file, [w, h])) = pic(k) else { return };
            let (x, sx) = if w * sx >= 640.0 { (320.0 + (x - 320.0) * wide, sx * wide) } else { (x, sx) };
            let (hw, hh) = (w * sx / 2.0, h / 2.0);
            let uv = if flip_v { [0.0, h, w, 0.0] } else { [0.0, 0.0, w, h] };
            quad(painter, v, art, &self.a.root, Some((&file, [w, h])), [[x - hw, y - hh], [x + hw, y - hh], [x - hw, y + hh], [x + hw, y + hh]], uv, [128.0; 3], a, blend);
        };
        let kc = ease(0.0, 40.0);
        spr(1, 320.0, -80.0 + 160.0 * kc, 1.0, kc, "alpha", false);
        spr(2, 320.0, 525.0 - 160.0 * kc, 1.0, kc, "alpha", false);
        let card = self.force.as_ref().filter(|_| self.picked.as_ref().is_some_and(|c| c.mode == Mode::Force));
        // (no glow band behind TEKKEN FORCE's card: PCSX2 t4force1 clear1)
        if f >= 70.0 && card.is_none() {
            let a = if f < 86.0 { lin(70.0, 16.0) } else { 0.75 + 0.25 * (std::f32::consts::TAU * (f - 86.0) / 128.0).cos() };
            spr(11, 320.0, 247.0, 1.0, a, "additive", false);
        }
        // TEKKEN FORCE's card (0x1F8E30) where the portraits are: from frame 31 the frame in from the right, X = (cos t + 1)
        // / 2 x 1000 (t pi / 30 a frame); from 57 the stage's picture in over 20 frames as Z 783 to 683 (0x1F8148: 424 x
        // 240 about Y -8; PCSX2 t4force1 clear1: 421 x 241 at 110, 96, so 686.24 both ways), the frame additive; from 77
        // the frame's pulse (cos(pi / 2 + k pi / 64) + 1) / 2 + 0.5
        if let (Some(r), true) = (card, f >= 31.0) {
            let x = (((f - 31.0).min(30.0) * std::f32::consts::PI / 30.0).cos() + 1.0) / 2.0 * 1000.0;
            let k2 = ease(57.0, 20.0);
            let z = 783.0 - 100.0 * k2;
            let q = [[-212.0f32, -120.0f32], [212.0, -120.0], [-212.0, 120.0], [212.0, 120.0]].map(|[lx, ly]| [320.0 + 686.24 * (x + lx) / z, 224.0 + 686.24 * (ly - 8.0) / z]);
            let pulse = if f >= 77.0 { (((std::f32::consts::FRAC_PI_2 + (f - 77.0) * std::f32::consts::PI / 64.0).cos() + 1.0) / 2.0 + 0.5).min(1.0) } else { 1.0 };
            for (k, a, blend) in [(r.stage.min(3), k2, "alpha"), (4, pulse, "additive")] {
                let p = &d["force"][k];
                if let (Some(file), Some(w), Some(h)) = (p["file"].as_str(), p["size"][0].as_f64(), p["size"][1].as_f64()) {
                    quad(painter, v, art, &self.a.root, Some((file, [w as f32, h as f32])), q, [0.0, 0.0, w as f32, h as f32], [128.0; 3], a, blend);
                }
            }
        }
        // the portraits (the select's projection: sx = 320 + 686.24 X / Z, sy = 224 + 640.49 Y / Z), turned and faded in
        for (i, &r) in rosters.iter().enumerate().filter(|_| card.is_none()) {
            let p = d["pic_of_roster"][r].as_i64().unwrap_or(0).max(0) as usize;
            let alt = (i == 1).then(|| [(14, 24), (18, 25), (12, 26)].iter().find(|x| x.0 == p).map(|x| x.1)).flatten();
            // (EXTRA FIGHTERS: its own portrait, whole)
            let extra = r.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i));
            let Some(file) = extra.map(|e| e.portrait.as_str()).or(d["portraits"][alt.unwrap_or(p)]["file"].as_str()) else { continue };
            let s = if i == 0 { -1.0 } else { 1.0 };
            let x = -s * 522.0 + s * (522.0 + 178.0) * ease(31.0, 30.0);
            let k2 = ease(57.0, 20.0);
            let z = 783.0 + (683.0 - 783.0) * k2;
            // (0.3927: 0x1DF620's turn, pi / 8)
            let yaw = -s * std::f32::consts::FRAC_PI_8 * k2;
            let a = lin(57.0, 20.0);
            if a <= 0.0 {
                continue;
            }
            let (c, sn) = (yaw.cos(), yaw.sin());
            let q = [[-122.0f32, -153.0f32], [122.0, -153.0], [-122.0, 153.0], [122.0, 153.0]].map(|[lx, ly]| {
                let (vx, vy, vz) = (x + lx * c, -8.0 + ly, z + lx * sn);
                [320.0 + 686.24 * vx / vz, 224.0 + 640.49 * vy / vz]
            });
            // (P2's portrait and frame show mirrored, PCSX2: Paul faces left, the frame's cut corner top left; its own
            // pictures for 12 / 14 / 18, U-flipped by their flag, so show unmirrored)
            let uv = if (i == 1) != alt.is_some() { [248.0, 0.0, 0.0, 307.0] } else { [0.0, 0.0, 248.0, 307.0] };
            quad(painter, v, art, &self.a.root, Some((file, [248.0, 307.0])), q, uv, [128.0; 3], a, "alpha");
            if let Some(glow) = d["portraits"][27]["file"].as_str().filter(|_| extra.is_none()) {
                let t = d["tint"][p].as_array().map_or([128.0; 3], |t| [0, 1, 2].map(|k| t.get(k).and_then(Value::as_f64).unwrap_or(128.0) as f32));
                quad(painter, v, art, &self.a.root, Some((glow, [248.0, 307.0])), q, uv, t, a, "additive");
            }
        }
        // the lightning, then the bars and text strips, V / S and the logo over it (PCSX2: the strip's words and the
        // logo stay unlit by it)
        if f >= 86.0 {
            spr(3, 320.0, 408.0, 1.0, 1.0, "additive", false);
        }
        let kb = ease(1.0, 40.0);
        if f >= 1.0 {
            spr(0, -320.0 + 640.0 * kb, 26.0, 40.0, 1.0, "additive", true);
            spr(0, 960.0 - 640.0 * kb, 406.0, 40.0, 1.0, "additive", false);
            spr(5, -256.0 + 576.0 * kb, 26.0, 1.0, 1.0, "alpha", false);
            spr(6, 852.0 - 620.0 * kb, 406.0, 1.0, 1.0, "alpha", false);
        }
        let kv = lin(61.0, 25.0);
        if kv > 0.0 {
            // (TEKKEN FORCE: no V / S, 0x1F9CE8 skipped)
            if card.is_none() {
                spr(9, 277.0, 224.0, 1.0, kv, "additive", false);
                spr(10, 277.0, 224.0, 1.0, kv, "alpha", false);
                spr(7, 380.0, 224.0, 1.0, kv, "additive", false);
                spr(8, 380.0, 224.0, 1.0, kv, "alpha", false);
            }
            spr(4, 545.0, 406.0, 1.0, kv, "alpha", false);
        }
        // TEAM BATTLE: each team's members small at the bottom with the VS (PCSX2 t4eng28: P1's from x 37, the CPU's from
        // 429, 43 apart, 346-389 down; the one fighting framed red, a CPU member not met yet "?")
        if let Some((l, t)) = self.ladder.as_ref().and_then(|l| Some((l, l.team.as_ref()?))).filter(|_| kv > 0.0) {
            let cpu: Vec<usize> = l.fights.iter().map(|f| f.0).collect();
            for (k, (list, now)) in [(&t.members, t.beaten), (&cpu, l.at)].into_iter().enumerate() {
                let x0 = if k == self.side { 37.0 } else { 429.0 };
                for (j, &r) in list.iter().enumerate() {
                    let x = x0 + 43.0 * j as f32;
                    let met = k == 0 || j <= l.at;
                    let edge = if j == now { Color32::from_rgba_unmultiplied(230, 40, 40, (255.0 * kv) as u8) } else { Color32::from_white_alpha((200.0 * kv) as u8) };
                    painter.rect_filled(egui::Rect::from_min_max(at(v, x - 1.5, 344.5), at(v, x + 41.5, 390.5)), 0.0, edge);
                    let place = [x, 346.0, x + 40.0, 389.0];
                    match r.checked_sub(EXTRA_ROSTER).and_then(|i| self.extras.get(i)).filter(|_| met) {
                        Some(e) => picture(painter, v, art, &self.a.root, &e.face, place, 128.0),
                        None => {
                            let pic = if met { 3 + CELL_ROSTER.iter().position(|&c| c == Some(r)).unwrap_or(9) as i32 } else { 23 };
                            sprite_picture(painter, v, art, &self.a.root, &self.a.select, pic, place);
                        }
                    }
                }
            }
        }
        // the white flash (then black: [`Self::draw_fade`])
        let white = if f < 81.0 {
            0.0
        } else if f < 86.0 {
            lin(81.0, 5.0)
        } else {
            1.0 - lin(86.0, 20.0)
        };
        fill(painter, v, [255, 255, 255], white);
    }

    /// The VS screen's black as it is left, over 16 frames: over its title too (0x251898, after the texts).
    pub fn draw_fade(&self, painter: &egui::Painter, v: &art::Screen) {
        if let Screen::Vs { leave: Some(n), .. } = self.screen {
            fill(painter, v, [0, 0, 0], n as f32 / 16.0);
        }
    }

    /// The texts in the fight UI's banner font (0x22BAF8's printf): the VS screen's title (VS BATTLE and the session's
    /// match, PCSX2: "1" under it; ARCADE's STAGE n, FINAL STAGE), CONTINUE? with its count, GAME OVER (palettes 18 /
    /// 20).
    pub fn banners(&self) -> Vec<tekken::t4::Banner> {
        let line = |text: String, palette: usize, kind: u32, y: f32| tekken::t4::Banner { text, palette, kind, x: None, y, s0: 1.0, hold: 1000, age: 8 };
        match self.screen {
            Screen::Vs { .. } => match (self.picked.as_ref().map(|c| c.mode), self.ladder.as_ref()) {
                // (TEKKEN FORCE's card and the attract demo's: no title, 0x1DF688, PCSX2 t4eng7)
                (Some(Mode::Force | Mode::Demo), _) => Vec::new(),
                // (PCSX2: SURVIVAL's FIGHT n where ARCADE has its stage; TEAM BATTLE's BATTLE and its number as VS BATTLE's)
                (Some(Mode::Survival), Some(l)) => vec![line(format!("FIGHT {}", l.at + 1), 6, 2, 44.0)],
                // (PCSX2 t4eng28: TRAINING)
                (Some(Mode::Training), _) => vec![line("TRAINING".into(), 6, 2, 44.0)],
                // (0x1DF844)
                (Some(Mode::Practice), _) => vec![line("PRACTICE".into(), 6, 2, 44.0)],
                (Some(Mode::Team), Some(l)) => {
                    let n = l.team.as_ref().map_or(0, |t| t.battles.len()) + 1;
                    vec![line("BATTLE".into(), 6, 2, 44.0), line(n.to_string(), 6, 3, 70.0)]
                }
                // (0x1DF6E4: no title over a challenger's match)
                (Some(Mode::Arcade), Some(l)) if l.rival.is_some() => Vec::new(),
                (Some(m), Some(l)) if m.ladder() && l.at + 1 == l.fights.len() => vec![line("FINAL STAGE".into(), 6, 2, 44.0)],
                (Some(m), Some(l)) if m.ladder() => vec![line(format!("STAGE {}", l.at + 1), 6, 2, 44.0)],
                _ => vec![line("VS BATTLE".into(), 6, 2, 44.0), line((self.wins.iter().sum::<u32>() + 1).to_string(), 6, 3, 70.0)],
            },
            // (PCSX2: one big line in gold, GAME OVER in red and gold, over the stage with the loser down)
            Screen::Continue { count, over: None } => vec![line(format!("CONTINUE? {}", (count / 110 + 1).min(9)), 18, 3, 190.0)],
            Screen::Continue { .. } => vec![line("GAME OVER".into(), 20, 3, 190.0)],
            // (0x1E07B8: printf 0x22C478 type 2, palette 0x16, centred, y 209)
            Screen::Challenger { .. } => vec![line("A NEW CHALLENGER!!".into(), 22, 2, 209.0)],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The select's looks: the first portrait fades in at frame 30, a move fades it over the last one and turns the bar for
    /// 12 frames, the random cell's change at once with no bar, a pick sets the bar at once and flashes the tile 60 frames.
    #[test]
    fn the_selects_portraits_and_bars_change_over() {
        let mut l = SideLook::default();
        (0..30).for_each(|f| l.step(f, 14, false, false));
        assert_eq!((l.portrait.0, l.bar), (None, (Some(14), None, 5)));
        l.step(30, 14, false, false);
        assert_eq!(l.portrait, (Some(14), None, 0));
        (31..60).for_each(|f| l.step(f, 14, false, false));
        l.step(60, 0, false, false);
        assert_eq!((l.portrait, l.bar), ((Some(0), Some(14), 0), (Some(0), Some(14), 0)));
        (61..80).for_each(|f| l.step(f, 0, false, false));
        assert_eq!((l.portrait.2, l.bar.2, l.flash), (12, 12, None));
        l.step(80, 7, true, false);
        assert_eq!((l.portrait, l.bar), ((Some(7), None, 12), (None, Some(0), 0)));
        l.step(81, 8, true, true);
        assert_eq!((l.portrait, l.bar, l.flash), ((Some(8), None, 12), (Some(8), None, 12), Some(0)));
        (82..200).for_each(|f| l.step(f, 8, true, true));
        assert_eq!(l.flash, Some(60));
        l.step(200, 8, false, false);
        assert_eq!(l.flash, None);
    }

    #[test]
    fn survival_carries_health_by_the_fights_length() {
        let points = |h: f64| (h * 65536.0) as i32;
        let (full, team) = (Mode::Survival.full_exact(), Mode::Team.full_exact());
        assert_eq!([full, team], [points(184.8), points(224.4)]);
        assert_eq!([Mode::Survival, Mode::Team, Mode::Force, Mode::Vs].map(Mode::full_health), [185, 225, 264, 165]);
        // (PCSX2 t4eng24 surv, whole points shown: 60 of 184 after a 4 s fight -> 140)
        assert_eq!(survival_carry(exact(full, 60), full, 240) >> 16, 140);
        // (PCSX2 t4eng28: TEAM BATTLE's winner at 150 of 224 starts battle 2 at 164)
        assert_eq!(team_carry(points(150.4), team) >> 16, 164);
        assert_eq!(team_carry(points(214.4), team), team);
        assert_eq!(survival_carry(points(170.8), full, 100), full);
        for (frames, k) in [(2100, 27), (1999, 27), (1799, 36)] {
            assert_eq!(survival_carry(points(60.0), full, frames), points(60.0) + (full >> 8) * k);
        }
        // (0.8 left is not a K.O., nothing left is)
        assert_eq!([exact(full, 1), exact(full, 0)], [points(0.8), 0]);
    }

    #[test]
    fn the_selects_count_takes_what_is_left_and_the_loser_picks_the_stage() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        f.boot = BOOT;
        let rest = |f: &mut Front, n| (0..n).for_each(|_| f.step([Pad::default(); 2], false));
        let stage = |f: &Front| if let Screen::Select { stage, .. } = &f.screen { *stage } else { None };
        f.select(Mode::Vs, [10, 10]);
        rest(&mut f, 1776);
        assert!(matches!(&f.screen, Screen::Select { sides, .. } if sides.iter().all(|s| s.pick.is_none())), "the count is not out yet");
        rest(&mut f, 1);
        // (both on Paul: never the same costume)
        let Screen::Select { sides, .. } = &f.screen else { panic!("expected select") };
        assert!(sides[0].pick.is_some() && sides[0].pick != sides[1].pick);

        // P1 won: P2 picks, past the last stage to the first, its area B, not above A
        f.streak = (0, 1);
        f.select(Mode::Vs, [10, 9]);
        rest(&mut f, 40);
        for _ in 0..2 {
            f.step([Pad { buttons: 1, ..Pad::default() }; 2], false);
            rest(&mut f, 1);
        }
        assert_eq!(stage(&f).map(|s| s.i), Some(RANDOM_STAGE));
        let by = |f: &mut Front, k: usize, p: Pad| {
            let mut pads = [Pad::default(); 2];
            pads[k] = p;
            f.step(pads, false);
            rest(f, 1);
        };
        by(&mut f, 0, Pad { right: true, ..Pad::default() });
        assert_eq!(stage(&f).map(|s| s.i), Some(RANDOM_STAGE), "not P1's to pick");
        by(&mut f, 1, Pad { right: true, ..Pad::default() });
        by(&mut f, 1, Pad { down: true, ..Pad::default() });
        by(&mut f, 1, Pad { down: true, ..Pad::default() });
        by(&mut f, 1, Pad { down: true, ..Pad::default() });
        assert_eq!(stage(&f).map(|s| (s.i, s.area)), Some((0, 2)));
        by(&mut f, 1, Pad { up: true, ..Pad::default() });
        by(&mut f, 1, Pad { buttons: 1, ..Pad::default() });
        rest(&mut f, 48);
        assert_eq!(f.picked.take().map(|c| (c.stage, c.area)), Some((200, Some(1))));
    }

    #[test]
    fn stories_open_their_own_rewards() {
        let mut p = Progress::default();
        // Steve: STATUE and Bryan's.. (0x310768's third); again: nothing new; Christie: Eddy and the next reward
        p.story_clear(0);
        assert_eq!((p.stages, p.earned, p.given), (1 << STATUE, REWARDS[2], 1 << 2));
        p.story_clear(0);
        assert_eq!((p.earned, p.given), (REWARDS[2], 1 << 2));
        p.story_clear(3);
        assert_eq!((p.earned, p.given), (REWARDS[2] | 1 << 22 | REWARDS[0], 0b101));
        // (Hwoarang's own is given already: the next one)
        p.story_clear(4);
        assert_eq!(p.given, 0b111);
        // Eddy and Miharu before they are earned: the cell's own costumes
        assert_eq!(LocalPick::new(3, 2).within(START), LocalPick::new(3, 1));
        assert_eq!(LocalPick::new(19, 4).within(START), LocalPick::new(19, 3));
        assert_eq!(LocalPick::new(3, 2).within(START | p.earned).roster, 22);
        // no pick turns into itself
        for r in 0..21 {
            for b in 1..=4 {
                let pick = LocalPick::new(r, b);
                let early = pick.within(START);
                assert!(pick.next(u32::MAX) != pick && early.next(START) != early, "{r} {b}");
            }
        }
    }

    #[test]
    fn a_first_clear_opens_the_next_reward() {
        let mut p = Progress::default();
        // Paul (roster 18) clears: Jin; again: nothing; King (9): Violet; Miharu (23) is Xiaoyu's block (7): Nina
        assert!(p.clear(18) && p.earned == 1 << 6);
        assert!(!p.clear(18) && p.earned == 1 << 6);
        assert!(p.clear(9) && p.earned == 1 << 6 | 1 << 21);
        assert!(p.clear(23) && !p.clear(19) && p.earned & 1 << 17 != 0);
        // nine clears give all nine; a tenth character, nothing more
        for r in [0, 1, 3, 4, 8, 12, 20] {
            p.clear(r);
        }
        assert_eq!(p.given, 0x1FF);
        assert_eq!(START | p.earned, (1 << 24) - 1 - (1 << 22) - (1 << 23));
    }

    #[test]
    fn survival_records_rank_a_run_as_pcsx2() {
        // (PCSX2 t4eng27: Kazuya's records set to 0 wins, a won fight shows 1ST; a fresh save's are all 7)
        let mut p = Progress { survival: vec![(14, 0); 20], ..Progress::default() };
        assert_eq!(p.survival_place(8, 0), None);
        assert_eq!(p.survival_place(8, 1), Some(0));
        assert_eq!(rank_label(0), " 1ST");
        assert_eq!(rank_label(12), "13TH");
        assert_eq!(p.survival_record(8, 1), Some(0));
        assert_eq!(p.survival_place(8, 1), Some(1));
        assert_eq!(Progress::default().survival_place(8, 7), None);
        assert_eq!(Progress::default().survival_place(8, 8), Some(0));
    }

    #[test]
    fn a_fresh_save_opens_every_fighter() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        // (every cell open, each its fighter; Lee's cell is Violet's block, Combot's needs a pack of format 34)
        assert!((0..CELL_ROSTER.len()).all(|c| !locked(f.open, c)));
        for c in 0..CELL_ROSTER.len() {
            assert!(f.fighters.get(roster_of(&f.fighters, f.open, c, 0)).copied().flatten().is_some(), "cell {c} has no fighter");
        }
        // (RANDOM goes round them all; RP / RK on Lee's, Kuma's, Christie's and Xiaoyu's cells: Violet, Panda, Eddy,
        // Miharu, each its block's fighter, dressed by its button)
        let random: std::collections::BTreeSet<usize> = (0..19 * 3).map(|t| roster_of(&f.fighters, f.open, RANDOM_CELL, t)).collect();
        assert_eq!(random.len(), 19);
        assert_eq!([(13, 2), (10, 4), (3, 2), (19, 4), (19, 1)].map(|(r, b)| dressed(r, b)), [21, 11, 22, 23, 19]);
        assert!(DRESSED.iter().all(|d| f.fighters[d.0].is_some() && f.fighters[d.0] == f.fighters[d.1]));
        assert_eq!((0..ROSTER.len()).filter(|&r| f.open & 1 << r != 0).count(), 24);
    }

    #[test]
    fn survival_draws_stages_and_opponents_by_its_rule() {
        // (0x1E88E8 / 0x1E86F8: stages 0-5 for the first four fights, then 0-9, none of the last four; no block of the
        // last four again; PCSX2's run: 1 2 4 5 9 0 6 3 5 4 7 1 2 9 3)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        let mut fights = Vec::new();
        for _ in 0..40 {
            let (opp, st) = f.survival_fight(&fights);
            let recent = &fights[fights.len().saturating_sub(4)..];
            assert!(st < if fights.len() > 3 { 10 } else { 6 });
            assert!(!recent.iter().any(|x: &(usize, usize)| x.1 == st || BLOCK.get(x.0) == BLOCK.get(opp)));
            fights.push((opp, st));
        }
    }

    #[test]
    fn force_labels_fit_the_current_aspect() {
        assert_eq!(force_label_side(1.0, 520.0, 155.0, 4.0 / 3.0), -1.0);
        assert_eq!(force_label_side(-1.0, 120.0, 155.0, 4.0 / 3.0), 1.0);
        assert_eq!(force_label_side(1.0, 520.0, 155.0, 16.0 / 9.0), 1.0);
        assert_eq!(force_label_side(-1.0, 120.0, 155.0, 16.0 / 9.0), -1.0);
    }

    /// The fights' pause (0x1A9610): each mode's rows, the cursor kept, DIFFICULTY LEVEL round its five, RETURN TO MODE
    /// SELECT asked with NO first, START over from any page.
    #[test]
    fn the_fight_pause() {
        let Ok(pack) = std::env::var("OK_T4_PACK") else { return };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        let none = Pad::default();
        let (down, right, left) = (Pad { down: true, ..none }, Pad { right: true, ..none }, Pad { left: true, ..none });
        let (circle, start) = (Pad { buttons: 8, ..none }, Pad { start: true, ..none });
        let open = |f: &mut Front, mode, cpu| {
            f.open_pause(Vec::new(), None, mode, cpu);
            (0..=PAUSE_INTRO).for_each(|_| assert_eq!(f.step_pause([none; 2]), None));
        };
        let press = |f: &mut Front, p: Pad| {
            let out = f.step_pause([p, none]);
            out.or_else(|| f.step_pause([none; 2]))
        };
        let row = |f: &Front| f.pause.as_ref().map(|p| p.cursor);
        for (mode, cpu, rows) in [
            (Mode::Arcade, true, &FIGHT_ROWS[..]),
            (Mode::Practice, true, &ALL_ROWS),
            (Mode::Story, true, &FIGHT_ROWS),
            (Mode::Vs, false, &TRAINING_ROWS),
            (Mode::Survival, true, &TRAINING_ROWS),
            (Mode::Force, true, &FORCE_PAUSE),
        ] {
            open(&mut f, mode, cpu);
            assert_eq!(f.pause.as_ref().map(|p| p.shown), Some(rows));
            assert_eq!(press(&mut f, start), Some(PauseAction::Resume));
        }
        // no input in the intro
        f.open_pause(Vec::new(), None, Mode::Practice, true);
        assert_eq!((press(&mut f, down), row(&f)), (None, Some(0)));
        f.open_pause(Vec::new(), None, Mode::Arcade, true);
        assert_eq!((press(&mut f, down), row(&f)), (None, Some(1)));
        (0..PAUSE_INTRO).for_each(|_| assert_eq!(f.step_pause([none; 2]), None));
        press(&mut f, down);
        press(&mut f, down);
        assert_eq!(row(&f), Some(11));
        let d = f.progress.difficulty;
        press(&mut f, left);
        assert_eq!(f.progress.difficulty, (d + 4) % 5);
        (0..5).for_each(|_| assert_eq!(press(&mut f, right), None));
        assert_eq!(f.cpu_level(Mode::Arcade).difficulty, (d + 4) % 5);
        assert_eq!(press(&mut f, start), Some(PauseAction::Resume));
        open(&mut f, Mode::Arcade, true);
        assert_eq!(row(&f), Some(11), "the row kept");
        press(&mut f, down);
        press(&mut f, down);
        press(&mut f, circle);
        assert_eq!(f.pause.as_ref().map(|p| p.ask), Some(Some(false)));
        assert_eq!((press(&mut f, circle), f.pause.as_ref().map(|p| p.ask)), (None, Some(None)), "NO");
        press(&mut f, circle);
        press(&mut f, left);
        assert_eq!(press(&mut f, circle), Some(PauseAction::ModeSelect));
        f.quit_run();
        open(&mut f, Mode::Force, true);
        assert_eq!(row(&f), Some(1), "from RETURN back to the first");
        press(&mut f, down);
        press(&mut f, circle);
        assert!(f.pause.as_ref().is_some_and(|p| p.how));
        assert_eq!(press(&mut f, start), Some(PauseAction::Resume));
    }

    /// PRACTICE's three modes (0x1BEA10): their rows, CPU LEVEL and INTERVAL in the dummy setting's place, the moves
    /// DEFENSIVE TRAINING picks from the dummy's COMMAND LIST, CHARACTER SELECT asked with NO first.
    #[test]
    fn practices_modes() {
        let Some(root) = std::env::var_os("OK_T4_PACK") else { return };
        let mut f = Front::load(&Path::new(&root).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        let none = Pad::default();
        let (down, up, right, left) = (Pad { down: true, ..none }, Pad { up: true, ..none }, Pad { right: true, ..none }, Pad { left: true, ..none });
        let (square, cross) = (Pad { buttons: 1, ..none }, Pad { buttons: 4, ..none });
        f.open_pause(Vec::new(), None, Mode::Practice, true);
        f.pause.as_mut().unwrap().dummy = (vec![Default::default(); 3], None, vec![4, 7, 9]);
        (0..=PAUSE_INTRO).for_each(|_| assert_eq!(f.step_pause([none; 2]), None));
        let press = |f: &mut Front, p: Pad| {
            let out = f.step_pause([p, none]);
            out.or_else(|| f.step_pause([none; 2]))
        };
        let shown = |f: &Front| f.pause.as_ref().map(|p| p.shown.len());
        press(&mut f, right);
        assert_eq!((f.training.mode, shown(&f)), (1, Some(8)));
        (0..3).for_each(|_| assert_eq!(press(&mut f, down), None));
        press(&mut f, right);
        assert_eq!((f.training.level, f.training.cpu().difficulty, f.training.cpu().stage, f.practice[0]), (2, 1, 5, 0));
        (0..3).for_each(|_| assert_eq!(press(&mut f, up), None));
        press(&mut f, right);
        assert_eq!((f.training.mode, shown(&f)), (2, Some(9)));
        (0..2).for_each(|_| assert_eq!(press(&mut f, down), None));
        press(&mut f, square);
        press(&mut f, cross);
        press(&mut f, down);
        press(&mut f, cross);
        assert_eq!(f.training.picked, [4, 7]);
        press(&mut f, cross);
        assert_eq!(f.training.picked, [4]);
        press(&mut f, square);
        (0..=PAUSE_INTRO).for_each(|_| assert_eq!(f.step_pause([none; 2]), None));
        press(&mut f, down);
        press(&mut f, left);
        assert_eq!((f.training.interval, f.practice[0]), (0, 0));
        (0..4).for_each(|_| assert_eq!(press(&mut f, down), None));
        assert_eq!((press(&mut f, square), press(&mut f, square)), (None, None), "NO");
        press(&mut f, square);
        press(&mut f, left);
        assert_eq!(press(&mut f, square), Some(PauseAction::CharacterSelect));
        f.training.begin();
        assert_eq!((f.training.mode, f.training.level, f.training.interval, f.training.picked.len()), (0, 2, 1, 0));
    }

    /// PRACTICE's COMMAND LIST's personal combos (0x1AB91C): SELECT records, cross plays a recorded one and closes no
    /// row's list, triangle tells how; the save holds one a slot.
    #[test]
    fn personal_combos() {
        let Some(root) = std::env::var_os("OK_T4_PACK") else { return };
        let mut f = Front::load(&Path::new(&root).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        let none = Pad::default();
        let (down, square, triangle, cross) = (Pad { down: true, ..none }, Pad { buttons: 1, ..none }, Pad { buttons: 2, ..none }, Pad { buttons: 4, ..none });
        f.progress.keep_combo(Combo { character: 14, slot: 1, ..Combo::default() });
        f.progress.keep_combo(Combo { character: 14, slot: 1, at: 60, ..Combo::default() });
        assert_eq!(f.progress.combos.len(), 1);
        f.open_pause(vec![Default::default()], None, Mode::Practice, true);
        let p = f.pause.as_mut().unwrap();
        (p.demos, p.list) = (vec![None], Some(0));
        (0..2).for_each(|_| p.show_combos(&f.progress.combos, 14));
        assert_eq!((p.rows.len(), p.rows[2].1.as_str(), p.rows[3].1.as_str()), (4, "01/01/70 00:01", "Not registered"));
        f.step_pause([none; 2]);
        let press = |f: &mut Front, p: Pad| {
            let out = f.step_pause([p, none]);
            out.or_else(|| f.step_pause([none; 2]))
        };
        let open = |f: &Front| f.pause.as_ref().is_some_and(|p| p.list.is_some());
        assert!(press(&mut f, cross).is_none() && open(&f), "no demonstration, and the list stays");
        press(&mut f, down);
        assert!(press(&mut f, cross).is_none() && open(&f), "nothing recorded");
        press(&mut f, down);
        assert_eq!(press(&mut f, cross), Some(PauseAction::Play(1)));
        press(&mut f, triangle);
        assert!(f.pause.as_ref().unwrap().told && press(&mut f, square).is_none() && f.pause.as_ref().unwrap().told);
        press(&mut f, triangle);
        assert!(!f.pause.as_ref().unwrap().told && open(&f));
        f.select = true;
        assert_eq!(f.step_pause([none; 2]), Some(PauseAction::Record(1)));
        f.select = false;
        press(&mut f, square);
        assert!(!open(&f));
        // (in the save at once, and as it was once read again)
        let new = Combo { character: 14, slot: 2, at: 120, runs: vec![(0, 5), (0x80, 3)] };
        f.keep_combo(new.clone());
        let kept: Progress = serde_json::from_str(&serde_json::to_string(&f.written().expect("to write")).unwrap()).unwrap();
        assert!(kept.combos.len() == 2 && kept.combos.contains(&new));
    }

    /// Each portrait of the records scene has its own fighter's name plate (the plates' order as their pictures read).
    #[test]
    fn records_name_plates_are_their_portraits() {
        let plates = "PAUL LAW LEI KING YOSHIMITSU NINA HWOARANG XIAOYU CHRISTIE JIN JULIA KUMA BRYAN HEIHACHI KAZUYA LEE STEVE MARDUK COMBOT PANDA VIOLET EDDY MIHARU";
        let plates: Vec<&str> = plates.split(' ').collect();
        for (face, &n) in RECORD_FACES.iter().zip(&FACE_NAME) {
            assert_eq!(plates.get(n).unwrap_or(&"FORCE"), face);
        }
        assert_eq!(plates.len(), NAME_LEFT.len());
    }

    #[test]
    fn force_without_credits_returns_to_records() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.force_begin(14, 1, 3);
        assert_eq!(f.fighter_name(13), Some("HEIHACHI"));
        let expected = f.force.as_ref().unwrap().player;
        f.a.ending = Default::default();
        f.screen = Screen::ForceAll { place: Some(0), frame: 40, leave: None };
        // (START: the lines at once; START again: on, after the black)
        let start = Pad { start: true, ..Pad::default() };
        for pad in [start, Pad::default(), start] {
            f.step([pad, Pad::default()], true);
            assert!(matches!(f.screen, Screen::ForceAll { frame: FORCE_TOTAL.., .. }));
        }
        assert_eq!(f.music_out(), Some(30));
        (0..FORCE_LEAVE).for_each(|_| f.step([Pad::default(); 2], true));
        assert!(matches!(f.screen, Screen::Records { player, place: Some(0), entry: Some(_), page: FORCE_PAGE, .. } if player == expected));
        assert!(f.force.is_none());
    }

    #[test]
    fn force_runs_four_stages_with_their_bosses_then_its_records() {
        // (PCSX2 t4force1: Kuma, Kazuya, Heihachi after the first stage's drawn boss; STAGE 1 CLEAR's 91 s and 231 of 264
        // as 9100 and 8700; a lost stage's CONTINUE? and START play it again from 0)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        let c = f.force_begin(14, 1, 0);
        assert!(c.stage == 212 && FORCE_POOL.contains(&c.fighters[1]));
        let first = ROSTER[f.roster(c.fighters[1])];
        f.force_cast(Some("Left Jab".into()), vec![("Force Trainee".into(), None), ("Force Trainee".into(), Some("Right Jab".into()))]);
        f.force_over(true, 11541, (91 * 60 + 30, 231, 264, [30, 7, 4, 0, 0]));
        let Screen::ForceClear { left, .. } = f.screen else { panic!("STAGE 1 CLEAR") };
        assert_eq!(left, [91, 87, 30, 7, 4, 0, 0]);
        assert_eq!(f.force_carry().0, 30051);
        // (counted up a count a frame: the HUD's score 011541 to 030051 as the PS2's, the clock to 0)
        (0..500).for_each(|_| f.step([Pad::default(); 2], true));
        assert_eq!(f.force_clear_hud(), Some((30051, 0)));
        // (the next stage's fight: the HUD its own again)
        let mut next = None;
        for _ in 0..600 {
            f.step([Pad::default(); 2], true);
            next = next.or(f.take());
        }
        assert_eq!((f.force_clear_hud(), f.force_icons().len()), (None, 0));
        let mut bosses = vec![];
        for stage in 1..4 {
            // (STAGE n CLEAR, then the next stage's card for the VS screen's 212 frames: PCSX2 t4force1 clear1, 3 s)
            let mut card = 0;
            let mut c = next.take();
            for _ in 0..2000 {
                if c.is_some() {
                    break;
                }
                f.step([Pad::default(); 2], true);
                card += usize::from(matches!(f.screen, Screen::Vs { .. }));
                c = f.take();
            }
            let c = c.expect("the next stage");
            assert!(stage == 1 || card == 212, "the card {card} frames");
            bosses.push((c.stage, c.fighters[1]));
            // (Heihachi in his second costume, the black gi: 0x310240's mask 2, PCSX2 t4force3 +0x48 = 53)
            assert!(c.fighters[1] != 13 || c.buttons[1] == 3, "Heihachi's costume button {}", c.buttons[1]);
            if stage == 2 {
                f.force_over(false, 900, (0, 0, 264, [0; 5]));
                f.step([Pad { start: true, ..Pad::default() }; 2], true);
                assert_eq!((f.take().map(|c| c.stage), f.force_carry().0), (Some(214), 0));
            }
            f.force_cast(None, vec![]);
            f.force_over(true, 40000, (0, 264, 264, [0; 5]));
        }
        assert_eq!(bosses, [(213, 11), (214, 14), (215, 13)]);
        // (then the ending: its roll's first line 360 frames in, 0x263F90's states 1-5)
        for _ in 0..1000 + FORCE_ALL_FRAMES {
            if f.force_ending().is_some() {
                break;
            }
            f.step([Pad::default(); 2], true);
        }
        let mut n = 0;
        while n < 1000 && !matches!(f.screen, Screen::ForceEnd { state: 6, .. }) {
            f.step([Pad::default(); 2], true);
            n += 1;
        }
        assert_eq!(n, 360);
        f.step([Pad::default(); 2], true);
        let Screen::ForceEnd { roll, lines, .. } = &f.screen else { panic!("the ending's roll") };
        let line = |k: u16, t: &str, g: u16| (k, t.to_string(), g);
        assert_eq!(lines.iter().map(|l| (l.1, l.2.as_str())).collect::<Vec<_>>(), [(472.0, "CAST")]);
        assert_eq!(roll[..6], [line(4, "CAST", 24), line(3, "", 72), line(4, "STAGE 1", 32), line(4, first, 24), line(4, "Left Jab", 80), line(4, "STAGE 2", 32)]);
        assert_eq!(roll[7], line(4, "---", 80));
        let k = roll.iter().position(|l| l.1 == "STAGE 1" && l.2 == 32 && l.0 == 4).map(|k| k + 12).unwrap_or(0);
        assert_eq!(roll[k..k + 6], [line(4, "STAGE 1", 32), line(0, "Force Trainee", 20), line(1, "---", 20), line(0, "Force Trainee", 20), line(1, "Right Jab", 20), line(0, "", 64)]);
        assert_eq!(roll[k + 6..k + 8], [line(4, "STAGE 2", 32), line(0, "(You did not fight)", 32)]);
        assert_eq!(
            roll[roll.len() - 7..],
            [
                line(0, "", 288),
                line(4, "STARRING", 34),
                line(4, "Kazuya Mishima", 34),
                line(3, "", 336),
                line(4, "TEKKEN FORCE", 24),
                line(4, "Produced by NAMCO", 24),
                line(4, "Thanks for playing", 260)
            ]
        );
        // (START: black over 63 frames, its records 60 frames later)
        f.step([Pad { start: true, ..Pad::default() }; 2], true);
        (0..60).for_each(|_| f.step([Pad::default(); 2], true));
        let Screen::Records { page, place: Some(0), .. } = f.screen else { panic!("the records' name entry") };
        assert_eq!((page, f.progress.force.len()), (FORCE_PAGE, 1));
    }

    /// (0x1E04B0: CONTINUE? run out, GAME OVER 181 frames, then the records: a placed TEKKEN FORCE score's name entry)
    #[test]
    fn game_over_leads_to_the_records() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let none = [Pad::default(); 2];
        let over = |f: &mut Front| {
            f.boot = BOOT;
            let n = (0..5000).take_while(|_| {
                f.step(none, true);
                matches!(f.screen, Screen::Continue { .. })
            });
            assert_eq!(n.count() as u32, CONTINUE + GAME_OVER);
        };
        for (mode, name) in [(Mode::Arcade, "ARCADE"), (Mode::TimeAttack, "TIME ATTACK")] {
            let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
            f.ladder = Some(f.new_ladder(mode, 8));
            f.after_match(mode, Some(1), [8, 0]);
            over(&mut f);
            assert!(matches!(f.screen, Screen::Records { place: None, entry: None, page: 0, .. }));
            assert_eq!(ITEMS[f.after_run.0].0, name);
        }
        for (score, placed) in [(FORCE_FRESH, false), (FORCE_FRESH + 1, true)] {
            let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
            f.force = Some(ForceRun { player: 8, fighter: 14, button: 1, stage: 1, totals: vec![0], score: 0, boss: 11, costumes: Default::default(), players: 1, seats: [0, 1, 2, 3], cast: vec![] });
            f.force_over(false, score, (0, 0, 264, [0; 5]));
            over(&mut f);
            let Screen::Records { page, place, entry, .. } = &f.screen else { panic!("the records") };
            assert_eq!((*page == FORCE_PAGE, place.is_some(), entry.is_some(), f.progress.force.len() == 1), (placed, placed, placed, placed));
        }
    }

    #[test]
    fn team_battle_brings_the_losers_next_member_and_ends_in_results() {
        // (PCSX2 t4eng27: Kazuya and Paul against two; Kazuya wins battle 1, loses battle 2, Paul loses battle 3: RESULTS
        // 01 - 02; t4eng28's trace: a winner at 150 of 224 starts the next battle at 164, 0x1973C0)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        let l = f.new_team(vec![8, 18], None);
        f.ladder = Some(l);
        assert_eq!(Mode::Team.full_health(), 225);
        assert_eq!(Mode::Force.full_health(), 264);
        f.add_time(&[600], Some(0), [151, 0]);
        assert_eq!(f.carry(), [Some(165), None]);
        f.after_match(Mode::Team, Some(0), [8, 0]);
        assert_eq!(f.team_marks(), Some(([1, 0], 2)));
        f.add_time(&[600], Some(1), [0, 101]);
        assert_eq!(f.carry(), [None, Some(129)]);
        f.after_match(Mode::Team, Some(1), [8, 0]);
        assert_eq!(f.ladder.as_ref().map(|l| l.player), Some(18));
        f.after_match(Mode::Team, Some(1), [18, 0]);
        let Screen::TeamResults { battles, .. } = &f.screen else { panic!("RESULTS") };
        assert_eq!(battles.iter().map(|b| b.2).collect::<Vec<_>>(), [Some(0), Some(1), Some(1)]);
        // (P2's run: its team on the right, the CPU's on the left)
        f.side = 1;
        let l = f.new_team(vec![8, 18], None);
        let cpu: Vec<usize> = l.fights.iter().map(|x| x.0).collect();
        f.ladder = Some(l);
        f.after_match(Mode::Team, Some(0), [cpu[0], 8]);
        assert_eq!((f.team_marks(), f.ladder.as_ref().map(|l| (l.player, l.at))), (Some(([1, 0], 2)), Some((18, 0))));
        assert_eq!(f.picked.as_ref().map(|c| c.rosters), Some([cpu[0], 18]));
        f.after_match(Mode::Team, Some(1), [cpu[0], 18]);
        f.after_match(Mode::Team, Some(1), [cpu[1], 18]);
        let Screen::TeamResults { teams, battles, .. } = &f.screen else { panic!("RESULTS") };
        assert_eq!(teams, &[cpu.clone(), vec![8, 18]]);
        assert_eq!(battles, &[(cpu[0], 8, Some(0)), (cpu[0], 18, Some(1)), (cpu[1], 18, Some(1))]);
    }

    #[test]
    fn a_streak_is_the_last_winners_and_a_draw_ends_it() {
        let after = |w: &[Option<usize>]| w.iter().fold((0, 0), |s, &w| streak(s, w));
        assert_eq!(after(&[Some(0), Some(0)]), (0, 2));
        assert_eq!(after(&[Some(0), Some(0), Some(1)]), (1, 1));
        assert_eq!(after(&[Some(1), None]).1, 0);
        assert_eq!(streak((1, 999), Some(1)), (1, 999));
    }

    /// ARCADE's challenger (0x1DE650, 0x1E8DD8): both choose, then a match in the ladder opponent's place; the run's player
    /// wins, the ladder goes on where it was; the challenger does, a new one on their side; CONTINUE?'s taken over goes on.
    #[test]
    fn a_challenger_in_arcade_takes_the_run_by_winning() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        f.boot = BOOT;
        let (none, start) = (Pad::default(), Pad { start: true, ..Pad::default() });
        // (the sides `picks` press their button once the select takes it, till the VS screen's match)
        fn play(f: &mut Front, picks: [bool; 2]) -> ([usize; 2], usize) {
            for n in 0..1200 {
                let pads = picks.map(|p| Pad { buttons: u32::from(p && n % 40 == 39) as _, ..Pad::default() });
                f.step(pads, false);
                if matches!(f.screen, Screen::Vs { .. }) {
                    return f.picked.as_ref().map(|c| (c.rosters, c.stage)).expect("the match");
                }
            }
            panic!("no match")
        }
        f.select(Mode::Arcade, [9, 10]);
        let first = play(&mut f, [true, false]);
        let me = first.0[0];
        assert!(!f.two_players() && f.time_attack().is_some());
        f.after_match(Mode::Arcade, Some(0), [0; 2]);
        let next = f.ladder.as_ref().map(|l| l.fights[1]).expect("the ladder");
        // in a fight
        assert!(f.challenger() && f.challenging() && !f.sounds.is_empty());
        (0..150).for_each(|_| f.step([none; 2], false));
        assert!(matches!(f.screen, Screen::Select { mode: Mode::Arcade, .. }) && f.p2_plays());
        let versus = play(&mut f, [true, true]);
        assert_eq!((versus.0[0], versus.1), (me, 200 + next.1));
        assert!(f.two_players() && !f.challenger() && f.banners().is_empty() && f.time_attack().is_none());
        // the run's player wins
        f.add_time(&[600], Some(0), [100, 0]);
        f.after_match(Mode::Arcade, Some(0), [0; 2]);
        assert_eq!((f.side, f.ladder.as_ref().map(|l| (l.at, l.fights[1], l.time))), (0, Some((1, next, 0))));
        assert_eq!(f.picked.as_ref().map(|c| c.rosters), Some([me, next.0]));
        // the challenger does
        assert!(f.challenger());
        (0..150).for_each(|_| f.step([none; 2], false));
        let them = play(&mut f, [true, true]).0[1];
        f.after_match(Mode::Arcade, Some(1), [0; 2]);
        assert_eq!((f.side, f.ladder.as_ref().map(|l| (l.at, l.player))), (1, Some((0, them))));
        assert_eq!(f.picked.as_ref().map(|c| c.rosters[1]), Some(them));
        // their wins and losses are side 2's
        f.after_match(Mode::Arcade, Some(1), [0; 2]);
        assert_eq!(f.ladder.as_ref().map(|l| l.at), Some(1));
        f.after_match(Mode::Arcade, Some(0), [0; 2]);
        assert!(matches!(f.screen, Screen::Continue { .. }));
        // the other side's START in the count takes the ladder over
        f.step([start, none], false);
        assert!(f.challenging() && f.side == 0);
        (0..150).for_each(|_| f.step([none; 2], false));
        let over = play(&mut f, [true, false]);
        assert_eq!((f.side, f.two_players(), f.ladder.as_ref().map(|l| (l.at, l.player))), (0, false, Some((1, over.0[0]))));
        f.mode_select();
        assert_eq!(f.side, 0);
    }

    #[test]
    fn either_pad_starts_a_mode_and_plays_it() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        let (none, ok) = (Pad::default(), Pad { buttons: 1, ..Pad::default() });
        for (k, item) in ITEMS.iter().enumerate().take(8) {
            for p2 in [false, true] {
                f.boot = BOOT;
                f.progress.notice = false;
                f.mode_select_at(k);
                (0..30).for_each(|_| f.step([none; 2], false));
                f.step(if p2 { [none, ok] } else { [ok, none] }, false);
                (0..80).for_each(|_| f.step([none; 2], false));
                assert!(matches!(f.screen, Screen::Select { .. }), "{} by {p2}", item.0);
                let right = matches!(item.0, "STORY BATTLE" | "ARCADE" | "TIME ATTACK" | "TEAM BATTLE" | "SURVIVAL");
                assert_eq!((f.side == 1, f.second), (p2 && right, p2 && !right && item.0 != "VS BATTLE"), "{}", item.0);
                if item.0 != "VS BATTLE" {
                    let picked = |f: &Front| matches!(&f.screen, Screen::Select { sides, .. } if sides[f.side].phase > 0) || f.team_pick[f.side].as_ref().is_some_and(|t| t.counted);
                    f.step(if p2 { [ok, none] } else { [none, ok] }, false);
                    assert!(!picked(&f), "{}: the other pad picks nothing", item.0);
                    f.step([none; 2], false);
                    f.step(if p2 { [none, ok] } else { [ok, none] }, false);
                    assert!(picked(&f), "{} by {p2}", item.0);
                }
            }
        }
        f.mode_select();
        assert_eq!((f.side, f.second), (0, false));
    }

    #[test]
    fn survival_and_story_go_on_when_their_player_on_the_right_wins() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        f.side = 1;
        f.ladder = Some(f.new_ladder(Mode::Survival, 3));
        f.add_time(&[240], Some(1), [0, 60]);
        assert!(f.carry()[0].is_none() && f.carry()[1].is_some_and(|h| h > 60));
        f.after_match(Mode::Survival, Some(1), [0; 2]);
        assert_eq!((f.survival(), f.picked.as_ref().map(|c| c.rosters[1])), (Some(1), Some(3)));
        f.after_match(Mode::Survival, Some(0), [0; 2]);
        assert!(matches!(f.screen, Screen::Results { player: 3, wins: 1, .. }));
        f.ladder = Some(f.new_story(3));
        f.after_match(Mode::Story, Some(1), [0; 2]);
        assert!(!matches!(f.screen, Screen::Continue { .. }));
        f.after_match(Mode::Story, Some(0), [0; 2]);
        assert!(matches!(f.screen, Screen::Continue { .. }));
    }

    #[test]
    fn the_other_sides_start_joins_arcades_and_team_battles_select() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        f.boot = BOOT;
        let start = Pad { start: true, ..Pad::default() };
        for (mode, joins) in [(Mode::Arcade, true), (Mode::Team, true), (Mode::TimeAttack, false), (Mode::Survival, false)] {
            f.select(mode, [9, 10]);
            (0..60).for_each(|_| f.step([Pad::default(); 2], false));
            assert!(!f.p2_plays());
            f.step([Pad::default(), start], false);
            assert_eq!(f.p2_plays(), joins, "{mode:?}");
            // (the press that joins picks nothing)
            f.step([Pad::default(), start], false);
            assert!(matches!(&f.screen, Screen::Select { sides, .. } if sides[1].pick.is_none()));
        }
    }

    #[test]
    fn a_challenger_brings_both_teams_select_then_a_two_player_ladder() {
        // (PCSX2 t4eng28 j0-j6: P2's START in a battle, A NEW CHALLENGER!!, each side's size P1's so far)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        assert!(!f.challenger(), "no TEAM BATTLE on");
        let l = f.new_team(vec![8, 18], None);
        f.ladder = Some(l);
        assert!(f.challenger() && f.ladder.is_none());
        f.boot = BOOT;
        assert_eq!(f.team_pick.each_ref().map(|t| t.as_ref().map(|t| t.count)), [Some(2), Some(2)]);
        for _ in 0..150 {
            f.step([Pad::default(); 2], false);
        }
        assert!(matches!(f.screen, Screen::Select { mode: Mode::Team, .. }) && f.team_pick[1].is_some());
        let l = f.new_team(vec![8, 18], Some(vec![0, 1, 3]));
        assert_eq!(l.fights.iter().map(|x| x.0).collect::<Vec<_>>(), [0, 1, 3]);
        f.ladder = Some(l);
        assert!(f.two_players() && !f.challenger());
    }

    #[test]
    fn vs_and_brawl_cpu_play_arcades_last_stage() {
        // (VS / TAG BRAWL's CPU at the GAME DIFFICULTY's stage 7; PRACTICE's stays on stage 0 as PCSX2's +0x30)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let progress = Progress { difficulty: 3, ..Progress::default() };
        let f = Front::load(&Path::new(&pack).join("assets"), Some(&progress)).expect("the pack's front end");
        assert_eq!(f.cpu_level(Mode::Vs), tekken_sim::t4::cpu::Level { mode: 3, difficulty: 3, stage: 7 });
        assert_eq!(f.cpu_level(Mode::Practice), tekken_sim::t4::cpu::Level { mode: 7, difficulty: 3, stage: 0 });
    }

    #[test]
    fn tag_brawl_is_right_of_vs_battle_and_starts_with_four() {
        // (OpenKumite's own: right on VS BATTLE TAG BRAWL, its modes, the setup; START a match of the four slots, 3P
        // joining with START on its own pad)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        f.mode_select_at(2);
        let press = |f: &mut Front, p: Pad| {
            f.step([p, Pad::default()], false);
            f.step([Pad::default(); 2], false);
        };
        let rest = |f: &mut Front, n: u32| (0..n).for_each(|_| f.step([Pad::default(); 2], false));
        rest(&mut f, 20);
        press(&mut f, Pad { right: true, ..Pad::default() });
        assert!(matches!(f.screen, Screen::Mode { cursor: BRAWL_ITEM, .. }));
        press(&mut f, Pad { buttons: 1, ..Pad::default() });
        assert!(matches!(f.screen, Screen::BrawlModes { cursor: 0, .. }));
        rest(&mut f, 20);
        press(&mut f, Pad { buttons: 1, ..Pad::default() });
        assert!(matches!(f.screen, Screen::Brawl(_)));
        assert!(!f.brawl_p2());
        let keys = |k, split| kumite_settings::controls::Controls::default().seat_keyboard_pads(split, |code| code == k);
        f.step(keys(kumite_settings::KeyCode::ShiftRight, f.brawl_p2()), true);
        assert!(f.brawl_p2());
        rest(&mut f, 1);
        f.more = [Pad { start: true, ..Pad::default() }, Pad::default()];
        rest(&mut f, 1);
        f.more = [Pad::default(); 2];
        f.step(keys(kumite_settings::KeyCode::Space, f.brawl_p2()), false);
        let setup = f.brawl.take().expect("the match");
        // P2 gets the opposing team's first seat, P3 joins P1.
        assert_eq!(setup.slots.map(|s| s.player), [Some(0), Some(2), Some(1), None]);
        let (choice, ids, _) = f.brawl_match(&setup).expect("the four's fighters");
        assert_eq!(choice.fighters, [ids[0], ids[2]]);
    }

    #[test]
    fn the_same_pick_takes_the_next_costume() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let root = Path::new(&pack).join("assets");
        let mut f = Front::load(&root, None).expect("the pack's front end");
        f.boot = BOOT;
        f.progress.options.quick = true;
        let rest = |f: &mut Front, n| (0..n).for_each(|_| f.step([Pad::default(); 2], false));
        let press = |f: &mut Front, buttons: [u8; 2]| {
            f.step(buttons.map(|buttons| Pad { buttons, ..Pad::default() }), false);
            rest(f, 1);
        };
        let selected = |f: &Front| {
            let Screen::Select { sides, .. } = &f.screen else { panic!("expected select") };
            sides.map(|s| s.pick.map(|p| p.button))
        };
        for mode in [Mode::Vs, Mode::Practice, Mode::Training] {
            f.select(mode, [10, 10]);
            rest(&mut f, 40);
            if mode == Mode::Vs {
                press(&mut f, [1, 2]);
                assert_eq!(selected(&f), [Some(1), Some(4)]);
                press(&mut f, [4, 4]);
                assert_eq!(selected(&f), [None, None]);
                press(&mut f, [0, 2]);
                // (P2 has the costume: P1's becomes the other)
                press(&mut f, [1, 0]);
                assert_eq!(selected(&f), [Some(4), Some(1)]);
                press(&mut f, [1, 1]);
            } else {
                press(&mut f, [8, 0]);
                press(&mut f, [8, 0]);
            }
            assert_eq!(selected(&f), [Some(4), Some(1)]);
            press(&mut f, [1, 0]);
            rest(&mut f, 48);
            assert_eq!(f.picked.take().expect("the locked outfits").buttons, [4, 1]);
        }

        f.select(Mode::Team, [10, 10]);
        f.team_pick = [0, 1].map(|_| Some(TeamPick { count: 2, counted: true, picks: Vec::new() }));
        rest(&mut f, 40);
        press(&mut f, [1, 2]);
        press(&mut f, [2, 8]);
        assert_eq!(f.team_pick.each_ref().map(|t| t.as_ref().expect("team").picks.len()), [1, 1]);
        press(&mut f, [4, 0]);
        press(&mut f, [1, 0]);
        f.step([Pad { left: true, ..Pad::default() }, Pad { right: true, ..Pad::default() }], false);
        press(&mut f, [8, 1]);
        rest(&mut f, 48);
        assert_eq!(f.picked.take().expect("first pairing").buttons, [1, 4]);
        f.after_match(Mode::Team, Some(1), [18, 18]);
        assert_eq!(f.picked.take().expect("second pairing").buttons, [4, 4]);

        f.ladder = None;
        for mode in [Mode::Vs, Mode::Arcade, Mode::TimeAttack, Mode::Survival, Mode::Force] {
            f.select(mode, [10, 10]);
            rest(&mut f, 40);
            if mode == Mode::Vs {
                f.step([Pad { buttons: 1, ..Pad::default() }, Pad::default()], true);
                assert_eq!(selected(&f), [Some(1), Some(4)]);
                continue;
            }
            press(&mut f, [8, 0]);
            rest(&mut f, 48);
            assert_eq!(f.picked.take().expect("single-player outfit").buttons[0], 4);
            f.ladder = None;
        }
    }

    #[test]
    fn tag_brawl_costumes_are_distinct_for_hosts_and_guests() {
        use crate::menu::Key;
        use crate::tagrun::{Cursor, TagSelect};
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let root = Path::new(&pack).join("assets");
        let f = Front::load(&root, None).expect("the pack's front end");
        let roster = f.brawl_roster();
        let (_, costumes) = crate::t4net::room_data(&root).expect("the installed pack");
        // Every combination of grid buttons must agree with the models the pack loads.
        for r in CELL_ROSTER.into_iter().flatten() {
            let id = f.fighter_of(r);
            for b in 1..=4 {
                let pick = LocalPick::new(r, b);
                assert_eq!(id, f.fighter_of(pick.roster));
                assert_eq!(costumes[id][usize::from(b - 1)], costumes[id][usize::from(pick.button - 1)]);
                for other in 1..=4 {
                    assert_eq!(pick == LocalPick::new(r, other), costumes[id][usize::from(b - 1)] == costumes[id][usize::from(other - 1)]);
                }
            }
        }
        let mut models = std::collections::HashSet::new();
        for (i, ch) in roster.characters.iter().enumerate() {
            let id = f.brawl_fighter(&roster, i).expect("a pack fighter");
            for &b in &ch.costumes {
                assert!(models.insert((id, costumes[id][b - 1])), "{} repeats a model", ch.name);
            }
        }
        for mode in BRAWL_MODES {
            let mut s = TagSelect::new(&roster, 1, 0, mode);
            let pick = s.slots[0].character;
            let face = Cursor::Face(s.faces.iter().position(|&c| c == pick).expect("a portrait"));
            s.current = 1;
            s.cursor = face;
            assert!(s.key_exact(0, Key::Button(0), &roster).is_none());
            assert_eq!(s.current, 1);
            assert_ne!(s.slots[1].character, pick);
            assert!(s.key_exact(1, Key::Start, &roster).is_some());
            s.guests[1] = Some(face);
            let seat = s.seat_of(1).expect("a second player");
            assert!(s.key_exact(1, Key::Button(0), &roster).is_none());
            assert_ne!(s.slots[seat].character, pick);
            assert!(s.key_exact(1, Key::Button(2), &roster).is_some());
            assert_eq!((s.slots[seat].character, s.slots[seat].costume), (pick, 1));
        }
    }

    /// EXTRA FIGHTERS are picks of TAG BRAWL while they are on, each its Tekken Tag Tournament record in its slot.
    #[test]
    fn tag_brawl_takes_extra_fighters() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        let own = f.brawl_roster().characters.len();
        f.extras = (0..3).map(|i| ExtraFighter { record: 573 + i, name: String::new(), face: String::new(), portrait: String::new() }).collect();
        assert_eq!(f.brawl_roster().characters.len(), own + 3);
        let slot = |character| crate::tagrun::SlotPick { character, costume: 0, player: None };
        let setup = crate::tagrun::TagSetup { slots: [slot(0), slot(own), slot(own + 2), slot(1)], difficulty: 0, mode: BRAWL_MODES[0], arcade: None };
        let (choice, ids, _) = f.brawl_match(&setup).expect("the four's fighters");
        assert_eq!([ids[1], ids[2]], [tekken::t4::TTT + 573, tekken::t4::TTT + 575]);
        assert_eq!(choice.fighters, [ids[0], ids[2]]);
        f.progress.options.extra_fighters = false;
        assert_eq!(f.brawl_roster().characters.len(), own);
    }

    #[test]
    fn tag_brawl_spawns_every_setup_pick() {
        // (every pick of the setup, the cells' alternates by button too (Violet, Miharu, Panda, Eddy), in every slot of
        // both modes: the pack fighter and button it fights as, and that fighter loaded is the roster picked)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let root = Path::new(&pack).join("assets");
        let f = Front::load(&root, Some(&Progress::default())).expect("the pack's front end");
        let roster = f.brawl_roster();
        for d in DRESSED {
            assert!(roster.characters.iter().any(|c| c.id == d.0), "alternate roster {} not offered", d.0);
        }
        for (c, ch) in roster.characters.iter().enumerate() {
            let mut spawned = None;
            for mode in BRAWL_MODES {
                for k in 0..4 {
                    let mut slots = [crate::tagrun::SlotPick { character: 0, costume: 0, player: None }; 4];
                    slots[k] = crate::tagrun::SlotPick { character: c, costume: 0, player: Some(k) };
                    let setup = crate::tagrun::TagSetup { slots, difficulty: 0, mode, arcade: None };
                    let (_, ids, buttons) = f.brawl_match(&setup).expect("the four's fighters");
                    let pick = (ids[k], buttons[k]);
                    assert_eq!(Some(pick.0), f.fighters[ch.id], "{} in slot {}", ch.name, k + 1);
                    assert_eq!(*spawned.get_or_insert(pick), pick, "{} in slot {}", ch.name, k + 1);
                }
            }
            let (id, button) = spawned.expect("a pick");
            let fight = tekken::t4::T4Fight::load(&root, [id, id], [button, button], None, Default::default()).expect("the fighter");
            assert_eq!(fight.lists[0].roster, Some(ch.id), "{} spawned as roster {:?}", ch.name, fight.lists[0].roster);
        }
    }

    /// On by default, for a save from before that (its `extra_fighters` false) too; turned off, it stays off.
    #[test]
    fn extra_fighters_are_on_until_turned_off() {
        assert!(Options::default().extra_fighters);
        let read = |s: &str| serde_json::from_str::<Options>(s).unwrap_or_else(|e| panic!("{e}"));
        assert!(read(r#"{"rounds": 3, "extra_fighters": false}"#).extra_fighters);
        let off = Options { extra_fighters: false, ..Options::default() };
        assert_eq!(read(&serde_json::to_string(&off).unwrap_or_default()), off);
    }

    #[test]
    fn extra_fighters_are_the_selects_second_page() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        f.extras = (0..3).map(|i| ExtraFighter { record: 573 + i, name: String::new(), face: String::new(), portrait: String::new() }).collect();
        let right = Pad { right: true, ..Pad::default() };
        let press = |f: &mut Front, p: Pad| {
            f.step([p, Pad::default()], false);
            f.step([Pad::default(); 2], false);
        };
        let cell = |f: &Front| if let Screen::Select { sides, .. } = &f.screen { sides[0].cell } else { usize::MAX };
        // (off: right of the last column wraps on its page; on: the extras' page, its empty cells passed over)
        f.progress.options.extra_fighters = false;
        f.select(Mode::Vs, [11, 10]);
        (0..40).for_each(|_| f.step([Pad::default(); 2], false));
        press(&mut f, right);
        assert_eq!(cell(&f), 8);
        f.progress.options.extra_fighters = true;
        f.select(Mode::Vs, [3, 10]);
        (0..40).for_each(|_| f.step([Pad::default(); 2], false));
        press(&mut f, right);
        assert_eq!(cell(&f), 20);
        press(&mut f, right);
        press(&mut f, right);
        press(&mut f, right);
        assert_eq!(cell(&f), 0, "past the extras' last: back to the first page");
        // (picked: its fighter Tekken Tag Tournament's record, held cells kept only while the page is there)
        f.select(Mode::Vs, [22, 10]);
        assert_eq!(cell(&f), 22);
        assert_eq!(roster_of(&f.fighters, f.open, 22, 0), EXTRA_ROSTER + 2);
        f.select(Mode::Story, [22, 10]);
        assert_eq!(cell(&f), 9);
    }

    #[test]
    fn the_selects_song_fades_only_till_the_fight() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.music = f.song("select_1p");
        assert!(f.music.is_some());
        f.screen = Screen::Vs { rosters: [0, 1], frame: 0, leave: None };
        assert_eq!(f.music_out(), Some(120));
        f.picked = Some(Choice { mode: Mode::Practice, rosters: [0, 1], fighters: [0, 1], buttons: [1; 2], stage: 200, area: None });
        assert_eq!(f.banners().iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["PRACTICE"]);
        (0..400).for_each(|_| f.step([Pad::default(); 2], true));
        assert_eq!(f.music_out(), None, "the arena's song would fade out");
    }

    #[test]
    fn the_select_shows_the_page_of_the_side_choosing() {
        // (PRACTICE: P1's pick on EXTRA FIGHTERS' page, then the opponent's cursor back on the first)
        let side = |cell, phase| Side { cell, phase, ..Side::default() };
        assert_eq!(grid_page(&[side(31, 0), side(10, 0)], [true, false]), 20);
        assert_eq!(grid_page(&[side(31, 2), side(8, 0)], [true; 2]), 0);
        assert_eq!(grid_page(&[side(8, 2), side(31, 0)], [true; 2]), 20);
        assert_eq!(grid_page(&[side(31, 2), side(8, 2)], [true; 2]), 20);
    }

    #[test]
    fn the_ladders_cpu_draws_extra_fighters_when_on() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.extras = (0..3).map(|i| ExtraFighter { record: 573 + i, name: String::new(), face: String::new(), portrait: String::new() }).collect();
        let extra = |r: usize| r >= EXTRA_ROSTER;
        // (off: the cast only, in every ladder)
        f.progress.options.extra_fighters = false;
        let l = f.new_ladder(Mode::Arcade, 0);
        assert!(!l.fights.iter().any(|x| extra(x.0)));
        f.progress.options.extra_fighters = true;
        // (on: ARCADE's opponents and TEAM BATTLE's members drawn with them, never the player; SURVIVAL's too, from the
        // start, each its own block; the boss still last; their fighter Tekken Tag's record)
        let (mut arcade, mut team, mut survival) = (false, false, false);
        for _ in 0..30 {
            let l = f.new_ladder(Mode::Arcade, EXTRA_ROSTER + 1);
            assert!(l.fights.iter().all(|x| x.0 != EXTRA_ROSTER + 1) && l.fights.last().map(|x| x.0) == Some(BOSS));
            arcade |= l.fights.iter().any(|x| extra(x.0));
            team |= f.new_team(vec![0; 8], None).fights.iter().any(|x| extra(x.0));
            let mut fights = Vec::new();
            for _ in 0..12 {
                let next = f.survival_fight(&fights);
                let recent = &fights[fights.len().saturating_sub(4)..];
                assert!(!recent.iter().any(|x: &(usize, usize)| x.0 == next.0));
                fights.push(next);
            }
            survival |= fights.iter().any(|x| extra(x.0));
        }
        assert!(arcade && team && survival);
        assert_eq!(f.fighter_of(EXTRA_ROSTER + 2), tekken::t4::TTT + 575);
    }

    #[test]
    fn tag_brawl_setup_plays_vs_selects_music() {
        // (VS select's music, SELECT 1P: TAG BRAWL's setup and its setup again after a match play the same)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let root = Path::new(&pack).join("assets");
        let mut f = Front::load(&root, Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        let press = |f: &mut Front, p: Pad| {
            f.step([p, Pad::default()], false);
            f.step([Pad::default(); 2], false);
        };
        let rest = |f: &mut Front, n: u32| (0..n).for_each(|_| f.step([Pad::default(); 2], false));
        let file = |f: &Front| f.music.as_ref().map(|t| t.file.clone());
        f.mode_select_at(2);
        rest(&mut f, 20);
        press(&mut f, Pad { buttons: 1, ..Pad::default() });
        for _ in 0..300 {
            if matches!(f.screen, Screen::Select { mode: Mode::Vs, .. }) {
                break;
            }
            rest(&mut f, 1);
        }
        assert!(matches!(f.screen, Screen::Select { mode: Mode::Vs, .. }), "VS BATTLE's select");
        let vs = file(&f);
        assert_eq!(vs, Some(root.join("t4/music/select_1p.flac")));
        f.mode_select_at(2);
        rest(&mut f, 20);
        press(&mut f, Pad { right: true, ..Pad::default() });
        press(&mut f, Pad { buttons: 1, ..Pad::default() });
        rest(&mut f, 20);
        press(&mut f, Pad { buttons: 1, ..Pad::default() });
        assert!(matches!(f.screen, Screen::Brawl(_)));
        assert_eq!(file(&f), vs, "TAG BRAWL's setup");
        f.more = [Pad { start: true, ..Pad::default() }, Pad::default()];
        rest(&mut f, 1);
        f.more = [Pad::default(); 2];
        press(&mut f, Pad { start: true, ..Pad::default() });
        let setup = f.brawl.take().expect("the match");
        f.mode_select_at(2);
        f.brawl_again(setup);
        assert_eq!(file(&f), vs, "TAG BRAWL's setup again");
    }

    /// PCSX2: Steve's Spitfire Combo after the Flicker Stance, his demonstration's counts 0, 2, 4, 6; King's chains scroll.
    #[test]
    fn a_demonstration_lights_its_inputs_and_scrolls_its_rows() {
        let (stance, combo) = ("\u{F0}C\u{F0}W", "During Flicker Stance \u{F0}U\u{F0}U\u{F0}U\u{F0}V");
        let counts = [inputs(stance), inputs(combo)];
        assert_eq!(counts, [2, 4]);
        let done = [30, 30, 50, 60, 80, 100];
        let styles = |at| [input_styles(stance, 0, done_by(&done, at)), input_styles(combo, 2, done_by(&done, at))];
        assert_eq!(styles(0), [vec![3; 2], vec![3; 4]]);
        assert_eq!(styles(32), [vec![0; 2], vec![3; 4]]);
        assert_eq!(styles(61), [vec![1, 1], vec![1, 0, 3, 3]]);
        assert_eq!(styles(200), [vec![1; 2], vec![1; 4]]);
        // (brackets are never lit, a neutral pad goes with the input before it)
        assert_eq!(input_styles("(\u{F0}D)\u{F0}U\u{F0}T\u{F0}V", 0, [1, 1]), [2, 1, 1, 3]);
        assert_eq!(panel_top(&counts, &done, 200), 0.0);
        let top = |at| panel_top(&[1, 1, 1, 1], &[10, 20, 30, 40], at);
        assert_eq!([top(0), top(22), top(23), top(26), top(32), top(33), top(36), top(99)], [0.0, 0.0, 0.25, 1.0, 1.0, 1.25, 2.0, 2.0]);
    }

    /// RESULTS, A NEW CHALLENGER!!, the attract demo's two songs in turn and STATUE's pool; a pack without them keeps
    /// what plays and the arena's own.
    #[test]
    fn the_songs_of_results_challengers_demos_and_statue() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        let file = |t: Option<Track>| t.and_then(|t| Some(t.file.file_name()?.to_str()?.to_string()));
        f.a.music = serde_json::json!({});
        f.play("results");
        assert_eq!((file(f.music.clone()), file(f.fight_song(210, None)), file(f.fight_song(200, Some(Mode::Demo)))), (None, None, None));
        let song = |n: &str| serde_json::json!({"file": format!("t4/music/{n}.flac"), "loop_start": 0.0});
        f.a.music = ["results", "challenger", "demo_1", "demo_2", "statue_19", "statue_20"].into_iter().map(|n| (n.to_string(), song(n))).collect::<serde_json::Map<_, _>>().into();
        f.training_done(0, 100);
        assert_eq!(file(f.music.clone()).as_deref(), Some("results.flac"));
        // (its name entry: 60 seconds once the page is in, no button before)
        f.boot = BOOT;
        let left = |f: &Front| if let Screen::TrainingResults { entry, .. } = &f.screen { entry.as_ref().map(|e| (e.left, e.letters.len())) } else { None };
        f.step([Pad { buttons: 1, ..Pad::default() }, Pad::default()], false);
        (1..RESULTS_IN).for_each(|_| f.step([Pad::default(); 2], false));
        assert_eq!(left(&f), Some((3600, 1)));
        (0..3599).for_each(|_| f.step([Pad::default(); 2], false));
        assert_eq!(left(&f), Some((1, 1)));
        f.step([Pad::default(); 2], false);
        assert_eq!(left(&f), None);
        f.mode_select();
        f.step([Pad::default(); 2], false);
        assert_eq!(file(f.music.clone()), None);
        let demos = [(); 3].map(|()| {
            f.demo();
            file(f.fight_song(200, Some(Mode::Demo))).unwrap()
        });
        assert_eq!(demos, ["demo_1.flac", "demo_2.flac", "demo_1.flac"]);
        assert_eq!([0, 1].map(|n| file(f.fight_song(216, Some(Mode::Embu(n)))).unwrap()), ["demo_2.flac", "demo_1.flac"]);
        let mut heard = std::collections::BTreeSet::new();
        for _ in 0..4 {
            f.step([Pad::default(); 2], false);
            heard.extend(file(f.fight_song(210, None)));
        }
        assert_eq!(heard.into_iter().collect::<Vec<_>>(), ["statue_19.flac", "statue_20.flac"]);
        assert_eq!(file(f.fight_song(200, None)), None, "another arena: its own");
    }

    #[test]
    fn survival_results_go_through_the_records_pages() {
        // (PCSX2 t4eng32: an unplaced run's START, the scene's 60 frames in, TIME ATTACK, GREATEST SURVIVORS and CHARACTER
        // USAGE each its rows x 30 + 300 + 60, 60 out, then the demo; START in it MODE SELECT on SURVIVAL; a lost match
        // its loser's usage)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        f.boot = BOOT;
        f.count_usage(Mode::Arcade, Some(1), [8, 18]);
        assert_eq!(f.record_rows(2, 0, None).first().map(|r| (r.0, r.1.as_str())), Some((BLOCK_FACE.get(14).copied(), "100.0%")));
        // (OPTIONS > RECORDS: the matches beside the share, the wins apart from WINS, TEKKEN FORCE in six digits)
        assert_eq!(f.ranking_rows(0, None).first().map(|r| (r.1.clone(), r.2.clone())), Some(("1".into(), "100.0%".into())));
        assert!(f.ranking_rows(1, None).iter().all(|r| r.1.ends_with(" WINS")) && f.ranking_rows(4, None).iter().all(|r| r.1.len() == 6));
        let start = Pad { start: true, ..Pad::default() };
        let rest = |f: &mut Front, n: u32| (0..n).for_each(|_| f.step([Pad::default(); 2], false));
        let results = || Screen::Results { player: 8, wins: 0, time: 0, place: None, frame: 0 };
        f.screen = results();
        f.step([start, Pad::default()], false);
        let rows = (0..3).map(|p| f.record_rows(p, 8, None).len() as u32 * 30 + 360).sum::<u32>();
        rest(&mut f, RECORDS_FADE + rows - 1);
        assert!(matches!(f.screen, Screen::Records { page: 2, .. }), "the last page still");
        rest(&mut f, 1 + RECORDS_FADE);
        // (0x1FE2D4: scene 5 first, the boot's namco and opening then the title; the demo the next time)
        assert!(matches!(f.screen, Screen::Title { .. }) && f.boot == 0, "the boot's logo");
        f.boot = BOOT;
        f.screen = results();
        f.step([start, Pad::default()], false);
        rest(&mut f, RECORDS_FADE + rows + RECORDS_FADE);
        assert!(matches!(f.screen, Screen::Vs { .. }), "the demo's VS screen");
        f.screen = results();
        f.step([start, Pad::default()], false);
        rest(&mut f, 200);
        f.step([start, Pad::default()], false);
        assert!(matches!(f.screen, Screen::Mode { cursor: 4, .. }));
        // (a placed run's: its GREATEST SURVIVORS and name entry, then CHARACTER USAGE)
        f.screen = Screen::Results { player: 8, wins: 9, time: 0, place: Some(0), frame: 0 };
        rest(&mut f, 1);
        f.step([start, Pad::default()], false);
        assert!(matches!(f.screen, Screen::Records { page: 1, entry: Some(_), .. }));
        rest(&mut f, RECORD_ENTRY_FRAMES + 2 * RECORDS_FADE + 1);
        assert!(matches!(f.screen, Screen::Records { page: 2, place: None, entry: None, .. }));
    }

    #[test]
    fn the_music_list_follows_its_cursor() {
        let mut j = Jukebox::default();
        let (down, up) = (Some(true), Some(false));
        // (the last song at the list's foot, EXIT under it, then round)
        (0..20).for_each(|_| assert!(j.turn(down, true, 21)));
        assert_eq!((j.cursor, j.top), (20, 10));
        assert!(j.turn(down, true, 21));
        assert_eq!((j.cursor, j.top), (21, 10));
        assert!(j.turn(down, true, 21));
        assert_eq!((j.cursor, j.top), (0, 0));
        assert!(j.turn(up, true, 21));
        assert_eq!((j.cursor, j.top), (21, 10));
        // (held: 20 frames, then every 4, stopping at the end)
        j = Jukebox::default();
        let moved: Vec<u32> = (1..=120).filter(|&n| j.turn(down, n == 1, 21)).collect();
        assert_eq!((moved[..4].to_vec(), moved.len(), j.cursor), (vec![1, 20, 24, 28], 21, 21));
        assert!(!j.turn(None, false, 21) && j.held == 0);
    }

    #[test]
    fn theater_plays_its_songs_and_opens_every_story() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        let press = |f: &mut Front, p: Pad| {
            (0..20).for_each(|_| f.step([Pad::default(); 2], false));
            f.step([p, Pad::default()], false);
        };
        let button = |b| Pad { buttons: b, ..Pad::default() };
        f.mode_select_at(THEATER_ITEM);
        press(&mut f, button(1));
        assert!(matches!(f.screen, Screen::Theater { row: 0, cell: None, .. }));
        if !f.a.cells.is_empty() {
            let rows: Vec<usize> = (0..20).map(|c| f.theater_rows(c).iter().filter(|r| r.1).count()).collect();
            // (two stories in cells 0 and 4; the openings and the two EMBUs)
            assert_eq!(rows, [4, 2, 2, 2, 3, 2, 2, 2, 4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
            assert_eq!(f.theater_rows(RANDOM_CELL)[0].2, [Show::Movie(OPENING)]);
            assert_eq!(f.theater_rows(4)[2].2, [Show::Movie(23), Show::Pages(36), Show::Movie(24)]);
            // (triangle's and square's: Jin in Hon-Maru, then the cell again)
            for (b, n) in [(2, 1), (1, 0)] {
                f.screen = Screen::Theater { row: 0, cell: Some(RANDOM_CELL), open: 0, frame: 0 };
                press(&mut f, button(b));
                let c = f.take().expect("an EMBU");
                assert_eq!((c.mode, c.fighters, c.stage), (Mode::Embu(n), [9; 2], 216));
                f.after_match(c.mode, None, c.rosters);
                assert!(f.theater.is_none() && matches!(f.screen, Screen::Theater { cell: Some(RANDOM_CELL), .. }));
            }
        }
        // (the third row is triangle's, as the panel's picture says: cell 4's epilogue)
        if !f.a.cells.is_empty() {
            f.screen = Screen::Theater { row: 0, cell: Some(4), open: 0, frame: 0 };
            press(&mut f, button(2));
            assert_eq!(f.movie, Some(23));
            f.movie = None;
            f.theater = None;
        }
        f.screen = Screen::Theater { row: 0, cell: None, open: 0, frame: 0 };
        press(&mut f, Pad { down: true, ..Pad::default() });
        press(&mut f, button(1));
        if f.a.songs.is_empty() {
            return eprintln!("skipped: a pack without THEATER's songs");
        }
        assert_eq!(f.a.songs.len(), 21);
        for (name, song) in &f.a.songs {
            assert!(song.file.exists(), "{name}'s song is missing");
        }
        assert!(f.jukebox.open);
        press(&mut f, button(8));
        assert!(f.music_changed() && f.music.is_some() && f.jukebox.playing == Some(0));
        press(&mut f, button(2));
        assert!(f.music_changed() && f.music.is_none() && f.jukebox.playing.is_none());
        press(&mut f, button(1));
        press(&mut f, button(4));
        assert!(!f.jukebox.open && f.music.is_none() && matches!(f.screen, Screen::Theater { row: 1, .. }));
        press(&mut f, button(4));
        assert!(matches!(f.screen, Screen::Mode { cursor: THEATER_ITEM, .. }));
    }

    #[test]
    fn options_open_from_mode_select_and_set_the_fights_rules() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        let press = |f: &mut Front, p: Pad| {
            (0..20).for_each(|_| f.step([Pad::default(); 2], false));
            f.step([p, Pad::default()], false);
        };
        let (ok, down, right, back) = (Pad { buttons: 1, ..Pad::default() }, Pad { down: true, ..Pad::default() }, Pad { right: true, ..Pad::default() }, Pad { buttons: 4, ..Pad::default() });
        // (everything unlocked: THEATER the tenth row)
        f.title();
        assert!(f.at_title());
        f.mode_select_at(0);
        assert!(f.at_title());
        (0..10).for_each(|_| press(&mut f, down));
        assert!(matches!(f.screen, Screen::Mode { cursor: 0, .. }), "ten rows");
        f.mode_select_at(8);
        press(&mut f, ok);
        assert!(matches!(f.screen, Screen::Options { page: 0, cursor: 0, .. }));
        assert!(!f.at_title());
        press(&mut f, ok);
        press(&mut f, down);
        press(&mut f, right);
        assert!(matches!(f.screen, Screen::Options { page: 1, cursor: 1, .. }));
        press(&mut f, back);
        assert!(matches!(f.screen, Screen::Options { page: 0, cursor: 0, .. }));
        assert_eq!(f.saved.as_ref().map(|p| p.options.rounds), Some(3));
        assert_eq!(f.game_rules(Mode::Arcade), Some((3, 3600)));
        assert_eq!(f.game_rules(Mode::Survival), None);
        press(&mut f, back);
        assert!(matches!(f.screen, Screen::Mode { cursor: 8, .. }));
        press(&mut f, down);
        assert!(matches!(f.screen, Screen::Mode { cursor: THEATER_ITEM, .. }));
        // (a mode left or the title: the row it was entered from)
        f.mode_select_at(5);
        press(&mut f, down);
        f.quit_run();
        assert!(matches!(f.screen, Screen::Mode { cursor: 6, .. }));
        f.title();
        f.mode_select();
        assert!(matches!(f.screen, Screen::Mode { cursor: 6, .. }));
    }

    #[test]
    fn back_from_team_battles_select_the_list_is_whole() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        f.mode_select_at(3);
        assert!(matches!(f.screen, Screen::Mode { open: 6, frame: 0, .. }), "from elsewhere it comes in");
        f.select(Mode::Team, [0, 1]);
        for k in 0..50 {
            f.step([Pad { buttons: if k == 45 { 4 } else { 0 }, ..Pad::default() }, Pad::default()], false);
        }
        assert!(matches!(f.screen, Screen::Mode { open: 0, frame: 60.., .. }));
    }

    #[test]
    fn game_options_turn_round_and_default_back() {
        // (PCSX2 t4eng33: a fresh save's MEDIUM, 2 rounds, 60 s, OFF, DEFAULT, OFF; ROUND TIME 30 .. 99, the infinity)
        let mut p = Progress { difficulty: DIFFICULTY_DEFAULT, ..Progress::default() };
        assert!(option_change(&mut p, 1, 2, 1) && option_change(&mut p, 1, 2, 1) && option_change(&mut p, 1, 2, 1));
        assert_eq!(ROUND_TIMES[p.options.time], u32::MAX);
        assert!(option_change(&mut p, 1, 2, 1));
        assert_eq!(ROUND_TIMES[p.options.time], 30);
        assert!(option_change(&mut p, 1, 1, -1) && option_change(&mut p, 1, 1, -1));
        assert_eq!(p.options.rounds, 5);
        assert!(!option_change(&mut p, 2, 1, 1), "BGM VOLUME stops at 10");
        assert!(option_change(&mut p, 1, 0, -1));
        assert_eq!(p.difficulty, 0);
        option_defaults(&mut p, 1);
        assert_eq!((p.difficulty, &p.options), (DIFFICULTY_DEFAULT, &Options::default()));
    }

    #[test]
    fn options_pages_open_their_screens_and_memory_card_gates_the_save() {
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), Some(&Progress::default())).expect("the pack's front end");
        f.boot = BOOT;
        let press = |f: &mut Front, p: Pad| {
            (0..20).for_each(|_| f.step([Pad::default(); 2], false));
            f.step([p, Pad::default()], false);
        };
        let pad = |buttons: u8| Pad { buttons, ..Pad::default() };
        let (ok, triangle, cross, circle) = (pad(1), pad(2), pad(4), pad(8));
        let (up, down, right) = (Pad { up: true, ..Pad::default() }, Pad { down: true, ..Pad::default() }, Pad { right: true, ..Pad::default() });
        let options = |cursor: usize| Screen::Options { page: 0, cursor, open: 0, frame: 0, ask: None };
        // (CONTROLLER SETUP: EXIT back to its row)
        f.screen = options(2);
        press(&mut f, ok);
        assert!(matches!(f.screen, Screen::Controller { .. }));
        (0..3).for_each(|_| press(&mut f, down));
        press(&mut f, ok);
        assert!(matches!(f.screen, Screen::Options { cursor: 2, .. }));
        // (RECORDS: right a heading, cross one character's 20 TIME ATTACK records, triangle out)
        f.screen = options(3);
        press(&mut f, ok);
        press(&mut f, right);
        press(&mut f, right);
        press(&mut f, down);
        assert!(matches!(f.screen, Screen::Rankings { heading: 2, cursor: 1, by: None, .. }));
        press(&mut f, cross);
        let Screen::Rankings { heading, by: Some(b), .. } = f.screen else { panic!("by character") };
        assert_eq!(f.ranking_rows(heading, Some(b)).len(), 20);
        (0..5).for_each(|_| press(&mut f, down));
        assert!(matches!(f.screen, Screen::Rankings { cursor: 5, top: 2, .. }), "four rows shown");
        press(&mut f, triangle);
        assert!(matches!(f.screen, Screen::Options { cursor: 3, .. }));
        // (ADJUST DISPLAY: the place within its reach, circle sets)
        f.screen = options(4);
        press(&mut f, ok);
        (0..40).for_each(|_| press(&mut f, right));
        press(&mut f, up);
        press(&mut f, circle);
        assert_eq!(f.progress.options.display, [DISPLAY_REACH[0], -2]);
        assert!(matches!(f.screen, Screen::Options { cursor: 4, .. }));
        // (MEMORY CARD: AUTO SAVE off keeps changes off the disk till SAVE DATA; LOAD DATA takes the written back)
        assert!(f.written().is_some(), "AUTO SAVE on: written");
        f.screen = options(5);
        press(&mut f, ok);
        press(&mut f, down);
        press(&mut f, down);
        press(&mut f, right);
        assert!(!f.progress.options.auto_save);
        (0..2).for_each(|_| press(&mut f, up));
        f.progress.options.quick = true;
        f.saved = Some(f.progress.clone());
        assert!(f.written().is_none(), "AUTO SAVE off");
        let left = Pad { left: true, ..Pad::default() };
        let ask = |f: &Front| if let Screen::Card { ask, .. } = &f.screen { ask.as_ref().map(|a| (a.msg, a.yes)) } else { None };
        let wait = |f: &mut Front, n: usize| (0..n).for_each(|_| f.step([Pad::default(); 2], false));
        press(&mut f, ok);
        assert_eq!(ask(&f), Some((CardMsg::Load, false)), "NO first");
        press(&mut f, ok);
        wait(&mut f, 20);
        assert!(f.progress.options.quick && ask(&f).is_none(), "NO loads nothing");
        press(&mut f, ok);
        press(&mut f, left);
        press(&mut f, ok);
        wait(&mut f, 200);
        assert!(ask(&f).is_none() && !f.progress.options.quick && f.progress.options.auto_save, "LOAD DATA: the written progress");
        f.progress.options.quick = true;
        press(&mut f, down);
        press(&mut f, ok);
        assert_eq!(ask(&f), Some((CardMsg::Overwrite, false)));
        assert!(f.written().is_none(), "not before YES");
        press(&mut f, left);
        press(&mut f, ok);
        wait(&mut f, 200);
        assert!(f.written().is_some_and(|p| p.options.quick), "SAVE DATA");
        // (nothing written yet: LOAD DATA says so till a button)
        f.on_disk = false;
        press(&mut f, up);
        press(&mut f, ok);
        wait(&mut f, 200);
        assert_eq!(ask(&f), Some((CardMsg::NoData, false)));
        press(&mut f, cross);
        wait(&mut f, 20);
        assert!(ask(&f).is_none());
        // (QUICK SELECT: ARCADE's select flat; HOLD opens it where the last pick was)
        assert!(f.flat_select(Mode::Arcade));
        f.progress.options.cursor_hold = true;
        f.progress.cells = Some([3, 4]);
        assert_eq!(f.first_cells(), [3, 4]);
        f.progress.options.cursor_hold = false;
        assert_eq!(f.first_cells(), [9, 10]);
        // (THEATER's notice at MODE SELECT till START)
        f.progress.notice = true;
        f.mode_select_at(0);
        press(&mut f, Pad { start: true, ..Pad::default() });
        assert!(!f.progress.notice && matches!(f.screen, Screen::Mode { cursor: 0, .. }));
    }

    #[test]
    fn the_records_font_maps_as_file_1409s_pictures() {
        assert_eq!(records_char('0'), Some((56, 22.0)));
        assert_eq!(records_char('9'), Some((85, 22.0)));
        assert_eq!([records_char('A'), records_char('S'), records_char('Z')].map(|g| g.map(|g| g.0)), [Some(86), Some(51), Some(103)]);
        assert_eq!(records_char(':'), Some((74, 10.0)));
        assert_eq!(records_char(' '), None);
    }

    #[test]
    fn character_usage_counts_up_once_a_row_is_below_the_header() {
        // (0x1FD7C4: the first of ten rows reaches 39 pixels down at frame 284, then 4 per mille a frame)
        assert_eq!(usage_count(0, 10, 284), 0);
        assert_eq!(usage_count(0, 10, 285), 4);
        assert_eq!(usage_count(0, 10, 410), 504);
        // (a placed run's page eases its place's row to the top over the scene's first 60 frames)
        assert_eq!(record_look(20, Some(7), 0, 0).0, 20.0 * 1200.0 - 1264.0);
        assert_eq!(record_look(20, Some(7), 0, 60).0, 7.0 * 1200.0 - 1264.0);
    }

    #[test]
    fn a_placed_survival_run_moves_the_names_below_it_down() {
        let mut p = Progress::default();
        assert_eq!(p.survival_record(8, 9), Some(0));
        p.name_survivor(8, 0, "ABC".into());
        assert_eq!(p.survival_record(8, 10), Some(0));
        assert_eq!((p.survivor(8, 0), p.survivor(8, 1)), ("KAZ".into(), "ABC".into()));
        p.name_survivor(8, 0, String::new());
        assert_eq!(p.survivor(8, 0), "KAZ");
        let mut e = Entry::new(100);
        let mut se = Vec::new();
        assert_eq!(e.step((false, true, false), &mut se), None);
        assert_eq!(e.step((false, false, true), &mut se), None);
        assert_eq!(e.step((false, false, true), &mut se), None);
        assert_eq!(e.step((false, false, true), &mut se), Some("BBB".into()));
    }

    #[test]
    fn a_name_entry_goes_back_leaves_spaces_and_refuses_words() {
        // (0x1FC958's letters from A: left is `>`, then `<`)
        let (left, right, ok) = ((true, false, false), (false, true, false), (false, false, true));
        let enter = |keys: &[(bool, bool, bool)]| {
            let mut e = Entry::new(1000);
            keys.iter().find_map(|&k| e.step(k, &mut Vec::new()))
        };
        // (A, then `<` back to it, B, and spaces by `>`)
        assert_eq!(enter(&[ok, left, left, ok, right, ok, left, left, ok, ok]), Some("B  ".into()));
        assert_eq!(enter(&[ok, ok, ok]), Some(String::new()));
        assert_eq!(enter(&[left, ok, ok, ok]), Some(String::new()));
        // (untouched till the count's end: the initials)
        let mut e = Entry::new(2);
        assert_eq!((e.step((false, false, false), &mut Vec::new()), e.step((false, false, false), &mut Vec::new())), (None, Some(String::new())));
        // (an arrow shows only while it is the letter being set)
        let mut e = Entry::new(100);
        assert_eq!(e.step(left, &mut Vec::new()), None);
        assert_eq!(e.shown(), ">");
        assert_eq!(e.step(ok, &mut Vec::new()), None);
        assert_eq!(e.shown(), " >");
    }

    #[test]
    fn a_lost_stages_time_counts_once_it_is_won() {
        // (0x2A9878 +0x3C: the lost match's frames to its retry's first round; each round's hundredths summed)
        let Some(pack) = std::env::var_os("OK_T4_PACK") else { return eprintln!("skipped: OK_T4_PACK unset") };
        let mut f = Front::load(&Path::new(&pack).join("assets"), None).expect("the pack's front end");
        let mut l = f.new_ladder(Mode::TimeAttack, 8);
        l.fights.truncate(2);
        f.ladder = Some(l);
        f.add_time(&[96, 1], Some(0), [100, 0]);
        f.after_match(Mode::TimeAttack, Some(0), [8, 0]);
        f.add_time(&[30, 30], Some(1), [0, 101]);
        assert_eq!(f.time_attack().map(|t| t.1), Some(157));
        f.add_time(&[7, 1], Some(0), [100, 0]);
        assert_eq!(f.time_attack().map(|t| t.1), Some(165));
        f.after_match(Mode::TimeAttack, Some(0), [8, 0]);
        let Screen::TimeResults { rows, total, place, .. } = &f.screen else { panic!("RESULTS") };
        assert_eq!(rows.iter().map(|r| (r.rounds.clone(), r.again)).collect::<Vec<_>>(), [(vec![160, 1], false), (vec![111, 1], true)]);
        assert_eq!((*total, *place), (273, Some(0)));
        // (START waits for the total, then the records and the name entry)
        let press = |f: &mut Front| {
            f.step([Pad::default(); 2], false);
            f.step([Pad { start: true, ..Pad::default() }, Pad::default()], false);
        };
        f.boot = BOOT;
        press(&mut f);
        assert!(matches!(f.screen, Screen::TimeResults { leave: None, .. }));
        (0..TIME_ROWS + TIME_ROW * 2 + 60).for_each(|_| f.step([Pad::default(); 2], false));
        press(&mut f);
        (0..30).for_each(|_| f.step([Pad::default(); 2], false));
        assert!(matches!(f.screen, Screen::Records { page: 0, place: Some(0), entry: Some(_), .. }));
        assert_eq!(f.record_rows(0, 8, Some(0)).first().map(|r| (r.1.as_str(), r.2.as_str())), Some(("00'02\"73", "KAZ")));
    }

    #[test]
    fn team_results_rows_rise_in_turn_and_scroll() {
        // (0x2663E8 / 0x266D70: 20 frames, 48 a battle; the last row lowest, one or two rows in the middle)
        assert_eq!([0, 20, 67, 68, 20 + 48 * 5].map(|t| team_entry(t, 5)), [(0, 0), (0, 0), (0, 47), (1, 0), (5, 0)]);
        assert_eq!(team_row(0, 20, 5, (0, 0)), -72);
        assert_eq!([2, 3, 4].map(|k| team_row(k, 300, 5, (0, 0))), [144, 72, 0]);
        assert_eq!([0, 1, 2].map(|k| team_row(k, 300, 5, (-2, 0))), [144, 72, 0]);
        assert_eq!([0, 1].map(|k| team_row(k, 400, 2, (0, 0))), [108, 36]);
        assert_eq!(team_row(0, 400, 1, (0, 0)), 72);
    }

    #[test]
    fn the_demos_page_comes_in_as_game_over_goes() {
        assert_eq!(demo_page(0), (1.0, [0.0; 5]));
        assert_eq!(demo_page(300), (1.0, [0.0; 5]));
        let (over, page) = demo_page(345);
        assert!(over < 0.2 && page[0] == 1.0 && (0.2..0.3).contains(&page[3]) && page[1] == 0.0);
        assert_eq!(demo_page(300 + 90 + 45), (0.0, [1.0; 5]));
    }

    #[test]
    fn the_last_stages_label_turns_to_final() {
        assert_eq!([0, 63, 64, 127, 128].map(|t| stage_label((8, true), t)), ["STAGE  8", "STAGE  8", " FINAL  ", " FINAL  ", "STAGE  8"]);
        assert_eq!(stage_label((7, false), 64), "STAGE  7");
    }

    #[test]
    fn join_prompt_turns_every_64_frames() {
        assert_eq!([0, 16, 64, 80].map(|t| join_prompt(t, true, 1)), [None, Some("PRESS P2 START"), None, Some("FREE PLAY")]);
        assert_eq!(join_prompt(16, true, 0), Some("PRESS P1 START"));
        assert_eq!([16, 80].map(|t| join_prompt(t, false, 1)), [Some("INSERT COIN"), Some("CREDIT 0")]);
    }

    #[test]
    fn the_big_win_count_makes_room_for_its_digits() {
        assert_eq!([(0, 1), (0, 100), (1, 9), (1, 10), (1, 100)].map(|(side, n)| big_wins_x(side, n)), [78.0, 78.0, 528.0, 494.0, 460.0]);
    }

    #[test]
    fn survivals_labels_read_as_the_originals() {
        assert_eq!([0, 1, 2, 1000].map(wins_label), ["WINS:0", " WIN:1", "WINS:2", "WINS:999"]);
        assert_eq!([0, 1, 2, 3, 19].map(rank_label), [" 1ST", " 2ND", " 3RD", " 4TH", "20TH"]);
    }

    #[test]
    fn time_attack_keeps_each_characters_fastest_20() {
        let mut p = Progress::default();
        assert_eq!(p.record(18, 5000), Some(0));
        assert_eq!(p.record(18, 4000), Some(0));
        assert_eq!(p.record(9, 9000), Some(0));
        for k in 0..30 {
            p.record(18, 6000 + k);
        }
        assert_eq!(p.times.iter().filter(|r| r.0 == 0).count(), 20);
        assert_eq!(p.record(18, 7000), None);
        assert_eq!(p.times_of(0).first(), Some(&4000));
        // (an older save's, kept in frames)
        let old = Progress { records: vec![(0, 60), (0, 111)], ..Progress::default() }.upgraded();
        assert_eq!((old.times, old.records.len()), (vec![(0, 100), (0, 185)], 0));
    }
}
