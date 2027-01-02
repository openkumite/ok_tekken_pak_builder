# ok_tekken_pak_builder

Makes the game paks of Tekken 3, Tekken Tag Tournament and Tekken 4 for [OpenKumite](https://github.com/openkumite/openkumite) from your own discs.

[Download `tekken.builder`](https://github.com/openkumite/ok_tekken_pak_builder/releases/latest) and add it in OpenKumite (GAME DATA, GAME PAKS, ADD A PAK OR BUILDER), then choose your disc. Or make the pak from source:

```sh
sh build_logic.sh
cargo run --release -- t3 t3.pak --t3 "/path/to/Tekken 3.cue"
cargo run --release -- ttt ttt.pak --ttt "/path/to/Tekken Tag Tournament.cue"
cargo run --release -- t4 t4.pak --t4 "/path/to/Tekken 4.iso" --ttt "/path/to/Tekken Tag Tournament.cue"
```

Tekken 4 needs the European disc (SCES-50878). The builder refuses other releases, because their menus cannot be converted yet.

Without arguments it lists each game's optional inputs (Tekken 2's fighters, the first Tekken's arenas, Counter-Strike's levels, the arcade Tekken 3's
stages and more). Open a pak with `openkumite t3.pak`, or add it in the launcher. It holds data from your discs: keep it for
your own use.

- `docs/`: [how to play](docs/playing.md), [command line options](docs/options.md) and how the logic is built
- `game/`: the games' logic (rules, menus, modes, picture), one for all three
- `sim/`: the fight itself, 60 steps a second, the same on every computer
- `build_logic.sh`: builds the logic as WASM into `logic/` (not in git), which goes into the paks
- `src/`: the pak builder. The converters [ok_tekken3_converter](https://github.com/openkumite/ok_tekken3_converter), [ok_tekken_tag_converter](https://github.com/openkumite/ok_tekken_tag_converter), [ok_tekken4_converter](https://github.com/openkumite/ok_tekken4_converter), [ok_tekken2_converter](https://github.com/openkumite/ok_tekken2_converter), [ok_tekken1_converter](https://github.com/openkumite/ok_tekken1_converter), [ok_tekken3_arcade_converter](https://github.com/openkumite/ok_tekken3_arcade_converter) and [ok_hl_cs_converter](https://github.com/openkumite/ok_hl_cs_converter) read the discs

`sh check.sh` runs every check. The tests that need game data say so and pass without it; `OPENKUMITE_ASSETS`, `OK_TTT_ASSETS`
and `OK_T4_ASSETS` name the folders the converters wrote.
The tests in `tests/` play a pak in the real program: `OPENKUMITE=/path/to/openkumite OK_T3_PAK=t3.pak OK_TTT_PAK=ttt.pak
OK_T4_PAK=ttt.pak cargo test --release --test '*'`.
