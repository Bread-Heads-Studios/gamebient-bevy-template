use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use gamebient_game::{assets, display, game, look, ui};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    // Pinned canvas policy at the game's own size; borderless
                    // fullscreen on Linux cabinets. See src/display.rs.
                    primary_window: Some(display::game_window("Gamebient Game")),
                    ..default()
                })
                .set(AssetPlugin {
                    // Nothing ships `.meta` files; asking for them is a 404
                    // per asset on the web.
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                }),
        )
        // Near-black clear color: visible wherever no geometry/UI covers the
        // viewport (notably the how-to-play showcase background), and in the
        // letterbox bars around the game on native displays.
        .insert_resource(ClearColor(Color::srgb(0.008, 0.012, 0.03)))
        .add_plugins((
            display::DisplayPlugin,
            // Look Packs (gamebient-kit gx-look): render-side only; never in GamePlugin.
            look::LookPlugin {
                contract: &ui::theme::LOOK,
            },
            game::GamePlugin::default(),
            // The best score between launches and page loads
            // (localStorage on web, the frame's best-score file natively).
            // Windowed only: never in GamePlugin, so the verifier and replay
            // tests never touch storage.
            game::best::BestScorePlugin,
            assets::AssetsPlugin,
            ui::UiPlugin,
            // Bezel and marquee around the letterboxed game. Native only;
            // GX_FRAME=off disables it. Never add this to GamePlugin.
            gamebient_game::frame::FramePlugin,
        ))
        .run();
}
