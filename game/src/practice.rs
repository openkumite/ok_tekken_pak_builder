//! Practice mode like the original (record 6): the MODE SELECT menu that opens on the first fighting frame and
//! with START, the 1P FREESTYLE / VS CPU / COMBO TRAINING sub-menus, the training dummy, and the attack data
//! over the fight (TOTAL DMG, DMG:nnn(nnn%), COUNTER, the combo box, HIGH / MID / LOW markers at the hit).
//! Layout, strings and colours come from screens.json `hud.practice`.

use crate::art::{int as u, num as n, pair as xy, Art, Screen as View, Tex};
use crate::menu::{sfx, Key};
use crate::rules as tekken;
use egui::Color32;
use serde_json::Value;
use tekken_sim::input::Pad;
use tekken_sim::HitEvent;

fn rect(v: &Value) -> [f32; 4] {
    [n(&v[0]), n(&v[1]), n(&v[2]), n(&v[3])]
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
}

/// One menu line.
#[derive(Clone, Debug, Default)]
struct Item {
    text: String,
    y: f32,
    values: Vec<String>,
    /// TRAINING DUMMY: the value goes on the next line.
    value_y: Option<f32>,
    ok_cancel: bool,
}

#[derive(Clone, Debug, Default)]
struct Menu {
    title: String,
    items: Vec<Item>,
}

/// A text with its font, colour and place.
#[derive(Clone, Debug, Default)]
struct Text {
    text: String,
    font: usize,
    colour: u32,
    x: f32,
    y: f32,
}

impl Text {
    fn from(v: &Value) -> Self {
        Self { text: v["text"].as_str().unwrap_or_default().to_string(), font: u(&v["font"]) as usize, colour: u(&v["colour"]), x: n(&v["x"]), y: n(&v["y"]) }
    }
}

/// The practice tables (screens.json `hud.practice`).
#[derive(Clone, Debug, Default)]
pub struct PracticeData {
    border_rgb: [u8; 3],
    panel_rgb: [u8; 3],
    boxes: [([f32; 4], [f32; 4]); 2],
    title_font: usize,
    title_colour: u32,
    title_y: f32,
    item_colour: u32,
    selected_colour: u32,
    value_right: f32,
    menu_x: [f32; 2],
    mode_select: Menu,
    menus: Vec<Menu>,
    quick_roll: [String; 2],
    /// The letters the menu's printer draws as arrows: the letter, its picture (uv), size and page.
    arrows: Vec<(char, [u32; 2])>,
    arrow_size: [u32; 2],
    arrow_page: [u32; 2],
    startup: u32,
    total: Text,
    total_x: [f32; 2],
    last_hit: Text,
    last_colours: [u32; 3],
    counter: Text,
    clean: Text,
    combo_frames: u32,
    hits: Text,
    combo_label: Text,
    combo_label_x: [f32; 2],
    damage: Text,
    damage_label: Text,
    damage_dx: [f32; 3],
    negative_dx: f32,
    marker_frames: u32,
    marker_ring: usize,
    marker_page: [u32; 2],
    marker_kinds: Vec<(u32, usize)>,
    /// The kind of the masks not in `marker_kinds`, and the masks that draw nothing (0x800B6554).
    marker_default: usize,
    no_marker: Vec<u32>,
    labels: Vec<(u32, u32, [u32; 2], u32, u32)>,
    burst: (u32, u32, [u32; 2], [u32; 2]),
    burst_size: [u32; 2],
    intro: Text,
    /// The dummy of this move set takes no actions, nor holds up to get up (0x800B81A8).
    pub inactive_moveset: Option<i64>,
    /// The pack has the command lists (format 20).
    commands: bool,
    replay_hint: Text,
    combos: Combos,
}

/// COMBO TRAINING's combos (`hud.practice.combos`, 0x800B25F8; none in an older pack) and how they show.
#[derive(Clone, Debug, Default)]
struct Combos {
    by_moveset: std::collections::HashMap<i64, Vec<Vec<Input>>>,
    /// The menu's PLAYER's name's x, and TYPE's value without combos.
    name_x: f32,
    none: String,
    /// The keys' row (0x800B7648): x, step, y, the most shown.
    row: [f32; 3],
    most: usize,
    page: [u32; 2],
    /// By direction, clockwise from up (0 none): uv, mirrored in x, in y.
    directions: Vec<[u32; 4]>,
    direction_size: [u32; 2],
    /// To come, played.
    direction_cluts: [[u32; 2]; 2],
    key_size: [u32; 2],
    /// The key's u, its ring's, their v.
    key_uv: [u32; 3],
    key_clut: [u32; 2],
    ring_cluts: [[u32; 2]; 2],
    blink: u32,
    /// PLAY = SELECT, and PLAY while it plays.
    play: Text,
    playing: Text,
}

/// A combo's step: its buttons and direction as facing right (the PS1 pad's bits: triangle, circle, cross, square; up,
/// forward, down, back) and its frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Input {
    buttons: u8,
    direction: u8,
    frames: u32,
}

impl Input {
    fn pad(self, facing_right: bool) -> Pad {
        let bit = |v: u8, k: u8| v >> k & 1;
        let (forward, back) = (bit(self.direction, 1) != 0, bit(self.direction, 3) != 0);
        Pad {
            up: bit(self.direction, 0) != 0,
            down: bit(self.direction, 2) != 0,
            right: if facing_right { forward } else { back },
            left: if facing_right { back } else { forward },
            // (1 square, 2 triangle, 3 cross, 4 circle)
            buttons: bit(self.buttons, 3) | bit(self.buttons, 0) << 1 | bit(self.buttons, 2) << 2 | bit(self.buttons, 1) << 3,
            ..Pad::default()
        }
    }
}

impl Combos {
    fn load(p: &Value) -> Self {
        let (c, m) = (&p["combos"], &p["menus"][2]["items"]);
        let (k, key) = (&c["keys"], &c["keys"]["key"]);
        let input = |i: &Value| Input { buttons: u(&i[0]) as u8, direction: u(&i[1]) as u8, frames: u(&i[2]) };
        let list = |v: &Value| v.as_array().into_iter().flatten().cloned().collect::<Vec<_>>();
        // (the hints stand where COMBO REPLAY's does)
        let hint = |v: &Value| Text { text: v["text"].as_str().unwrap_or_default().to_string(), colour: u(&v["colour"]), ..Text::from(&p["hud"]["replay_hint"]) };
        Self {
            by_moveset: c["by_moveset"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(set, v)| Some((set.parse().ok()?, list(v).iter().map(|combo| list(combo).iter().map(input).collect()).collect())))
                .collect(),
            name_x: n(&m[2]["name_x"]),
            none: m[3]["none"].as_str().unwrap_or_default().to_string(),
            row: [n(&k["x"]), n(&k["dx"]), n(&k["y"])],
            most: u(&k["most"]) as usize,
            page: xy(&k["page"]),
            directions: list(&k["directions"]).iter().map(|d| [0, 1, 2, 3].map(|i| u(&d[i]))).collect(),
            direction_size: [u(&k["w"]), u(&k["h"])],
            direction_cluts: [0, 1].map(|i| xy(&k["direction_cluts"][i])),
            key_size: [u(&key["w"]), u(&key["h"])],
            key_uv: [u(&key["u"]), u(&key["ring_u"]), u(&key["v"])],
            key_clut: xy(&key["clut"]),
            ring_cluts: [0, 1].map(|i| xy(&key["ring_cluts"][i])),
            blink: u(&c["blink"]),
            play: hint(&c["play"]),
            playing: hint(&c["playing"]),
        }
    }
}

impl PracticeData {
    pub fn load(screens: &Value) -> Self {
        let p = &screens["hud"]["practice"];
        let menu = |m: &Value| Menu {
            title: m["title"].as_str().unwrap_or_default().to_string(),
            items: m["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|i| Item {
                    text: i["text"].as_str().unwrap_or_default().to_string(),
                    y: n(&i["y"]),
                    values: strings(&i["values"]),
                    value_y: i["value_y"].as_f64().map(|v| v as f32),
                    ok_cancel: i["ok_cancel"].as_bool().unwrap_or(false),
                })
                .collect(),
        };
        let rgb = |v: &Value| [u(&v[0]) as u8, u(&v[1]) as u8, u(&v[2]) as u8];
        let h = &p["hud"];
        let c = &h["combo"];
        let m = &h["markers"];
        let roll = &p["menus"][0]["items"][2]["value_names"];
        Self {
            border_rgb: rgb(&p["box"]["border_rgb"]),
            panel_rgb: rgb(&p["box"]["panel_rgb"]),
            boxes: [(rect(&p["box"]["mode_select"]["border"]), rect(&p["box"]["mode_select"]["panel"])), (rect(&p["box"]["sub"]["border"]), rect(&p["box"]["sub"]["panel"]))],
            title_font: u(&p["text"]["title_font"]) as usize,
            title_colour: u(&p["text"]["title_colour"]),
            title_y: n(&p["text"]["title_y"]),
            item_colour: u(&p["text"]["item_colour"]),
            selected_colour: u(&p["text"]["selected_colour"]),
            value_right: n(&p["text"]["value_right"]),
            menu_x: [n(&p["text"]["x"]["mode_select"]), n(&p["text"]["x"]["sub"])],
            mode_select: menu(&p["mode_select"]),
            menus: p["menus"].as_array().into_iter().flatten().map(menu).collect(),
            quick_roll: ["6", "7"].map(|k| roll[k].as_str().unwrap_or_default().to_string()),
            arrows: {
                let a = &p["text"]["arrows"];
                (0..2).filter_map(|k| Some((a["chars"][k].as_str()?.chars().next()?, xy(&a["uv"][k])))).collect()
            },
            arrow_size: [u(&p["text"]["arrows"]["w"]), u(&p["text"]["arrows"]["h"])],
            arrow_page: xy(&p["text"]["arrows"]["page"]),
            startup: h["startup_frames"].as_u64().unwrap_or(0) as u32,
            total: Text::from(&h["total"]),
            total_x: [n(&h["total"]["x"][0]), n(&h["total"]["x"][1])],
            last_hit: Text::from(&h["last_hit"]),
            last_colours: [u(&h["last_hit"]["colour_equal"]), u(&h["last_hit"]["colour_less"]), u(&h["last_hit"]["colour_more"])],
            counter: Text::from(&h["counter"]),
            clean: Text::from(&h["clean"]),
            combo_frames: c["frames"].as_u64().unwrap_or(0) as u32,
            hits: Text::from(&c["hits"]),
            combo_label: Text::from(&c["label"]),
            combo_label_x: [n(&c["label"]["x"][0]), n(&c["label"]["x"][1])],
            damage: Text::from(&c["damage"]),
            damage_label: Text::from(&c["damage_label"]),
            damage_dx: [0, 1, 2].map(|k| n(&c["damage_label"]["dx"][k])),
            negative_dx: n(&c["damage_label"]["negative_dx"]),
            marker_frames: m["frames"].as_u64().unwrap_or(0) as u32,
            marker_ring: m["ring"].as_u64().unwrap_or(4).max(1) as usize,
            marker_page: xy(&m["page"]),
            marker_kinds: m["kinds"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((u32::from_str_radix(k.trim_start_matches("0x"), 16).ok()?, v.as_u64()? as usize))).collect(),
            marker_default: m["default_kind"].as_u64().unwrap_or(0) as usize,
            no_marker: m["no_marker"].as_array().into_iter().flatten().filter_map(|v| Some(v.as_u64()? as u32)).collect(),
            labels: m["labels"].as_array().into_iter().flatten().map(|l| (u(&l["u"]), u(&l["v"]), xy(&l["clut"]), u(&l["w"]), u(&l["h"]))).collect(),
            burst: (u(&m["burst"]["u"]), u(&m["burst"]["v"]), xy(&m["burst"]["clut"]), xy(&m["burst"]["special_clut"])),
            burst_size: [u(&m["burst"]["w"]), u(&m["burst"]["h"])],
            intro: Text::from(&screens["hud"]["intro"]["practice"]),
            inactive_moveset: p["dummy"]["inactive_moveset"].as_i64(),
            commands: screens["hud"]["commands"]["lists"].is_object(),
            replay_hint: Text::from(&h["replay_hint"]),
            combos: Combos::load(p),
        }
    }
}

/// Practice modes (MODE SELECT items 0..2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PracticeMode {
    Freestyle,
    VsCpu,
    ComboTraining,
}

/// What the app must do after a menu key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// The menu closed: apply the settings (the CPU for VS CPU).
    Closed,
    /// PLAYER SELECT: back to character select.
    PlayerSelect,
    /// RESET: back to the main menu.
    Reset,
}

/// Standing (0x800B83C0): in the stance, which some sway through (Eddy: aliases 3 to 5), or a move that leads to itself.
pub fn stands(f: &tekken_sim::Fighter, gd: &tekken_sim::GameData) -> bool {
    f.queued().is_none() && !f.is_reacting() && ((3..=5).contains(&f.alias) || f.current_move(gd).next.alias == f.alias)
}

/// A direction's bits as its place clockwise from up (0x800B6D44), 0 none.
fn clockwise(direction: u8) -> usize {
    [0, 1, 3, 2, 5, 0, 4, 0, 7, 8, 0, 0, 6].get(usize::from(direction)).copied().unwrap_or(0)
}

/// A combo's keys as they show: each new direction, then each new press, with their step.
fn keys(combo: &[Input]) -> Vec<(usize, u8, u8)> {
    let (mut out, mut was) = (Vec::new(), Input::default());
    for (k, i) in combo.iter().enumerate() {
        if i.direction != 0 && i.direction != was.direction {
            out.push((k, i.direction, 0));
        }
        if i.buttons & !was.buttons != 0 {
            out.push((k, 0, i.buttons));
        }
        was = *i;
    }
    out
}

/// The hits taken by one side (0x800B3A84's 32-byte record).
#[derive(Clone, Copy, Debug, Default)]
struct Stats {
    total: i32,
    combo_damage: i32,
    base: i32,
    actual: i32,
    timer: u32,
    count: u32,
    shown: u32,
    counter: bool,
    clean: bool,
}

#[derive(Clone, Debug)]
struct Marker {
    /// None: the hit takes a place in the ring but draws nothing.
    kind: Option<usize>,
    timer: u32,
    /// Hit point in metres (world).
    point: glam::Vec3,
    /// Where it lands on the screen, fixed when first drawn (the game projects it once, at the hit).
    screen: std::cell::Cell<Option<(f32, f32)>>,
}

/// The dummy's settings value names (TRAINING DUMMY list order).
const STAND: usize = 0;
const CROUCH: usize = 1;
const STAND_GUARD: usize = 2;
const CROUCH_GUARD: usize = 3;
const GUARD_ALL: usize = 4;
const AUTO_GUARD: usize = 5;
const QUICK_ROLL_DOWN: usize = 6;
const QUICK_ROLL_UP: usize = 7;
const CONTROLLER: usize = 8;

/// COMBO TRAINING's demo (0x800B3328's states).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Demo {
    /// Waiting for SELECT; the last one's keys blink for these frames (0x800B34B8).
    #[default]
    Ready,
    Ended(u32),
    /// SELECT: until the fighter stands (0x800B3778).
    Settling,
    /// The step played, and its frames left (0x800B7D84).
    Playing(usize, u32),
}

pub struct Practice {
    /// The fighters' names (COMBO PLAYER's).
    pub names: [String; 2],
    /// Their move sets (their combos), and the demo of `values[2][2]`'s combo `values[2][3]`.
    pub movesets: [i64; 2],
    demo: Demo,
    select: bool,
    /// COMBO REPLAY (0x800B8730): the frames since the last one, those since the player last stood, the dummy's combo.
    since_replay: usize,
    since_free: usize,
    combo: u32,
    pub data: PracticeData,
    pub mode: PracticeMode,
    /// The menu is open (the fight is paused).
    pub open: bool,
    /// Its COMMAND LIST is open over it.
    pub commands: bool,
    mode_select: bool,
    cursor_mode: usize,
    cursor_sub: [usize; 3],
    /// Item 0 reads OK once a setting changed, CANCEL before.
    changed: bool,
    /// Settings per sub-menu item (value index), by mode.
    values: [[usize; 8]; 3],
    /// The menu opened by itself once.
    opened_once: bool,
    startup: u32,
    stats: [Stats; 2],
    markers: Vec<Marker>,
    frame: u32,
}

impl Practice {
    pub fn new(data: PracticeData) -> Self {
        // defaults (0x800B2894): ATTACK DATA on, CPU MEDIUM / STAGE 3, dummy STAND
        let mut values = [[0; 8]; 3];
        for v in &mut values {
            v[4] = 1;
        }
        values[1][2] = 1;
        values[1][3] = 2;
        values[1][4] = 1;
        let startup = data.startup;
        Self {
            names: Default::default(),
            movesets: [-1; 2],
            demo: Demo::default(),
            select: false,
            since_replay: 0,
            since_free: 0,
            combo: 0,
            data,
            mode: PracticeMode::Freestyle,
            open: false,
            commands: false,
            mode_select: true,
            cursor_mode: 0,
            cursor_sub: [0; 3],
            changed: false,
            values,
            opened_once: false,
            startup,
            stats: [Stats::default(); 2],
            markers: Vec::new(),
            frame: 0,
        }
    }

    fn mode_index(&self) -> usize {
        self.mode as usize
    }

    /// HIT ANALYSIS (item 5 in every sub-menu): the fighters lit green while they can take a command, red while not (0x800B66B8).
    pub fn analysis(&self) -> bool {
        self.values[self.mode_index()][5] == 1
    }

    /// ATTACK DATA (item 4 in every sub-menu).
    fn attack_data(&self) -> bool {
        self.values[self.mode_index()][4] == 1
    }

    /// The dummy's TRAINING DUMMY setting (freestyle only; combo training stands).
    pub fn dummy(&self) -> usize {
        if self.mode == PracticeMode::Freestyle {
            self.values[0][2]
        } else {
            STAND
        }
    }

    /// VS CPU: (difficulty 0..2, level 0..9).
    pub fn cpu(&self) -> Option<(usize, usize)> {
        (self.mode == PracticeMode::VsCpu).then_some((self.values[1][2], self.values[1][3]))
    }

    /// The dummy is played from the second pad / keyboard layout.
    pub fn dummy_on_pad2(&self) -> bool {
        self.dummy() == CONTROLLER
    }

    /// The dummy guards without a direction (+0xCA): AUTO GUARD (0x800B82B8) and CONTROLLER (0x800B4264) alone; the
    /// others take every hit they hold no guard against.
    pub fn dummy_guards(&self) -> bool {
        matches!(self.dummy(), AUTO_GUARD | CONTROLLER)
    }

    /// COUNTER ATTACKS (1P FREESTYLE's alone, 0x800B39F8): the hits on the dummy are counter hits.
    pub fn counters(&self) -> bool {
        self.mode == PracticeMode::Freestyle && self.values[0][3] == 1
    }

    /// COMBO PLAYER's combos.
    fn combos(&self) -> &[Vec<Input>] {
        self.data.combos.by_moveset.get(&self.movesets[self.values[2][2].min(1)]).map_or(&[], Vec::as_slice)
    }

    /// COMBO TRAINING each fight frame: SELECT plays COMBO PLAYER's combo of COMBO TYPE, once that fighter stands
    /// (0x800B3328); a hit on them ends it. The pad it plays, and whose.
    pub fn combo_step(&mut self, select: bool, f: &tekken_sim::Fight) -> Option<(usize, Pad)> {
        // (the others' SELECT is COMBO REPLAY's)
        if self.mode != PracticeMode::ComboTraining {
            return None;
        }
        let pressed = !std::mem::replace(&mut self.select, select) && select;
        let side = self.values[2][2].min(1);
        let fighter = &f.fighters[side];
        let combo = self.combos().get(self.values[2][3])?;
        let mut pad = Pad::default();
        match self.demo {
            Demo::Ready | Demo::Ended(_) if pressed => self.demo = Demo::Settling,
            Demo::Ended(n) => self.demo = if n > 1 { Demo::Ended(n - 1) } else { Demo::Ready },
            Demo::Ready => {}
            Demo::Settling => {
                pad.up = fighter.next_is_lying(&f.data);
                if !pad.up && stands(fighter, &f.data) {
                    self.demo = Demo::Playing(0, combo.first().map_or(0, |i| i.frames));
                }
                return Some((side, pad));
            }
            Demo::Playing(..) if fighter.is_reacting() => self.demo = Demo::Ready,
            Demo::Playing(at, left) => {
                let next = if left > 0 { Some((at, left)) } else { combo.get(at + 1).map(|i| (at + 1, i.frames)) };
                let Some((at, left)) = next else {
                    self.demo = Demo::Ended(self.data.combos.blink);
                    return Some((side, pad));
                };
                pad = combo[at].pad(f.facing_right(side));
                self.demo = Demo::Playing(at, left.saturating_sub(1));
                return Some((side, pad));
            }
        }
        None
    }

    /// COMBO REPLAY after each fight frame (0x800B8730): the frames to show again, once a combo on the dummy of its
    /// setting's hits is over, or (MANUAL) on SELECT. `free`: the player stands.
    pub fn replay_step(&mut self, select: bool, free: bool) -> Option<usize> {
        const LEAST: usize = 90;
        const MOST: usize = 300;
        let was = std::mem::replace(&mut self.combo, self.stats[1].count);
        let pressed = !std::mem::replace(&mut self.select, select) && select;
        let ended = if self.combo == 0 { was } else { 0 };
        self.since_replay = (self.since_replay + 1).min(MOST);
        self.since_free = if was == 0 && self.combo == 0 && free { 0 } else { self.since_free + 1 };
        if self.since_replay < LEAST {
            return None;
        }
        let frames = match self.values[self.mode_index()][6] {
            // (+4, +5 and +6 COMBO)
            v @ 1..=3 if ended >= v as u32 + 3 => self.since_free + 30,
            4 if pressed => self.since_replay.min(280),
            _ => return None,
        };
        let frames = frames.min(self.since_replay).clamp(LEAST, MOST);
        (self.since_replay, self.since_free) = (0, 0);
        Some(frames - 2)
    }

    /// SELECT plays the combo (COMBO TRAINING) or shows the last seconds again (COMBO REPLAY's MANUAL).
    pub fn takes_select(&self) -> bool {
        match self.mode {
            PracticeMode::ComboTraining => !self.combos().is_empty(),
            _ => self.values[self.mode_index()][6] == 4,
        }
    }

    pub fn open_menu(&mut self) {
        self.demo = Demo::Ready;
        self.open = true;
        self.changed = false;
        self.cursor_sub = [0; 3];
    }

    /// Per fight step (also while paused): the menu opens by itself on the first fighting frame.
    pub fn step(&mut self, fighting: bool) {
        self.frame += 1;
        if fighting && !self.opened_once {
            self.opened_once = true;
            self.open_menu();
        }
        if self.open {
            return;
        }
        // nothing is drawn before the first menu and for 30 frames after it (0x800954BC grace)
        if self.opened_once {
            self.startup = self.startup.saturating_sub(1);
        }
        for s in &mut self.stats {
            s.timer = s.timer.saturating_sub(1);
        }
        for m in &mut self.markers {
            m.timer = m.timer.saturating_sub(1);
        }
        self.markers.retain(|m| m.timer > 0);
    }

    /// The hits of the last step. `neutral[v]`: side v acts freely again (its combo ends).
    pub fn hits(&mut self, hits: &[HitEvent], neutral: [bool; 2]) {
        for (v, free) in neutral.iter().enumerate() {
            if *free {
                self.stats[v].count = 0;
            }
        }
        for h in hits.iter().filter(|h| !h.blocked && h.damage > 0) {
            let s = &mut self.stats[h.victim];
            s.total += h.damage;
            s.base = h.base_damage;
            s.actual = h.damage;
            s.counter = h.counter;
            s.clean = h.clean;
            s.count = if s.count >= 99 { 0 } else { s.count + 1 };
            s.combo_damage = if s.count >= 2 { (s.combo_damage + h.damage).clamp(-999, 999) } else { h.damage };
            if s.count >= 2 {
                s.shown = s.count;
                s.timer = self.data.combo_frames;
            }
            // markers on the dummy, at the hit point
            if h.victim == 1 {
                let d = &self.data;
                let kind = d.marker_kinds.iter().find(|(m, _)| *m == h.mask).map_or(d.marker_default, |k| k.1);
                let kind = (!d.no_marker.contains(&h.mask)).then_some(kind);
                if self.markers.len() >= d.marker_ring {
                    self.markers.remove(0);
                }
                self.markers.push(Marker { kind, timer: d.marker_frames, point: h.point / tekken::UNITS, screen: Default::default() });
            }
        }
    }

    /// The dummy's pad (freestyle actions, 0x800B81A8); `facing_right`: the dummy faces +x; `low`: the attacker's
    /// current move hits low; `down`: the dummy's next move is a lying one, so it holds up to get up instead of
    /// its action (0x800B82E4, every action; not for `inactive_moveset`). `roll`: struck, whether a quick roll's buttons
    /// are down on this frame (every other one while the move can roll, 0x800B84CC); the quick rolls hold up only
    /// when it is None.
    pub fn dummy_pad(&self, facing_right: bool, low: bool, down: bool, roll: Option<bool>) -> Pad {
        let back = |p: Pad| if facing_right { Pad { left: true, ..p } } else { Pad { right: true, ..p } };
        if let (Some(press), QUICK_ROLL_DOWN | QUICK_ROLL_UP) = (roll, self.dummy()) {
            // (down: 3+4, 0x60; up: 1+2, 0x90)
            let buttons = if self.dummy() == QUICK_ROLL_DOWN { 0b1100 } else { 0b0011 };
            return Pad { buttons: if press { buttons } else { 0 }, ..Pad::default() };
        }
        if down {
            return Pad { up: true, ..Pad::default() };
        }
        match self.dummy() {
            CROUCH => Pad { down: true, ..Pad::default() },
            STAND_GUARD => back(Pad::default()),
            CROUCH_GUARD => back(Pad { down: true, ..Pad::default() }),
            GUARD_ALL | AUTO_GUARD => back(Pad { down: low, ..Pad::default() }),
            _ => Pad::default(),
        }
    }

    /// A menu key while the menu is open.
    pub fn key(&mut self, key: Key) -> Action {
        // the command list: START or a button back to the menu (its directions scroll it, the app's)
        if self.commands {
            if matches!(key, Key::Start | Key::Button(_) | Key::Back) {
                sfx::play(sfx::pick());
                self.commands = false;
            }
            return Action::None;
        }
        // the practice menu's sounds (record 6): cursor and value changes 0x546C, confirm 0x4CEB
        match key {
            Key::Up | Key::Down | Key::Left | Key::Right => sfx::play(sfx::cursor()),
            Key::Start | Key::Button(_) => sfx::play(sfx::back()),
            Key::Back => {}
        }
        if self.mode_select {
            let n = self.data.mode_select.items.len().max(1);
            match key {
                Key::Up | Key::Down => {
                    self.cursor_mode = if key == Key::Down { (self.cursor_mode + 1) % n } else { (self.cursor_mode + n - 1) % n };
                    // landing on a mode switches to it at once (0x800B44FC)
                    self.mode = match self.cursor_mode {
                        1 => PracticeMode::VsCpu,
                        2 => PracticeMode::ComboTraining,
                        0 => PracticeMode::Freestyle,
                        _ => self.mode,
                    };
                }
                Key::Start | Key::Button(_) => match self.cursor_mode {
                    0..=2 => {
                        self.mode_select = false;
                        self.changed = false;
                        self.cursor_sub = [0; 3];
                    }
                    3 => {
                        self.open = false;
                        return Action::PlayerSelect;
                    }
                    _ => {
                        self.open = false;
                        return Action::Reset;
                    }
                },
                Key::Back => {
                    self.open = false;
                    return Action::Closed;
                }
                _ => {}
            }
            return Action::None;
        }
        let m = self.mode_index();
        let items = self.data.menus.get(m).map_or(0, |mm| mm.items.len()).max(1);
        let combos = self.combos().len();
        let cur = &mut self.cursor_sub[m];
        match key {
            Key::Up => *cur = (*cur + items - 1) % items,
            Key::Down => *cur = (*cur + 1) % items,
            Key::Left | Key::Right => {
                let len = match (m, *cur) {
                    (2, 2) => 2,
                    (2, 3) => combos,
                    _ => self.data.menus.get(m).and_then(|mm| mm.items.get(*cur)).map_or(0, |i| if i.ok_cancel { 0 } else { i.values.len() }),
                };
                if len > 0 {
                    let v = &mut self.values[m][*cur];
                    *v = if key == Key::Right { (*v + 1) % len } else { (*v + len - 1) % len };
                    // (another COMBO PLAYER: the first of their combos)
                    if (m, *cur) == (2, 2) {
                        self.values[2][3] = 0;
                    }
                    self.changed = true;
                }
            }
            Key::Start | Key::Button(_) => {
                let last = items - 1;
                if *cur == 0 {
                    self.open = false;
                    return Action::Closed;
                } else if *cur == last {
                    self.mode_select = true;
                } else if *cur == 1 && self.data.commands {
                    // COMMAND LIST: the player's list over the menu (0x80078BCC); an older pack has none
                    self.commands = true;
                } else {
                    // a value item: back to OK
                    *cur = 0;
                }
            }
            Key::Back => self.mode_select = true,
        }
        Action::None
    }

    /// Everything practice draws, in front of the fight: "PRACTICE MODE" during the fly-in, the attack data and
    /// the open menu. `project`: a point in metres to the 368x480 screen.
    pub fn draw(&self, ctx: &egui::Context, art: &Art, intro: bool, project: &dyn Fn(glam::Vec3) -> Option<(f32, f32)>) {
        let v = View::fit(ctx.content_rect());
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("practice"))).with_clip_rect(v.rect);
        if intro {
            let t = &self.data.intro;
            art.text(&painter, &v, t.font, t.colour, t.x, t.y, &t.text, Color32::WHITE);
        }
        self.draw_hud(&painter, &v, art, project);
        if !self.open && self.startup == 0 {
            self.draw_combo(&painter, &v, art);
        }
        if self.open && !self.commands {
            self.draw_menu(&painter, &v, art);
        }
    }

    /// The menu box and its lines (0x800B5318 / 0x800B545C...).
    fn draw_menu(&self, painter: &egui::Painter, v: &View, art: &Art) {
        let d = &self.data;
        let (menu, k, cursor) = if self.mode_select {
            (&d.mode_select, 0, self.cursor_mode)
        } else {
            let m = self.mode_index();
            match d.menus.get(m) {
                Some(menu) => (menu, 1, self.cursor_sub[m]),
                None => return,
            }
        };
        let (border, panel) = d.boxes[k];
        let [r, g, b] = d.border_rgb;
        Art::shade(painter, v, border, [Color32::from_rgb(r, g, b); 4]);
        let [r, g, b] = d.panel_rgb;
        Art::shade(painter, v, panel, [Color32::from_rgb(r, g, b); 4]);
        let x = d.menu_x[k];
        art.text(painter, v, d.title_font, d.title_colour, x, d.title_y, &menu.title, Color32::WHITE);
        let m = self.mode_index();
        for (i, item) in menu.items.iter().enumerate() {
            let colour = if i == cursor { d.selected_colour } else { d.item_colour };
            if item.ok_cancel {
                let t = item.values.get(usize::from(!self.changed)).map_or("OK", |s| s.as_str());
                art.text(painter, v, 0, colour, x, item.y, t, Color32::WHITE);
                continue;
            }
            // (COMBO TRAINING's player, by number and name, and type: 0x800B5E10)
            if (k, m, i) == (1, 2, 2) {
                let side = self.values[2][2].min(1);
                art.text(painter, v, 0, colour, x, item.y, &item.text.replace("%d", &(side + 1).to_string()), Color32::WHITE);
                art.text(painter, v, 0, colour, d.combos.name_x, item.y, &self.names[side], Color32::WHITE);
                continue;
            }
            art.text(painter, v, 0, colour, x, item.y, &item.text, Color32::WHITE);
            if (k, m, i) == (1, 2, 3) {
                let value = if self.combos().is_empty() { d.combos.none.clone() } else { (self.values[2][3] + 1).to_string() };
                art.text(painter, v, 0, colour, x + d.value_right - art.text_w(0, &value), item.y, &value, Color32::WHITE);
                continue;
            }
            if k == 1 && !item.values.is_empty() {
                let val = self.values[m][i];
                let roll = item.value_y.is_some() && (6..=7).contains(&val);
                let text = if roll { d.quick_roll[val - 6].clone() } else { item.values.get(val).cloned().unwrap_or_default() };
                let y = item.value_y.unwrap_or(item.y);
                let right = x + d.value_right;
                let x0 = right - art.text_w(0, &text);
                // the quick rolls' last letter (d / u): the printer's arrow for it (the text's colour's CLUT, as the
                // font's)
                let arrow = d.arrows.iter().find(|a| roll && text.ends_with(a.0)).map(|a| a.1);
                if let Some([au, av]) = arrow {
                    let n = text.chars().count().saturating_sub(1);
                    let head: String = text.chars().take(n).collect();
                    art.text(painter, v, 0, colour, x0, y, &head, Color32::WHITE);
                    let t = Tex { page: d.arrow_page, bpp: 4, u: au, v: av, clut: Some(art.font_clut(0, colour)) };
                    art.sprite(painter, v, &["exe", "r010"], &t, d.arrow_size[0], d.arrow_size[1], x0 + art.text_w(0, &head), y, Color32::WHITE);
                } else {
                    art.text(painter, v, 0, colour, x0, y, &text, Color32::WHITE);
                }
            }
        }
    }

    /// The combo's keys (0x800B7648: each direction and button as it comes, the last ones when there are too many),
    /// those played lit, and the hints (0x800B6248).
    fn draw_combo(&self, painter: &egui::Painter, v: &View, art: &Art) {
        let hint = |t: &Text| art.text(painter, v, t.font, t.colour, t.x, t.y, &t.text, Color32::WHITE);
        let manual = self.mode == PracticeMode::Freestyle && self.values[0][6] == 4;
        if manual {
            hint(&self.data.replay_hint);
        }
        let c = &self.data.combos;
        let Some(combo) = self.combos().get(self.values[2][3]).filter(|_| self.mode == PracticeMode::ComboTraining) else { return };
        match self.demo {
            Demo::Playing(..) => hint(&c.playing),
            Demo::Settling => {}
            _ => hint(&c.play),
        }
        let lit = |k: usize| match self.demo {
            Demo::Playing(at, _) => k <= at,
            Demo::Ended(n) => n & 0x10 == 0,
            _ => false,
        };
        let keys = keys(combo);
        let [x, dx, y] = c.row;
        for (n, &(k, direction, buttons)) in keys[keys.len().saturating_sub(c.most)..].iter().enumerate() {
            let (x, lit) = (x + dx * n as f32, usize::from(lit(k)));
            let tex = |uv: [u32; 2], clut: [u32; 2]| Tex { page: c.page, bpp: 4, u: uv[0], v: uv[1], clut: Some(clut) };
            if direction != 0 {
                let Some(&[tu, tv, mx, my]) = c.directions.get(clockwise(direction)) else { continue };
                let [w, h] = c.direction_size;
                let (wf, hf) = (w as f32, h as f32);
                let (x, dw) = if mx != 0 { (x + wf, -wf) } else { (x, wf) };
                let (y, dh) = if my != 0 { (y + hf, -hf) } else { (y, hf) };
                art.quad(painter, v, &["exe", "r010"], &tex([tu, tv], c.direction_cluts[lit]), w, h, [x, y, dw, dh], [Color32::WHITE; 4]);
            } else {
                let ([w, h], [ku, ring, kv]) = (c.key_size, c.key_uv);
                // (0x800B6C28: square, triangle, cross, circle the CLUT's bits, eight to a row)
                let b = u32::from(Input { buttons, ..Input::default() }.pad(true).buttons);
                let clut = [c.key_clut[0] + 16 * (b & 7), c.key_clut[1] + (b >> 3)];
                art.sprite(painter, v, &["exe", "r010"], &tex([ring, kv], c.ring_cluts[lit]), w, h, x, y, Color32::WHITE);
                art.sprite(painter, v, &["exe", "r010"], &tex([ku, kv], clut), w, h, x, y, Color32::WHITE);
            }
        }
    }

    /// The attack data over the fight (0x800B6248); `project`: metres -> screen pixels (368x480).
    fn draw_hud(&self, painter: &egui::Painter, v: &View, art: &Art, project: &dyn Fn(glam::Vec3) -> Option<(f32, f32)>) {
        if self.open || self.startup > 0 || !self.attack_data() {
            return;
        }
        let d = &self.data;
        let text = |t: &Text, colour: u32, x: f32, y: f32, s: &str| art.text(painter, v, t.font, colour, x, y, s, Color32::WHITE);
        // TOTAL DMG: what the player dealt (left) and took (right)
        let total = |s: &Stats| d.total.text.replace("%d", &s.total.to_string());
        text(&d.total, d.total.colour, d.total_x[0], d.total.y, &total(&self.stats[1]));
        text(&d.total, d.total.colour, d.total_x[1], d.total.y, &total(&self.stats[0]));
        let s = &self.stats[1];
        let pct = if s.base != 0 && s.actual != 0 { s.actual * 100 / s.base } else { 0 };
        let colour = d.last_colours[match s.actual.cmp(&s.base) {
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Greater => 2,
        }];
        let last = d.last_hit.text.replacen("%03d", &format!("{:03}", s.actual), 1).replacen("%03d", &format!("{pct:03}"), 1).replace("%%", "%");
        text(&d.last_hit, colour, d.last_hit.x, d.last_hit.y, &last);
        if s.counter {
            text(&d.counter, d.counter.colour, d.counter.x, d.counter.y, &d.counter.text);
        }
        if s.clean {
            text(&d.clean, d.clean.colour, d.clean.x, d.clean.y, &d.clean.text);
        }
        // the combo box: hits + COMBO, damage + DAMAGE, for 90 frames after a combo hit
        if s.timer > 0 && s.shown >= 2 && s.combo_damage > 0 {
            let hits = s.shown.to_string();
            text(&d.hits, d.hits.colour, d.hits.x, d.hits.y, &hits);
            let lx = d.combo_label_x[usize::from(s.shown >= 10)];
            text(&d.combo_label, d.combo_label.colour, lx, d.combo_label.y, &d.combo_label.text);
            let dmg = s.combo_damage;
            text(&d.damage, d.damage.colour, d.damage.x, d.damage.y, &dmg.to_string());
            let a = dmg.abs();
            let dx = d.damage_dx[if a < 10 {
                0
            } else if a < 100 {
                1
            } else {
                2
            }] + if dmg < 0 { d.negative_dx } else { 0.0 };
            text(&d.damage_label, d.damage_label.colour, d.damage_label.x + dx, d.damage_label.y, &d.damage_label.text);
        }
        // HIGH / MID / LOW / ! at the hit point (burst under the label)
        let (bu, bv, bclut, bspecial) = d.burst;
        for m in self.markers.iter().rev() {
            if m.screen.get().is_none() {
                m.screen.set(project(m.point));
            }
            let (Some((x, y)), Some(kind)) = (m.screen.get(), m.kind) else { continue };
            let special = kind == 3;
            let burst = Tex { page: d.marker_page, bpp: 4, u: bu, v: bv, clut: Some(if special { bspecial } else { bclut }) };
            let [bw, bh] = d.burst_size;
            art.sprite(painter, v, &["exe"], &burst, bw, bh, x - (bw / 2) as f32, y - (bh / 2) as f32, Color32::WHITE);
            if let Some(&(lu, lv, clut, w, h)) = d.labels.get(kind) {
                let t = Tex { page: d.marker_page, bpp: 4, u: lu, v: lv, clut: Some(clut) };
                art.sprite(painter, v, &["exe"], &t, w, h, x - w as f32 / 2.0, y - h as f32 / 2.0, Color32::WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Option<PracticeData> {
        let p = crate::test_assets().join("gamedata/screens.json");
        let b = kumite_fs::read(&p).ok()?;
        Some(PracticeData::load(&serde_json::from_slice(&b).ok()?))
    }

    fn hit(victim: usize, damage: i32, base: i32, mask: u32) -> HitEvent {
        HitEvent {
            attacker: 1 - victim,
            anim: String::new(),
            zone: 0,
            damage,
            base_damage: base,
            mask,
            blocked: false,
            counter: false,
            clean: false,
            strike: glam::Vec3::ZERO,
            limb: 0,
            ki: false,
            point: glam::Vec3::ZERO,
            victim,
            health: 100,
            finishing: false,
            throw: false,
        }
    }

    /// A downed dummy holds up to get up (0x800B82E4), whatever its action, the quick rolls too.
    #[test]
    fn a_downed_dummy_gets_up() {
        let Some(d) = data() else { return };
        let mut p = Practice::new(d);
        for value in STAND..CONTROLLER {
            p.values[0][2] = value;
            assert!(p.dummy_pad(true, false, true, None).up, "dummy {value}");
        }
        p.values[0][2] = CROUCH;
        assert!(p.dummy_pad(true, false, false, None).down && !p.dummy_pad(true, false, false, None).up);
    }

    /// Knocked down (lying face up, common alias 153), the dummy gets up in every TRAINING DUMMY action: it holds up
    /// from the first lying frame (0x800B82E4), so its get-up starts as soon as the lying move takes up, and it is
    /// on its feet when the get-up ends.
    #[test]
    fn a_knocked_down_dummy_gets_up() {
        let (Some(d), Ok(a)) = (data(), ok_pak_assets::Assets::new(crate::test_assets())) else { return };
        let mut p = Practice::new(d);
        for value in STAND..CONTROLLER {
            p.values[0][2] = value;
            let mut g = tekken::Game::load(&a, [71, 71]).expect("Paul");
            assert!(g.fight.fighters[1].play_alias(153));
            let lying = |g: &tekken::Game| g.fight.fighters[1].current_move(&g.fight.data).posture.raw & 0x204 != 0;
            let mut up = None;
            for k in 0..60 {
                let f = &g.fight;
                let pad = p.dummy_pad(f.facing_right(1), false, f.fighters[1].next_is_lying(&f.data), None);
                g.step([Pad::default(), pad]);
                up = up.or((!lying(&g)).then_some(k));
            }
            assert!(up.is_some_and(|k| k <= 2) && !lying(&g), "dummy {value}: up at {up:?}");
        }
    }

    /// Paul's d/f+2 at the dummy: only the ones that guard take no damage.
    #[test]
    fn only_a_guarding_dummy_blocks() {
        let (Some(d), Ok(a)) = (data(), ok_pak_assets::Assets::new(crate::test_assets())) else { return };
        let mut p = Practice::new(d);
        for value in STAND..=CONTROLLER {
            p.values[0][2] = value;
            let mut g = tekken::Game::load(&a, [71, 71]).expect("Paul");
            let full = g.fight.fighters[1].health;
            for k in 0..200 {
                g.fight.fighters[1].guard_input = p.dummy_guards();
                let f = &g.fight;
                let near = (f.fighters[0].root() - f.fighters[1].root()).length() / tekken::UNITS < 1.3;
                let own = match k % 12 {
                    0 if near => Pad { right: true, down: true, buttons: 2, ..Pad::default() },
                    _ => Pad { right: !near, ..Pad::default() },
                };
                let pad = if value == CONTROLLER { Pad::default() } else { p.dummy_pad(f.facing_right(1), false, false, None) };
                g.step([own, pad]);
            }
            // (a mid: crouching does not guard it)
            let guards = matches!(value, STAND_GUARD | GUARD_ALL | AUTO_GUARD | CONTROLLER);
            assert_eq!(g.fight.fighters[1].health == full, guards, "dummy {value}");
        }
    }

    /// COUNTER ATTACKS: Paul's d/f+2 on the standing dummy is a counter hit, for the damage of a plain one.
    #[test]
    fn counter_attacks_make_counter_hits() {
        let (Some(d), Ok(a)) = (data(), ok_pak_assets::Assets::new(crate::test_assets())) else { return };
        let mut p = Practice::new(d);
        let mut first = |on: usize| {
            p.values[0][3] = on;
            let mut g = tekken::Game::load(&a, [71, 71]).expect("Paul");
            g.fight.fighters[1].guard_input = p.dummy_guards();
            g.fight.fighters[1].countered = p.counters();
            for k in 0..200 {
                let f = &g.fight;
                let near = (f.fighters[0].root() - f.fighters[1].root()).length() / tekken::UNITS < 1.3;
                let own = if near && k % 12 == 0 { Pad { right: true, down: true, buttons: 2, ..Pad::default() } } else { Pad { right: !near, ..Pad::default() } };
                g.step([own, Pad::default()]);
                if let Some(h) = g.fight.hits.iter().find(|h| h.victim == 1) {
                    return (h.counter, h.damage);
                }
            }
            panic!("no hit");
        };
        let (plain, countered) = (first(0), first(1));
        assert!(!plain.0 && countered.0 && plain.1 == countered.1 && plain.1 > 0, "{plain:?} {countered:?}");
        p.mode = PracticeMode::ComboTraining;
        assert!(!p.counters());
    }

    /// COMBO TRAINING: SELECT plays the fighter's combos of the original's table on the standing dummy: each lands, and
    /// the first of Paul's as one combo; then the fighter is the player's again.
    #[test]
    fn combos_play_on_the_dummy() {
        let (Some(d), Ok(a)) = (data(), ok_pak_assets::Assets::new(crate::test_assets())) else { return };
        if d.combos.by_moveset.is_empty() {
            return; // (a pack from before the combos)
        }
        let mut p = Practice::new(d);
        p.mode = PracticeMode::ComboTraining;
        let (mut landed, mut shown) = (Vec::new(), 0);
        // (a model of each fighter's: Paul, and the others by their move sets)
        let mut seen = std::collections::HashSet::new();
        let sets = p.data.combos.by_moveset.len();
        for model in 0..279 {
            if landed.iter().map(|l: &(i64, usize, usize)| l.0).collect::<std::collections::HashSet<_>>().len() == sets {
                break;
            }
            let Ok(g) = tekken::Game::load(&a, [model, 71]) else { continue };
            let set = g.fight.fighters[0].moveset.moveset_id.unwrap_or(-1);
            if !seen.insert(set) {
                continue;
            }
            p.movesets = [set, -1];
            for kind in 0..p.combos().len() {
                p.values[2][3] = kind;
                p.demo = Demo::Ready;
                let mut g = tekken::Game::load(&a, [model, 71]).expect("the fighter");
                let (mut hits, mut played, mut done) = (0, 0, None);
                for k in 0..900 {
                    g.fight.fighters[1].guard_input = p.dummy_guards();
                    let f = &g.fight;
                    let near = (f.fighters[0].root() - f.fighters[1].root()).length() / tekken::UNITS < 1.2;
                    let mut pads = [Pad { right: !near && p.demo == Demo::Ready && done.is_none(), ..Pad::default() }, Pad::default()];
                    let select = near && p.demo == Demo::Ready && done.is_none();
                    let pad = p.combo_step(select, f);
                    if let Some((side, pad)) = pad {
                        assert_eq!(side, 0);
                        pads[side] = pad;
                        played += u32::from(matches!(p.demo, Demo::Playing(..)));
                    }
                    if matches!(p.demo, Demo::Ended(_)) && done.is_none() {
                        done = Some(k);
                    }
                    g.step(pads);
                    hits += g.fight.hits.iter().filter(|h| h.victim == 1).count();
                    if done.is_some_and(|d| k > d + 120) {
                        break;
                    }
                }
                let frames: u32 = p.combos()[kind].iter().map(|i| i.frames).sum();
                assert!(done.is_some() && played >= frames, "move set {set}, combo {kind}: {played} of {frames} frames");
                shown += 1;
                landed.push((set, kind, hits));
            }
        }
        println!("{landed:?}");
        assert_eq!(shown, p.data.combos.by_moveset.values().map(Vec::len).sum::<usize>());
        let missed: Vec<_> = landed.iter().filter(|l| l.2 < 2).collect();
        assert!(missed.is_empty(), "under two hits: {missed:?}");
    }

    /// The keys' row: a direction or a press once while it is held; the pad mirrored facing left.
    #[test]
    fn combo_inputs_show_and_mirror() {
        let i = |direction, buttons| Input { buttons, direction, frames: 3 };
        // down, down-forward, forward, right punch held on, right punch with left kick
        let combo = [i(0, 0), i(4, 0), i(6, 0), i(2, 0), i(2, 1), i(0, 1), i(0, 5)];
        assert_eq!(keys(&combo), [(1, 4, 0), (2, 6, 0), (3, 2, 0), (4, 0, 1), (6, 0, 5)]);
        assert_eq!([4, 6, 2, 8, 0].map(clockwise), [5, 4, 3, 7, 0]);
        let pad = i(6, 1).pad(true);
        assert!(pad.down && pad.right && !pad.left && pad.buttons == 2);
        assert!(i(6, 1).pad(false).left && !i(6, 1).pad(false).right);
    }

    /// COMBO REPLAY: after a combo of the setting's hits, once it is over; MANUAL on SELECT; not again within 90 frames.
    #[test]
    fn a_combo_is_shown_again() {
        let Some(d) = data() else { return };
        let mut p = Practice::new(d);
        let mut run = |setting: usize, hits: u32, select: bool| {
            (p.values[0][6], p.since_replay, p.combo) = (setting, 0, 0);
            let mut shown = Vec::new();
            for k in 0..400 {
                // (a hit every 20 frames from frame 100)
                p.stats[1].count = if (100..100 + 20 * hits).contains(&k) { (k - 100) / 20 + 1 } else { 0 };
                shown.extend(p.replay_step(select && k == 200, k < 90).map(|n| (k, n)));
            }
            shown
        };
        assert_eq!(run(0, 6, true), []);
        // (over on frame 180, free up to frame 89: 91 frames and 30)
        assert_eq!(run(1, 4, false), [(180, 91 + 30 - 2)]);
        assert_eq!(run(2, 4, false), []);
        assert_eq!(run(3, 6, false).len(), 1);
        assert_eq!(run(4, 6, true), [(200, 201 - 2)]);
        assert_eq!(run(4, 6, false), []);
    }

    /// The bout shows its last frames again and the fight goes on, the fighters where they were.
    #[test]
    fn hit_analysis_tells_who_is_free() {
        let Ok(a) = ok_pak_assets::Assets::new(crate::test_assets()) else { return };
        let mut g = tekken::Game::load(&a, [71, 71]).expect("the fighters");
        for _ in 0..30 {
            g.step([Pad::default(); 2]);
        }
        let free = |g: &tekken::Game| g.fight.fighters[0].free(&g.fight.data);
        assert!(free(&g), "standing");
        g.step([Pad { buttons: 8, ..Pad::default() }, Pad::default()]);
        let kick: Vec<bool> = (0..60)
            .map(|_| {
                g.step([Pad::default(); 2]);
                free(&g)
            })
            .collect();
        assert!(!kick[3] && kick[59], "a kick is not free, its end is: {kick:?}");
    }

    #[test]
    fn an_instant_replay_returns_to_the_fight() {
        use tekken::bout::{Bout, Phase};
        let Ok(a) = ok_pak_assets::Assets::new(crate::test_assets()) else { return };
        let mut b = Bout::new(tekken::Game::load(&a, [71, 71]).expect("Paul"), tekken::ai_data(&a).expect("the CPU's data"), 2, false);
        (b.free, b.cpu) = (true, [None, None]);
        for _ in 0..200 {
            b.step([Pad::default(); 2]);
        }
        assert_eq!(b.phase, Phase::Fight);
        let roots = |b: &Bout| [0, 1].map(|i| b.game.fight.fighters[i].root());
        let at = roots(&b);
        b.instant_replay(100);
        let mut n = 0;
        while b.replay_frame().is_some() {
            b.step([Pad::default(); 2]);
            n += 1;
            assert!(n < 700);
        }
        // (at least the K.O. replay's fewest frames, at half speed)
        assert!((280..=300).contains(&n), "{n}");
        assert!(b.phase == Phase::Fight && b.game.display.is_none() && roots(&b) == at);
    }

    /// Launched, the QUICK ROLL dummies press their roll on every other frame and roll as they land, each to its side;
    /// the standing one lies there first.
    #[test]
    fn a_launched_dummy_quick_rolls() {
        let (Some(d), Ok(a)) = (data(), ok_pak_assets::Assets::new(crate::test_assets())) else { return };
        let mut p = Practice::new(d);
        let mut ends = Vec::new();
        for value in [STAND, QUICK_ROLL_DOWN, QUICK_ROLL_UP] {
            p.values[0][2] = value;
            let mut g = tekken::Game::load(&a, [71, 71]).expect("Paul");
            let (mut pressed, mut reacted, mut moves) = (0, false, Vec::new());
            for k in 0..240u64 {
                g.fight.fighters[1].guard_input = p.dummy_guards();
                let f = &g.fight;
                let (d, gd) = (&f.fighters[1], &f.data);
                let roll = d.may_quick_roll(gd).map(|can| can && f.frame & 1 == 1);
                reacted |= roll.is_some();
                let pad = p.dummy_pad(f.facing_right(1), false, d.next_is_lying(gd), roll);
                pressed += u32::from(pad.buttons != 0);
                // the attacker: up to him, then d/f+2, the launcher
                let near = (f.fighters[0].root() - d.root()).length() / tekken::UNITS < 1.3;
                let own = match k {
                    0..90 if !near && !reacted => Pad { right: true, ..Pad::default() },
                    _ if near && !reacted && k % 12 == 0 => Pad { right: true, down: true, buttons: 2, ..Pad::default() },
                    _ => Pad::default(),
                };
                let anim = d.current_move(gd).anim.clone();
                if reacted && moves.last() != Some(&anim) {
                    moves.push(anim);
                }
                g.step([own, pad]);
            }
            assert!(reacted, "the launcher hits");
            assert_eq!(pressed > 0, value != STAND, "dummy {value}: {pressed} {moves:?}");
            ends.push(moves);
        }
        assert!(ends[0] != ends[1] && ends[1] != ends[2] && ends[0] != ends[2], "each gets up its own way: {ends:?}");
    }

    #[test]
    fn the_menu_opens_by_itself_and_switches_modes() {
        let Some(d) = data() else { return };
        assert!(d.mode_select.items.len() == 5 && d.mode_select.items.iter().all(|i| !i.text.is_empty()));
        let mut p = Practice::new(d);
        p.step(false);
        assert!(!p.open);
        p.step(true);
        assert!(p.open, "opens on the first fighting frame");
        p.key(Key::Down);
        assert_eq!(p.mode, PracticeMode::VsCpu, "moving the cursor switches the mode");
        p.key(Key::Start);
        assert_eq!(p.cpu(), Some((1, 2)), "MEDIUM, STAGE 3 by default");
        p.key(Key::Down);
        p.key(Key::Down);
        p.key(Key::Right);
        assert_eq!(p.cpu(), Some((2, 2)));
        assert!(p.changed, "item 0 now reads OK");
        p.key(Key::Start);
        assert_eq!(p.cursor_sub[1], 0, "confirm on a value goes back to OK");
        assert_eq!(p.key(Key::Start), Action::Closed);
        assert!(!p.open);
    }

    #[test]
    fn combos_count_and_markers_appear() {
        let Some(d) = data() else { return };
        let mut p = Practice::new(d);
        p.opened_once = true;
        p.hits(&[hit(1, 10, 10, 0x412)], [false; 2]);
        p.hits(&[hit(1, 8, 10, 0x217)], [false; 2]);
        let s = p.stats[1];
        assert_eq!((s.total, s.count, s.shown, s.combo_damage, s.actual, s.base), (18, 2, 2, 18, 8, 10));
        assert_eq!(p.markers.iter().map(|m| m.kind).collect::<Vec<_>>(), [Some(0), Some(1)], "HIGH then MID");
        p.hits(&[], [false, true]);
        p.hits(&[hit(1, 5, 5, 0x10F)], [false; 2]);
        assert_eq!((p.stats[1].count, p.stats[1].combo_damage, p.stats[1].total), (1, 5, 23), "a new combo after recovering");
        p.hits(&[hit(1, 1, 1, 0x800), hit(1, 1, 1, 0x123)], [false; 2]);
        assert_eq!(p.markers.iter().map(|m| m.kind).collect::<Vec<_>>()[2..], [None, Some(0)], "0x800: no marker; others: HIGH");
    }
}
