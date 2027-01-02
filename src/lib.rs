//! The pak builder of Tekken 3, Tekken Tag Tournament and Tekken 4: the games' logic (`game/` and `sim/`, one for all
//! three, built into `logic/tekken.wasm`) and the player's own discs, as the converters read them, become one pak a
//! game. Tekken 4 plays on Tekken Tag Tournament's files, so its pak holds both discs.

use anyhow::{bail, ensure, Context, Result};
use ok_converter_common::disc::{Disc, Folder};
use ok_converter_common::io::{Ctx, DiscFile, Layered, Sub};
use ok_pak_common::builder::{Files, Game, Input, InputKind, Job, OldSave, Out, Pak, PakBuilder, Part, Saves, Source, Sources, Vfs, NOTE};
use ok_tekken1_converter::ps1::Source as Source1;
use ok_tekken3_arcade_converter::roms::{RomSet, ZipRoms};
use ok_tekken4_converter::{archive::Archive, index::Release};
use serde_json::{json, Map, Value};

mod tekken1;

const LOGIC: &[u8] = include_bytes!("../logic/tekken.wasm");
/// Where a converter puts the files the game reads as they are.
const ASSETS: &str = ok_tekken2_converter::pack::ASSETS;

const fn part(id: &'static str, name: &'static str, bytes: u64) -> Part {
    Part { id, name, bytes }
}
pub const T3: Input = Input {
    id: "t3",
    name: "Tekken 3",
    about: "PlayStation, USA (SLUS-00402).",
    choose: "Choose its disc image: the .cue (its .bin files beside it), .chd, .iso, .pbp, .ccd, .mds, .ecm, or a .zip, .7z, .tar, .gz, .xz or .zst of it.",
    required: true,
    kind: InputKind::Image,
    types: &[],
    bytes: 1_750_000_000,
    optional: &[part("endings", "Ending movies", 250_000_000), part("opening", "Opening movie", 34_000_000), part("movies", "Prologue movie", 7_000_000), part("music", "Music", 731_000_000)],
};
pub const T2: Input = Input {
    id: "t2",
    name: "Tekken 2",
    about: "PlayStation, USA v1.1. Its fighters join the roster, with their stages, music and endings. Optional.",
    required: false,
    bytes: 2_400_000_000,
    optional: &[part("endings", "Ending movies", 267_000_000), part("music", "Music", 668_000_000)],
    ..T3
};
pub const T1: Input = Input {
    id: "t1",
    name: "Tekken",
    about: "PlayStation, USA (SLUS-00006). Its 11 arenas join the game, for fights against the CPU, VS and practice. Optional.",
    required: false,
    bytes: 20_000_000,
    optional: &[],
    ..T3
};
pub const CS: Input = Input {
    id: "cs",
    name: "Counter-Strike",
    about: "Half-Life with Counter-Strike. Its levels become arenas, and two more Tekken Force stages. Optional.",
    choose: "Choose the Half-Life folder (with cstrike/ and valve/).",
    required: false,
    kind: InputKind::Folder,
    types: &["bsp", "wad"],
    bytes: 100_000_000,
    optional: &[],
};
pub const ARCADE: Input = Input {
    id: "t3arcade",
    name: "Tekken 3 Arcade",
    about: "The arcade game (Namco System 12). Its 3D stages replace the PlayStation game's. Optional.",
    choose: "Choose its ROM set: MAME's tekken3.zip.",
    required: false,
    kind: InputKind::Image,
    types: &["zip"],
    bytes: 30_000_000,
    optional: &[],
};
pub const TTT: Input = Input {
    id: "ttt",
    name: "Tekken Tag Tournament",
    about: "PlayStation 2, USA v2.00 (SLUS-20001).",
    choose: "Choose its disc image: the .cue (its .bin file beside it), .iso, .chd, or a .zip of it.",
    bytes: 990_000_000,
    optional: &[part("endings", "Endings", 178_000_000), part("opening", "Opening movie", 89_000_000), part("movies", "Arcade movie", 30_000_000), part("music", "Music", 209_000_000)],
    ..T3
};
pub const T4: Input = Input {
    id: "t4",
    name: "Tekken 4",
    about: "PlayStation 2, Europe (SCES-50878). The USA disc has no menus here yet.",
    bytes: 4_000_000_000,
    optional: &[part("music", "Music", 230_000_000), part("movies", "Movies", 2_850_000_000)],
    ..TTT
};
const T3_FIGHTERS: Input = Input { about: "PlayStation, USA (SLUS-00402). Its fighters who are not in the game join it. Optional.", required: false, optional: &[], ..T3 };
/// The games' version is the builder's: OpenKumite offers a pak its new logic only when they differ.
const VERSION: &str = env!("CARGO_PKG_VERSION");
const GAMES: [Game; 3] = [
    Game { id: "t3", name: T3.name, version: VERSION, data: 0, stage: None, inputs: &[T3, T2, T1, CS, ARCADE] },
    Game {
        id: "ttt",
        name: TTT.name,
        version: VERSION,
        data: 0,
        stage: None,
        inputs: &[TTT, T3_FIGHTERS, ARCADE, Input { about: "PlayStation 2, Europe (SCES-50878). Its arenas join the game's. Optional.", required: false, ..T4 }],
    },
    Game { id: "t4", name: T4.name, version: VERSION, data: 0, stage: None, inputs: &[T4, TTT, T3_FIGHTERS, ARCADE] },
];

/// The ROM set's files by name.
struct Roms<'a>(&'a dyn Folder);

impl RomSet for Roms<'_> {
    fn has(&self, name: &str) -> bool {
        self.0.file(name).is_some()
    }
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        self.0.file(name).with_context(|| format!("the ROM set has no {name}"))?.open()?.read_to_end(&mut data)?;
        Ok(data)
    }
}

fn roms(source: &Source) -> Result<Box<dyn RomSet + '_>> {
    let Files::Image { folder, name } = &source.files else { bail!("choose the ROM set's .zip, not a folder") };
    Ok(if name.to_ascii_lowercase().ends_with(".zip") {
        let file = folder.file(name).with_context(|| format!("there is no {name}"))?;
        Box::new(ZipRoms::new(file.open()?)?)
    } else {
        Box::new(Roms(folder.as_ref()))
    })
}

fn read_manifest(files: &dyn Vfs) -> Result<Map<String, Value>> {
    Ok(serde_json::from_slice(&files.read("manifest.json")?)?)
}
fn write_manifest(files: &dyn Vfs, manifest: &Map<String, Value>) -> Result<()> {
    files.write("manifest.json", serde_json::to_string_pretty(manifest)?.as_bytes())
}
/// The game reads what is in this part from its manifest, inside the pak in the folder `id`.
fn keep_manifest(files: &dyn Vfs, id: &str) -> Result<()> {
    files.write(&format!("{ASSETS}/{id}/manifest.json"), &files.read("manifest.json")?)
}

/// What the disc image did not hold (the manifest's `source.missing`: an ISO has no XA music, one without its audio tracks
/// no CD audio), for the player: the game plays without it.
fn missing(manifest: &Map<String, Value>) -> Option<String> {
    let missing: Vec<&str> = manifest.get("source")?["missing"].as_array()?.iter().filter_map(Value::as_str).collect();
    let (last, rest) = missing.split_last()?;
    let what = if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) };
    Some(format!("Without {what}: the disc image did not hold them. Use a full image (.cue with its .bin files, .chd, ...) to add them."))
}
fn tell_missing(job: &Job, id: &str) -> Result<()> {
    if let Some(note) = missing(&read_manifest(&job.folder(id))?) {
        (job.log)(&format!("{NOTE}{note}"));
    }
    Ok(())
}

/// What Counter-Strike, Tekken and Tekken 2 add to and change in Tekken 3's files, and the whole's manifest.
fn add_to_tekken3(job: &Job, t1: Option<&Disc>, t2: bool, cs: bool) -> Result<()> {
    let [extras, base, t2_files, cs_files] = ["extras", "t3", "t2", "cs"].map(|p| job.folder(p));
    let [t2_assets, cs_assets] = [&t2_files, &cs_files].map(|p| Sub { inner: p, prefix: ASSETS.into() });
    let view = Layered { top: &extras, below: vec![&t2_assets, &cs_assets, &base] };
    let ctx = job.ctx(&view);
    let mut parts = Map::new();
    if cs {
        job.go()?;
        ctx.log("[install] Counter-Strike");
        ok_hl_cs_converter::pack::install(&ctx, &cs_files).context("Counter-Strike")?;
        parts.insert("cs".into(), read_manifest(&cs_files)?.remove("levels").unwrap_or_default());
    }
    if let Some(disc) = t1 {
        job.go()?;
        ctx.log("[install] Tekken's arenas");
        tekken1::install(&ctx, &Source1 { data: Box::new(disc.data()?.clone()), cdda: Default::default() }).context("Tekken")?;
        parts.insert("t1".into(), json!({"disc": "SLUS-00006"}));
    }
    if t2 {
        job.go()?;
        ctx.log("[install] Tekken 2");
        ok_tekken2_converter::pack::install(&ctx, &t2_files).context("Tekken 2")?;
        parts.insert("t2".into(), read_manifest(&t2_files)?.remove("source").unwrap_or_default());
    }
    let mut whole = read_manifest(&base)?;
    whole.insert("packs".into(), Value::Object(parts));
    whole.insert("fingerprint".into(), json!(ok_tekken3_converter::convert_all::fingerprint(&view)?));
    write_manifest(&extras, &whole)
}

/// Tekken 3's fighters over Tekken Tag Tournament's files (`game`), with the whole's manifest, in `extras`.
pub fn add_to_tag(game: &dyn Vfs, t3: &dyn Vfs, extras: &dyn Vfs, log: &(dyn Fn(&str) + Sync)) -> Result<()> {
    extras.remove_all("")?;
    let view = Layered { top: extras, below: vec![game] };
    log("[install] Tekken 3's fighters");
    ok_tekken3_converter::ttt::install(&Ctx { out: &view, log, jobs: 1 }, t3).context("Tekken 3's fighters in Tekken Tag Tournament")?;
    let mut whole = read_manifest(game)?;
    whole.insert("fingerprint".into(), json!(ok_tekken_tag_converter::assets::fingerprint(&view)?));
    write_manifest(extras, &whole)
}

/// The player's copies for one pak, each opened before anything is converted.
pub struct Discs<'a> {
    from: &'a Sources,
    t3: Option<Disc>,
    t1: Option<Disc>,
    t2: Option<Disc>,
    levels: Option<&'a dyn Vfs>,
    arcade: Option<Box<dyn RomSet + 'a>>,
    tag: Option<Disc>,
    t4: Option<Disc>,
}

impl<'a> Discs<'a> {
    pub fn open(from: &'a Sources, job: &Job) -> Result<Self> {
        let disc = |id: &str| -> Result<Option<Disc>> { from.contains_key(id).then(|| job.disc(from, id)).transpose() };
        let levels = match from.get(CS.id).map(|s| &s.files) {
            Some(Files::Folder(folder)) => Some(folder.as_ref()),
            Some(Files::Image { .. }) => bail!("choose the Half-Life folder, not a file"),
            None => None,
        };
        let arcade = from.get(ARCADE.id).map(roms).transpose()?;
        Ok(Self { from, t3: disc("t3")?, t1: disc("t1")?, t2: disc("t2")?, levels, arcade, tag: disc("ttt")?, t4: disc("t4")? })
    }
    /// What the player leaves out of a copy, and what the pak never needs (`never`: ids and parts).
    fn skip<'b>(&'b self, id: &str, never: &[(&str, &'b str)]) -> Vec<&'b str> {
        let own = self.from.get(id).into_iter().flat_map(|s| s.skip.iter().map(String::as_str));
        own.chain(never.iter().filter(|n| n.0 == id).map(|n| n.1)).collect()
    }
    /// Tekken 3 with all that joins it, in [`Job::work`]: the folders in [`TEKKEN_3`].
    pub fn tekken3(&self, job: &Job, never: &[(&str, &str)]) -> Result<()> {
        // (the small parts first: what is wrong with one is told soon)
        self.stages(job)?;
        if let Some(folder) = self.levels {
            ok_hl_cs_converter::pack::convert(&job.ctx(&job.folder("cs")), folder)?;
        }
        if let Some(disc) = &self.t2 {
            let music = [2, 3].map(|n| disc.audio(n).map(|t| Box::new(t.clone()) as Box<dyn DiscFile>));
            ok_tekken2_converter::pack::convert(&job.ctx(&job.folder("t2")), disc.data()?, &music, &self.skip("t2", never))?;
            tell_missing(job, "t2")?;
        }
        self.tekken3_alone(job, never)?;
        if self.t1.is_some() || self.t2.is_some() || self.levels.is_some() {
            add_to_tekken3(job, self.t1.as_ref(), self.t2.is_some(), self.levels.is_some())?;
        }
        Ok(())
    }
    fn tekken3_alone(&self, job: &Job, never: &[(&str, &str)]) -> Result<()> {
        let disc = self.t3.as_ref().context("the t3 disc is missing")?;
        let music = disc.audio(2).map(|t| t as &dyn DiscFile);
        // (when it was converted is not in the pak: the same discs make the same pak)
        ok_tekken3_converter::convert_all::convert_resumable(&job.ctx(&job.folder("t3")), disc.data()?, music, &self.skip("t3", never), "")?;
        tell_missing(job, "t3")
    }
    fn stages(&self, job: &Job) -> Result<()> {
        let Some(roms) = &self.arcade else { return Ok(()) };
        let files = job.folder("arcade");
        ok_tekken3_arcade_converter::pack::convert(&job.ctx(&files), roms.as_ref())?;
        keep_manifest(&files, "arcade")
    }
    /// Tekken Tag Tournament's files, as its converter lays them out.
    pub fn tag(&self, job: &Job, to: &dyn Vfs, never: &[(&str, &str)]) -> Result<()> {
        let disc = self.tag.as_ref().context("the ttt disc is missing")?;
        ok_tekken_tag_converter::pack::convert(&job.ctx(to), disc.data()?, false, &self.skip("ttt", never)).map(drop)
    }
    /// Tekken 4's.
    pub fn tekken4(&self, job: &Job, to: &dyn Vfs, never: &[(&str, &str)]) -> Result<()> {
        let disc = self.t4.as_ref().context("the t4 disc is missing")?;
        ok_tekken4_converter::pack::convert(&job.ctx(to), disc.data()?, &self.skip("t4", never)).map(drop)
    }
}

/// The folders of Tekken 3's files, the first over the next.
pub const TEKKEN_3: [&str; 5] = ["extras", "t2/assets", "cs/assets", "arcade/assets", "t3"];
const TAG: [&str; 4] = ["extras", "arcade/assets", "t4/assets", "ttt/assets"];

/// Without its menus the game would only play one fight, Steve against Paul.
/// shortcut: Europe's disc only, until the converter finds the menus of the others.
fn has_menus(release: Release) -> Result<()> {
    ensure!(release == Release::Pal, "Tekken 4 needs the European disc (SCES-50878). The menus of other releases, such as the USA disc (SLUS-20328), cannot be converted yet");
    Ok(())
}

pub struct Tekken;

impl PakBuilder for Tekken {
    fn games(&self) -> &'static [Game] {
        &GAMES
    }
    fn logic(&self) -> &'static [u8] {
        LOGIC
    }
    fn build(&self, game: &str, from: &Sources, job: &Job, out: &mut dyn Out) -> Result<()> {
        let made = ok_pak_common::builder::game(&GAMES, game)?;
        for input in made.inputs.iter().filter(|i| i.required) {
            ensure!(from.contains_key(input.id), "the {} disc is missing", input.id);
        }
        let discs = Discs::open(from, job)?;
        if let Some(disc) = discs.t4.as_ref().filter(|_| game == T4.id) {
            has_menus(Archive::open(disc.data()?)?.release)?;
        }
        let layers = if game == "t3" {
            discs.tekken3(job, &[])?;
            &TEKKEN_3[..]
        } else {
            discs.stages(job)?;
            let tag = job.folder("ttt");
            discs.tag(job, &tag, &[])?;
            if discs.t3.is_some() {
                discs.tekken3_alone(job, &[])?;
                let t3 = job.folder("t3");
                add_to_tag(&Sub { inner: &tag, prefix: ASSETS.into() }, &t3, &job.folder("extras"), job.log)?;
                t3.remove_all("")?;
            }
            if discs.t4.is_some() {
                let files = job.folder("t4");
                discs.tekken4(job, &files, &[])?;
                keep_manifest(&files, "t4")?;
            }
            &TAG[..]
        };
        (job.log)("[pak] the files");
        let pak = Pak::new(made, LOGIC, job, out)?;
        for layer in layers {
            pak.take(&job.folder(layer))?;
        }
        pak.finish()
    }
    /// The records, and the replays: the three games shared them, natively in a folder.
    fn old_saves(&self, game: &str, kept: &dyn Saves) -> Vec<OldSave> {
        let records = match game {
            "t3" => "openkumite_save.json",
            "ttt" => "openkumite_save_ttt.json",
            _ => "openkumite_save_t4.json",
        };
        let folder = kept.list("replays/").into_iter().filter(|f| f.ends_with(".okreplay"));
        let replays = folder.chain(kept.list("openkumite_replay:")).map(|file| {
            let id = file.trim_start_matches("replays/").trim_start_matches("openkumite_replay:").trim_end_matches(".okreplay");
            OldSave::new(&format!("replay_{}", id.replace('-', "_")), &file).listed()
        });
        std::iter::once(OldSave::json("records", records)).chain(replays).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the player can leave out is what the converters can.
    #[test]
    fn every_optional_part_is_the_converters_own() {
        for (input, of) in [
            (T3, &ok_tekken3_converter::convert_all::OPTIONAL[..]),
            (T2, &ok_tekken2_converter::pack::OPTIONAL[..]),
            (TTT, &ok_tekken_tag_converter::pack::OPTIONAL[..]),
            (T4, &ok_tekken4_converter::pack::OPTIONAL[..]),
        ] {
            let ours: Vec<_> = input.optional.iter().map(|p| p.id).collect();
            let theirs: Vec<_> = of.iter().map(|p| p.0).collect();
            assert_eq!(ours, theirs, "{}", input.name);
        }
    }

    #[test]
    fn what_the_disc_image_did_not_hold_is_told() {
        let note = |v: Value| missing(v.as_object().unwrap());
        assert_eq!(note(json!({"source": {"file": "t.bin"}})), None);
        assert_eq!(note(json!({"source": {"missing": []}})), None);
        let text = note(json!({"source": {"missing": ["movies", "XA music", "CD audio"]}})).unwrap();
        assert!(text.starts_with("Without movies, XA music and CD audio: "), "{text}");
    }

    #[test]
    fn tekken_4_without_menus_is_refused() {
        assert!(has_menus(Release::of("SCES_508.78")).is_ok());
        assert!(has_menus(Release::of("SLUS_203.28")).unwrap_err().to_string().contains("European disc"));
    }

    #[test]
    fn a_missing_disc_is_told_before_anything_is_converted() {
        let work = ok_converter_common::io::StdFs("nowhere".into());
        let job = Job { log: &|line| panic!("{line}"), cancelled: &|| false, work: &work, scratch: &|| bail!("no archive here"), jobs: 1, written: &Default::default() };
        for game in GAMES {
            let e = Tekken.build(game.id, &Sources::new(), &job, &mut std::io::Cursor::new(Vec::new())).unwrap_err();
            assert!(e.to_string().contains("disc is missing"), "{e}");
        }
    }
}
