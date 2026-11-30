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
            .add_systems(PostUpdate, name_prompts.after(crate::look::LookSet));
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
}
