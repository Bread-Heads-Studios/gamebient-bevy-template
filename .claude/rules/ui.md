---
paths:
  - "src/ui/**"
---

# UI code

Loaded when you edit UI. Full rules: "Typography and cards" and "Screen
shape" in `docs/conventions.md`.

- Set a face on every `Text`: `DISPLAY.font(size)`, `BODY.fitted(text, max)`
  or `fonts::body(size)`. Nothing renders in the default Fira Mono, and
  never touch the default font slot (the cabinet frame uses it).
- Every string you fit goes into `fonts::tests::fitted()`.
- Never animate `font_size` (each size leaks a glyph atlas). Animate
  `UiTransform` or alpha.
- Author against a 720 short side. Never set `UiScale` and never write a
  resolution; sizes come from `src/display.rs`.
- The code behind `fit.rs`, `card.rs`, `studio_logo.rs`, `first_play.rs` and
  `transition.rs` is gamebient-kit's `gx-ui`. Change it there, then bump the tag.
- Menu screens read `first_play::MenuInput` and act through
  `confirm_into`; never `GameInput` behind `fade.is_idle()`. A prompt is
  written `PRESS ENTER ...` and tagged `ButtonPrompt`. Any other line that
  names a key (`Z`, `ARROWS`, `ESC`) is written for the keyboard and tagged
  `KeyCopy::default()`, so a phone reads `A`, `D-PAD`, `PAUSE`; a line that
  names `ENTER` is tagged `KeyCopy::enter_is(PadEnter::A | B)` with the
  button a gamepad presses there (the pause card's quit: `B`). See "The
  path to first play" in `AGENTS.md`.
- The title settles by t = 1.0 s (autopilot shots fire then); nothing
  flashes faster than 3 Hz.
