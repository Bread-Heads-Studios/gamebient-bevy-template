//! The headless harness (`game::scenario`) on the template's kinds (Player,
//! Coin) and counters (score, lives). Template only: a game's own harness
//! tests live beside its own helpers.

use bevy::prelude::*;
use gamebient_game::game::content::model::{LevelFile, PlacedThing};
use gamebient_game::game::replay::recorder::ReplayRecorder;
use gamebient_game::game::replay::{Replay, verify};
use gamebient_game::game::rule_table::{COUNTERS, STAGE};
use gamebient_game::game::scenario::{Buttons, FLOOR_TOP, START, Scenario};
use gamebient_game::game::states::GameState;

#[test]
fn the_stage_is_the_player_at_its_start_and_no_floor() {
    let mut s = Scenario::new();
    s.start();
    assert_eq!(s.count("Player"), 1);
    assert_eq!(s.count("Coin"), 0);
    let p = s.pos("Player").unwrap();
    assert!((p - START).length() < 0.01, "{p}");
    assert_eq!(STAGE.player, "Player");
    assert!(STAGE.floor.is_none());
    assert_eq!(FLOOR_TOP, -0.5);
}

#[test]
fn the_player_walks_and_collects_a_coin_for_a_point() {
    let mut s = Scenario::new();
    s.place("Coin", START.x + STAGE.beside, START.y).start();
    let score = s.counter("score").unwrap();
    s.hold(Buttons::RIGHT, 30);
    assert_eq!(s.count("Coin"), 0, "walking right picks the coin up");
    assert_eq!(s.counter("score"), Some(score + 1));
    let p = s.pos("Player").unwrap();
    assert!(p.x > START.x + 3.0, "{p}");
}

#[test]
fn counters_are_read_and_set_by_name_and_clamp() {
    let mut s = Scenario::new();
    s.start();
    for c in COUNTERS {
        s.set_counter(c.name, c.max + 5);
        assert_eq!(s.counter(c.name), Some(c.max), "{}", c.name);
        s.set_counter(c.name, c.min - 5);
        assert_eq!(s.counter(c.name), Some(c.min), "{}", c.name);
    }
    assert_eq!(s.counter("gems"), None);
    s.set_counter("gems", 3);
}

#[test]
fn put_moves_the_player_before_the_start_and_teleports_after() {
    let mut s = Scenario::new();
    assert!(s.put("Player", 4.0, 1.0));
    assert_eq!(s.placed_pos("Player"), Some(Vec2::new(4.0, 1.0)));
    assert!(!s.put("Coin", 0.0, 0.0), "no coin to move");
    s.start();
    assert!((s.pos("Player").unwrap() - Vec2::new(4.0, 1.0)).length() < 0.01);
    assert!(s.put("Player", -2.0, 0.0));
    assert!((s.pos("Player").unwrap() - Vec2::new(-2.0, 0.0)).length() < 0.01);
}

#[test]
fn a_level_it_is_handed_is_placed() {
    let level = LevelFile {
        v: 1,
        things: vec![
            PlacedThing {
                id: "p".into(),
                kind: "Player".into(),
                at: [-3.0, 0.0],
                size: None,
            },
            PlacedThing {
                id: "c".into(),
                kind: "Coin".into(),
                at: [3.0, 0.0],
                size: None,
            },
            PlacedThing {
                id: "d".into(),
                kind: "Coin".into(),
                at: [5.0, 0.0],
                size: None,
            },
        ],
    };
    let mut s = Scenario::with_level(&level);
    assert_eq!(s.placed_pos("Player"), Some(Vec2::new(-3.0, 0.0)));
    s.start();
    assert_eq!(s.count("Coin"), 2);
    assert_eq!(s.size_of("Coin"), Some(Vec2::new(0.6, 0.6)));
    assert_eq!(s.size_of("Ghost"), None);
}

#[test]
fn step_holds_for_one_tick_and_press_taps() {
    let mut s = Scenario::new();
    s.start();
    let t = s.now();
    let x = s.pos("Player").unwrap().x;
    s.step(Buttons::RIGHT).step(Buttons::RIGHT);
    assert_eq!(s.now(), t + 2);
    assert!(s.pos("Player").unwrap().x > x);
    s.press(Buttons::A);
    assert_eq!(s.now(), t + 3);
}

#[test]
fn sounds_are_logged_and_heard_by_name() {
    use gamebient_game::game::rules::model::check_file;
    use gamebient_game::game::rules::vocab;
    let mut s = Scenario::new();
    let v = vocab(s.app.world());
    let rules = check_file(
        br#"{"v":1,"rules":[{"id":"a","when":{"start":true},"do":[{"sound":"confirm"}]}]}"#,
        &v,
    )
    .unwrap();
    s.rules(rules).start().tick(2);
    assert!(s.heard("confirm"));
    assert!(!s.heard("pause"));
    assert!(!s.sounds().is_empty());
}

/// Ends the run and returns its sealed replay.
fn seal(s: &mut Scenario) -> Replay {
    s.app
        .world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::GameOver);
    s.app.update();
    s.app
        .world()
        .resource::<ReplayRecorder>()
        .last_run()
        .cloned()
        .expect("run sealed on OnExit(Playing)")
}

/// The shape for any test that hands a recording to `verify` or
/// `verify_bytes`: record it on the built-in level
/// (`Scenario::default_level`, `LevelSource::Test`), never on a
/// `Scenario::new` or `Scenario::with_level` stage. `verify` re-simulates a
/// replay on the level its content hash names, and a stage's replay names
/// `content/` (whatever `content/level.json` and `content/rules.json` hold),
/// not the stage it was played on, so it verifies only while `content/`
/// happens to play the same as the stage: a level or rules edit fails it,
/// and so does `tools/test_extreme_content.sh` in CI. A built-in level
/// recording names the test level and carries its own start values, so it
/// verifies whatever `content/` holds. See "Tests that verify a recording"
/// in `docs/replay-verification.md`.
#[test]
fn a_run_recorded_on_the_built_in_level_verifies() {
    let mut s = Scenario::default_level();
    s.seed(21).start();
    s.hold(Buttons::RIGHT, 40);
    s.press(Buttons::A);
    s.hold(Buttons::LEFT, 40);
    let replay = seal(&mut s);
    assert!(
        replay.runs.len() >= 2,
        "the run varies its input, so the verdict rests on something"
    );
    let v = verify(&replay);
    assert!(
        v.matches,
        "{v:?} vs claimed score {} checksum {}",
        replay.score, replay.checksum
    );
    assert_eq!(v.ticks, replay.ticks);
    assert!(
        !v.is_default_content,
        "the built-in level is never a release's default content: {v:?}"
    );
}
