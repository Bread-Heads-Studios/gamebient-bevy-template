//! The short path to first play: everything between the engine starting and
//! the first run that is not the game's own screens. Synced from the
//! template; copy it verbatim.
//!
//! * [`MenuInput`]: what the logo, title, how-to-play and end cards read
//!   instead of `GameInput`. It is the canon Confirm **or a tap / click on
//!   the game** (web builds), and it holds a confirm pressed while a card is
//!   still fading in instead of dropping it. It never writes `GameInput`,
//!   `VirtualInput` or the tick input, so a tap cannot reach gameplay or a
//!   recorded replay.
//! * [`PromptDevice`] and [`ButtonPrompt`]: a prompt written `PRESS ENTER
//!   ...` is shown as `TAP A ...` on a touch screen and `PRESS A ...` on a
//!   gamepad, following whatever the player last used.
//! * [`KeyCopy`]: any other line that names keys (the controls line, a
//!   how-to-play line, a pause hint, a HUD hint) is written for the keyboard
//!   and tagged; on a touch screen or a gamepad it names the pad's buttons
//!   (`ARROWS / WASD` is `D-PAD`, `Z` is `A`, `X` is `B`, `ESC` is `PAUSE`).
//! * [`InstantPlay`]: `?instant=1` (web) / `GX_INSTANT=1` (native testing).
//!   The website's own play pages ask for it; cabinets and docks never do.
//!   The studio logo is not shown and the first screen is how-to-play for a
//!   browser that has never seen it, the title otherwise
//!   (`how_to_play::instant_entry`); one confirm from either starts play.
//! * [`SeenHowToPlay`]: on the web it is remembered in `localStorage`, so
//!   how-to-play shows once per browser instead of once per page load.
//!
//! UI only. Nothing here is read by a sim system, and the headless verifier
//! never builds it.

use bevy::input::touch::Touches;
use bevy::prelude::*;

use crate::game::input::GameInput;
use crate::game::states::GameState;
use crate::ui::transition::ScreenFade;

// ---------------------------------------------------------------------------
// Launch flags
// ---------------------------------------------------------------------------

/// The host asked for the short path (`?instant=1`). See the module docs.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstantPlay(pub bool);

impl InstantPlay {
    pub fn from_launch() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let on = flag_on(std::env::var("GX_INSTANT").ok().as_deref());
        #[cfg(target_arch = "wasm32")]
        let on = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .is_some_and(|q| query_flag(&q, "instant"));
        Self(on)
    }
}

/// A flag value is on unless it is missing, empty or `0`.
fn flag_on(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v != "0")
}

/// `?key=1` (or a bare `?key`) in a page's query string.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn query_flag(search: &str, key: &str) -> bool {
    search
        .trim_start_matches('?')
        .split('&')
        .any(|pair| match pair.split_once('=') {
            Some((k, value)) => k == key && flag_on(Some(value)),
            None => pair == key,
        })
}

// ---------------------------------------------------------------------------
// How-to-play, once per browser
// ---------------------------------------------------------------------------

/// Set once the player has seen the how-to-play screen. Native: once per
/// boot. Web: once per browser (`localStorage`; a browser that refuses
/// storage falls back to once per page load).
#[derive(Resource, Default, Debug, PartialEq, Eq)]
pub struct SeenHowToPlay(pub bool);

impl SeenHowToPlay {
    /// What this browser remembers. Always `false` off the web.
    pub fn from_launch() -> Self {
        Self(stored_seen())
    }

    /// Marks the screen seen and, on the web, remembers it.
    pub fn mark(&mut self) {
        if !self.0 {
            self.0 = true;
            store_seen();
        }
    }
}

/// The storage key, per game: several games can share an origin in local
/// testing, and the demo and full bundles of one game share theirs.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn seen_key() -> String {
    format!("gx:{}:how-to-seen", env!("CARGO_PKG_NAME"))
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    // Both steps fail in a browser that blocks storage for a framed page.
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn stored_seen() -> bool {
    storage()
        .and_then(|s| s.get_item(&seen_key()).ok().flatten())
        .is_some()
}

#[cfg(target_arch = "wasm32")]
fn store_seen() {
    if let Some(s) = storage() {
        let _ = s.set_item(&seen_key(), "1");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn stored_seen() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn store_seen() {}

// ---------------------------------------------------------------------------
// Menu input: Confirm or a tap, and nothing dropped during a fade-in
// ---------------------------------------------------------------------------

/// Whether a tap or click on the game counts on menu screens. On for web
/// builds, off natively (a cabinet has no pointer, and a stray click must
/// not steer a capture). A test may switch it on.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointerConfirm(pub bool);

impl PointerConfirm {
    /// On for web builds only.
    pub fn for_platform() -> Self {
        Self(cfg!(target_arch = "wasm32"))
    }
}

/// How a screen treats a confirm that arrives while it is still fading in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Act at once and cut the fade-in short. The screens on the way to
    /// first play: studio logo, title, how-to-play.
    Eager,
    /// Hold it until the card has arrived, then act. End cards, so the
    /// score is on screen before a mashed button can dismiss it.
    Settled,
}

/// Where the screen fade is, as [`confirm_latch`] needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeNow {
    Idle,
    FadingIn,
    FadingOut,
}

impl FadeNow {
    pub fn of(fade: &ScreenFade) -> Self {
        if fade.is_fading_out() {
            Self::FadingOut
        } else if fade.is_fading_in() {
            Self::FadingIn
        } else {
            Self::Idle
        }
    }
}

/// Pure core of [`MenuInput::confirm_into`]: given this frame's confirm
/// edge, should the screen act now? `held` carries a confirm pressed during
/// a [`Pace::Settled`] screen's fade-in to the frame the fade ends. A press
/// while the screen is already leaving belongs to no screen and is dropped.
pub fn confirm_latch(held: &mut bool, pressed: bool, fade: FadeNow, pace: Pace) -> bool {
    match (fade, pace) {
        (FadeNow::FadingOut, _) => {
            *held = false;
            false
        }
        (FadeNow::FadingIn, Pace::Eager) => {
            *held = false;
            pressed
        }
        (FadeNow::FadingIn, Pace::Settled) => {
            *held |= pressed;
            false
        }
        (FadeNow::Idle, _) => std::mem::take(held) || pressed,
    }
}

/// Whether the pointer was pressed on the game this frame.
pub fn pointer_pressed(enabled: bool, mouse_left: bool, touch: bool) -> bool {
    enabled && (mouse_left || touch)
}

/// This frame's menu input. Menu screens read this, never `GameInput`.
#[derive(Resource, Default, Debug)]
pub struct MenuInput {
    /// Canon Confirm (A, B or Start), or a tap / click on the game.
    pub confirm: bool,
    /// Any canon button, or a tap / click on the game (studio-logo skip).
    pub any: bool,
    /// The tap / click on the game alone, for a screen whose buttons are not
    /// the canon Confirm (a title where B opens a sub-screen): pass
    /// `menu.tap || <its own buttons>` to [`MenuInput::press_into`].
    pub tap: bool,
    held: bool,
}

impl MenuInput {
    /// Acts on a confirm for the current screen: asks the fade for `target`
    /// when this frame's confirm (or one held through the fade-in) should
    /// count. Returns true on the frame the request is accepted.
    pub fn confirm_into(&mut self, fade: &mut ScreenFade, pace: Pace, target: GameState) -> bool {
        self.press_into(self.confirm, fade, pace, target)
    }

    /// [`Self::confirm_into`] for a screen that decides for itself what
    /// counts as its press this frame (see [`MenuInput::tap`]).
    pub fn press_into(
        &mut self,
        pressed: bool,
        fade: &mut ScreenFade,
        pace: Pace,
        target: GameState,
    ) -> bool {
        if !confirm_latch(&mut self.held, pressed, FadeNow::of(fade), pace) {
            return false;
        }
        match pace {
            Pace::Eager => fade.request_eager(target),
            Pace::Settled => fade.request(target),
        }
    }
}

/// Fills [`MenuInput`] from the frame's `GameInput` and the pointer.
pub fn collect_menu_input(
    input: Res<GameInput>,
    pointer: Res<PointerConfirm>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    fade: Option<Res<ScreenFade>>,
    mut menu: ResMut<MenuInput>,
) {
    let tap = pointer_pressed(
        pointer.0,
        mouse.is_some_and(|m| m.just_pressed(MouseButton::Left)),
        touches.is_some_and(|t| t.any_just_pressed()),
    );
    menu.tap = tap;
    menu.confirm = input.confirm_just_pressed || tap;
    menu.any = input.any_just_pressed || tap;
    // A held confirm never outlives its screen.
    if fade.is_some_and(|f| f.is_fading_out()) {
        menu.held = false;
    }
}

// ---------------------------------------------------------------------------
// Prompts that name the button the player has
// ---------------------------------------------------------------------------

/// What the player is holding, as far as the prompts are concerned.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PromptDevice {
    /// `PRESS ENTER`. How every prompt is written in the source.
    #[default]
    Keyboard,
    /// `TAP A`: the on-screen pad's A button (a tap on the game works too).
    Touch,
    /// `PRESS A`.
    Gamepad,
}

/// Every way a prompt may name the button, as (verb, button) words.
const PHRASES: [(PromptDevice, [&str; 2]); 3] = [
    (PromptDevice::Keyboard, ["PRESS", "ENTER"]),
    (PromptDevice::Touch, ["TAP", "A"]),
    (PromptDevice::Gamepad, ["PRESS", "A"]),
];

impl PromptDevice {
    /// The two words a prompt uses for this device's confirm button.
    pub fn phrase(self) -> [&'static str; 2] {
        PHRASES
            .iter()
            .find(|(d, _)| *d == self)
            .map_or(["PRESS", "ENTER"], |(_, words)| *words)
    }
}

/// `text` with its button phrase rewritten for `device`: `PRESS ENTER - CLOCK
/// IN` becomes `TAP A - CLOCK IN`. Whole words only, first phrase only.
/// `None` when the text names no button or already names this one. Every
/// other device's phrase is shorter than the keyboard's, so a prompt fitted
/// as written still fits.
pub fn name_button(text: &str, device: PromptDevice) -> Option<String> {
    let words: Vec<&str> = text.split(' ').collect();
    let at = (0..words.len().saturating_sub(1)).find(|&i| {
        PHRASES
            .iter()
            .any(|(_, p)| words[i] == p[0] && words[i + 1] == p[1])
    })?;
    let want = device.phrase();
    if words[at] == want[0] && words[at + 1] == want[1] {
        return None;
    }
    let mut out: Vec<&str> = words;
    out[at] = want[0];
    out[at + 1] = want[1];
    Some(out.join(" "))
}

/// Put this on a prompt's `Text` (written `PRESS ENTER ...`) so it names
/// the button the player has.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ButtonPrompt;

/// What a button press from outside Bevy's own keyboard and gamepads means:
/// the on-screen pad on a touch screen, a gamepad (the browser's Gamepad
/// API, a cabinet's relay) on a web page without one, and nothing natively,
/// where it is the autopilot or a kiosk launcher.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualPressMeans(pub Option<PromptDevice>);

/// What was pressed this frame, by source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub touch: bool,
    pub key: bool,
    pub gamepad: bool,
    /// A canon button with no keyboard key or Bevy gamepad behind it.
    pub other: bool,
}

/// The device the prompts should name after this frame's presses.
pub fn next_device(
    now: PromptDevice,
    pressed: Pressed,
    virtual_means: Option<PromptDevice>,
) -> PromptDevice {
    if pressed.touch {
        PromptDevice::Touch
    } else if pressed.key {
        PromptDevice::Keyboard
    } else if pressed.gamepad {
        PromptDevice::Gamepad
    } else if pressed.other {
        virtual_means.unwrap_or(now)
    } else {
        now
    }
}

/// Follows the player's last-used device.
pub fn detect_device(
    input: Res<GameInput>,
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    touches: Option<Res<Touches>>,
    virtual_means: Res<VirtualPressMeans>,
    mut device: ResMut<PromptDevice>,
) {
    let key = keyboard.is_some_and(|k| k.get_just_pressed().next().is_some());
    let gamepad = gamepads
        .iter()
        .any(|pad| pad.get_just_pressed().next().is_some());
    let pressed = Pressed {
        touch: touches.is_some_and(|t| t.any_just_pressed()),
        key,
        gamepad,
        other: input.any_just_pressed && !key && !gamepad,
    };
    let next = next_device(*device, pressed, virtual_means.0);
    device.set_if_neq(next);
}

/// Rewrites every [`ButtonPrompt`] for the current device. Cheap enough to
/// run every frame (a handful of short strings), which also catches a prompt
/// spawned or restyled by a Look Pack this frame.
pub fn name_prompts(device: Res<PromptDevice>, mut prompts: Query<&mut Text, With<ButtonPrompt>>) {
    for mut text in &mut prompts {
        if let Some(named) = name_button(&text.0, *device) {
            text.0 = named;
        }
    }
}

/// Whether this page has a touch screen. Always `false` off the web.
fn web_touch() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// The device to name before anything is pressed, and what a virtual press
/// means, from the platform and whether the page has a touch screen.
pub fn starting_device(web: bool, touch: bool) -> (PromptDevice, VirtualPressMeans) {
    match (web, touch) {
        (true, true) => (
            PromptDevice::Touch,
            VirtualPressMeans(Some(PromptDevice::Touch)),
        ),
        (true, false) => (
            PromptDevice::Keyboard,
            VirtualPressMeans(Some(PromptDevice::Gamepad)),
        ),
        (false, _) => (PromptDevice::Keyboard, VirtualPressMeans(None)),
    }
}

// ---------------------------------------------------------------------------
// Copy that names the buttons the player has
// ---------------------------------------------------------------------------

/// Put this on any `Text` or `Text2d` that names keyboard keys: the controls
/// line, a how-to-play line, a pause hint, a HUD hint. Write the text for the
/// keyboard; on a touch screen or a gamepad it names the pad's buttons
/// instead ([`name_keys`]). Whatever is written into the text later (a Look
/// Pack string, a new hint) is taken as the new keyboard wording.
///
/// A line that names `ENTER` also says which button a gamepad presses there:
/// [`KeyCopy::enter_is`].
///
/// Not for a prompt (`PRESS ENTER ...` takes [`ButtonPrompt`]), and not for a
/// text a system rewrites every frame: build that one with [`name_keys`].
#[derive(Component, Clone, Debug, Default)]
pub struct KeyCopy {
    /// The text as the game wrote it.
    written: String,
    /// What this component last put on screen, and for which device.
    shown: String,
    device: Option<PromptDevice>,
    /// What a gamepad presses where this line says `ENTER`.
    enter: PadEnter,
}

impl KeyCopy {
    /// For a line that names `ENTER`: the button a gamepad presses there.
    /// The pause card's quit is `KeyCopy::enter_is(PadEnter::B)`.
    pub fn enter_is(enter: PadEnter) -> Self {
        Self {
            enter,
            ..Self::default()
        }
    }
}

/// What a gamepad presses where the keyboard presses Enter. No gamepad
/// button is the canon Start (a gamepad's Start button is the canon Pause),
/// so a gamepad reaches an `ENTER` line through whichever other button the
/// game reads there, and only the line knows which.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PadEnter {
    /// Not said: `ENTER` stays as written on a gamepad.
    #[default]
    Unnamed,
    /// The game reads the canon Confirm (A, B or Start) there: `A`.
    A,
    /// The game reads Start or B there, as the pause card's quit does: `B`.
    B,
}

/// A canon button, as copy names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Move,
    A,
    B,
    Start,
    Pause,
}

/// A key or button named in a line of copy: tokens `from..to`.
#[derive(Clone, Copy, Debug)]
struct Named {
    from: usize,
    to: usize,
    button: Button,
    /// Already the pad's own word (`A`, `D-PAD`, `STICK`, `START`), not a
    /// keyboard key.
    pad_word: bool,
    stick: bool,
}

/// `text` cut into alternating words (ASCII letters and digits) and gaps.
fn words_and_gaps(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut last: Option<bool> = None;
    for (i, c) in text.char_indices() {
        let word = c.is_ascii_alphanumeric();
        if last.is_some_and(|l| l != word) {
            out.push(&text[start..i]);
            start = i;
        }
        last = Some(word);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

fn is_word(token: &str) -> bool {
    token.starts_with(|c: char| c.is_ascii_alphanumeric())
}

/// The key or button the word at `i` names, if it names one. Key words match
/// in any case; the single letters only as capitals.
fn named_at(tokens: &[&str], i: usize) -> Option<Named> {
    let then = |gap: &str, word: &str| {
        tokens.get(i + 1) == Some(&gap)
            && tokens
                .get(i + 2)
                .is_some_and(|t| t.eq_ignore_ascii_case(word))
    };
    let named = |len: usize, button: Button, pad_word: bool| {
        Some(Named {
            from: i,
            to: i + len,
            button,
            pad_word,
            stick: false,
        })
    };
    match tokens[i].to_ascii_uppercase().as_str() {
        "ARROW" if then(" ", "KEYS") => named(3, Button::Move, false),
        "ARROWS" | "WASD" => named(1, Button::Move, false),
        "D" if then("-", "PAD") => named(3, Button::Move, true),
        "DPAD" => named(1, Button::Move, true),
        "STICK" => Some(Named {
            from: i,
            to: i + 1,
            button: Button::Move,
            pad_word: true,
            stick: true,
        }),
        "SPACE" | "SPACEBAR" => named(1, Button::A, false),
        "ENTER" => named(1, Button::Start, false),
        "START" => named(1, Button::Start, true),
        "ESC" => named(1, Button::Pause, false),
        _ => match tokens[i] {
            "Z" => named(1, Button::A, false),
            "X" => named(1, Button::B, false),
            "A" => named(1, Button::A, true),
            "B" => named(1, Button::B, true),
            _ => None,
        },
    }
}

/// What `device` calls a named key, when that differs from what is written.
/// A gamepad has no Start of its own (its Start button is the canon Pause),
/// so `ENTER` is whatever the line says it is there ([`PadEnter`]).
fn pad_word(named: &Named, device: PromptDevice, enter: PadEnter) -> Option<&'static str> {
    use PromptDevice::{Gamepad, Keyboard, Touch};
    match (device, named.button, named.pad_word) {
        (Keyboard, ..) => None,
        (Touch, Button::Move, true) if named.stick => Some("D-PAD"),
        (_, _, true) => None,
        (_, Button::Move, false) => Some("D-PAD"),
        (_, Button::A, false) => Some("A"),
        (_, Button::B, false) => Some("B"),
        (Touch, Button::Start, false) => Some("START"),
        (Gamepad, Button::Start, false) => match enter {
            PadEnter::Unnamed => None,
            PadEnter::A => Some("A"),
            PadEnter::B => Some("B"),
        },
        (Touch, Button::Pause, false) => Some("PAUSE"),
        (Gamepad, Button::Pause, false) => Some("START"),
    }
}

/// `D-PAD` in a line of capitals, `D-pad` in a sentence.
fn cased(word: &str, sentence: bool) -> String {
    if !sentence || word.len() == 1 {
        return word.to_string();
    }
    let (head, tail) = word.split_at(1);
    format!("{head}{}", tail.to_ascii_lowercase())
}

/// Whether what stands between two named keys says they are alternatives:
/// `Z / SPACE`, `Z/A`, `Z or A`.
fn joins(between: &[&str]) -> bool {
    match between {
        [gap] => gap.trim() == "/",
        [a, or, b] => a.trim().is_empty() && b.trim().is_empty() && or.eq_ignore_ascii_case("or"),
        _ => false,
    }
}

/// A gap that separates the entries of a controls line: `  |  ` or two or
/// more spaces.
fn is_list_gap(gap: &str) -> bool {
    gap.chars().all(|c| c == ' ' || c == '|') && (gap.contains('|') || gap.len() >= 2)
}

/// `text`, written for the keyboard, as `device` should read it:
///
/// * `ARROWS`, `WASD` and `ARROW KEYS` are `D-PAD`; `Z` and `SPACE` are `A`;
///   `X` is `B`. On a touch screen `ENTER` is `START`, `ESC` is `PAUSE` and
///   `STICK` is `D-PAD`; on a gamepad `ESC` is `START` and `ENTER` stays
///   ([`name_keys_with`] names it).
/// * Alternatives that now name one button collapse: `ARROWS / WASD`,
///   `Z / SPACE` and `Z or A` each become one name.
/// * An entry that now only repeats its button's label (`ESC: PAUSE` is
///   `PAUSE: PAUSE` on the on-screen pad) is dropped from a controls line.
///
/// A line with a lower-case letter gets `D-pad`, `Start`, `Pause`. Words are
/// whole words; `Z`, `X`, `A` and `B` count only as capitals. The keyboard
/// gets the text unchanged.
pub fn name_keys(text: &str, device: PromptDevice) -> String {
    name_keys_with(text, device, PadEnter::Unnamed)
}

/// [`name_keys`] for a line that names `ENTER`: on a gamepad it reads as the
/// button `enter` says the game takes there (`ENTER: QUIT TO TITLE` is
/// `B: QUIT TO TITLE` on the pause card), and an alternative that now names
/// the same button collapses (`ENTER / X` is `B`).
pub fn name_keys_with(text: &str, device: PromptDevice, enter: PadEnter) -> String {
    if device == PromptDevice::Keyboard {
        return text.to_string();
    }
    let tokens = words_and_gaps(text);
    let sentence = text.chars().any(|c| c.is_ascii_lowercase());
    let mut out: Vec<Option<String>> = tokens.iter().map(|t| Some((*t).to_string())).collect();

    // 1. Rename every key this device calls something else.
    let mut found: Vec<(Named, String, bool)> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let Some(named) = is_word(tokens[i]).then(|| named_at(&tokens, i)).flatten() else {
            i += 1;
            continue;
        };
        let renamed = pad_word(&named, device, enter).map(|word| cased(word, sentence));
        let shown = renamed
            .clone()
            .unwrap_or_else(|| tokens[named.from..named.to].concat());
        if let Some(word) = &renamed {
            out[named.from] = Some(word.clone());
            for token in &mut out[named.from + 1..named.to] {
                *token = None;
            }
        }
        found.push((named, shown, renamed.is_some()));
        i = named.to;
    }

    // 2. One name for one button.
    let mut kept: Option<(usize, usize)> = None; // (index in `found`, end of its run)
    for k in 0..found.len() {
        if let Some((p, run_end)) = kept {
            let (a, b) = (&found[p], &found[k]);
            if (a.2 || b.2) && a.1.eq_ignore_ascii_case(&b.1) && joins(&tokens[run_end..b.0.from]) {
                for token in &mut out[run_end..b.0.to] {
                    *token = None;
                }
                kept = Some((p, b.0.to));
                continue;
            }
        }
        kept = Some((k, found[k].0.to));
    }

    // 3. Drop an entry that only repeats its button's label.
    let live = |out: &[Option<String>], from: usize| (from..out.len()).find(|&j| out[j].is_some());
    let live_before =
        |out: &[Option<String>], before: usize| (0..before).rev().find(|&j| out[j].is_some());
    for (named, shown, renamed) in &found {
        if !renamed || out[named.from].is_none() {
            continue;
        }
        let Some(colon) = live(&out, named.to) else {
            continue;
        };
        let is_colon = out[colon]
            .as_deref()
            .is_some_and(|g| g.starts_with(':') && g[1..].trim().is_empty());
        let Some(label) = live(&out, colon + 1) else {
            continue;
        };
        if !is_colon
            || !out[label]
                .as_deref()
                .is_some_and(|w| w.eq_ignore_ascii_case(shown))
        {
            continue;
        }
        // Take it out of a list only, with the gap on one side of it (the
        // list part of that gap: `!  ` keeps its `!`), never the whole line.
        let before = live_before(&out, named.from);
        let after = live(&out, label + 1);
        let cut_before = before.and_then(|j| {
            let gap = out[j].as_deref().unwrap_or_default();
            let head = gap.trim_end_matches([' ', '|']);
            is_list_gap(&gap[head.len()..]).then(|| (j, head.to_string()))
        });
        let cut_after = after.and_then(|j| {
            let gap = out[j].as_deref().unwrap_or_default();
            let tail = gap.trim_start_matches([' ', '|']);
            is_list_gap(&gap[..gap.len() - tail.len()]).then(|| (j, tail.to_string()))
        });
        let fenced =
            (before.is_none() || cut_before.is_some()) && (after.is_none() || cut_after.is_some());
        let Some((gap, rest)) = cut_before.or(cut_after).filter(|_| fenced) else {
            continue;
        };
        for token in &mut out[named.from..=label] {
            *token = None;
        }
        out[gap] = (!rest.is_empty()).then_some(rest);
    }

    out.into_iter().flatten().collect()
}

/// The longest of `written`'s wordings (keyboard, touch, gamepad): what a
/// tagged line is sized on, `BODY.fitted(&widest_key_copy(TEXT), max)`, so it
/// fits whichever device names its keys. Most lines get shorter on a pad;
/// `ESC` grows (`PAUSE` on touch, `START` on a gamepad).
pub fn widest_key_copy(written: &str) -> String {
    [PromptDevice::Touch, PromptDevice::Gamepad]
        .into_iter()
        .map(|device| name_keys(written, device))
        .fold(written.to_string(), |widest, named| {
            if named.chars().count() > widest.chars().count() {
                named
            } else {
                widest
            }
        })
}

/// What a [`KeyCopy`] should show now: `Some` when the text must change.
/// `current` is what the text holds; anything other than what the component
/// last showed is the game's new wording.
fn key_copy_update(copy: &mut KeyCopy, current: &str, device: PromptDevice) -> Option<String> {
    if copy.device == Some(device) && current == copy.shown {
        return None;
    }
    if current != copy.shown {
        copy.written = current.to_string();
    }
    copy.shown = name_keys_with(&copy.written, device, copy.enter);
    copy.device = Some(device);
    (current != copy.shown).then(|| copy.shown.clone())
}

/// Rewrites every [`KeyCopy`] for the current device. Does nothing (and
/// allocates nothing) on a frame where neither the device nor a text changed.
pub fn name_key_copy(
    device: Res<PromptDevice>,
    mut texts: Query<(&mut Text, &mut KeyCopy), Without<Text2d>>,
    mut texts_2d: Query<(&mut Text2d, &mut KeyCopy), Without<Text>>,
) {
    for (mut text, mut copy) in &mut texts {
        if let Some(named) = key_copy_update(copy.bypass_change_detection(), &text.0, *device) {
            text.0 = named;
        }
    }
    for (mut text, mut copy) in &mut texts_2d {
        if let Some(named) = key_copy_update(copy.bypass_change_detection(), &text.0, *device) {
            text.0 = named;
        }
    }
}

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

/// Added by `UiPlugin`.
pub struct FirstPlayPlugin;

impl Plugin for FirstPlayPlugin {
    fn build(&self, app: &mut App) {
        let instant = InstantPlay::from_launch();
        if instant.0 {
            info!("instant play: studio logo skipped, one confirm to play");
        }
        let (device, virtual_means) = starting_device(cfg!(target_arch = "wasm32"), web_touch());
        app.insert_resource(instant)
            .insert_resource(SeenHowToPlay::from_launch())
            .insert_resource(device)
            .insert_resource(virtual_means)
            .insert_resource(PointerConfirm::for_platform())
            .init_resource::<MenuInput>()
            // After the crate has built this frame's `GameInput`.
            .add_systems(
                PreUpdate,
                (collect_menu_input, detect_device).after(gamebient_input::input::collect_input),
            )
            // After `LookSet`: a look change rewrites a prompt's text there.
            .add_systems(
                PostUpdate,
                (name_prompts, name_key_copy).after(crate::look::LookSet),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_flag_is_read_from_the_query() {
        assert!(query_flag("?instant=1", "instant"));
        assert!(query_flag("?mute=1&instant", "instant"));
        assert!(!query_flag("?instant=0", "instant"));
        assert!(!query_flag("?instantly=1", "instant"));
        assert!(!query_flag("?mute=1", "instant"));
        assert!(!query_flag("", "instant"));
        assert!(!InstantPlay::default().0);
    }

    #[test]
    fn marking_how_to_play_seen_is_idempotent() {
        let mut seen = SeenHowToPlay::default();
        seen.mark();
        seen.mark();
        assert!(seen.0);
        assert!(seen_key().starts_with("gx:") && seen_key().ends_with(":how-to-seen"));
    }

    #[test]
    fn a_tap_counts_only_where_the_pointer_is_enabled() {
        assert!(pointer_pressed(true, true, false), "click");
        assert!(pointer_pressed(true, false, true), "tap");
        assert!(!pointer_pressed(true, false, false));
        assert!(!pointer_pressed(false, true, true), "native: no pointer");
    }

    #[test]
    fn eager_screens_act_on_a_press_during_the_fade_in() {
        let mut held = false;
        assert!(confirm_latch(
            &mut held,
            true,
            FadeNow::FadingIn,
            Pace::Eager
        ));
        assert!(!held);
        assert!(confirm_latch(&mut held, true, FadeNow::Idle, Pace::Eager));
        assert!(!confirm_latch(&mut held, false, FadeNow::Idle, Pace::Eager));
    }

    #[test]
    fn settled_screens_hold_a_fade_in_press_until_the_card_has_arrived() {
        let mut held = false;
        let settled = Pace::Settled;
        assert!(!confirm_latch(&mut held, true, FadeNow::FadingIn, settled));
        // Still arriving, button already released: nothing yet, not lost.
        assert!(!confirm_latch(&mut held, false, FadeNow::FadingIn, settled));
        // The frame the fade ends, it acts, once.
        assert!(confirm_latch(&mut held, false, FadeNow::Idle, settled));
        assert!(!confirm_latch(&mut held, false, FadeNow::Idle, settled));
    }

    #[test]
    fn a_press_while_the_screen_is_leaving_is_dropped_and_clears_the_hold() {
        for pace in [Pace::Eager, Pace::Settled] {
            let mut held = true;
            assert!(!confirm_latch(&mut held, true, FadeNow::FadingOut, pace));
            assert!(!held);
            assert!(!confirm_latch(&mut held, false, FadeNow::Idle, pace));
        }
    }

    #[test]
    fn confirm_into_cuts_a_title_fade_in_short_but_not_an_end_card() {
        // Title, half way through its fade-in: the press starts the run.
        let mut fade = ScreenFade::boot();
        fade.tick(0.3);
        let mut menu = MenuInput {
            confirm: true,
            ..default()
        };
        assert!(menu.confirm_into(&mut fade, Pace::Eager, GameState::Playing));
        assert!(fade.is_fading_out());

        // End card, same moment: held, then acted on when the fade ends.
        let mut fade = ScreenFade::boot();
        fade.tick(0.3);
        let mut menu = MenuInput {
            confirm: true,
            ..default()
        };
        assert!(!menu.confirm_into(&mut fade, Pace::Settled, GameState::Playing));
        assert!(fade.is_fading_in());
        menu.confirm = false;
        fade.tick(0.4);
        assert!(menu.confirm_into(&mut fade, Pace::Settled, GameState::Playing));
        assert!(fade.is_fading_out());
    }

    /// A screen with its own buttons feeds its own press; a canon Confirm
    /// it did not ask for does nothing.
    #[test]
    fn press_into_takes_the_screens_own_press() {
        let mut fade = ScreenFade::default();
        let mut menu = MenuInput {
            confirm: true,
            ..default()
        };
        assert!(!menu.press_into(false, &mut fade, Pace::Eager, GameState::Playing));
        assert!(fade.is_idle());
        assert!(menu.press_into(true, &mut fade, Pace::Eager, GameState::Playing));
        assert!(fade.is_fading_out());
    }

    #[test]
    fn prompts_name_the_button_for_each_device() {
        let written = "PRESS ENTER - CLOCK IN";
        assert_eq!(name_button(written, PromptDevice::Keyboard), None);
        assert_eq!(
            name_button(written, PromptDevice::Touch).as_deref(),
            Some("TAP A - CLOCK IN")
        );
        assert_eq!(
            name_button(written, PromptDevice::Gamepad).as_deref(),
            Some("PRESS A - CLOCK IN")
        );
        // And back again, from either form.
        assert_eq!(
            name_button("TAP A TO PLAY", PromptDevice::Keyboard).as_deref(),
            Some("PRESS ENTER TO PLAY")
        );
        assert_eq!(
            name_button("PRESS A TO PLAY", PromptDevice::Touch).as_deref(),
            Some("TAP A TO PLAY")
        );
        assert_eq!(name_button("TAP A TO PLAY", PromptDevice::Touch), None);
    }

    #[test]
    fn only_a_whole_button_phrase_is_renamed() {
        for text in [
            "PRESS ANY KEY",
            "PRESS ENTERPRISE",
            "HIT START",
            "",
            "PRESS",
        ] {
            for device in [
                PromptDevice::Keyboard,
                PromptDevice::Touch,
                PromptDevice::Gamepad,
            ] {
                assert_eq!(name_button(text, device), None, "{text:?}");
            }
        }
        // A phrase mid-sentence is found; only the first one changes.
        assert_eq!(
            name_button("NEW BEST! PRESS ENTER OR PRESS ENTER", PromptDevice::Touch).as_deref(),
            Some("NEW BEST! TAP A OR PRESS ENTER")
        );
    }

    #[test]
    fn no_device_makes_a_prompt_longer_than_it_was_written() {
        let written = "PRESS ENTER TO PLAY";
        for device in [PromptDevice::Touch, PromptDevice::Gamepad] {
            let named = name_button(written, device).unwrap();
            assert!(named.len() < written.len(), "{named}");
            assert!(named.is_ascii());
        }
    }

    #[test]
    fn the_prompt_follows_the_last_device_used() {
        use PromptDevice::*;
        let p = |touch, key, gamepad, other| Pressed {
            touch,
            key,
            gamepad,
            other,
        };
        let nothing = p(false, false, false, false);
        assert_eq!(next_device(Touch, nothing, Some(Touch)), Touch);
        assert_eq!(
            next_device(Touch, p(false, true, false, false), None),
            Keyboard
        );
        assert_eq!(
            next_device(Keyboard, p(false, false, true, false), None),
            Gamepad
        );
        assert_eq!(
            next_device(Keyboard, p(true, false, false, false), None),
            Touch
        );
        // The on-screen pad on a phone, a relayed gamepad on a desktop page,
        // and natively (autopilot, kiosk launcher) no change at all.
        let pad = p(false, false, false, true);
        assert_eq!(next_device(Keyboard, pad, Some(Touch)), Touch);
        assert_eq!(next_device(Keyboard, pad, Some(Gamepad)), Gamepad);
        assert_eq!(next_device(Keyboard, pad, None), Keyboard);
    }

    #[test]
    fn a_phone_starts_on_tap_and_everything_else_on_the_keyboard() {
        use PromptDevice::*;
        assert_eq!(starting_device(true, true).0, Touch);
        assert_eq!(starting_device(true, false).0, Keyboard);
        assert_eq!(starting_device(false, false).0, Keyboard);
        assert_eq!(starting_device(false, true).0, Keyboard);
        assert_eq!(starting_device(false, true).1, VirtualPressMeans(None));
    }

    /// The tap reaches `MenuInput` and nothing else: `GameInput` stays as
    /// the crate built it, so gameplay and the tick input never see it.
    #[test]
    fn a_tap_confirms_menus_without_touching_game_input() {
        let mut app = App::new();
        app.init_resource::<GameInput>()
            .init_resource::<MenuInput>()
            .insert_resource(PointerConfirm(true))
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, collect_menu_input);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let menu = app.world().resource::<MenuInput>();
        assert!(menu.confirm && menu.any && menu.tap);
        assert_eq!(*app.world().resource::<GameInput>(), GameInput::default());

        // The same click with the pointer off (native) is not a confirm.
        app.insert_resource(PointerConfirm(false));
        app.update();
        assert!(!app.world().resource::<MenuInput>().confirm);
    }

    #[test]
    fn a_prompt_is_renamed_when_the_device_changes() {
        let mut app = App::new();
        app.insert_resource(PromptDevice::Touch)
            .add_systems(Update, name_prompts);
        let prompt = app
            .world_mut()
            .spawn((Text::new("PRESS ENTER TO PLAY"), ButtonPrompt))
            .id();
        let other = app.world_mut().spawn(Text::new("PRESS ENTER TO QUIT")).id();
        app.update();
        let text = |app: &App, e| app.world().get::<Text>(e).unwrap().0.clone();
        assert_eq!(text(&app, prompt), "TAP A TO PLAY");
        assert_eq!(text(&app, other), "PRESS ENTER TO QUIT", "not a prompt");
        app.insert_resource(PromptDevice::Keyboard);
        app.update();
        assert_eq!(text(&app, prompt), "PRESS ENTER TO PLAY");
    }

    #[test]
    fn the_keyboard_reads_copy_as_written() {
        for text in [
            "Arrows / WASD: Move  |  Z: A  X: B  |  Esc: Pause",
            "ESC: RESUME",
            "",
        ] {
            assert_eq!(name_keys(text, PromptDevice::Keyboard), text);
        }
    }

    /// Real controls lines from the fleet, as a phone should read them.
    #[test]
    fn a_touch_screen_reads_the_pads_buttons() {
        let touch = |text| name_keys(text, PromptDevice::Touch);
        assert_eq!(
            touch("ARROWS / WASD: MOVE  |  Z: DELIVER  |  X: DUMP  |  ESC: PAUSE"),
            "D-PAD: MOVE  |  A: DELIVER  |  B: DUMP"
        );
        assert_eq!(
            touch("Arrows / WASD: Swim  |  Z (hold): Jaws  X: Dash  |  Esc: Pause"),
            "D-pad: Swim  |  A (hold): Jaws  B: Dash"
        );
        assert_eq!(
            touch("ARROWS: PICK  Z: SEND  X: THANKS!  ESC: PAUSE"),
            "D-PAD: PICK  A: SEND  B: THANKS!"
        );
        assert_eq!(
            touch("Z / SPACE: RIP  |  LEFT / DOWN / RIGHT: GRADE  |  ESC: PAUSE"),
            "A: RIP  |  LEFT / DOWN / RIGHT: GRADE"
        );
        assert_eq!(
            touch("A: FART   B: HOLD IT IN   STICK: STEER   ESC: PAUSE"),
            "A: FART   B: HOLD IT IN   D-PAD: STEER"
        );
        assert_eq!(
            touch("ARROWS / WASD / D-PAD: STEP ON THE BEAT  |  ESC: PAUSE"),
            "D-PAD: STEP ON THE BEAT"
        );
        assert_eq!(touch("ESC: RESUME"), "PAUSE: RESUME");
        assert_eq!(touch("ENTER: QUIT TO TITLE"), "START: QUIT TO TITLE");
        assert_eq!(touch("X / ESC - CLOSE"), "B / PAUSE - CLOSE");
        assert_eq!(touch("[Z] FLASH READY"), "[A] FLASH READY");
        assert_eq!(touch("MASH Z!"), "MASH A!");
    }

    #[test]
    fn sentences_keep_their_case_and_their_other_words() {
        let touch = |text| name_keys(text, PromptDevice::Touch);
        assert_eq!(
            touch("Arrows / WASD to move. Drive under a lean to save the stack."),
            "D-pad to move. Drive under a lean to save the stack."
        );
        assert_eq!(
            touch("Hold Z to unhinge your jaws - an open mouth drags. X dashes."),
            "Hold A to unhinge your jaws - an open mouth drags. B dashes."
        );
        assert_eq!(
            touch("WASD / arrows. SPACE is your escape jet;\nSwim Burst upgrades it."),
            "D-pad. A is your escape jet;\nSwim Burst upgrades it."
        );
        assert_eq!(
            touch("Z or A         SEND IT"),
            "A         SEND IT",
            "a key and its own button are one name"
        );
        assert_eq!(
            touch("Z or Left: Left Flipper  |  X or Right: Right Flipper"),
            "A or Left: Left Flipper  |  B or Right: Right Flipper"
        );
        // Not keys: a lower-case letter, a word that merely contains one,
        // the article in a line of capitals.
        for text in ["2 x 3", "ENTERPRISE", "HOLD THE LINE", "A BIG SCORE: A LOT"] {
            assert_eq!(touch(text), text);
        }
        assert_eq!(
            touch("HOLD Z: DOCUMENT A CRIME"),
            "HOLD A: DOCUMENT A CRIME"
        );
    }

    #[test]
    fn a_gamepad_reads_its_own_buttons() {
        let pad = |text| name_keys(text, PromptDevice::Gamepad);
        assert_eq!(
            pad("ARROWS / WASD: MOVE  |  Z: DELIVER  |  X: DUMP  |  ESC: PAUSE"),
            "D-PAD: MOVE  |  A: DELIVER  |  B: DUMP  |  START: PAUSE"
        );
        assert_eq!(pad("ESC: RESUME"), "START: RESUME");
        // No gamepad button is the canon Start, so ENTER stays as written
        // unless the line says which button stands in for it.
        assert_eq!(pad("ENTER: QUIT TO TITLE"), "ENTER: QUIT TO TITLE");
        assert_eq!(pad("MOVE ARROWS/STICK"), "MOVE D-PAD/STICK");
        assert_eq!(pad("STICK: STEER"), "STICK: STEER");
    }

    #[test]
    fn an_entry_that_repeats_its_label_leaves_a_list_cleanly() {
        let touch = |text| name_keys(text, PromptDevice::Touch);
        assert_eq!(touch("ESC: PAUSE  |  ARROWS: MOVE"), "D-PAD: MOVE");
        assert_eq!(
            touch("Z: FIRE  |  ESC: PAUSE  |  X: SWAP"),
            "A: FIRE  |  B: SWAP"
        );
        assert_eq!(
            touch("Arrows / WASD: Move  |  Z: A  X: B  |  Esc: Pause"),
            "D-pad: Move"
        );
        // Never the whole line, and never out of a sentence.
        assert_eq!(touch("ESC: PAUSE"), "PAUSE: PAUSE");
        assert_eq!(
            touch("Press ESC: pause the game"),
            "Press Pause: pause the game"
        );
    }

    /// A fitted line is sized on its longest wording. Only `ESC` grows.
    #[test]
    fn the_widest_wording_is_the_one_a_line_is_fitted_on() {
        let shrinks = "Arrows / WASD: Move  |  Z: A  X: B  |  Esc: Pause";
        assert_eq!(widest_key_copy(shrinks), shrinks);
        assert_eq!(widest_key_copy("NO KEYS HERE"), "NO KEYS HERE");
        // A gamepad's START: PAUSE is longer than ESC: PAUSE.
        assert_eq!(
            widest_key_copy("ARROWS: AIM  |  Z: FIRE  |  ESC: PAUSE"),
            "D-PAD: AIM  |  A: FIRE  |  START: PAUSE"
        );
        assert_eq!(widest_key_copy("ESC: RESUME"), "PAUSE: RESUME");
        for text in [shrinks, "ESC: RESUME", "ARROWS: AIM  |  ESC: PAUSE"] {
            let room = widest_key_copy(text).chars().count();
            for device in [
                PromptDevice::Keyboard,
                PromptDevice::Touch,
                PromptDevice::Gamepad,
            ] {
                assert!(name_keys(text, device).chars().count() <= room);
            }
        }
    }

    #[test]
    fn key_copy_follows_the_device_and_a_rewritten_text() {
        let mut app = App::new();
        app.insert_resource(PromptDevice::Touch)
            .add_systems(Update, name_key_copy);
        let hint = app
            .world_mut()
            .spawn((Text::new("ESC: RESUME"), KeyCopy::default()))
            .id();
        let world_hint = app
            .world_mut()
            .spawn((Text2d::new("MASH Z!"), KeyCopy::default()))
            .id();
        let plain = app.world_mut().spawn(Text::new("ESC: RESUME")).id();
        let text = |app: &App, e| app.world().get::<Text>(e).unwrap().0.clone();
        app.update();
        assert_eq!(text(&app, hint), "PAUSE: RESUME");
        assert_eq!(app.world().get::<Text2d>(world_hint).unwrap().0, "MASH A!");
        assert_eq!(text(&app, plain), "ESC: RESUME", "not tagged");

        // The player picks up a keyboard: back to what was written.
        app.insert_resource(PromptDevice::Keyboard);
        app.update();
        assert_eq!(text(&app, hint), "ESC: RESUME");

        // A Look Pack rewrites the string: that is the new wording.
        app.insert_resource(PromptDevice::Touch);
        app.update();
        app.world_mut().get_mut::<Text>(hint).unwrap().0 = "ESC: BACK TO WORK".into();
        app.update();
        assert_eq!(text(&app, hint), "PAUSE: BACK TO WORK");
        app.insert_resource(PromptDevice::Gamepad);
        app.update();
        assert_eq!(text(&app, hint), "START: BACK TO WORK");
    }

    /// The pause card quits on Start or B and a gamepad has no Start: its
    /// line names B there. A line whose Enter is the canon Confirm names A.
    #[test]
    fn a_line_says_what_a_gamepad_presses_for_enter() {
        use PromptDevice::*;
        let quit = |text, device| name_keys_with(text, device, PadEnter::B);
        assert_eq!(quit("ENTER: QUIT TO TITLE", Gamepad), "B: QUIT TO TITLE");
        assert_eq!(quit("ENTER: CLOCK OUT", Gamepad), "B: CLOCK OUT");
        // Written with its alternative: one name for one button.
        assert_eq!(
            quit("ENTER / X: QUIT TO TITLE", Gamepad),
            "B: QUIT TO TITLE"
        );
        assert_eq!(
            quit("ENTER / B: QUIT TO TITLE", Gamepad),
            "B: QUIT TO TITLE"
        );
        assert_eq!(quit("Enter or X quits", Gamepad), "B quits");
        // The on-screen pad has a Start, and the keyboard an Enter.
        assert_eq!(quit("ENTER: QUIT TO TITLE", Touch), "START: QUIT TO TITLE");
        assert_eq!(
            quit("ENTER / X: QUIT TO TITLE", Touch),
            "START / B: QUIT TO TITLE"
        );
        assert_eq!(
            quit("ENTER: QUIT TO TITLE", Keyboard),
            "ENTER: QUIT TO TITLE"
        );

        let take = |text, device| name_keys_with(text, device, PadEnter::A);
        assert_eq!(
            take("LEFT/RIGHT - CHOOSE     ENTER - TAKE", Gamepad),
            "LEFT/RIGHT - CHOOSE     A - TAKE"
        );
        assert_eq!(take("Z / ENTER: TAKE", Gamepad), "A: TAKE");
        assert_eq!(take("X OR ENTER: DIVE", Gamepad), "B OR A: DIVE");
        // Never longer than what is written, so a fitted line still fits.
        for enter in [PadEnter::A, PadEnter::B] {
            for text in ["ENTER: QUIT TO TITLE", "ENTER / X: QUIT TO TITLE"] {
                let named = name_keys_with(text, Gamepad, enter);
                assert!(named.chars().count() <= text.chars().count());
            }
        }
    }

    /// A tagged line keeps what its game said about Enter when a Look Pack
    /// rewrites it.
    #[test]
    fn a_key_copy_names_its_enter_on_a_gamepad() {
        let mut app = App::new();
        app.insert_resource(PromptDevice::Gamepad)
            .add_systems(Update, name_key_copy);
        let quit = app
            .world_mut()
            .spawn((
                Text::new("ENTER: QUIT TO TITLE"),
                KeyCopy::enter_is(PadEnter::B),
            ))
            .id();
        let unsaid = app
            .world_mut()
            .spawn((Text::new("ENTER: QUIT TO TITLE"), KeyCopy::default()))
            .id();
        let text = |app: &App, e| app.world().get::<Text>(e).unwrap().0.clone();
        app.update();
        assert_eq!(text(&app, quit), "B: QUIT TO TITLE");
        assert_eq!(text(&app, unsaid), "ENTER: QUIT TO TITLE");
        app.world_mut().get_mut::<Text>(quit).unwrap().0 = "ENTER: CLOCK OUT".into();
        app.update();
        assert_eq!(text(&app, quit), "B: CLOCK OUT");
        app.insert_resource(PromptDevice::Touch);
        app.update();
        assert_eq!(text(&app, quit), "START: CLOCK OUT");
        app.insert_resource(PromptDevice::Keyboard);
        app.update();
        assert_eq!(text(&app, quit), "ENTER: CLOCK OUT");
    }

    /// A settled text is left alone, so it is not laid out again each frame.
    #[test]
    fn a_settled_key_copy_is_not_touched() {
        let mut copy = KeyCopy::default();
        let first = key_copy_update(&mut copy, "Z: FIRE", PromptDevice::Touch);
        assert_eq!(first.as_deref(), Some("A: FIRE"));
        assert_eq!(
            key_copy_update(&mut copy, "A: FIRE", PromptDevice::Touch),
            None
        );
        // Keyboard copy on a keyboard never changes.
        let mut copy = KeyCopy::default();
        assert_eq!(
            key_copy_update(&mut copy, "Z: FIRE", PromptDevice::Keyboard),
            None
        );
        assert_eq!(
            key_copy_update(&mut copy, "Z: FIRE", PromptDevice::Keyboard),
            None
        );
    }
}
