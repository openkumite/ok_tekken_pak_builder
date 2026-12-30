# Playing Tekken 3, Tekken Tag Tournament and Tekken 4

## Modes

With data installed, Tekken 3 starts at the title screen. Modes include Arcade, VS, Team Battle, Time Attack, Survival, Force,
Practice and Watch CPU, plus OpenKumite's own Tag Brawl and Online. Tag Brawl (four fighters on the stage at once,
two on two, each for themselves or a tag arcade; up to four players, the CPU in the empty seats) is on Tekken Tag
Tournament's main menu too, with its fighters, arenas, HUD and sounds. Force (in both games) is co-op for up to
four players: 2P joins with START on the select, 3P's or 4P's START there opens Tag Brawl's setup where each
player picks a fighter; any of them can drop in during a stage; each has a life a stage and a score.

## Controls

| | Move | Buttons 1 2 3 4 (LP RP LK RK) | Start |
|---|---|---|---|
| One player | arrows or WASD | U I J K | Enter |
| VS, player 1 | WASD | F G V B | |
| VS, player 2 | arrows | ; ' . / (or numpad 4 5 1 2) | |
| Gamepad | d-pad or stick | Square Triangle Cross Circle | Start (Select = back) |

Tap up/down to sidestep. Standing still or holding back guards highs and mids; crouching guards lows. Esc pauses.
With more than two on the stage (TAG BRAWL, Force, Ball 2 ON 2) TARGET locks on to the foe you fight and each press
moves on to the next one: Tab or O (player 2: comma or numpad 3), R3 on a gamepad, the TARGET button on a touch screen.
The marker over that foe is filled while locked on; the lock lets go when the foe goes down.
Keys and pad buttons can be changed under OPTION (KEYBOARD, KEY CONFIGURATION).

In Tekken 3 and Tekken Tag Tournament, press Start during the first entrance to go straight
to the round call. Use `--no-intro` to skip entrances in local matches automatically.
In Tag, OPTIONS → CONTROLLER SETUP works with the Tag pack alone. Hold a button or select
one with Left/Right, then use Up/Down to change its action. You can also reassign TAG.
The browser hides the keyboard hint when it would cover the game.
With both packs installed, switch on OPTIONS → GAME OPTIONS → TEKKEN 4 ARENAS to use
all twelve arenas in Tag. The renderer skips faded water tiles on Beach and inactive debris on Statue.

## Tekken Tag Tournament

In Tekken Tag Tournament, open **Options → Game Options → Tekken 4 Arenas** after installing the
Tekken 4 pack. Choose **On** to mix the arenas, **Only** to use just the Tekken 4 arenas for
stage selection and the Arcade ladder, or **Off** to leave them out. If you remove the pack,
the game falls back to its regular arenas. The browser starts loading the selected teams’ motions
during the VS screen.

## Tekken 4

Tekken 4 uses its own move data, menus, arenas, walls and uneven floors. Choose STORY BATTLE, ARCADE,
TIME ATTACK, VS BATTLE, TEAM BATTLE, SURVIVAL, PRACTICE or TEKKEN FORCE. If the pak
has Tekken Tag Tournament, its fighters are on the select screen outside Story Battle and Tekken Force;
turn them off with **Game options → Extra fighters**.
For local **Tag Brawl**, press Right on VS BATTLE. For [online play](#online), including
both Tag Brawl modes, press Right on TEAM BATTLE and choose **ONLINE**.
In local Tag Brawl, press Right Shift or numpad Enter to join as player two on the keyboard.
Press Space or Enter as player one to start the match. Right Shift and numpad Enter also
let player two join a local Tekken Force run. These are the default keyboard bindings.

THEATRE is open from the start, with every fighter's prologue and epilogue: the panel beside the grid names the
button for each. Its MUSIC page plays the game's 21 songs and REPLAY opens the saved matches. With the app's UNLOCK
ALL CHARACTERS off, THEATRE opens after a cleared story and the epilogues you have not seen are dim.

Each fighter’s costume can be selected once per lineup in all Tekken 4 modes. If two buttons
select the same outfit, locking one also reserves the other. A duplicate stays unconfirmed.
Choose a different outfit or fighter, or undo the earlier pick to release its outfit.
In local VS, Practice and Training, try right kick for the alternate outfit. Team Battle
keeps each member’s costume between fights.

In Tekken 3's Practice, START opens the menu. **COMBO TRAINING** shows a combo's buttons, and SELECT plays it on the
dummy (a pak built before the combos were added has none). **COMBO REPLAY** shows a combo of 4, 5 or 6 hits and more
again in slow motion; on MANUAL, SELECT shows the last seconds again. START ends the replay. **HIT ANALYSIS** lights
a fighter green while they can act and red while they can't. SELECT is Backspace on a keyboard.

The title and 3D character select screens loop their background movies from the converted disc.
Tag Brawl opens with all four fighter intros. Press Start or an attack button to skip them.
A knockout replay follows the final hit at half speed. Press Start to skip the replay.
Online, these inputs apply to the whole room.

Tekken 4 uses the stage floor and walls for foot placement, throws and camera framing.
Fighters keep looking at their opponent during attacks, knockdowns and recovery. The replay
shows the same head movement. In Tag Brawl and Tekken Force, fighters follow their current target.
Fights and camera cuts can still differ from the PS2 game. See [Tekken 4 regression checks](t4-force.md#arena-and-fight-checks).

**Tekken Force** has four stages, boss entrances, breakable scenery and a results table. Press Start on
another controller to join during play. OpenKumite supports up to four players in local co-op.
In local and online co-op, each player has a full-size life bar with their number and fighter name.
The current target’s health appears above the enemy.
See [Tekken Force setup and camera checks](t4-force.md).

## The arcade stages of Tekken 3

With the arcade stages converted, OPTION, GRAPHICS, STAGES chooses ARCADE or PLAYSTATION (`--stages arcade|ps`). They
only change what is drawn: the fingerprint, online play and replays are the same with them or without. Each has the
arcade game's sky behind its model, a panorama that turns with the camera. What moves on the arcade stages moves here: the torches' flames, the
amusement park's carousel, and the helicopter by the ring on steel towers (it hovers, its rotors turning: its flights
are not worked out). The ROM set also keeps an arena no stage of the arcade game uses, a circular
stone arena: with the arcade stages on, it is Mokujin's home (a one-on-one fight with him on the second side, his fight
of the arcade ladder; an arcade pack converted before 0.5.1 is converted again for it) in place of the forest he shares with Yoshimitsu.

## The arenas of the first Tekken

With your disc of Tekken (PlayStation, USA, SLUS-00006) added to the Tekken 3 conversion, the main menu has
**TEKKEN 1 ARENAS**: Windermere, Kyoto, Acropolis, Chiba Marine Stadium, Monument Valley, King George Island, Fiji,
Venice, Angkor Wat, Szechwan and Chicago. Up and Down choose the arena, Left and Right what to play there: **VS CPU**,
**VERSUS** for two players or **PRACTICE**. After the match you are back on the list. The other modes keep Tekken 3's
stages.

The arenas are as open as the original's: a floor that goes on for ever and a panorama round it, without walls. Only
the arenas come from that disc: no fighters, music or movies. Its program has no light of its own for each arena, so the
fighters have the game's plain light, and their shadow's direction is OpenKumite's choice.

## Disc formats and what can be left out

Supported disc formats depend on the game. For Tekken 3, use a `.cue` with its `.bin` files (or a
`.bin` alone: a `.cue` beside it is found, and a split image's `Track 2` and `Track 3`), `.chd`, CloneCD `.ccd` with its
`.img`, Alcohol `.mds` with its `.mdf`, `.ecm`, a popstation `EBOOT.PBP`, or an `.iso`; or any of them in an archive:
`.zip`, `.7z`, `.tar`, `.gz`, `.xz`, `.zst` (unpacked once into a temporary file beside the game data, or in the
browser's storage, and removed after the conversion). In the browser, choose all of the image's files (the `.cue` and
its `.bin` files) at once, or the one archive. An `.iso` keeps only each sector's data: the game plays
from it, without the movies and the streamed (XA) music, and the Game data screen says so; a full image converted again
adds them. The fingerprint (online play) is the same either way: it covers no music or movies.

The Tekken 3 conversion takes about a minute and 1.7 GB; Tekken 2 adds about 1.7 GB, Counter-Strike 0.1 GB, the first Tekken's arenas 20 MB. Packs can
be added, converted again or removed later.

Every fighter and every ending is open from the start: Tekken 3's Theater has them all, the Tekken 2 fighters' under
TEKKEN 2 MOVIE THEATER. With the app's UNLOCK ALL CHARACTERS off, Theater shows the endings you have seen.

To save room, a game's page lets you skip what the game plays without, each with the room it saves: the ending
movies (an arcade clear goes straight to the staff roll; Theater greys them), the opening movie (the title comes at
once), the other movies (Tekken 3's prologue, Tekken Tag's arcade movie) and the music (fights play silent). All of
them left out, Tekken 3 takes 0.7 GB, Tekken 2 0.8 GB with its fighters installed and Tekken Tag 0.6 GB. On a
converted game, skipping a part removes it at once; adding it back needs the disc image (CONVERT AGAIN). The
fingerprint is the same: online play does not mind. In the game data's folder:

## Online

**Tekken 4** has its own rooms. Choose **ONLINE** beside **TEAM BATTLE** on Mode Select.
Create or join a room using the same signalling server and room code. Each device can bring one
or two players. The room checks the engine build and Tekken 4 game data before seating players.

| Mode | Players | Setup |
| --- | --- | --- |
| VS Battle | 2 | Pick one fighter each. First to two rounds wins. |
| Team Battle | 2 | The host chooses two to eight fighters per team. Winners carry health into the next pairing. |
| Tekken Force | 2–4 | Choose one fighter per player before starting. The same group plays all four stages together. |
| Tag Brawl 2 on 2 | 2–4 | Four fighters share the arena. 1P picks a partner before fighter selection. |
| Tag Brawl Free for All | 2–4 | Each fighter plays for their own round wins. The last fighter standing wins the round. |

In **Tag Brawl**, CPU fighters fill any empty slots. In 2 on 2, use Left or Right and Start
to choose teams. With two players, choose 2P as your partner to play together against the CPU
or keep the default to face each other. Each player picks their own fighter. After picking a
fighter, 1P can choose each CPU fighter or press Start to accept the remaining defaults.

Each costume can be used once per online match, including CPU slots. The picker shows
which attack buttons are free. Two buttons can select the same outfit. Pressing one for a
taken outfit leaves your pick open. Use another button or press Start for a free outfit.
**FULL** means all costumes are taken. Choose another fighter with Left or Right.
Back releases a locked costume.

The host selects the mode. In VS, Team Battle and Tag Brawl, 1P can change the arena with Up or Down
before locking in. Use Left and Right to choose from the 19 Tekken 4 fighters and an attack
button to pick a costume. Back undoes a pick or returns to the room. The timer fills empty slots.
Online matches use shared default rules and leave local unlocks and options unchanged.

For direct UDP on a LAN, choose **Tekken 4** as the main game on each device. On native builds
run `openkumite --host 7000` on the host and `openkumite --join HOST_IP:7000` on the other devices.
Add `--locals 2` to share a device. Browser players use WebRTC rooms.
If a player disconnects, start a fresh match after they rejoin the room.

Tekken Tag Tournament has the same rooms: ONLINE on its main menu, after TAG BRAWL. Its room plays VS BATTLE (tag
pairs, picked on its own select, on a random arena of its own) and TAG BRAWL's three modes. Online, the select is the
same on every computer: everyone is unlocked, the options are the defaults, and the arcade pack's arenas are left out
(the fingerprint does not cover them). Both computers need the same Tekken Tag data, extras included: the room checks
the fingerprint.

## Replays

In Tekken 4, press Right on **SURVIVAL** to open **REPLAYS** (or choose **REPLAY** in THEATRE). Each device saves online VS and
Tag Brawl matches, each Team Battle pairing and each Force stage separately. You can watch a later
stage directly. Replays preserve teams, CPU assignments, starting score, team health and inputs
corrected by rollback.

Every match is recorded and saved as a replay when it ends: Arcade, VS, Team Battle, Time Attack, Survival, Ball and
its 2 ON 2, the extra levels, the tag brawl (Tag Arcade too), each Force stage (players joining on the way too), online
ones as well; in Tekken Tag its tag battles (Arcade, VS, Team Battle, Time Attack, Survival) and its TAG BRAWL too. Practice is not, nor Tekken Bowl, nor a match a cheat or a debug tool changed (its inputs no longer make it). The game is deterministic, so a replay is
the match's setup and every step's inputs: a couple of KB a match. The newest 50 are kept (15 in a browser), plus any
marked kept. Natively they are files in `replays/` in the save folder; in a browser, the page's storage.

**REPLAYS** on the main menu (Tekken 3's and Tekken Tag's) lists them: START plays one, button 1 keeps it, button 2 (twice) deletes it, button 3
exports it, button 4 imports. While one
plays:

| Key | Pad | |
|---|---|---|
| Space / Enter | START | play / pause (at the end: from the start) |
| ← / → | left / right | 5 seconds back / on |
| Page Up / Page Down | | the previous / next round |
| Home | | the start |
| . | button 1 | one step (pauses) |
| ↑ / ↓ | up / down | faster / slower (0.1× to 4×) |
| C | button 2 | the free camera (drag to orbit, right drag to pan, wheel to zoom) |
| H | button 3 | the HUD on / off |
| I | button 4 | each player's inputs, in numpad notation |
| K | | keep |
| V | | make a video |
| Esc | BACK | back to the list |

**Sharing.** **Export…** saves a replay as an `.okreplay` file (a couple of KB) to send to anyone; **Import…** (or
dropping the file on the game's window) adds one, kept. In a browser, Export downloads the file and Import opens the
browser's file picker. The match is computed the same everywhere, so a replay plays the same on another computer: checked
from macOS to the browser build, to Linux and to Windows, and from Windows to macOS (each plays to the same end state).

**Video.** **Video…** (in the list or while one plays; native builds) makes an MP4 of a replay: 720p, 1080p, 1440p or
4K, with or without the HUD, from the game's camera or the free camera where it is. It is rendered off-screen at 60
frames a second whatever the computer, its sounds and music mixed from the game's own, and encoded inside the game
(on macOS HEVC video by the Mac's hardware encoder, elsewhere AV1 by rav1e; Opus audio): nothing to install, and the
game plays on meanwhile (the export runs in a process of its own, its progress and Cancel at the top left). On an M1
Pro the hardware encoder takes a quarter of the replay's length at 1080p, two thirds at 4K; AV1 takes its time: about
1.5x the length at 720p and 3x at 1080p, longer at 4K (`OPENKUMITE_VIDEO=software` chooses it on macOS). AV1 plays in current browsers, VLC and recent phones and TVs; some
older devices do not play it. From the command line: `openkumite --export-video ID|latest --out FILE.mp4 [--size
1920x1080] [--no-hud] [--free-cam YAW,PITCH,DIST,X,Y,Z]`.
`sh demo_videos.sh` records AI-vs-AI matches headless and makes each an MP4 (`--help` for its options).

A replay plays only on the game data it was recorded on (the pak's fingerprint: a replay of another pak says so and does not play). Before it plays it is run through once (copies kept for
seeking), and its end is checked against the state recorded: the viewer says **verified**, or that it differs; played
to its end, it is checked again. Online, each computer saves its own replay; the last frames, past the match's end,
may hold the other player's predicted inputs (the result is the same on both). `--replay ID|latest` plays one from the
command line.

## Collision

- **Tekken 3 and Tekken Tag Tournament** check every crossed cell on stages with a wall grid.
  Impact effects start where the strike enters the first eligible body volume.
  On Tekken 4 stages, wall reactions keep the corrected position across frames. A knockout
  uses the fighter's own fall animation. Broken obstacles release their collision segments.
- **Tekken 4** uses wider integer arithmetic for long strikes so the middle of a sweep can connect.
