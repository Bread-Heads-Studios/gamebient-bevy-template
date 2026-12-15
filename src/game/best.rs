//! The best score, kept between launches and page loads.
//!
//! Web: `localStorage` key `gx:<crate name>:best` (the same shape as the
//! how-to-play flag, `gx:<crate>:how-to-seen`), a decimal integer. Native: the
//! cabinet frame's best-score file (`frame::best_score`, one decimal integer),
//! so the title, the frame's marquee and the next launch all read one number.
//! A missing, empty or damaged value is 0, which means "no best yet" in both
//! score orders.
//!
//! [`BestScorePlugin`] is windowed-only (`main.rs` adds it; never
//! `GamePlugin`, so the headless verifier and the replay tests never touch
//! disk or storage). It loads into `GameData::high_score` at `Startup` and
//! saves whenever the game is outside `Playing` and the best changed.
//!
//! "NEW BEST" is `GameData::is_new_best`: strictly better than the best the
//! run started with (`GameData::best_at_start`), never a tie.

use bevy::prelude::*;

use super::scoring::{GameData, HIGHER_SCORE_IS_BETTER};
use super::states::GameState;

/// The storage key for this game's best score: `gx:<crate name>:best`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn best_key() -> String {
    format!("gx:{}:best", env!("CARGO_PKG_NAME"))
}

/// A stored best. Missing, empty, negative or damaged text is 0.
pub fn parse_best(text: &str) -> u32 {
    text.trim().parse().unwrap_or(0)
}

/// The text stored for a best score.
pub fn format_best(best: u32) -> String {
    best.to_string()
}

/// Whether `score` beats `best` in the game's score order. 0 is "no best
/// yet": any positive score beats it, and a 0 score never beats anything.
/// Strict: a tie is not a record.
pub fn beats(higher_is_better: bool, best: u32, score: u32) -> bool {
    if higher_is_better {
        score > best
    } else {
        score > 0 && (best == 0 || score < best)
    }
}

/// The better of two bests (0 meaning none), in the game's score order.
pub fn better_of(higher_is_better: bool, a: u32, b: u32) -> u32 {
    if a == 0 {
        b
    } else if b == 0 || !beats(higher_is_better, a, b) {
        a
    } else {
        b
    }
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    // Both steps fail in a browser that blocks storage for a framed page.
    web_sys::window()?.local_storage().ok().flatten()
}

/// The stored best (0 when there is none or storage is refused).
#[cfg(target_arch = "wasm32")]
pub fn load_stored_best() -> u32 {
    storage()
        .and_then(|s| s.get_item(&best_key()).ok().flatten())
        .map_or(0, |text| parse_best(&text))
}

#[cfg(target_arch = "wasm32")]
pub fn store_best(best: u32) {
    if let Some(s) = storage() {
        let _ = s.set_item(&best_key(), &format_best(best));
    }
}

/// The stored best: the frame's best-score file (0 when there is none).
#[cfg(not(target_arch = "wasm32"))]
pub fn load_stored_best() -> u32 {
    let best = crate::frame::best_score::best_score_path_from_env()
        .map_or(0, |path| crate::frame::best_score::load_best(&path));
    u32::try_from(best).unwrap_or(u32::MAX)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn store_best(best: u32) {
    use crate::frame::best_score::{best_score_path_from_env, save_best};
    if let Some(path) = best_score_path_from_env()
        && let Err(error) = save_best(&path, u64::from(best))
    {
        warn!("best score: could not write {}: {error}", path.display());
    }
}

/// `Startup`: the stored best becomes the game's high score.
pub fn load_best(mut data: ResMut<GameData>) {
    data.high_score = better_of(HIGHER_SCORE_IS_BETTER, data.high_score, load_stored_best());
    data.best_at_start = data.high_score;
}

/// `Update`, outside `Playing`: writes the best when it changed. `last` is
/// what is stored; the first run of the system adopts the loaded value, so
/// nothing is written at boot.
pub fn persist_best(data: Res<GameData>, mut last: Local<Option<u32>>) {
    match *last {
        None => *last = Some(data.high_score),
        Some(stored) if stored != data.high_score => {
            store_best(data.high_score);
            *last = Some(data.high_score);
        }
        Some(_) => {}
    }
}

/// Loads the best at boot and keeps it saved. Windowed builds only.
pub struct BestScorePlugin;

impl Plugin for BestScorePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_best).add_systems(
            Update,
            persist_best.run_if(not(in_state(GameState::Playing))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_gx_crate_best() {
        let key = best_key();
        assert!(key.starts_with("gx:") && key.ends_with(":best"), "{key}");
        assert!(key.contains(env!("CARGO_PKG_NAME")));
    }

    #[test]
    fn stored_text_round_trips_and_damage_is_zero() {
        assert_eq!(parse_best(&format_best(1234)), 1234);
        assert_eq!(parse_best(" 77\n"), 77);
        for bad in ["", "abc", "-5", "1.5", "99999999999999"] {
            assert_eq!(parse_best(bad), 0, "{bad:?}");
        }
    }

    #[test]
    fn a_record_is_strictly_better_in_either_order() {
        assert!(beats(true, 10, 11));
        assert!(!beats(true, 10, 10), "a tie is not a record");
        assert!(!beats(true, 10, 9));
        assert!(beats(true, 0, 1));
        assert!(!beats(true, 0, 0));
        assert!(beats(false, 10, 9));
        assert!(!beats(false, 10, 10));
        assert!(!beats(false, 10, 11));
        assert!(beats(false, 0, 5), "no best yet: any time is a record");
        assert!(!beats(false, 10, 0), "a 0 score is never a record");
    }

    #[test]
    fn the_better_of_two_bests_ignores_zero() {
        assert_eq!(better_of(true, 0, 0), 0);
        assert_eq!(better_of(true, 0, 5), 5);
        assert_eq!(better_of(true, 5, 0), 5);
        assert_eq!(better_of(true, 5, 9), 9);
        assert_eq!(better_of(true, 9, 5), 9);
        assert_eq!(better_of(false, 0, 5), 5);
        assert_eq!(better_of(false, 5, 0), 5);
        assert_eq!(better_of(false, 5, 9), 5);
        assert_eq!(better_of(false, 9, 5), 5);
    }
}
