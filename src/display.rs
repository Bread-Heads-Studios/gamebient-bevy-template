//! The game's shape on screen: one pinned size, a letterboxed viewport on
//! native displays, and a UI scale that follows the viewport's short side
//! (gamebient-kit `gx-display`). The sanctioned sizes are 960x720 (4:3),
//! 720x720 (1:1) and 720x960 (3:4). `tools/game-size.sh` reads the two
//! constants. Presentation only: nothing that runs in `SimSet` may read it.

/// Pinned backbuffer width in physical pixels. Per game.
pub const GAME_WIDTH: u32 = 960;
/// Pinned backbuffer height in physical pixels. Per game.
pub const GAME_HEIGHT: u32 = 720;

gx_display::display_for!(GAME_WIDTH, GAME_HEIGHT);
