# AGENTS.md

Guidance for coding agents working in this repository. (Claude Code reads this via
`CLAUDE.md`, which points here.) Human-facing usage is in [README.md](README.md).

## Overview

A Bevy 0.18 / Rust 2024 game for the Gamebient ColecoVision GX platform, generated
from the Gamebient Bevy template. Targets native (x86_64 Linux, aarch64 Pi) and web
(wasm32 + WebGL2). Geometry is procedural; the codebase favors small, focused,
one-responsibility files.

**Bevy is pinned at 0.18.** Models are often trained on older Bevy and newer
upstream releases exist; before writing a Bevy API from memory, check
[docs/bevy-reference.md](docs/bevy-reference.md).

**What the game is** lives in [docs/game-brief.md](docs/game-brief.md): pitch,
core loop, MVP (seven items at most), build order, demo cut and voice. Fill it
in before the first gameplay code; the cover and metadata skills read it.

## New game checklist

For a game just made with `./init-game.sh`. Each step is something a new
game has failed its first CI run or its first deploy on.

1. **Brief and shape.** Fill in `docs/game-brief.md`, then set `GAME_WIDTH` /
   `GAME_HEIGHT` in `src/display.rs`.
2. **Both replay fixtures, after the first sim change and every one after.**
   `cargo test` asks for the native one only:
   `cargo run --features verify --bin verify -- --selftest --write tests/fixtures/selftest.gxr`.
   The wasm one is the deploy gate (`build_web.sh` ends on it), and until
   you re-record it it is still the template's, so the first deploy build
   fails while CI is green:
   `tools/build_verify.sh`, then
   `node tools/verify_fixture.mjs --record tests/fixtures/selftest-wasm.gxr`,
   then `node tools/verify_fixture.mjs tests/fixtures/selftest-wasm.gxr`
   must print `"matches":true`. Commit both files. `cargo test`
   (`the_two_fixtures_record_the_same_run`) fails when the two disagree on
   content, ticks or seed, which catches the template's fixture in a game
   with its own tunables, but not a sim change that moves none of those:
   only the commands above do.
3. **Tests that verify a recording record on the built-in level.** A
   recording handed to `verify` / `verify_bytes` comes from
   `Scenario::default_level()` (`LevelSource::Test`), never from a
   `Scenario::new()` or `with_level` stage: a stage's replay names
   `content/`, so it verifies only while `content/` happens to play like the
   stage, and the extreme-content run fails it.
   `a_run_recorded_on_the_built_in_level_verifies` in `tests/scenario.rs` is
   the shape; the reason is in `docs/replay-verification.md`, "Tests that
   verify a recording".
4. **Run what CI runs before the first push**, with `RUSTFLAGS="-D warnings"`:
   `cargo fmt --all -- --check`,
   `cargo clippy --all-targets --all-features -- -D warnings`,
   `cargo test --all-targets --all-features`,
   `shellcheck tools/*.sh build_web.sh install.sh .claude/hooks/*.sh` and
   `tools/test_extreme_content.sh` (it builds a second copy in
   `target/extreme-content`; a level with no kind placed twice has its
   removal reported `NOT RUN`, which is fine).
5. **Two parts of CI are the template's only.** The `rollout` job, which
   tests the rollout script against the template's own history, lives in the
   template's `ci.yml` alone; `init-game.sh` replaces that file with the thin
   caller from `tools/caller-workflows/`, so a game never has it. The `check`
   job's "Stale-size lint" step (`tools/test_aspect_docs.sh`) asserts the
   template's own `assets/info.json` and docs and would fail once the game has
   its own marquee and bezel, so `game-ci.yml` skips it outside the template
   repository (`github.repository`). A game may delete the lint script.
6. **Deploy settings and placeholders:** the `VERCEL_*` secret and variables
   and `GX_ENTITLEMENT_PUBKEY` ("Build / CI / release model", "Demo and full
   bundles"), then the cover and `assets/info.json` ("How to add things").

## Architecture & conventions

- **One file per system/feature.** A module (`src/game/player.rs`,
  `src/ui/hud.rs`, …) owns one concern and exposes plain `fn` systems.
- **Plugins compose the app.** `GamePlugin`, `AssetsPlugin`, and `UiPlugin` each
  register their own systems/resources. `main.rs` only wires plugins + the window.
- **Enum state machine.** `GameState` (`Menu` → `Playing` → `GameOver`) in
  `src/game/states.rs`. Gameplay systems run with `.run_if(in_state(GameState::Playing))`;
  screen setup/teardown hangs off `OnEnter` / `OnExit`.
- **`GameEntity` cleanup marker.** Entities spawned for a run are tagged
  `GameEntity` and despawned in `cleanup_game_entities` on `OnExit(Playing)`.
- **Extract pure logic and unit-test it.** Game rules live in methods/functions
  (e.g. `GameData::add_score` in `src/game/scoring.rs`) so they can be tested
  without a Bevy `App`. See the `#[cfg(test)] mod tests` there — follow that pattern.
- **Curated Bevy features.** `Cargo.toml` sets `default-features = false` and lists
  features explicitly; native-only features are gated to `cfg(not(target_arch = "wasm32"))`.
  Add features deliberately — they affect the wasm bundle size.
- **One display module.** `src/display.rs` owns the game's size (`GAME_WIDTH` x
  `GAME_HEIGHT`: 960x720, 720x720 or 720x960), the window (`game_window`), the
  native letterbox (`GameViewport`, applied to every window camera without
  `FrameCamera`) and `UiScale` (viewport short side / 720). Never write a
  resolution anywhere else, never set `UiScale` yourself, and never read display
  state from sim code. See docs/conventions.md, "Screen shape".
- **Deterministic sim.** Run state changes only inside `sim::SimSet`
  (`FixedUpdate`, 60 Hz, chained). Sim systems read `TickInput`, draw
  randomness from `GameRng`, and never touch wall-clock or
  `std::collections::HashMap`. Each run records a replay the site
  re-simulates with `src/bin/verify.rs`; see `docs/replay-verification.md`.

## How to add things

- **A gameplay system:** write a `fn` taking the `Res`/`Query` it needs, register it
  in the owning plugin under `Update` with `.run_if(in_state(GameState::Playing))`
  (or `Startup`/`OnEnter`/`OnExit` as appropriate) — or in `GamePlugin` inside the
  `SimSet` chain (not `Update`) if it mutates run state; `player::move_player` is
  the model.
- **An asset:** load/create it in `AssetsPlugin` (a `Startup` system inserting a
  resource of handles), then reference that resource where you spawn.
- **A sound:** add an `SfxEvent` variant and its `bake` arm (a `tracker::Fx`
  program on the house chip, in the game's key; also return it from
  `program`, or `None` there for a non-chip sound), list it in `SfxEvent::ALL`,
  emit it from gameplay. Mark fanfares with `is_sting` so they duck the music.
- **Music:** compose a `Song` in `src/game/audio/songs.rs` and point a `MUSIC`
  row at it with `Cue::loop_baked("name", f)` / `sting_baked` (or `loop_file`
  for an authored `.ogg`); layers via `.with_layers(&[Layer::baked("name", f)])`.
  Names are unique snake_case: they key `content/audio/songs.json` and the
  editor's `sound.preview` (event names key `sfx.json`). Boss/leg changes via
  `CueEvent::Switch`. Then `GX_AUDIO_EXPORT=<dir> cargo test --test audio_export
  -- --nocapture` and listen. Rules: `docs/conventions.md` "Audio" and the
  game's `docs/audio-identity.md`.
- **A test:** pull the rule into a pure method/function, add a `#[cfg(test)] mod tests`.
  `cargo test` runs in CI.
- **A tunable** (a number the editor may change live): a field of a
  `Reflect` resource in `src/game/tuning.rs` with
  `#[reflect(@Tune::float("Label", min, max).unit("px/s"))]`, on a resource
  marked `#[reflect(Resource, @Group::thing("bullet", "Bullet"))]`,
  registered in `GamePlugin`'s `tunables_registration` with
  `tunables::register::<T>(app)` **in a fixed order** (the index is replay
  data: never reorder registrations between releases). Gameplay reads the
  resource; changes arrive through `tunables::PendingTunes`, land in
  `SimSet` (`tunables::apply_pending_tunes`), fold into the checksum and
  ride in the replay (`GXR2`; determinism rule 11). A field's Rust type
  must match its `Tune` kind (`f32`; `u32`/`i32`; `bool`; `Srgba`; `Vec2`;
  `[f32; 4]`; a unit enum for choice/button/sound) or `register` panics at
  startup, which `cargo test` catches.
- **A check** (a scenario a card can re-run): a `fn(&Tunes) -> Result<(),
  String>` that builds its own headless stage, uses `ensure!` and never
  panics (a wasm panic kills the game), listed in the game's
  `tunables::CheckList`. `cargo test` runs every check at the defaults.
  `tools/build_editor.sh` builds the `--features editor` bundle the editor
  frames (`dist-editor/`) with the `wasm-editor` profile (no LTO, stripped,
  about a second to rebuild after an edit; publishing keeps `wasm-release`); see
  `docs/superpowers/specs/2026-11-06-editor-design.md`.
- **Time travel (editor builds):** `src/game/time/` (copied verbatim, like `rules/`) answers `time.pause` / `time.resume` / `time.step {n}` / `time.seek {tick}` / `time.branch` / `time.speed {x}` with `time {tick, of, paused, speed, seeking, edited, run, over}` (plus `refused: "<sentence>"` for a command not taken; `over: true` once the run leaves `Playing`, and a seek still takes an ended run back in), plus `time.mark` and `time.diverged`. A seek re-simulates from tick 0 through `FixedMain` (`seek::run_ticks`) after `seek::restart_run` runs the `BeginRun` schedule. Keep every run-start reset inside `BeginRun`, never in another `OnEnter(Playing)` system, and every run entity a `GameEntity`, or a seek will miss it. Marks: `rule_table::MARKS`. Rules swaps ride in the GXR2 `RULE` section; edited runs set the `origin` edited bit and are never submitted. Tests: `tests/time.rs` and `tests/seek_budget.rs` (`cargo test --all-features`). Guide: `docs/content-kit.md`, "Time travel".
- **A visual check:** `cargo run --features autopilot` plays a scripted ~60 s
  session (logo → title → how-to-play → bot-played run → pause → game over) and
  saves renderer screenshots `01-studio-logo` … `09-game-over` to
  `/tmp/gamebient-game-shots` (override with `AUTOPILOT_DIR`). No OS capture or
  input permissions needed. The bot and the `06-…` signature beat in
  `src/game/autopilot.rs` are the two game-specific parts; customize them when
  gameplay exists. The feature is dev-only and never ships.
- **Footage:** `tools/record.sh` records the same tour offline (fixed 1/60 s
  clock, one `Screenshot` per frame, `events.jsonl`) into `build/record/`
  and cuts beat clips + `chapters.md` (`src/game/record/`,
  `tools/cut_clips.py`). Under `record` the autopilot's `shot()` logs a
  `RecordBeat` instead of taking its own screenshot (Bevy drops a second
  `Screenshot` of the same window in one frame). Add game messages to the log
  with `record::log_messages::<T>(app)` in `GamePlugin`.
  `src/game/record/audio.rs` logs every `AudioPlayer` playback each frame and
  mixes them into `audio.wav` at `AppExit`, which `record.sh` muxes into
  `tour.mp4` (loudness-normalized) and `cut_clips.py` carries into
  `clips/<beat>.mp4`. `cut_clips.py` also renders `banner.png` from
  `tools/vertical-banner.svg` via `rsvg-convert` and reframes the tour and
  clips to 1080x1920 (`tour-vertical.mp4`, `clips/vertical/<beat>.mp4`) for
  vertical-format posting. `tools/store-assets.sh` turns a `record.sh` capture
  into the store screenshots, trailer and v2 metadata the website renders
  (see `docs/build-and-release.md`). The `recording-game-footage` skill rolls this out
  and writes `docs/video-notes.md`.
- **The box cover and mint metadata:** `assets/cartridge.png` (768x1024) and
  `assets/info.json` are what the marketplace mints. Both ship as placeholders:
  `make-cartridge.sh` composes the cover from an autopilot shot and
  `tools/cartridge-cover.svg`, which must be redesigned in the game's own voice,
  and `info.json`'s description/genre/hosts must be filled in. Use the
  `designing-cartridge-covers` and `generating-cartridge-metadata` skills.
- **Sizes come from one place:** `tools/game-size.sh` prints the game's size
  from `src/display.rs`. `record.sh`, `make-cartridge.sh` and
  `store-assets.sh` ask it; never write 1280, 720, 1920 or 1080 into a tool.
- **Cabinet frame art:** `tools/frame-art.sh` renders `tools/marquee.svg` to
  `assets/marquee.png` (1080x360) and `tools/bezel.svg` to `assets/bezel.png`
  (1920x1920) and refuses a bezel with detail in its central 1080x1080 or
  with high contrast. The SVGs ship as placeholders; the PNGs do not ship. A
  game with no `assets/marquee.png` or `assets/bezel.png` falls back to the
  shared ColecoVision GX art on the cabinet, so run `frame-art.sh` only once
  the SVGs are designed. `frame-art.md` in the `designing-cartridge-covers`
  skill says how to make them from the cover.
- **Replay verification:** `cargo test --all-features` runs the codec tests and
  the native `--selftest`; regenerate `tests/fixtures/selftest.gxr` whenever the
  sim changes — `cargo run --features verify --bin verify -- --selftest --write
  tests/fixtures/selftest.gxr` — `cargo test` tells you when. Re-record the
  wasm fixture in the same change, because it is the one the deploy build
  blocks on and `cargo test` cannot re-simulate it: `tools/build_verify.sh &&
  node tools/verify_fixture.mjs --record tests/fixtures/selftest-wasm.gxr`,
  then `node tools/verify_fixture.mjs tests/fixtures/selftest-wasm.gxr`
  (`"matches":true`). See `docs/replay-verification.md`, "Two fixtures".
- **Rolling replay verification into a game:** `tools/rollout-replay.sh <game>`
  then the `rolling-out-replay-verification` skill.
- **Converting a game to 4:3 / 1:1 / 3:4 with the cabinet frame:**
  `tools/rollout-aspect.sh <game> <4:3|1:1|3:4>` copies the verbatim files,
  pins the size, writes `tests/display_contract.rs` and prints `HAND EDIT:`
  lines for the rest. `tools/frame-accept.sh --check-copies <game>` proves the
  copies are still verbatim; `tools/frame-accept.sh --shots <dir> --window WxH
  --ratio <r>` checks kept screenshots. Neither is copied into a game.
- **A marquee highlight:** write `frame::Highlight::rgb(r, g, b)` with a
  `MessageWriter<frame::Highlight>`. The frame (`src/frame/`, native only,
  added in `main.rs`) and web hosts both react. See "Cabinet frame" in
  `docs/conventions.md`.

### Demo and full bundles

Every web deploy carries two bundles from one commit: the **demo** at `/`
(built with `--features demo`) and the **full game** under `/full/`, which
`middleware.ts` serves only when the URL carries a valid ColecoVision GX
entitlement as a path segment: the website frames
`https://<host>/full/<token>/` (a 12 h Ed25519 token it signs for an owner;
public key in the Vercel env `GX_ENTITLEMENT_PUBKEY`). The middleware verifies
the segment and rewrites to the real static path, so the bundle's relative
loads (`/full/<token>/gamebient-game.<hash>.js`, `.../assets/...`) carry the
token too. There are no cookies: the game is framed cross-site and Safari
blocks third-party cookies. Every `/full/` path without a valid token segment,
including `/full/`, `/full/index.html` and the bare hashed files, is 403. The middleware sets the cache policy of rewritten files (`cacheControlFor`): hashed bundle files are `private, immutable`, everything else `no-store`. Native, Pi, `verify`, `autopilot`
and `record` builds are always the full game.

The cut lives in `src/game/demo.rs` and nowhere else:

- `DEMO_CAP` and `demo_reached(..)` express the cap in the game's own unit
  ("after level 2" is `level >= 3`, checked when the next unit begins).
  Change the `end_demo` parameter to whatever resource holds that unit.
- `end_demo` runs in `FixedUpdate` after `SimSet`, latches `sim::RunOver`
  (the sim freezes, as on `sim::end_run`), posts `HostEvent::Custom
  { name: "demo_end" }`, and fades into `GameState::DemoEnd`.
- `src/ui/demo_end.rs` draws `DEMO OVER` / `OWN <TITLE> TO KEEP PLAYING`;
  set `FULL_GAME_LINE` to name what the full game has more of. The title
  card shows a `DEMO` chip in the demo bundle (`demo::DEMO`).
- `demo::DemoCutOff` is inserted by `replay::build_headless_app`, so replay
  fixtures and the verifier never see the cut; a game whose test harness
  builds its own headless app and runs long fixtures must insert it too.
- `assets/info.json`: `demo_url` is the host root, `game_url` is
  `<host>/full/`; the website appends `<token>/`.

Port checklist: feature in `Cargo.toml`; `DemoEnd` in `states.rs` plus every
`match` on `GameState`; `demo.rs` with the game's cut and tests;
`ui/demo_end.rs`, `ui/mod.rs`, `ui/menu.rs` edits; `build_web.sh`,
`middleware.ts`, `tools/entitlement.mjs`, `tools/test_entitlement.mjs`,
`vercel.json` headers and the CI step copied from the template; `game_url`;
`GX_ENTITLEMENT_PUBKEY` on the game's Vercel project; then release and run the
production checks below. Also:

- Register `end_demo` in `game/mod.rs`.
- Insert `DemoCutOff` in `replay/mod.rs`.
- Add the `DemoEnd` row to a MUSIC table (a table, not a `match`).
- `"framework": null` goes first in `vercel.json`, plus the `.vercel` and
  `.env*` lines in `.gitignore`.
- Add the four `fitted()` rows. A new fitted row may force a display-font
  `advance_em` bump (Voidrunner's Audiowide needed 0.77 -> 0.78 for
  `DEMO OVER`).
- In games whose `menu_input` or game-over flow differs (name entry,
  leaderboard screens, `OnEnter(GameOver)` side effects), Confirm in
  `DemoEnd` goes to `Menu` and skips those effects; decide per game.
- Edit `FULL_GAME_LINE` (grep `MORE LEVELS`).

Production checks after a release:

- `curl -sI https://<host>/full/` is 403 with `x-gx-entitlement: missing`.
- `curl -sI https://<host>/full/garbage.garbage/` is 403 with
  `x-gx-entitlement: signature` or `format`.
- With a token minted for `<host>`,
  `curl -s https://<host>/full/<token>/ | grep -o 'gamebient-game_bg\.[0-9a-f]*\.wasm'`
  prints the full bundle's hash, and `curl -sI https://<host>/full/<token>/<that wasm>`
  is 200.
- `/play/<pda>` on colecovisiongx.com as an owner runs past the cut, on iOS
  Safari too; the cabinet paired to that wallet does too; a `/play` run still
  lands on the verified leaderboard.
- `/` plays and stops at the cut with the card.

## The path to first play

`src/ui/first_play.rs` (copied verbatim into games) owns everything between
the engine starting and the first run that is not the game's own screens.
The target is about ten seconds from opening a game to playing it.

- **Menu screens read `first_play::MenuInput`, never `GameInput`.** It is the
  canon Confirm (A, B or Start) or, on web builds, a tap or click on the game
  (`PointerConfirm`, off natively). The tap is read from Bevy's pointer state
  in the UI layer only: it never writes `GameInput`, `VirtualInput` or the
  tick input, so it cannot reach gameplay or a recorded replay. Never read
  the pointer from a sim system.
- **A press during a fade-in is never dropped.** A screen acts through
  `menu.confirm_into(&mut fade, pace, target)`: `Pace::Eager` (studio logo,
  title, how-to-play) acts at once and cuts the fade-in short
  (`ScreenFade::request_eager`); `Pace::Settled` (game over, demo over)
  holds the press until the card has arrived, so a mashed button cannot
  dismiss a score nobody has seen. Everything else keeps `fade.request`.
- **Prompts name the button the player has.** Write a prompt for the
  keyboard, starting `PRESS ENTER`, and tag its `Text` with `ButtonPrompt`:
  it reads `TAP A ...` on a touch screen (the on-screen pad's A; a tap on
  the game works too) and `PRESS A ...` on a gamepad, following the last
  device used (`PromptDevice`). The other phrases are shorter, so the fitted
  size holds. A Look Pack's prompt string follows the same rule.
- **Every other line that names a key is tagged `KeyCopy`.** Write the
  controls line, how-to-play lines, pause hints and HUD hints for the
  keyboard and put `KeyCopy::default()` on the `Text` (or `Text2d`). On a
  touch screen or a gamepad `first_play::name_keys` renames the keys to the
  pad's buttons: `ARROWS`, `WASD` and `ARROW KEYS` are `D-PAD`, `Z` and
  `SPACE` are `A`, `X` is `B`; on touch `ENTER` is `START`, `ESC` is `PAUSE`
  and `STICK` is `D-PAD`; on a gamepad `ESC` is `START`. No gamepad button
  is the canon Start, so a line that names `ENTER` says which button a
  gamepad presses there: `KeyCopy::enter_is(PadEnter::B)` where the game
  reads Start or B (the pause card's quit reads `B: QUIT TO TITLE`),
  `PadEnter::A` where it reads the canon Confirm; with plain
  `KeyCopy::default()` `ENTER` stays as written. Alternatives that now name one
  button collapse (`ARROWS / WASD`, `Z / SPACE`, `Z or A`), and an entry
  that only repeats its button's label (`ESC: PAUSE` on the on-screen pad)
  leaves a controls line. A Look Pack string on a tagged line is renamed
  the same way. Rules for the copy:
  - Name keys as whole words, the single letters in capitals. `Z`, `X`,
    `SPACE`, `ENTER`, `ESC`, `ARROWS` and `WASD` in a tagged line always
    mean the key, so do not tag a line that uses one as an ordinary word.
  - Directions (`LEFT / RIGHT`, `Hold Down`) are true on every device and
    stay as written.
  - Size a tagged line on its longest wording:
    `BODY.fitted(&widest_key_copy(TEXT), max)`, and measure that wording
    wherever a test measures the line. Most lines get shorter on a pad;
    `ESC` grows (`PAUSE` on touch, `START` on a gamepad). List each fitted,
    tagged string in `fonts::tests::fitted_key_copy()`, which adds every
    device's wording to `fitted()`.
  - Do not tag a text a system rewrites every frame (a HUD counter): build
    its string with `name_keys(text, *device)` from `Res<PromptDevice>`
    instead, so the text is laid out once.
  - Never tag a line that only makes sense on a keyboard (a two-player
    key map); hide it or leave it.
- **How-to-play is remembered per browser** on the web
  (`SeenHowToPlay`, `localStorage` key `gx:<crate>:how-to-seen`), once per
  boot natively. A browser that refuses storage to a framed page falls back
  to once per page load.
- **Instant play:** `?instant=1` (web; `GX_INSTANT=1` natively, for testing),
  read into `InstantPlay`. The website's own play pages add it; cabinets and
  docks never do. With it the studio logo is not shown (the state lasts a
  frame or two behind the black boot overlay) and the first screen is
  how-to-play for a browser that has never seen it, the title otherwise
  (`how_to_play::instant_entry`). One confirm from either starts the run.
- **The studio logo** is skipped by any canon button or (web) a tap, even
  while it is still fading in; on web the skip fade is 0.2 s.
- Without the flag, native and cabinet flows are as before: logo, title,
  how-to-play once, play. `autopilot` and `record` are unchanged.

**Porting it into a game** (about 30 lines of hand edits):

1. Copy `src/ui/first_play.rs` and `src/ui/studio_logo.rs` from the
   template, and `src/ui/transition.rs` too if the game's copy is still the
   template's; a game that changed its `Pulse` half takes the `ScreenFade`
   additions by hand (`QUICK_FADE_SECS`, `request_eager`,
   `request_eager_with`, `is_fading_in`, `is_fading_out` and their two
   tests). Add `pub mod first_play;` and
   `.add_plugins(first_play::FirstPlayPlugin)` to `src/ui/mod.rs` and delete
   its `.init_resource::<how_to_play::SeenHowToPlay>()`.
2. `Cargo.toml`: add `"Navigator"` and `"Storage"` to the wasm `web-sys`
   features.
3. `how_to_play.rs`: replace the `SeenHowToPlay` struct with
   `pub use crate::ui::first_play::SeenHowToPlay;`, make `mark_seen` call
   `seen.mark()`, add `instant_entry`, and change `how_to_play_input` to
   `menu.confirm_into(&mut fade, Pace::Eager, GameState::Playing)`.
4. `menu.rs`: `menu_input` takes `ResMut<MenuInput>` and routes through
   `confirm_into` (`Pace::Eager` on the title, `Pace::Settled` on end
   cards). A game whose title starts on its own buttons (A or Start only,
   B opening a sub-screen) keeps them: it passes `menu.tap || <its
   buttons>` to `menu.press_into(..)` instead.
5. Tag every `PRESS ENTER ...` prompt with `ButtonPrompt` (title,
   how-to-play, game over, demo over, any game-specific card) and make sure
   each is written `PRESS ENTER ...`.
6. Grep the UI for any other `confirm_just_pressed` / `fade.is_idle()` on a
   menu screen and move it to `MenuInput`. Leave pause and gameplay alone.
   Then grep every user-facing string for key names (`ARROWS`, `WASD`,
   `Z`, `X`, `SPACE`, `ENTER`, `ESC`) and tag each line that is not a
   prompt with `KeyCopy::default()`: the title's controls line, the
   how-to-play lines, the two pause hints, HUD and sub-screen hints. A
   line that names `ENTER` takes `KeyCopy::enter_is(..)` instead: read the
   system behind it to see which button a gamepad presses there.
7. `cargo test`, then `GX_INSTANT=1 cargo run` and a web build opened with
   `?mute=1` and `?mute=1&instant=1` on a phone-sized touch profile: a tap on
   the game must start a run, and a replay recorded that way must verify.

A game whose states are named differently (`MainMenu`, `ItemKey`, a flat
`src/`) edits `instant_entry`, the `GameState::Menu` in `studio_logo.rs`
and the three `use` paths at the top of `first_play.rs`; nothing else in
that file names a state.

## Retry, best score and the demo card

Four behaviours every game has, so a player never hits a dead end and a
host can sell. Each is small; a game ported from an older template matches
them by name.

- **One-press retry** (`src/ui/menu.rs`). On `GameOver` and `DemoEnd`,
  Confirm (A, Start, Enter, or a tap on the game) goes straight to
  `GameState::Playing`, and B (`X` on a keyboard) goes to the title.
  `menu_input` reads `GameInput` for it because `MenuInput::confirm`
  includes B: the retry press is `menu.tap || primary_just_pressed ||
  start_just_pressed`, B is `secondary_just_pressed`, and the pure
  `end_card_target(retry, back)` names the target. Retry keeps
  `Pace::Settled` (`menu.press_into(retry, .., Pace::Settled, Playing)`),
  so a mashed button cannot skip the score, and a B pressed while the card
  is still fading in is dropped, not held. `Playing` is entered through
  the fade, so `OnEnter(Playing)` runs the same `BeginRun` chain as from
  the title: put no run-start reset in a `Menu`-only system. The prompt is
  `menu::CONTINUE_PROMPT` / `demo_end::RESTART_PROMPT` (`PRESS ENTER TO
  PLAY AGAIN`, `ButtonPrompt`) with `menu::TITLE_HINT` (`X: TITLE`,
  `KeyCopy`, listed in `fonts::tests::fitted_key_copy`) under it, both
  spawned by `menu::spawn_end_prompt`. A game that confirms elsewhere
  (name entry, a leaderboard screen) routes retry from the last of them.
- **Best score kept between launches** (`src/game/best.rs`). Web:
  `localStorage` key `gx:<crate name>:best` (`best_key()`, crate name from
  `CARGO_PKG_NAME`, same shape as `gx:<crate>:how-to-seen`), the value a
  decimal integer; unreadable or damaged is 0. Native: the cabinet frame's
  best-score file (`frame::best_score`, the same file the marquee reads).
  `BestScorePlugin` (added in `main.rs`, never in `GamePlugin`, so the
  verifier and replay tests touch no storage) loads it into
  `GameData::high_score` at `Startup` (`load_best`) and writes it from
  `Update` outside `Playing` when it changed (`persist_best`). The pure
  parts (`parse_best`, `format_best`, `beats`, `better_of`) are unit
  tested; `beats(higher_is_better, best, score)` is strict, and a game
  whose score is better when lower sets `scoring::HIGHER_SCORE_IS_BETTER`
  to false. `high_score` moves up during a run, so **NEW BEST** reads
  `GameData::is_new_best()`: the score against `GameData::best_at_start`,
  which `reset_game_data` (in `BeginRun`) sets to the best the run started
  with. Strictly better only; a tie, or a first run scoring 0, is not one.
  A game with its own score resource keeps the same three pieces: a
  `best_at_start` the run-start reset sets, the strict compare, and the
  plugin loading and saving the number its title shows.
- **No `.meta` requests** (`src/main.rs`). `DefaultPlugins` sets
  `AssetPlugin { meta_check: AssetMetaCheck::Never, .. }`; nothing ships
  `.meta` files and each probe is a 404 on the web.
- **The demo card sells** (`src/game/demo.rs`, `src/ui/demo_end.rs`).
  `demo_end` posts `{"score":<run score>,"best":<best, this run included>}`
  (`demo::demo_end_data`; integers, the host reads them from the event's
  `data`), and the DEMO OVER card shows the score, and the best or NEW BEST,
  above the same one-press retry prompt.

## The loader (`index.html`)

- `<link rel="modulepreload">` for the JS and `<link rel="preload" as="fetch">`
  for the wasm start both downloads with the HTML parse; the loader then
  fetches them in parallel (`Promise.all`). `build_web.sh` rewrites the
  hrefs to the hashed files, and the wasm one (the `data-gx-wasm` line) and
  the `const WASM_BR = null; /* gx:wasm-br */` line to the `.br` file, so
  there is no `HEAD` probe: Vercel serves a `.br` with `Content-Encoding: br`
  (`vercel.json`). A server that does not (a local `http.server`) hands
  the loader bytes that do not compile, and it falls back to the plain
  `.wasm`, which is always shipped. If you move the `WASM_BR` line, keep
  `data-gx-wasm` on the preload: `build_web.sh` fails the build when
  either rewrite finds nothing.
- Two messages go to the embedding host with `postMessage`, before the
  engine exists (the glue starts with it): `{type:"gx:game_ready", v:1,
  ms}` when "Click to Start" is on screen (`ms` is `performance.now()`:
  milliseconds since navigation start), and `{type:"gx:game_error", v:1,
  stage, message}` from the loader's error screen (`stage` `load` or
  `start`) and from `window.onerror` / `unhandledrejection` (`stage`
  `runtime`, at most five, a wasm panic included). The target is a host the
  `GX_HOST_ORIGINS` list accepts: the page that last messaged the game, or
  the embedder's origin (`ancestorOrigins`, else the referrer); messages
  wait until one is known. Unframed pages post nothing.
- "Click to Start" stays. It is the user gesture that unlocks audio in
  this frame. `?instant=1` does not give the frame one (a host's press
  arrives as a `postMessage`, which is not a user activation), so skipping
  the gate would start the game silent on some browsers. Revisit only with
  a host that delegates activation (`allow="autoplay"` plus a real press
  forwarded as input) and a test on iOS Safari.

## Content kit

Level layout, saved tunable values, sprites and audio live as files in
`content/` (embedded at build, replaceable live by the editor). Full guide:
`docs/content-kit.md`. An agent asked to move, add or remove Things edits
`content/level.json`; asked to change how a kind behaves, edits Rust. A new
kind goes through `thing_kind` in `kinds_registration`, above `ContentPlugin`;
its `on_spawn` must not depend on art existing. The level and saved tunables
are run content (in the replay hash); sprites and audio are not. The selftest
and checks use `test_level()` and Rust-default tunables. The editor's level
editor (`GameState::Editing`, `content::edit`) shows the level frozen and runs
no sim system; each kind's `EditRules` and the `LevelGrid` resource tell it
what it may do (docs/content-kit.md, "The level editor").

## Typography and cards

Full rules: "Typography and cards" in `docs/conventions.md`.

- **Two faces, one optional accent**, embedded in `src/ui/fonts.rs`:
  `DISPLAY` (titles, headlines, big numbers) and `BODY` (prompts, HUD,
  labels), plus the shared studio faces `STUDIO` / `STUDIO_ITALIC`. Each
  is a `Face` (`include_bytes!` TTF, fixed `uuid_handle!`, real weight,
  measured `advance_em`) with its licence beside it in `src/ui/fonts/`.
  Set a face on every UI `Text` (`DISPLAY.font(size)`,
  `BODY.fitted(text, max)`); nothing in the UI uses Fira Mono.
- **Never touch the default font slot**: the cabinet frame's marquee and
  caption use it.
- **Fitting is per face.** `fit_font_size(face, text, max, view_w)` uses
  `face.advance_em`; `fonts::tests` parses the TTFs and fails if a string
  in `tests::fitted()` is wider than the declared metric. Add every string
  you fit to that list.
- **Text spawned from `src/game/` takes `Option<Res<UiFonts>>`** and
  `fonts::body_or_default` / `display_or_default`: the verifier has no
  `UiPlugin`. Never a required `Res`.
- **Never animate `font_size`** (each size leaks a glyph atlas); animate
  `UiTransform` or alpha.
- **Title anatomy:** animated on-theme backdrop, display lockup with depth
  in the upper ~45%, a prompt rail on a plate (pulsing verb prompt naming
  the button the player has, via `ButtonPrompt`; one controls line, tagged
  `KeyCopy`; best chip), settled by t = 1.0 s.
- **Cards:** one `CardStyle` set per game in `src/ui/theme.rs`, built with
  `card::card` / `card_with`, entering with `card::intro()` (<= 250 ms,
  `UiTransform`), spaced on the 8 px scale (`card::S1..S6`). Game over and
  pause are cards.
- `fit.rs`, `card.rs`, `studio_logo.rs` and `first_play.rs` are copied
  into games verbatim; `fonts.rs`, `theme.rs`, `backdrop.rs` and the screens
  are the game's own.
  `Face` has `widest_em`, an `advances` table (every printable-ASCII
  character's widest **shaped** advance in ems, kerning and contextual
  alternates included, which `LookFit` sizes pack strings by) and a
  residual `kerns` list (usually `&[]`), all held to the font by the
  test-only `src/ui/font_metrics.rs`, which shapes with cosmic-text as
  Bevy does: a game that recopies `fit.rs` adds them to each face (see
  "Porting: fonts"), and `fit.rs` needs `src/look/` (for `LookFit` and
  `look::refit::{Advances, Kern}`). Games' older `fit.rs` copies keep
  working until then.

## Look Packs

- `src/look/` (copied verbatim into games) loads a **Look Pack**: a flat folder of `look.json` plus `.png` / `.ogg`, which restyles palette, strings, slot recipes, images or shapes, and audio cues. Schema v2 (`SCHEMA_VERSION`) adds `shape` slots: a list of primitives (`sphere`, `cuboid`, `cylinder`, `cone`, `torus`, `capsule`, `quad`) merged into one mesh, bounded by the slot's `ShapeSpec` (`max_prims`, `max_vertices`, per-axis `extent: [x, y, z]`). Schema v3 adds `glow`: role → 0.0–1.0, dimming the emissive parts a game lists in `Contract::glow` (never brighter than the game's own). v1 packs still load; a newer `v` is refused; a `shape` in a v1 pack is an error. Built-in packs live in `assets/looks/<id>/` and are embedded (on web only packs up to 64 KiB; larger ones are fetched on demand, see Porting). A game shows sponsor end cards by declaring the four `endcard*` palette roles, inserting `EndCardStyle` (see `theme::end_card_style`, which sizes the column with `theme::end_card_text_width(slot_w)`, `slot_w` = the width the slot is given: its parent's content width, the parent's width less its padding and border; a game writes `theme::end_card_slot_width()` for its game-over card and builds the style from it, never from the view; the 224 / 16 / 32 `end_card_text_width` subtracts are the end card's own image, gap and padding) and spawning `look::end_card_slot(theme::end_card_slot_width())` on its game-over card (a template-owned wrapper node of that width around the `EndCardSlot`, `Display::None` until a pack fills the slot, shown while filled, hidden on clear, ordered after `fill_slots` and before layout, so a `row_gap` column gets no gap under the default look; the rule: **the slot's own `Node` is replaced by `fill_slots`, so the width goes on the wrapper, and `end_card_slot_width()` is the wrapper's content width**; a bare `(Node::default(), look::EndCardSlot)` still works and then takes its parent's width). A slot with no style logs one warning (`EndCardStyleMissing`) and `tests/app_boots.rs` fails the port. Guide: `docs/look-packs.md`.
- `LookPlugin` also handles host `look.set` / `look.clear` (hosted looks, `src/look/hosted.rs`); games need gamebient-input ≥ v0.5.0 and a `HostCommand::Custom { .. } => {}` arm in `game/host.rs`.
- The game's look contract is `theme::LOOK` in `src/ui/theme.rs`: palette roles, string keys with max lengths, slots, recipes, audio cues and fonts. Add a role or key there before a pack can use it.
- Shapes: give a slot `shape: Some(ShapeSpec { … })` in `LOOK`, then either `ShapeTargets::register("slot", handle)` from render-side code (rewrites the mesh asset behind an existing handle; the target must keep `RenderAssetUsages::MAIN_WORLD`) or `look::build_mesh(&shape)` at spawn. It writes asset contents only, never entities or sim state. The default look stays bit-identical. Example pack: `assets/looks/sample-shapes`.
- Tag spawned entities with `LookColour::new("role")` / `LookText("key")` instead of reading the pack in spawn code where you can.
- **Helpers beyond `LookColour` / `LookText`** (all in `src/look/`, registered by `LookPlugin`, tested in `tests/looks.rs` and `src/look/glow.rs`; guide: `docs/look-packs.md` "Helpers"): `LookBorder::new(role).alpha(a)` for a node's uniform `BorderColor` (it writes all four sides); `LookImage::new(role).alpha(a)` for an `ImageNode`'s `color` (`LookColour` never reaches it: buttons carry an image and a background); `LookShadow::new(role).alpha(a)` for `TextShadow::color` and every `BoxShadow` colour on the entity (a literal shadow clashes under a pack); `LookGradient::two(top, bottom)` / `::new([Some(LookTint), None, ..])` / `::role(role, &[alphas])` for `BackgroundGradient` stops; a **card** is `commands.spawn(card_with(&STYLE, node)).card_look(&STYLE, &ROLES)` (`ui::card::{CardRoles, CardLookExt}`: fill `LookColour`, border `LookBorder`, gradient `LookGradient`, shadow `LookShadow`, **only the parts the style has**; `CardRoles` consts sit beside the style in `theme.rs`, tint alphas equal to the style's; `ui/card.rs` now names `crate::look`, re-copy it with `src/look/`); **`.keep_alpha()`** on `LookColour` / `LookTint` (and so on `LookBorder`, `LookImage`, `LookShadow` and gradient stops) retints RGB only and keeps the alpha the component has, for a static tag on an entity whose alpha a game system animates (score pop, banner, fade), which otherwise repaints at full alpha on `LookChanged` (colour a system writes still takes no tag); **`LookTint::toward_white(w)`** mixes the role colour `w` of the way toward white (sRGB) for a lightened gradient stop, each stop its own tint so each names its own role, and **`.default_is(literal)`** makes the tint write exactly the literal the game spawned it with while the role is at the contract default (no float round trip), else the default is computed from the role; `LookGlow::new(role, emissive)` (3D, not under `gx_look_no_pbr`) for an emissive that is **not** a multiple of the base colour, beside `LookColour::new(role)` without `.emissive`, **the same role on both** (so one palette entry recolours the part and one `glow` entry dims it; list the role in `Contract::glow`; a separate glow role is an exception for a glow a pack recolours independently, and a pack must then set and dim that role itself) (use `LookColour::emissive(s)` only when emissive RGB = base × s; it scales RGB only and keeps the material's stored emissive alpha so the `LinearRgba` round-trips exactly; Bevy 0.18 ignores that alpha, exposure is `emissive_exposure_weight`); `LookFit` (`DISPLAY.look_fit(key, max)` or `.look_fit_in(key, max, box_px)`, from `ui/fit.rs`) beside `LookText(key)` for any line whose whole text is `look.string(key)` and whose size is fitted (not a composed line such as `"OWN " + title`: size that from a game system); both keep the game's own string at exactly its `fitted` size and size any other string first by an **estimate** of its shaped width from the face's per-glyph `advances` table (kerning and contextual alternates seen in any three-character context included, against the line less 1 px), then **clamp** it after Bevy's text layout (`refit::clamp_fit`: a pack line laid out wider than its line, or wrapped, shrinks until it fits, within a frame or two; never the default string, never under the default look; UI `Text` only, not `Text2d`), which is the fit guarantee for font rules that reach further (Inter's `<---` ligature); never above the default's size), so ordinary pack words land close to the default size; `LookLight(role)` on a `PointLight` / `SpotLight` / `DirectionalLight` / camera `AmbientLight` entity and the resources `LookAmbient(role)` (`GlobalAmbientLight`) and `LookClearColour(role)` (`ClearColor`, 2D too; insert it beside the game's `ClearColor` in `main.rs`) for scene colours (colour only, intensity untouched; written on `LookChanged` and, under a pack, on spawn; nothing at spawn under the default look; lights 3D only, not under `gx_look_no_pbr`); `ActiveLook::mix(from, to, t)` for a role ramp a game system paints from state. Do not write game-local copies of these.
- **Never read `ActiveLook` or `LookAssets` from a sim system or a sim spawn** (`OnEnter(Playing)` included). `LookPlugin` goes in `main.rs`, never `GamePlugin`. Spawn the sim half bare and dress it from a render-side plugin, as `content::level::spawn_level` (sim entity, art on a child) / `player::dress_player` (registered by `AssetsPlugin`, dresses the art child) do.
- `tests/looks.rs` (copied into games unchanged; template-only look tests are in `tests/looks_template.rs`) has `no_built_in_pack_changes_a_replay`, which replays the selftest under every built-in pack and must stay green, but it only catches a sim read whose result differs under some built-in pack's values, never a render-only branch (the verifier has no asset stores). A port adds a built-in pack that sets every palette role, string key and slot the game reads.
- Packs are checked for limits and headers, not fully decoded (Bevy's Vorbis decoder can panic on a bad body), so take packs only from allowlisted creators until the decode probe lands (step 5).
- Hot reload updates within half a second, the menu title included (`LookText` + `LookFit`).
- **Porting:** copy `src/look/` from template **main** byte for byte, `editor.rs` included, and never edit the game's copy; never use another game's copy as the reference (Voidrunner's has drifted). Two lines depend on the game. **2D without `bevy_pbr`:** add `println!("cargo::rustc-cfg=gx_look_no_pbr");` to `build.rs`'s `main` (before `embed_looks()`); that compiles out the `StandardMaterial` retint (`retint_material`) and its registration. It is a build-script cfg, not a Cargo feature, because CI's `--all-features` would turn a feature on for 3D games; `embed_looks()` declares it (`cargo::rustc-check-cfg`), and `tools/test_look_2d.sh` (CI) proves `src/look/` builds that way with no `bevy_pbr` in the graph. 2D games colour with `LookColour` on a `Sprite` or a `MeshMaterial2d<ColorMaterial>` (`retint_color_material`, always on). A material tag rewrites the material asset, so every entity drawing that handle changes; tagged entities with different roles on one shared handle get whichever the query visits last (no set order), so give each role its own material, and only `color` is written (a translucent `.alpha()` needs a blending material). **Editor:** `embed_looks()` also declares `cfg(feature, values("editor"))`, so a game without the editor gets no `unexpected_cfgs` and needs no `[lints]` entry; a game must **not** declare `editor = []` unless it has the tunables layer (`--all-features` would build `look/editor.rs`, which needs `game::content`). **Tests:** copy `tests/looks.rs` unchanged except the crate name in its `use` lines (generic over the game's `theme::LOOK` / `PALETTE` / `STRINGS` and built-in packs; it needs one built-in pack that changes a role and a key) and do **not** copy `tests/looks_template.rs` (template-only: player slot, recipes, shapes, sprites, editor, GXR2 content hash); put game-specific look tests in a file of the game's own so `looks.rs` stays recopyable. Check the end card by wearing `docs/sponsor-kit/end-card-sample/` (`cargo run -- --look <template>/docs/sponsor-kit/end-card-sample`): an end card and nothing else, so any game with the four `endcard*` roles accepts it; the template's `sample-sponsor` does not load in other games. Copy `look_contract_tests` from `src/ui/theme.rs` unchanged (uses only `crate::look` and `theme`; it calls the game's own `theme::end_card_slot_width()` and asserts `end_card_style().text_width == end_card_text_width(end_card_slot_width())`, so a recopy without that one function fails to compile, by design; it also bounds `text_width` to 200..=480, which a slot narrower than about 472 px fails, since the text column is the slot less 224 + 16 + 32: such a game widens its slot or keeps its own copy of that one test); `look_contract_game_tests` reads the template's audio module, so a game writes its own against its sound list or leaves it out while `AUDIO_CUES` is empty. The generator lives in `src/look/embed.rs` (not a crate module; std + `blake3` only), so copying `src/look/` brings it. A game's own `build.rs` adds `#[path = "src/look/embed.rs"] mod look_embed;` and calls `look_embed::embed_looks();` from `main`, and the game adds `blake3 = "1"` to `[build-dependencies]` and creates `assets/looks/` with at least the `README.md`; without them `look/pack.rs`'s `include!` fails to compile (it needs both `EMBEDDED` and `FETCHABLE`). Native bundles (Pi, x86) embed every built-in pack; the web bundle embeds packs up to 64 KiB and lists larger ones in `FETCHABLE` (id, files, content hash), which `look::fetch` fetches on `?look=<id>` from relative `assets/looks/<id>/<file>?h=<16 hex of the build hash>` (the query is a cache buster; the build-time hash check gates apply, failure keeps the default look with one warning; works under `/full/<token>/` because the URL is relative) A port must also add to `Cargo.toml`, under `[target.'cfg(target_arch = "wasm32")'.dependencies]`, `js-sys = "=0.3.85"` and `wasm-bindgen-futures = "=0.4.58"` plus the `Response` feature on `web-sys` (all already in the lockfile through Bevy's web backend), and in `build.rs` the `#[path = "src/look/embed.rs"] mod look_embed;` item and a `look_embed::embed_looks();` call. `GX_WEB_EMBED_MAX=<bytes>` lowers the 64 KiB threshold for a local test build only. Mid-run look changes (hot reload, the web fetch) go through `look::swap::LookSwap::apply`.
- **Porting: the boot test.** Copy `tests/app_boots.rs` unchanged except the crate name (it compiles with or without `bevy_pbr`: the `StandardMaterial` store is behind the `gx_look_no_pbr` cfg, and `tools/test_look_2d.sh` builds and runs the template's copy that way against a stand-in game). It builds the real plugin set headless (`MinimalPlugins` + asset/state/input/window/text plugins, the render-side asset stores, `UiScale`, then `DisplayPlugin`, `LookPlugin`, windowed `GamePlugin`, `AssetsPlugin`, `UiPlugin`, `FramePlugin`), runs frames, initialises **every** schedule (each state's `OnEnter` / `OnExit`), then runs a few frames of `Playing` and of `GameOver`, under the default look and every built-in pack. It catches a B0001 conflicting query anywhere, and a missing resource only in the systems those frames run (boot, `Playing`, `GameOver`); a pause or demo-end system gets the B0001 check only. If a game's screens need another engine resource or asset store headless, add it in `app()` with a comment; don't write a second boot test.
- **Porting: fonts.** Recopying `src/ui/fit.rs` needs `widest_em`, `advances: &NAME_ADVANCES` (95 ems, `' '..='~'`) and `kerns` on every `Face`. Copy `src/ui/font_metrics.rs` unchanged except its config block (`DEFAULT_TITLE` = the game's own string for the look key, `TITLE_KEY` = that `theme::STRINGS` key; pack strings are sized from its `max_chars`; monospace faces skip the closeness test, `<---` must defeat the estimate only where the face really has a widening ligature, `widest_em` need not be ≥ `advance_em`, so a re-copy may lower a face's `widest_em` (dive-rise's is 0.600) and the printed value is the one to paste; the clamp test lays the title out in `ui::fonts::BODY`, so `fonts.rs` needs a `Face` named `BODY`; the clamp tests need `bevy_picking`, which a `default-features = false` game adds as a test-only dev-dependency feature) (test-only: add `#[cfg(test)] mod font_metrics;` to `ui/mod.rs`, and the dev-dependency `cosmic-text = { version = "=0.16.0", features = ["shape-run-cache"] }`, already in the lockfile through bevy_text), run `cargo test print_glyph_tables -- --ignored --nocapture`, and paste per face: the `advances` rows into a `const NAME_ADVANCES: Advances = [..];` carrying `#[allow(clippy::approx_constant)]` (a measured 0.3010 reads as log10 2), the printed `widest_em`, and `kerns: &[]` (or the printed pairs if any). Its tests then hold the tables to the font, check the estimate on every three-character string, the worst cases and kerned strings such as `"*LIMITED*"`, and check, in Bevy's real UI layout run headless, that the clamp brings estimate overflows such as `"PRESS START <---"` (which wraps) inside their box on one line and never touches the default (it needs bevy's `bevy_picking`, on in native builds). In the game's own `fonts::tests`, swap a TTF-summing `real_advance_em` for `crate::ui::font_metrics::real_advance_em` (shaped) and delete any copies of the moved tests (`declared_widest_covers_every_printable_ascii_glyph`, `declared_advances_match_every_printable_ascii_glyph`, `print_advance_tables`, `a_worst_case_pack_string_fits_its_look_fit_line`, `a_realistic_pack_string_gets_close_to_the_default_size`); keep the game's `fitted()` rows and the tests over them.
- **Porting: the four review patterns.** Every wave-1 review found at least one; check each before calling a port done.
  1. **Static tags on system-written colours.** An entity whose colour a game system writes from state (hearts lit or spent, rarity rims, combo heat, a timer going red) must **not** carry a static `LookColour`: on `LookChanged` the tag repaints it the role's flat colour and the state is lost (lost hearts drawn lit). Leave it untagged (a static tag on an entity whose **alpha** alone a system animates is fine with `.keep_alpha()`); make the game system read the role from `Option<Res<ActiveLook>>` (`look.colour(role)`, `look.mix(from, to, t)`) and re-run when the look changes (`look.is_changed()` or a `LookChanged` reader, besides its own state trigger). Under the default look it must write the same colour as before. The same holds for every tag: no `LookBorder` on a border a system highlights, no `LookGradient` on a gradient it animates, no `LookFit` on a size it animates (a score pop).
  2. **Fit-at-spawn-only.** A line sized at spawn from `look.string(key)` keeps that size when a look arrives later (hosted `look.set`, reload, clear). Give it `LookFit` (`refit_text` refits on spawn and on every `LookChanged`), or rebuild the screen on `LookChanged`.
  3. **Fit width vs container.** A line fitted to the view but drawn inside a card, rail or plank overflows the box first. Fit it to the box: `face.look_fit_in(key, max, interior_px)` (width less padding and border). Only a pack's words fit the box; the game's own string keeps exactly its `fitted` size, so the default look cannot change (a default that overflows its box is a separate, deliberate default-look fix).
  4. **Widest-glyph `max_chars`.** `max_chars` is a count, not a width: `advance_em` is an average, so `max_chars` W's (or `@`s) overrun a line the average fits. Fitted lines: `LookFit` estimates non-default words' shaped width (`Face::advances`, kerning included) so ordinary words land near the default size, and its clamp shrinks any pack line Bevy lays out too wide, so the worst case (`max_chars` × `widest_em`) and kerned or ligated strings fit. Fixed-size lines: set `max_chars` so `max_chars × widest_em × size ≤ box`, and test it against the TTF in a game test (as `ui::font_metrics::a_worst_case_pack_string_fits_its_look_fit_line` does, shaped).
- **Prompt pulses run after `LookSet`.** A system that writes a tagged entity's `TextColor` alpha every frame (`transition::pulse_text`) goes in `PostUpdate` `.after(look::LookSet)`; in `Update` a look change in `PostUpdate` overwrites its alpha for a frame.
- **Anchor entities for shared materials.** When a sim spawn draws a shared material handle (every tire, every scoop), never tag the sim entity: spawn one persistent, invisible anchor per handle from a render-side plugin (`AssetsPlugin` or `UiPlugin`, after the handles exist, never `GamePlugin`), e.g. `commands.spawn((LookColour::new(role), LookGlow::new(role, emissive), MeshMaterial3d(handle.clone())))` (2D: `MeshMaterial2d`). The retint rewrites the asset, so every mesh drawing the handle follows, from the first frame and on every change. No `Mesh3d`, so it draws nothing; no `GameEntity` / `StateScoped`, so it outlives runs. One role per handle (two anchors with different roles on one handle race). Sundae Shooter's `src/assets/anchors.rs` is the reference.
- Look-only editor tunables are `.cosmetic()`.
- Try a pack: `GX_LOOK=<id> cargo run`, `cargo run -- --look ./folder` (live reload), `?look=<id>` on web. Check one: `cargo run --features look-check --bin look-check -- <folder>`.
- The editor (`--features editor`): `src/look/editor.rs` adds the catalog's `looks` (the contract as data, the packs, the validator's limits) and the host messages `look.preview` (validate with the game's own validator, then wear it through `LookSwap`) / `look.preview.clear`, answered by `look {id, ok, errors, hash, warnings}`. A refused pack changes nothing. These are not the hosted looks' `look.set` / `look.clear` (`src/look/hosted.rs`); either kind of command supersedes a fetch in flight, so the latest one wins. The editor saves a pack the game took cleanly to `assets/looks/<id>/` and any other (a draft) to `looks-drafts/<id>/`, which nothing in the build or the tests reads: never move a draft into `assets/looks/` by hand until `look-check` passes it with no warnings. Guide: `docs/look-packs.md` ("The editor").

## Build / CI / release model

- **Scripts:** `build.sh <pi|x86|web>` compiles one target (`web` delegates to
  `build_web.sh`, the Vercel build command); `package.sh <pi|x86>` makes a tarball;
  `fetch-cartridge.sh` pulls the cartridge binary from the latest GitHub release;
  `make-cartridge.sh` regenerates the `assets/cartridge.png` box cover (an
  autopilot gameplay screenshot composed into `tools/cartridge-cover.svg`,
  rendered with `rsvg-convert` — `brew install librsvg`).
- **Workflows are reusable** (`game-ci.yml`, `game-deploy.yml`, `game-release.yml`):
  `ci.yml`/`deploy.yml`/`release.yml` are thin callers; the logic and its
  inputs are in `docs/reusable-workflows.md`. Games copy `tools/caller-workflows/`.
- **`ci.yml`** runs on PRs and direct pushes to `main`: `shellcheck`,
  `fmt --check`, `clippy -D warnings`, `cargo test`, then the script suites
  (`tools/test_extreme_content.sh` and the rest), all in the `check` job. It
  skips docs-only changes and pushes that merely land an already-tested PR.
  No wasm build: that is `deploy.yml`'s job, so a stale
  `tests/fixtures/selftest-wasm.gxr` shows up there, not here ("New game
  checklist", step 2). The `rollout` job (`tools/test_rollout_replay.sh`)
  and the `check` job's "Stale-size lint" step (`tools/test_aspect_docs.sh`)
  run in the template repository only: the first needs the template's git
  history, the second asserts the template's own `assets/info.json` and docs.
- **`deploy.yml`** builds the web bundle on GitHub and uploads it to Vercel
  prebuilt (`vercel pull` → `vercel build` → `vercel deploy --prebuilt`): pushes
  to `main` go to production; a manual run gives a preview. Vercel's own Git builds
  are off (`vercel.json` `git.deploymentEnabled: false`) because its build machines
  cost ~5x more per build and keep no cargo cache. `build_web.sh` ends with the
  replay fixture gate, so a determinism break stops the deploy. Needs secret
  `VERCEL_TOKEN` and variables `VERCEL_ORG_ID` / `VERCEL_PROJECT_ID`; without
  `VERCEL_PROJECT_ID` the job is skipped.
- **`release.yml`** is **manual only** (`workflow_dispatch`) while the fleet ships
  web-first: a matrix builds web/x86/pi, packages tarballs + the flat cartridge,
  and publishes a GitHub Release. Re-add the `v*` tag trigger to restore it.
- **`build_web.sh` runs `bundle` twice** (demo, then full); `dist/verify.zip` is
  built once from the full sim. **CI runs** `node --test tools/test_entitlement.mjs`; `build_web.sh` runs the
  replay fixture gate.
- **Cartridge binary is not in git.** It's a release asset, fetched at build time by
  `fetch-cartridge.sh`. Vercel needs `GH_TOKEN` (fine-grained PAT, Contents: Read).

Deeper detail: [docs/build-and-release.md](docs/build-and-release.md) and
[docs/conventions.md](docs/conventions.md).

## Writing checks

Applies to tests, `tools/test_*`, gate scripts (`frame-accept.sh`,
`frame-art.sh`'s refusals) and skills. Adapted from Claude-Code-Game-Studios
(MIT).

- **Watch it fail.** A check you have not seen fail is not known to check
  anything. Break what it guards, confirm it fails, restore. A regression test
  must fail on the unfixed code before the fix goes in; a fixture that cannot
  exercise the bug passes against it and looks authoritative doing so.
- **"Could not run" is its own result.** A check whose input is missing (no
  screenshots, no fixture, no tool on PATH) says so by name (`SKIP: ...`,
  `NOT RUN`) and never prints the pass line. Zero files scanned is not zero
  problems. It must not outrank a real failure either.
- **Assert something that cannot be true by accident.** A distinctive token,
  not a word a path or another identifier also contains.
- **Derive the covered set** (walk `src/game/`, list `tools/*.sh`) rather than
  enumerate it, so a new file cannot land outside coverage. If you keep a hand
  list, say why next to it.

## Claude Code setup

`.claude/` holds Claude-only helpers; everything binding is also in this file
or `docs/`.

- **Path-scoped rules** in `.claude/rules/` load when matching files are
  edited: `sim.md` (`src/game/**`), `ui.md`, `frame.md`, `tools.md`,
  `checks.md`. They are short checklists that point at `docs/conventions.md`;
  change the doc first, then the rule.
- **`.claude/settings.json`** sets `GX_MUTE=1` for every command Claude runs,
  denies reading `.env*` and force pushes, and runs
  `.claude/hooks/sim-changed.sh`, which reminds once per session to regenerate
  both replay fixtures after a sim edit. Hooks are shellchecked in CI.

## Gotchas & hard-won lessons

These cost real debugging time on the project this template was extracted from:

- **`wasm-bindgen-cli` version MUST equal the `wasm-bindgen` lib version** in
  `Cargo.lock`, or the wasm bundle fails to load at runtime. Nothing
  to bump by hand: `tools/ensure-wasm-bindgen.sh` (called by `build_web.sh`,
  `install.sh`, `tools/build_editor.sh`, `tools/build_verify.sh`) and the
  deploy/release workflows derive the CLI version from `Cargo.lock` via
  `tools/wasm-bindgen-version.sh`. The Rust version is pinned once in
  `rust-toolchain.toml` (workflows read it); bump it there and run clippy.
  The wasm-only pins `js-sys`
  (`=0.3.85`) and `wasm-bindgen-futures` (`=0.4.58`) in `Cargo.toml` must move
  with it, to the versions the new `wasm-bindgen` resolves to in `Cargo.lock`.
- **`wasm-opt` needs the feature flags** `--enable-bulk-memory
  --enable-nontrapping-float-to-int --enable-sign-ext` to match the target-features
  in `.cargo/config.toml`. Without them, older binaryen rejects the module
  ("all used features should be allowed"). Already set in `build_web.sh`.
- **The aarch64 (Pi) release build OOM-kills `rustc`** under fat LTO +
  `codegen-units=1`. `release.yml` relaxes the Pi build to thin LTO +
  `codegen-units=16` (forwarded into the cross container via `Cross.toml`
  `[build.env] passthrough`) plus swap. x86/web keep fat LTO.
- **Brotli compression in `build_web.sh` needs Node** (preinstalled on GitHub and
  Vercel runners). Missing Node = uncompressed wasm, warned but non-fatal.
- **Cartridge fetch needs `GH_TOKEN`** in Vercel — fine-grained PAT, **Contents:
  Read** only. A missing/expired token silently 404s `binary_url` (the deploy still
  succeeds, by design).
- **Vercel preview deployments are auth-gated** (deployment protection). You can't
  `curl` a preview URL anonymously — verify the cartridge fetch via build logs or the
  production deploy.
- **Never commit build outputs** (`dist/`, `target/`, compiled binaries, the
  cartridge tarball). They're gitignored; keep `.git` lean.
- **`init-game.sh` is one-shot** and self-deletes. It uses BSD/macOS `sed -i ''`;
  on Linux change to `sed -i`.
- **`SmallRng` differs on wasm32** (xoshiro128 vs 256): the sim uses
  `rand_xoshiro::Xoshiro256PlusPlus` explicitly.
- **The wasm verifier must not call `App::run`**: Bevy's wasm runner wants
  `window.setTimeout`, which Node lacks; `verify()` steps `app.update()` itself.
- **`GX_BUILD_ID` must be unique per release**: `build.rs` and
  `tools/build_verify.sh` derive the sha from `git rev-parse --short=7 HEAD`,
  falling back to `VERCEL_GIT_COMMIT_SHA`; a build with neither fails on
  purpose (never ships `+unknown`), because the site caches a verifier per
  build id — every release must carry a new one.
- **`world_to_viewport` includes the letterbox offset.** It returns window
  pixels; UI nodes are placed relative to the camera viewport. On a desktop
  window the offset is zero and the bug is invisible; on a cabinet every
  projected label lands a bar's width off. Subtract
  `camera.logical_viewport_rect().min` first.
- **Linux native opens borderless fullscreen**; autopilot and record builds
  stay windowed so captures are the game's own size. The check is
  `cfg!(feature = "capture")` in `display::game_window`; `autopilot` implies
  it, and a game with any other capture feature makes it imply `capture` in
  `Cargo.toml` (docs/conventions.md, "Capture builds stay windowed"). `GX_WINDOW_SIZE=WxH`
  forces a window of that size on any native build.
- **The house chip (`chip`, `tracker`, `house`, `synth`) comes from
  `gx-audio` in gamebient-kit**, re-exported from `src/game/audio/mod.rs`.
  Change it there and bump the tag; older games still carry verbatim copies
  (`tools/frame-accept.sh --check-copies`). The house sting is also hash-pinned; a game that wants a
  different studio sound is wrong, that sound is the label.
- **`src/game/rules/` is a verbatim copy** (`tools/frame-accept.sh
  --check-copies`): a game changes only `src/game/rule_table.rs`. Rule
  tests in a game are shape tests: never pin `content/rules.json` to what
  shipped, because the editor saves it.
- **`src/game/scenario/` and `src/game/checks_data/` are verbatim copies**
  (`tools/frame-accept.sh --check-copies`): a game describes its stage in
  `rule_table::STAGE` and adds its own `Scenario` helpers in its own file
  (an `impl Scenario` block). `data_checks_pass` reads the committed
  `content/checks.json` on purpose: it is the publish gate. Every other
  test stays a shape test.
- **A replay recorded on a `Scenario::new()` stage does not `verify`.** Its
  content hash names `content/`, not the stage, so the verifier replays it
  on the content level. Record on `Scenario::default_level()`
  (`docs/replay-verification.md`, "Tests that verify a recording").
- **`GX_MUTE=1` (native) or `?mute=1` (web) starts a run silent.** It mutes
  sinks only (`game::host::LocalMute`), so `record` footage keeps full audio
  and a host `unmute` can't undo it. Set it whenever an agent launches a game.
- **`/full/` is open when served locally** (`python3 -m http.server`): only
  Vercel runs `middleware.ts`. Never mirror `dist/full/` anywhere else.
- **`cargo test --all-features` includes `demo`.** A test that scores past
  `DEMO_CAP` in a windowed or headless `GamePlugin` app lands in `DemoEnd`,
  not `GameOver`; keep fixtures below the cap or run them without the feature.
- **`fonts::tests::fitted()` must list `demo_end::own_line(menu::TITLE)`**
  (it does in the template); a game with a longer title re-checks that row.
