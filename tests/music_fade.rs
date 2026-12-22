//! Tekken 3's match call fades the music (0x8003E060 -> 0x8006B6C8; PS1 t3sim51: out over 180 vsyncs from YOU WIN):
//! an arcade match run headless with its sounds logged (`--sound-log`), P1 (the human's seat, played by the AI) winning
//! on time; the music fades from the step after the call's voice. On OK_T3_PAK (Tekken 3's), skipped
//! without them or a GPU.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // tests: a failure stops them

mod common;

/// A sound log's line: its step and event ("step N fade to 0 over 180").
fn at(l: &str) -> Option<(u64, &str)> {
    let (n, e) = l.split_once("step ")?.1.split_once(' ')?;
    Some((n.parse().ok()?, e))
}

#[test]
fn you_win_fades_the_music_as_on_the_ps1() {
    let Some(assets) = common::pak("OK_T3_PAK") else { return };
    let save = std::env::temp_dir().join(format!("openkumite_fade_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&save);
    std::fs::create_dir_all(&save).unwrap();
    let args = ["--mode", "arcade", "--player", "paul", "--ai", "1", "--rounds", "1", "--round-time", "10", "--seed", "1", "--frames", "1000", "--sound-log", "--shot"];
    let o = common::play(&assets).args(args).arg(save.join("end.png")).env("OPENKUMITE_SAVE_DIR", &save).env("RUST_LOG", "openkumite=info,sound=debug").output().unwrap();
    let log = String::from_utf8_lossy(&o.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&save);
    if !log.contains("step 0 music Some") {
        eprintln!("skipping: no match ran (a GPU?):\n{log}");
        return;
    }
    assert!(log.contains("Result { winner: Some(0) }"), "P1 wins (YOU WIN):\n{log}");
    let (step, fade) = log.lines().filter_map(at).find(|(_, e)| e.starts_with("fade")).expect("the music fades");
    assert_eq!(fade, "fade to 0 over 180");
    assert!(log.lines().filter_map(at).any(|(n, e)| n + 1 == step && e.starts_with("Sound") && e.contains("sfx/ann/")), "the fade starts the step after the call's voice");
}
