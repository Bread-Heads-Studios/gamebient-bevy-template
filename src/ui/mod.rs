use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

pub mod backdrop;
pub mod card;
pub mod demo_end;
pub mod first_play;
pub mod fit;
#[cfg(test)]
mod font_metrics;
pub mod fonts;
pub mod how_to_play;
pub mod hud;
pub mod menu;
pub mod studio_logo;
pub mod theme;
pub mod transition;

use crate::game::states::GameState;

/// Title screen, game-over screen, in-run HUD, and cross-state transitions.
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app
            // Cross-state fade overlay + shared prompt pulse
            .insert_resource(transition::ScreenFade::boot())
            .insert_resource(theme::end_card_style())
            // Menu input (Confirm or a tap), prompts that name the player's
            // button, `?instant=1` and the remembered how-to-play.
            .add_plugins(first_play::FirstPlayPlugin)
            .add_systems(Startup, transition::spawn_fade_overlay)
            .add_systems(Update, transition::update_fade)
            // After `LookSet`: a look change retints `TextColor` there and
            // would otherwise overwrite this frame's pulse alpha for a frame.
            .add_systems(
                PostUpdate,
                transition::pulse_text.after(crate::look::LookSet),
            )
            // Card entrances and the title backdrop's drift (presentation).
            .add_systems(Update, (card::animate_card_intro, backdrop::drift_grid))
            // Studio logo boot screen
            .add_systems(
                OnEnter(GameState::StudioLogo),
                studio_logo::spawn_studio_logo,
            )
            .add_systems(
                Update,
                studio_logo::advance_studio_logo.run_if(in_state(GameState::StudioLogo)),
            )
            .add_systems(
                OnExit(GameState::StudioLogo),
                studio_logo::despawn_studio_logo,
            )
            // How-to-play screen (shown once, before the first game;
            // `first_play::SeenHowToPlay` is inserted by `FirstPlayPlugin`)
            .add_systems(
                OnEnter(GameState::HowToPlay),
                (
                    how_to_play::spawn_how_to_play,
                    how_to_play::mark_seen,
                    how_to_play::sweep_on_enter,
                ),
            )
            .add_systems(
                Update,
                (
                    how_to_play::spin_items,
                    how_to_play::position_labels,
                    how_to_play::how_to_play_input,
                )
                    .run_if(in_state(GameState::HowToPlay)),
            )
            .add_systems(
                OnExit(GameState::HowToPlay),
                how_to_play::despawn_how_to_play,
            )
            // Menu / Game Over
            .add_systems(OnEnter(GameState::Menu), menu::spawn_menu)
            .add_systems(OnExit(GameState::Menu), menu::despawn_menu)
            .add_systems(OnEnter(GameState::GameOver), menu::spawn_game_over)
            .add_systems(OnExit(GameState::GameOver), menu::despawn_menu)
            .add_systems(OnEnter(GameState::DemoEnd), demo_end::spawn_demo_end)
            .add_systems(OnExit(GameState::DemoEnd), menu::despawn_menu)
            .add_systems(Update, menu::menu_input)
            // In-run HUD. In the run-start chain's schedule, not
            // `OnEnter(Playing)`: the HUD is a `GameEntity`, so a time-travel
            // seek (`game::time::seek::restart_run`) despawns it and runs
            // `BeginRun` again, which must bring it back.
            .add_systems(crate::game::BeginRun, hud::spawn_hud)
            .add_systems(Update, hud::update_hud.run_if(in_state(GameState::Playing)));
    }

    /// Installs the embedded fonts before the first frame. Not a `Startup`
    /// system: the initial state's `OnEnter` (the studio logo's text) runs
    /// in `StateTransition`, ahead of `PreStartup`. See `fonts::install_fonts`.
    fn finish(&self, app: &mut App) {
        app.world_mut()
            .run_system_once(fonts::install_fonts)
            .expect("install_fonts runs once Assets<Font> exists (TextPlugin)");
    }
}
