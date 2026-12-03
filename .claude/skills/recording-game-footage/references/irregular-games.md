# Games whose layout differs from the template

`rollout-record.sh` assumes `src/game/{mod,autopilot,states,scoring}.rs` and
`src/game/audio/mod.rs::SfxEvent`. A game that differs gets `HAND EDIT` lines
from the script, and `cargo check --features record` names the exact lines.

Each game below already carries its own wiring: the `#[cfg(feature =
"record")]` block next to where it registers `AutopilotPlugin`. That block is
the source of truth. Read it before changing anything, and keep it when a
re-run of the script prints `HAND EDIT` lines for it.

| Game | How it differs | Where the recorder is wired |
|---|---|---|
| `Hunted` | Flat layout: no `src/game/` directory; `autopilot.rs`, `audio.rs`, `states.rs` sit directly under `src/`, and the recorder is at `src/record/`. No score resource (a run timer instead), so it logs state, `SfxEvent` and pause only. | `src/main.rs` |
| `pack-the-ripper` | `autopilot.rs` is a crate-root module while the recorder stays at `src/game/record/`, so `shot()` writes `crate::game::record::RecordBeat`. `GameData` has `value`, `streak` and `trust` instead of `score`. | `src/main.rs` |
| `voidrunner` | No `SfxEvent` enum; it logs `scoring::ScoreEvent` messages instead, plus `score` and `lives` from `GameData`. | `src/game/mod.rs` |
| `Gravestone_Gauntlet` | Score lives in `scoring::ScoreBoard`; it logs `score`, `combo` and `wave` from it. | `src/game/mod.rs` |
| `BeerPong` (Table Titans) | Two players and no single score: it logs cups and streak per side from `scoring::MatchData`. | `src/game/mod.rs` |

A game not listed here matches the template layout; the script needs no
follow-up beyond `cargo check`.

## What goes wrong in a game that differs

- **`app` is not always `&mut App`.** In a template-shaped game the
  `record::log_*` calls sit inside `impl Plugin for GamePlugin { fn build(&self,
  app: &mut App) }`, so `app` is already a reference and the script's generated
  calls (`record::log_state::<GameState>(app)`, etc.) compile as-is. In a game
  that wires everything from `fn main() { let mut app = App::new(); ... }`,
  `app` is a local value: every `record::log_*(app, ...)` call needs
  `&mut app`, or `cargo check` fails with "expected `&mut App`, found `App`".
- **`super::record::RecordBeat` in `shot()` only works when `autopilot.rs` and
  the recorder are siblings under the same parent module.** The script always
  emits `super::record::RecordBeat`. That is right when both sit under
  `src/game/`, or both at the crate root. When `autopilot.rs` is at the crate
  root and the recorder under `src/game/`, change it by hand to
  `crate::game::record::RecordBeat`.
- **A flat-layout game gets `src/record/` straight from the script.** With no
  `src/game/mod.rs`, the script copies the recorder folder module to
  `src/record/` and prints `HAND EDIT` lines for the module declaration and
  the `RecordPlugin` block, which it only auto-wires into `src/game/mod.rs`.
  Declare the module and add the block where `AutopilotPlugin` is registered.
- **Log what the game actually has.** The script writes a `log_messages` line
  for `audio::SfxEvent` and a `log_value` line for `GameData`'s `score`. A game
  with another message type, another score resource or several values replaces
  those lines; a message type needs `#[derive(Debug)]`.
- **A `SubStates` type is not safe to pass to `log_state`.** `log_state`'s
  system takes `Res<State<S>>` with no run condition; Bevy only inserts that
  resource for a `SubStates` while its source state matches, so logging one
  panics outside that state. Only pass top-level `States` enums (or a
  `SubStates` you have confirmed is always active) to `log_state`.
