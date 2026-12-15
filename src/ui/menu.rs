use bevy::prelude::*;

use crate::game::audio::SfxEvent;
use crate::game::demo;
use crate::game::input::GameInput;
use crate::game::scoring::GameData;
use crate::game::states::GameState;
use crate::look::{ActiveLook, LookColour, LookText};
use crate::ui::backdrop::spawn_backdrop;
use crate::ui::card::{CardLookExt, S1, S2, S4, S6, card_node, card_with, chip_node, intro};
use crate::ui::demo_end::spawn_demo_tag;
use crate::ui::first_play::{ButtonPrompt, KeyCopy, MenuInput, Pace, widest_key_copy};
use crate::ui::fonts::{BODY, DISPLAY};
use crate::ui::how_to_play::{SeenHowToPlay, start_target};
use crate::ui::theme::{
    self, BADGE, BADGE_ROLES, CHIP, CHIP_ROLES, CORAL, MUTED, PAPER, RAIL, RAIL_ROLES, SIGNAL,
    TITLE_SHADOW,
};
use crate::ui::transition::{Pulse, ScreenFade};

#[derive(Component)]
pub struct MenuRoot;

/// Title text, sized to fit the game's width whatever its ratio.
pub const TITLE: &str = "GAMEBIENT GAME";
/// One line under the title. TEMPLATE NOTE: the game's own tagline.
pub const TAGLINE: &str = "A COLECOVISION GX CARTRIDGE";
/// The start prompt always names the button. Write it for the keyboard,
/// starting `PRESS ENTER`: tagged `ButtonPrompt`, it reads `TAP A ...` on a
/// touch screen and `PRESS A ...` on a gamepad (`first_play::name_button`).
/// TEMPLATE NOTE: a themed verb ("PRESS ENTER - CLOCK IN").
pub const START_PROMPT: &str = "PRESS ENTER TO PLAY";
/// Controls line under the start prompt. ASCII only. Write it for the
/// keyboard: tagged `KeyCopy`, it names the pad's buttons on a touch screen
/// or a gamepad (`first_play::name_keys`).
/// It is sized on its longest wording (`widest_key_copy`).
pub const CONTROLS: &str = "Arrows / WASD: Move  |  Z: A  X: B  |  Esc: Pause";
/// Game-over headline. TEMPLATE NOTE: a themed artefact's title ("SHIFT
/// REPORT", "LAST SLICE").
pub const GAME_OVER_HEADLINE: &str = "GAME OVER";
/// The end cards' prompt: Confirm starts a fresh run at once. Written for
/// the keyboard like `START_PROMPT` (tag it `ButtonPrompt`).
pub const CONTINUE_PROMPT: &str = "PRESS ENTER TO PLAY AGAIN";
/// Under the end cards' prompt: B goes back to the title. Written for the
/// keyboard and tagged `KeyCopy` (`X` reads `B` on a pad).
pub const TITLE_HINT: &str = "X: TITLE";

/// The shared prompt pulse: about 0.5 Hz, never fully gone.
pub const PROMPT_PULSE: Pulse = Pulse {
    speed: 3.0,
    min: 0.35,
    max: 1.0,
};

/// Text of the best-score chip.
pub fn best_label(best: u32) -> String {
    if best == 0 {
        "BEST --".to_string()
    } else {
        format!("BEST {best}")
    }
}

/// Spawns the title screen, in the house anatomy: an animated backdrop, the
/// lockup in the upper ~45%, and the prompt rail on a plate at the bottom.
///
/// The title comes from the active Look Pack (`LookText`) and is refitted
/// whenever the look changes (`LookFit`): the template's own title keeps
/// its `fitted` size; a pack's is sized by its real width
/// (`Face::advances`), never above that.
///
/// TEMPLATE NOTE: artwork variant: if your game has full-bleed title art
/// (logotype baked in), replace the lockup's text with an `ImageNode` and
/// preload the handle at Startup so it never pops in:
///
/// ```ignore
/// #[derive(Resource)]
/// pub struct TitleArtwork(pub Handle<Image>);
/// pub fn preload_title_artwork(mut commands: Commands, assets: Res<AssetServer>) {
///     commands.insert_resource(TitleArtwork(assets.load("title.png")));
/// }
/// ```
pub fn spawn_menu(mut commands: Commands, data: Res<GameData>, look: Option<Res<ActiveLook>>) {
    let title = look.as_deref().map_or(TITLE, |l| l.string("title"));
    let best = best_label(data.high_score);
    commands
        .spawn((
            MenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ))
        .with_children(|root| {
            spawn_backdrop(root, false);

            // Lockup: display face with depth, an accent rule, one tagline.
            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(8.0),
                width: Val::Percent(100.0),
                height: Val::Percent(44.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(S2),
                ..default()
            })
            .with_children(|lockup| {
                lockup.spawn((
                    Text::new(title),
                    LookText("title"),
                    DISPLAY.fitted(title, 88.0),
                    DISPLAY.look_fit("title", 88.0),
                    TextColor(PAPER),
                    LookColour::new("paper"),
                    TextShadow {
                        offset: Vec2::new(0.0, 6.0),
                        color: TITLE_SHADOW,
                    },
                ));
                lockup.spawn((
                    Node {
                        width: Val::Px(S6 + S2),
                        height: Val::Px(4.0),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(CORAL),
                ));
                lockup.spawn((
                    Text::new(TAGLINE),
                    BODY.fitted(TAGLINE, 20.0),
                    TextColor(SIGNAL),
                ));
                if demo::DEMO {
                    spawn_demo_tag(lockup);
                }
            });

            // Prompt rail: themed plate, pulsing verb prompt, one controls
            // line and the best score.
            root.spawn(Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(S4),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|rail_row| {
                rail_row
                    .spawn(card_with(
                        &RAIL,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(S4), Val::Px(S2)),
                            row_gap: Val::Px(S1 + 4.0),
                            ..default()
                        },
                    ))
                    .card_look(&RAIL, &RAIL_ROLES)
                    .with_children(|rail| {
                        rail.spawn((
                            Text::new(START_PROMPT),
                            BODY.fitted(START_PROMPT, 28.0),
                            TextColor(PAPER),
                            PROMPT_PULSE,
                            ButtonPrompt,
                        ));
                        rail.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(S2),
                            ..default()
                        })
                        .with_children(|line| {
                            line.spawn(card_with(&CHIP, chip_node()))
                                .card_look(&CHIP, &CHIP_ROLES)
                                .with_child((Text::new(best), BODY.font(15.0), TextColor(SIGNAL)));
                            line.spawn((
                                Text::new(CONTROLS),
                                BODY.fitted(&widest_key_copy(CONTROLS), 16.0),
                                TextColor(MUTED),
                                KeyCopy::default(),
                            ));
                        });
                    });
            });
        });
}

/// Spawns the game-over screen: the backdrop dimmed, and a card with the
/// score as the hero number and the best as a chip (or a NEW BEST badge).
///
/// TEMPLATE NOTE: make this the game's themed artefact (a receipt, a
/// scorecard, a headstone) by restyling the card in `theme.rs` and the copy
/// above; keep the score the hero.
pub fn spawn_game_over(mut commands: Commands, data: Res<GameData>) {
    let new_best = data.is_new_best();
    let score = data.score.to_string();
    let best = best_label(data.high_score);
    commands
        .spawn((
            MenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(S4),
                ..default()
            },
        ))
        .with_children(|root| {
            spawn_backdrop(root, true);
            // `max_width` is the width `theme::end_card_style` sizes the end
            // card's column against.
            let card_node = Node {
                max_width: Val::Px(theme::game_over_card_width()),
                ..card_node()
            };
            root.spawn((card_with(&theme::CARD, card_node), intro()))
                .card_look(&theme::CARD, &theme::CARD_ROLES)
                .with_children(|card| {
                    card.spawn((
                        Text::new(GAME_OVER_HEADLINE),
                        DISPLAY.fitted(GAME_OVER_HEADLINE, 40.0),
                        TextColor(CORAL),
                    ));
                    card.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(Val::Px(S6)),
                        ..default()
                    })
                    .with_children(|hero| {
                        hero.spawn((Text::new("SCORE"), BODY.font(16.0), TextColor(MUTED)));
                        hero.spawn((
                            Text::new(score),
                            DISPLAY.font(112.0),
                            TextColor(PAPER),
                            TextShadow {
                                offset: Vec2::new(0.0, 6.0),
                                color: TITLE_SHADOW,
                            },
                        ));
                    });
                    if new_best {
                        card.spawn(card_with(&BADGE, chip_node()))
                            .card_look(&BADGE, &BADGE_ROLES)
                            .with_child((Text::new("NEW BEST"), BODY.font(16.0), TextColor(CORAL)));
                    } else {
                        card.spawn(card_with(&CHIP, chip_node()))
                            .card_look(&CHIP, &CHIP_ROLES)
                            .with_child((Text::new(best), BODY.font(16.0), TextColor(SIGNAL)));
                    }
                    // A sponsor pack's end card (`look::end_card`); hidden, and
                    // taking no `row_gap`, until a pack fills it. The wrapper
                    // carries the width (`fill_slots` replaces the slot's own
                    // `Node`): `end_card_slot_width` is its content width.
                    card.spawn(crate::look::end_card_slot(theme::end_card_slot_width()));
                    if demo::DEMO {
                        card.spawn(card_with(&CHIP, chip_node()))
                            .card_look(&CHIP, &CHIP_ROLES)
                            .with_child((
                                Text::new(crate::ui::demo_end::FULL_GAME_LINE),
                                BODY.font(14.0),
                                TextColor(MUTED),
                            ));
                    }
                });
            spawn_end_prompt(root, CONTINUE_PROMPT);
        });
}

/// The prompt plate under an end card (game over, demo over): the pulsing
/// retry prompt and, under it, the back-to-title hint.
pub fn spawn_end_prompt(root: &mut ChildSpawnerCommands, prompt: &str) {
    root.spawn(card_with(
        &RAIL,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(S4), Val::Px(S2)),
            margin: UiRect::top(Val::Px(S1)),
            row_gap: Val::Px(S1),
            ..default()
        },
    ))
    .card_look(&RAIL, &RAIL_ROLES)
    .with_children(|rail| {
        rail.spawn((
            Text::new(prompt),
            BODY.fitted(prompt, 24.0),
            TextColor(PAPER),
            PROMPT_PULSE,
            ButtonPrompt,
        ));
        rail.spawn((
            Text::new(TITLE_HINT),
            BODY.fitted(&widest_key_copy(TITLE_HINT), 16.0),
            TextColor(MUTED),
            KeyCopy::default(),
        ));
    });
}

pub fn despawn_menu(mut commands: Commands, query: Query<Entity, With<MenuRoot>>) {
    for e in &query {
        commands.entity(e).despawn();
    }
}

/// Where an end card's buttons lead. Confirm (A, Start, or a tap) starts a
/// fresh run; B goes back to the title. Confirm wins if both arrive at once.
pub fn end_card_target(retry: bool, back: bool) -> Option<GameState> {
    if retry {
        Some(GameState::Playing)
    } else if back {
        Some(GameState::Menu)
    } else {
        None
    }
}

/// Confirm routes `Menu -> HowToPlay/Playing` (the how-to-play gate). On an
/// end card (`GameOver`, `DemoEnd`) Confirm starts a fresh run in one press
/// (`GameOver -> Playing`: `OnEnter(Playing)` runs the same `BeginRun` reset
/// as from the title) and B returns to the title. Always through the fade.
///
/// Confirm is `first_play::MenuInput`: Enter / Space / Z, any face button,
/// pad Start or A, or a tap or click on the game (web). On the title a press
/// during the fade-in counts at once (`Pace::Eager`); on an end card it is
/// held until the card has arrived (`Pace::Settled`), so the score is seen.
/// A B pressed while the card is still arriving is dropped, not held.
pub fn menu_input(
    mut menu: ResMut<MenuInput>,
    input: Res<GameInput>,
    state: Res<State<GameState>>,
    seen: Res<SeenHowToPlay>,
    mut fade: ResMut<ScreenFade>,
    mut sfx: MessageWriter<SfxEvent>,
) {
    let accepted = match state.get() {
        GameState::Menu => menu.confirm_into(&mut fade, Pace::Eager, start_target(seen.0)),
        GameState::GameOver | GameState::DemoEnd => {
            // B is a canon Confirm button, so the retry press is a tap, A or
            // Start; B has its own meaning on these cards.
            let retry = menu.tap || input.primary_just_pressed || input.start_just_pressed;
            let settled = !fade.is_fading_in() && !fade.is_fading_out();
            let back = input.secondary_just_pressed && settled;
            if !retry && let Some(target) = end_card_target(false, back) {
                fade.request(target)
            } else {
                menu.press_into(retry, &mut fade, Pace::Settled, GameState::Playing)
            }
        }
        _ => return,
    };
    if accepted {
        sfx.write(SfxEvent::Confirm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_retries_and_b_goes_to_the_title() {
        assert_eq!(end_card_target(true, false), Some(GameState::Playing));
        assert_eq!(end_card_target(false, true), Some(GameState::Menu));
        assert_eq!(end_card_target(true, true), Some(GameState::Playing));
        assert_eq!(end_card_target(false, false), None);
    }

    #[test]
    fn the_end_card_prompts_are_ascii_and_name_the_retry() {
        for s in [CONTINUE_PROMPT, TITLE_HINT] {
            assert!(s.is_ascii(), "{s}");
        }
        assert!(CONTINUE_PROMPT.starts_with("PRESS ENTER"));
    }
}
