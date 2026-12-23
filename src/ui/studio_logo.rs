//! The Bread Heads studio card (gamebient-kit `gx-ui`).

use crate::game::states::GameState;
use crate::ui::fit::Face;
use crate::ui::{fonts, how_to_play};

gx_ui::studio_logo_for!(GameState);

impl gx_ui::MenuFlow for GameState {
    const MENU: Self = GameState::Menu;

    fn instant_entry(seen_how_to_play: bool) -> Self {
        how_to_play::instant_entry(seen_how_to_play)
    }

    fn studio_faces() -> [&'static Face; 2] {
        [&fonts::STUDIO, &fonts::STUDIO_ITALIC]
    }
}
