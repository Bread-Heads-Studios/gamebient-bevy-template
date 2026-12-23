---
paths:
  - "src/frame.rs"
  - "src/display.rs"
---

# Display and cabinet frame

Loaded when you edit the display module or the frame. Full rules: "Screen
shape" and "Cabinet frame" in `docs/conventions.md`.

- `src/display.rs` is the only place the game's size is written.
- The code is gamebient-kit's `gx-display`; `src/frame.rs` and `src/display.rs`
  hold only the game's side. Fix the frame in the kit, then bump the tag.
- `Camera::world_to_viewport` includes the letterbox offset: use
  `display::label_origin(..)`, never a hand copy of the maths.
- The frame shares numbers and test vectors with the website
  (`src/lib/cabinetFrame/`); change both together.
- `FramePlugin` is native and windowed only; it does nothing on wasm and is
  never added to `GamePlugin`.
- Capture builds stay windowed via the `capture` feature only; do not edit
  `game_window` or the frame for a new capture feature.
- After an aspect change, `tools/frame-accept.sh` checks verbatim copies and
  screenshots.
