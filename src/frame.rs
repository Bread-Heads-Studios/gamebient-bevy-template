//! What the cabinet frame (gamebient-kit `gx-display`) reads from this game.

use crate::game::scoring::{GameData, HIGHER_SCORE_IS_BETTER, LeaderboardScore};
use crate::game::states::{GameState, Paused};

gx_display::frame_for!(ThisGame);

pub struct ThisGame;

impl FrameGame for ThisGame {
    type State = GameState;
    type Score = GameData;
    type Paused = Paused;
    const PACKAGE: &'static str = env!("CARGO_PKG_NAME");
    const HIGHER_SCORE_IS_BETTER: bool = HIGHER_SCORE_IS_BETTER;
    const CAPTURE: bool = cfg!(feature = "capture");

    fn phase(state: GameState) -> FramePhase {
        match state {
            GameState::Playing => FramePhase::Playing,
            GameState::GameOver | GameState::DemoEnd => FramePhase::GameOver,
            _ => FramePhase::Attract,
        }
    }

    fn score(score: &GameData) -> u32 {
        score.leaderboard_score()
    }

    fn is_paused(paused: &Paused) -> bool {
        paused.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn both_end_cards_end_the_run() {
        assert_eq!(ThisGame::phase(GameState::Menu), FramePhase::Attract);
        assert_eq!(ThisGame::phase(GameState::Playing), FramePhase::Playing);
        assert_eq!(ThisGame::phase(GameState::GameOver), FramePhase::GameOver);
        assert_eq!(ThisGame::phase(GameState::DemoEnd), FramePhase::GameOver);
    }

    /// The verifier's app. Nothing of the frame may be in it.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_headless_build_has_no_frame() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(StatesPlugin)
            .add_plugins(InputPlugin)
            .add_plugins(crate::game::GamePlugin { headless: true });
        app.update();
        let world = app.world_mut();
        assert!(!world.contains_resource::<driver::FrameRuntime>());
        assert!(!world.contains_resource::<driver::FrameGeometry>());
        assert!(!world.contains_resource::<art::FrameArt>());
        let mut cameras = world.query_filtered::<Entity, With<FrameCamera>>();
        assert_eq!(cameras.iter(world).count(), 0);
    }
}
