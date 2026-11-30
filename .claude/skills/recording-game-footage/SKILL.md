---
name: recording-game-footage
description: Use when a Gamebient game needs play-video footage, trailer clips, or video notes; when the user says "record footage", "make the play video", "video notes", or "roll out the recorder"; or when a game lacks docs/video-notes.md or its notes predate a gameplay change
---

# Recording Game Footage

## Overview

Every template-derived game can record its own autopilot tour offline:
`tools/record.sh` runs the game with `--features record` on a fixed 1/60 s
clock, captures every frame, encodes `build/record/tour.mp4` (60 fps, at
1.5x the game's own size from `tools/game-size.sh`: 1440x1080 for a 4:3
game, 1080x1080 for 1:1, 1080x1440 for 3:4), cuts `clips/<beat>.mp4` and
`shots/<beat>.png` around each autopilot beat, and writes `events.jsonl`,
`manifest.json`, `chapters.md`. The cabinet frame is off in every capture.
Recordings also carry a mixed audio track (`audio.wav`, muxed into
`tour.mp4` at −16 LUFS) and 9:16 versions of everything (`clips/vertical/
<beat>.mp4`, `tour-vertical.mp4`): the whole frame, 1080 wide, centred over
a blurred fill, with a title plate above it and a CTA plate below it. Where
the gameplay lands depends on the game's ratio: y 555-1365 for 4:3,
y 420-1500 for 1:1, y 240-1680 for 3:4. At 3:4 only 240 rows remain on each
side, so both plates are drawn smaller (title capped at 72 px). The plates
never cover gameplay. The skill's job is to get a
game to that point, verify it, and turn the result plus a code read into
`docs/video-notes.md` for whoever edits the video. The recorder lives in the
template (`src/game/record/`, `tools/record.sh`, `tools/cut_clips.py`; design
specs `docs/superpowers/specs/2026-09-09-recording-harness-design.md` and
`docs/superpowers/specs/2026-09-10-recording-audio-vertical-reel-design.md`),
and a game made from the template has it from the start. The skill's
canonical home is the template's `.claude/skills/`, symlinked from the
workspace root; copies in game repos are only copies.

`GX_MUTE=1` (which the workspace sets for every command) silences the
speakers, not the footage: the recorder captures the mix at full volume.
Leave it set.

Supporting files: [notes-template.md](references/notes-template.md) (the
section skeleton), [irregular-games.md](references/irregular-games.md)
(games whose layout differs from the template). A game recorded before has
its earlier research in its own `docs/video-notes.md`; start from that, and
verify it against the code before reuse.

## Process

1. **Roll out if missing.** `grep -q '^record = ' games/<g>/Cargo.toml` or
   run `tools/rollout-record.sh games/<g>` from a template checkout that is
   at `origin/main` (the primary checkout may be parked on an old branch).
   The same script re-copies the recorder into a game that has an older
   one. Read every `HAND EDIT` line it prints and fix them (see
   irregular-games.md). Then in the game:
   `cargo fmt --all -- --check && cargo check --features record && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all-features` (CI runs the fmt check; the rollout script already formats).
   Commit: `feat(record): offline footage recorder from the template`.
2. **Record.** `tools/record.sh` in the game dir. First release build takes
   minutes; the tour itself takes 3-6 minutes because every frame is read
   back from the GPU. Do not run two recordings at once, or a recording
   beside another Bevy build. The whole run can outlast a ten-minute command
   limit: start it as a background command and wait for it to exit, without
   starting anything else meanwhile. A subagent must stay alive until its
   recording exits; one that backgrounds `record.sh` and returns loses the
   run. Afterwards check that no game process is left running.
3. **Verify** before writing anything:
   - `manifest.json` `frames` is within 5 of
     `ffprobe -v error -select_streams v -show_entries stream=nb_frames -of csv=p=0 build/record/tour.mp4`;
   - every beat in `manifest.json` has `clips/<beat>.mp4` and `shots/<beat>.png`;
   - `grep -c SfxEvent build/record/events.jsonl` is greater than zero (or the
     game's equivalent message);
   - `ffprobe` shows an `aac` stream on `tour.mp4` and on every clip; manifest
     `audio.peak > 0` (a `null` audio field means no `AudioPlayer` played —
     check the game isn't muting itself under the harness);
   - `ls build/record/clips/vertical | wc -l` equals the beat count;
   - `ffprobe` reports `tour.mp4` at 1.5x `tools/game-size.sh` (1440x1080,
     1080x1080 or 1080x1440);
   - Read `shots/06-*.png` and `shots/05-mid-play.png` as images: gameplay
     is visible, HUD shows a score or progress, no letterbox band, no
     marquee or bezel. Also
     extract and Read one frame from `clips/vertical/<beat>.mp4` to confirm
     the whole frame sits centred over the blurred fill, with the title
     plate above it and the CTA plate below it, neither touching the
     gameplay. If the bot idles or the
     signature beat never fires, fix `src/game/autopilot.rs` first (the
     `designing-cartridge-covers` skill's autopilot.md covers this) and
     re-record.
4. **Write `docs/video-notes.md`** from notes-template.md. Paste
   `chapters.md`'s table verbatim. Fill the editorial sections by reading
   the README, `docs/superpowers/specs/*-design.md`, the gameplay `src/game/*.rs`
   files that define scoring, waves, levels, bosses, upgrades, and any
   copy/flavor-text file. Every claim cites a file. Quote flavor text
   verbatim. Numbers (thresholds, counts, timings) come from constants in
   the code, not from memory.
5. **Report.** Clip paths, the lead clip you'd cut first, and everything the
   tour did not reach (a boss, a fever mode, a rare drop) as candidates for
   a custom recording scenario. Commit `docs/video-notes.md`:
   `docs: video notes for <Game>`. Add or update the game's row in the
   workspace's `docs/video-notes-index.md`; the sizzle reel reads its
   `Folder` and `Lead clip` columns.

The same capture feeds the store page: `tools/store-assets.sh` cuts the
screenshots and trailer from `build/record/` and writes them into
`assets/info.json` (the `generating-cartridge-metadata` skill).

## Sizzle reel

Once several games have recordings with audio and vertical clips, cut a
catalog trailer that leads with each game's title card and its best beat.
From the workspace root:

```bash
python3 .claude/skills/recording-game-footage/tools/reel.py --init
# writes docs/reel.json from docs/video-notes-index.md; reorder, drop, or
# retime entries there before building
python3 .claude/skills/recording-game-footage/tools/reel.py
```

Outputs `build/reel/reel-16x9.mp4` and `build/reel/reel-9x16.mp4`. Each game
in `docs/reel.json` needs a recording in `games/<folder>/build/record/` and
its `assets/cartridge.png`. Verify with `ffprobe` durations (for N games,
N × (`card_secs` + each clip's `length`) + `end_secs`; the defaults are 1.5,
4.5 and 3 s) and by reading one frame each from a title card, a clip, and
the end card.

One reel mixes games of different ratios. No clip is stretched or cropped:

| Reel | Source | Where the game lands |
|---|---|---|
| 16x9 (landscape) | `clips/<beat>.mp4` | fitted to the frame's height and centred over a blurred fill of itself: a 4:3 clip is 1440x1080 at x 240, a 1:1 clip 1080x1080 at x 420, a 3:4 clip 810x1080 at x 555 |
| 9x16 (portrait) | `clips/vertical/<beat>.mp4` | used as recorded: gameplay at full width with its title and CTA plates (a 4:3 clip shows gameplay at y 555-1365) |

`reel.py` prints each clip's placement as it builds. Read one frame of a
3:4 game from the 16x9 reel and check the picture is upright and unsquashed
with blur on both sides.

## Common mistakes

| Mistake | Fix |
|---------|-----|
| Recording with `cargo run --features autopilot` | That saves nine stills only. Use `tools/record.sh`. |
| Two `Screenshot`s in one frame | Under `record`, `shot()` must write `RecordBeat`, never spawn a Screenshot; Bevy drops the duplicate. |
| Notes carried over from an older `docs/video-notes.md` without checking the code | Games change. Re-verify constants and names in `src/`. |
| Unsetting `GX_MUTE` to "get audio" | Not needed: the mute never reaches the recording. If `audio.peak` is 0 the cause is elsewhere (see below). |
| Run ends after a few seconds with "No windows are open, exiting" | The window closed early; a plain re-run has been enough. |
| Frame count far below expected | The run crashed or the bot skipped a state; read the cargo output, check `events.jsonl`'s last lines. |
| Committing `build/record` | It is gitignored; never force-add it. Deliver clips by path or SendUserFile. |
| Running on the web build | The recorder is native-only; web builds never include it. |
| A game with no `src/game/` | The recorder lands at `src/record/` and is wired from `main.rs` (see irregular-games.md). |
| Manifest `audio.peak` is 0 | The game muted itself under the autopilot (grand-theft-otto honours `AUTOPILOT_SOUND`, which `record.sh` sets); look for `GlobalVolume` inserts gated on harness/autopilot flags. |
| `record.sh: captured WxH, expected WxH` | The window did not get its size. A 3:4 capture at 1.5 is 1440 rows tall: record on a display with more rows than that, or run `AUTOPILOT_SCALE=1.0 tools/record.sh`. |
| `game-size: src/display.rs not found` | The game still renders at the legacy 16:9 size. Record it as it is with `GAME_SIZE=1280x720 tools/record.sh`. |
| Reusing clips recorded before the game changed size or ratio | Re-record; `store-assets.sh` refuses footage at another ratio. |
