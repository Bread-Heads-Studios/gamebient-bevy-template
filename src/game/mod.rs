use crate::look::{LookColour, LookText};
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

pub mod audio;
#[cfg(feature = "autopilot")]
pub mod autopilot;
pub mod best;
pub mod checks_data;
pub mod content;
pub mod demo;
pub mod host;
pub mod input;
pub mod player;
#[cfg(feature = "record")]
pub mod record;
pub mod replay;
pub mod rule_table;
pub mod rules;
pub mod scenario;
pub mod scoring;
pub mod sim;
pub mod states;
#[cfg(feature = "editor")]
pub mod time;
pub mod tunables;
pub mod tuning;

use states::GameState;

/// Marker for entities spawned during a run; despawned on cleanup.
#[derive(Component)]
pub struct GameEntity;

/// The run-start chain as its own schedule, so the editor's time travel
/// (`game::time`) can start a run again in place, without leaving
/// `Playing`. `OnEnter(Playing)` runs it through [`run_begin_run`]; the
/// systems and their order are exactly what `OnEnter(Playing)` ran before.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct BeginRun;

/// `OnEnter(Playing)`: the run-start chain ([`BeginRun`]).
pub fn run_begin_run(world: &mut World) {
    world.run_schedule(BeginRun);
}

/// `headless: true` builds the sim only (no scene, audio, overlay or fade)
/// for the replay verifier. The windowed game uses `GamePlugin::default()`.
#[derive(Default)]
pub struct GamePlugin {
    pub headless: bool,
}

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        let input = if self.headless {
            gamebient_input::GxInputPlugin::headless("Gamebient Game")
        } else {
            let mut p = gamebient_input::GxInputPlugin::named("Gamebient Game");
            p.config.tick_input = true;
            p
        };
        tunables_registration(app);
        kinds_registration(app);
        // After the kinds: the embedded level's kinds are checked against them.
        app.add_plugins(content::ContentPlugin);
        // After the content kit: the embedded rules name its kinds.
        app.add_plugins(rules::RulesPlugin);
        // After the rules: checks name the kit's kinds too.
        app.add_plugins(checks_data::ChecksDataPlugin);
        app.init_state::<GameState>()
            // Canon input + web glue. StateEvents posts every GameState
            // transition to the embedding host (website analytics, cabinet).
            .add_plugins(input)
            .add_plugins(gamebient_input::StateEvents::<GameState>::default())
            // Host commands (pause / resume / mute) and the events hosts act
            // on (started, gameover, score, paused).
            .add_plugins(host::HostBridgePlugin)
            .insert_resource(Time::<Fixed>::from_duration(sim::tick_duration()))
            .init_resource::<scoring::GameData>()
            .init_resource::<states::Paused>()
            .init_resource::<states::QuietPause>()
            .init_resource::<sim::SimTick>()
            .init_resource::<sim::RunClock>()
            .init_resource::<sim::RunSeed>()
            .init_resource::<sim::PendingSeed>()
            .init_resource::<sim::GameRng>()
            .init_resource::<sim::Checksum>()
            .init_resource::<sim::SimPrev>()
            .init_resource::<sim::RunOver>()
            .init_resource::<sim::SpawnCounter>()
            .init_resource::<replay::recorder::ReplayRecorder>()
            .init_resource::<replay::recorder::RunEdited>()
            .init_resource::<content::edit::EditView>()
            .init_resource::<content::edit::CanvasProbe>()
            .add_message::<scoring::ScoreEvent>()
            .add_message::<audio::SfxEvent>()
            // Music control from gameplay (switches, layers). Registered in
            // both modes so sim code can emit them under the verifier too.
            .add_message::<audio::CueEvent>()
            .add_message::<audio::LayerEvent>()
            // Three clauses, and every game needs all three: the run is
            // live, it is not paused, and it is not already over.
            // `sim::run_not_over` freezes the sim on the tick the run ends
            // so the windowed game's game-over fade (`Update`, frame delta)
            // cannot add a frame-rate-dependent tail of ticks the headless
            // verifier can't reproduce. See `sim::RunOver` / `sim::end_run`.
            .configure_sets(
                FixedUpdate,
                sim::SimSet.run_if(
                    in_state(GameState::Playing)
                        .and(states::not_paused)
                        .and(sim::run_not_over),
                ),
            )
            .add_systems(
                BeginRun,
                (
                    reset_paused,
                    reset_game_data,
                    sim::begin_run,
                    // The run's start values and their content hash, folded
                    // into the fresh checksum before anything else.
                    tunables::begin_run_tunables,
                    replay::recorder::begin_recording,
                    // The level's things, in file order (the player among them).
                    content::level::spawn_level,
                    // After the level: every thing's start, for `respawn`.
                    rules::begin_run_rules,
                )
                    .chain(),
            )
            .add_systems(OnEnter(GameState::Playing), run_begin_run)
            .add_systems(
                FixedUpdate,
                toggle_pause
                    .run_if(in_state(GameState::Playing))
                    .before(sim::SimSet),
            )
            .add_systems(
                FixedUpdate,
                (
                    sim::advance_tick,
                    // The sim's own clock, restated from the tick index
                    // before anything can read it. `Time<Fixed>::elapsed()`
                    // is app-lifetime, not run-lifetime, so a sim system
                    // that reads it forks on how long the player sat in the
                    // menu — see `sim::RunClock` and determinism rule 7.
                    // Keep this second, whatever else a port chains here.
                    sim::sync_run_clock,
                    // Pending tunable changes land here, between ticks.
                    tunables::apply_pending_tunes,
                    player::move_player,
                    scoring::collect_coins,
                    // The data rules (`content/rules.json`), after physics
                    // and the game's own Rust rules.
                    rules::run_rules,
                    scoring::handle_score_events,
                    sim::checksum_tick,
                    player::checksum_player,
                    replay::recorder::record_tick,
                    sim::remember_sim_prev,
                )
                    .chain()
                    .in_set(sim::SimSet),
            )
            // Keeps a paused stretch from moving the press edges the replay
            // reproduces: see `sim::restore_tick_frame_while_paused`. Runs in
            // both modes — the headless verifier never pauses (the recorder
            // masks PAUSE), but the two apps must be built the same way.
            .add_systems(
                FixedUpdate,
                sim::restore_tick_frame_while_paused
                    .after(sim::SimSet)
                    .run_if(in_state(GameState::Playing).and(|p: Res<states::Paused>| p.0)),
            )
            // The demo bundle's content cap. After the sim so the capped
            // tick is simulated and recorded in full; `run_not_over` keeps it
            // from firing twice. Both modes: the headless verifier is never
            // built with `demo`; replay apps carry `DemoCutOff` and skip it.
            .add_systems(
                FixedUpdate,
                demo::end_demo
                    .after(sim::SimSet)
                    .run_if(
                        in_state(GameState::Playing)
                            .and(sim::run_not_over)
                            .and(not(resource_exists::<demo::DemoCutOff>)),
                    )
                    .run_if(|| cfg!(feature = "demo")),
            )
            .add_systems(
                OnExit(GameState::Playing),
                (replay::recorder::seal_run, cleanup_game_entities).chain(),
            )
            // The level editor: the run is despawned, the level shown,
            // the camera fitted to it. No SimSet system runs in Editing.
            .add_systems(
                OnEnter(GameState::Editing),
                (
                    cleanup_game_entities,
                    content::edit::spawn_edit_level,
                    // The real canvas before the fit (the default is the
                    // game's own size, wider than a hosted editor's frame).
                    content::edit::track_canvas_rect,
                    content::edit::fit_edit_view,
                )
                    .chain(),
            )
            .add_systems(OnExit(GameState::Editing), cleanup_game_entities);

        // The editor's time travel (pause, step, seek, branch, speed), in
        // both modes so the headless tests drive it.
        #[cfg(feature = "editor")]
        app.add_plugins(time::TimePlugin);

        if !self.headless {
            app.add_plugins(content::edit::EditCameraPlugin);
            app.init_resource::<audio::MusicCache>()
                .init_resource::<audio::CurrentCue>()
                .init_resource::<audio::Duck>()
                .add_systems(
                    Startup,
                    (
                        setup_scene,
                        // Bakes `sfx.json` programs, so after they load.
                        audio::setup_sfx.after(content::audio::load_embedded_audio),
                    ),
                )
                .add_systems(
                    Update,
                    (
                        audio::play_sfx,
                        audio::music_director,
                        audio::layer_control,
                        audio::update_music_voices,
                    )
                        .chain(),
                )
                // Renders the baked cues one per frame while the title is
                // up, so entering a state never waits on a render.
                .add_systems(
                    Update,
                    audio::prewarm_music
                        .run_if(in_state(GameState::Menu))
                        .after(audio::update_music_voices),
                )
                .add_systems(
                    Update,
                    (pause_quit, sync_pause_overlay)
                        .chain()
                        .run_if(in_state(GameState::Playing)),
                )
                .add_systems(OnExit(GameState::Playing), cleanup_pause_overlay);

            // The autopilot/record dev harnesses drive a real window
            // (screenshots, `ScreenFade`, a manual render clock) and have no
            // meaning for the headless sim; keep them out of headless apps
            // even when the feature is enabled (CI runs `cargo test
            // --all-features`, which would otherwise build a headless app
            // with these systems wired in).
            #[cfg(feature = "autopilot")]
            app.add_plugins(autopilot::AutopilotPlugin);
            #[cfg(feature = "record")]
            {
                app.add_plugins(record::RecordPlugin);
                record::log_state::<GameState>(app);
                record::log_messages::<audio::SfxEvent>(app);
                record::log_value::<scoring::GameData>(app, "score", |d| i64::from(d.score));
                record::log_value::<states::Paused>(app, "pause", |p| i64::from(p.0));
            }
        }
    }
}

/// The game's tunable resources, in the order their index ids are assigned.
/// TEMPLATE NOTE: list the game's own `tuning.rs` resources here.
fn tunables_registration(app: &mut App) {
    app.add_plugins(tunables::TunablesPlugin);
    tunables::register::<tuning::RunTuning>(app);
}

/// The game's kinds of Thing, in the order their indices are assigned
/// (never reorder between releases). `content/level.json` places them.
///
/// TEMPLATE NOTE: replace these two with your game's own kinds: a size and
/// a placeholder colour each, and an `on_spawn` that inserts the kind's
/// markers and bodies (sim components only; art goes on children).
fn kinds_registration(app: &mut App) {
    use content::kit::{EditRules, KindProps, KitAppExt, LevelGrid};
    app.thing_kind(
        "Player",
        KindProps {
            size: Vec2::new(1.0, 1.0),
            // The Look's `player` colour; `player::dress_player` retints it.
            colour: crate::ui::theme::PLAYER,
            on_spawn: Some(|e| {
                e.insert(player::Player);
            }),
            edit: EditRules {
                resizable: false,
                max: Some(1),
                placeable: true,
            },
        },
    )
    .thing_kind(
        "Coin",
        KindProps {
            size: Vec2::new(0.6, 0.6),
            colour: Color::srgb(1.0, 0.85, 0.2),
            on_spawn: Some(|e| {
                e.insert(scoring::Coin);
            }),
            edit: EditRules::default(),
        },
    );
    // The template's world is about 22 units wide: a 20-unit grid would
    // snap everything to the middle.
    app.insert_resource(LevelGrid(1.0));
}

/// One-time scene setup: a camera and a directional light.
///
/// The camera's vertical field of view is fixed at 45 degrees, so at z = 20
/// the view is 16.6 world units tall at every ratio and its width follows
/// the game's ratio: 22.1 units at 4:3, 16.6 at 1:1, 12.4 at 3:4 (it was
/// 29.5 at 16:9). Keep world content inside that.
fn setup_scene(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 0.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(4.0, 8.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Despawns all run entities when leaving `Playing`.
fn cleanup_game_entities(mut commands: Commands, query: Query<Entity, With<GameEntity>>) {
    for e in &query {
        commands.entity(e).despawn();
    }
}

/// Marker for the pause overlay so it can be despawned on unpause.
#[derive(Component)]
struct PauseOverlay;

/// Resets pause state when a run starts (a quiet editor pause included).
fn reset_paused(mut paused: ResMut<states::Paused>, mut quiet: ResMut<states::QuietPause>) {
    paused.0 = false;
    quiet.0 = false;
}

/// Resets per-run data when a run starts (preserving the cross-run high score).
fn reset_game_data(mut data: ResMut<scoring::GameData>) {
    let high_score = data.high_score;
    *data = scoring::GameData::default();
    data.high_score = high_score;
    // The bar NEW BEST is judged against (`GameData::is_new_best`).
    data.best_at_start = high_score;
}

/// Despawns the pause overlay when leaving Playing (e.g. quit while paused).
fn cleanup_pause_overlay(mut commands: Commands, query: Query<Entity, With<PauseOverlay>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

/// Toggles pause on the canon Pause action (Escape, gamepad Start, pad
/// Pause). The overlay is driven by `sync_pause_overlay`, so a host pause
/// (gx:set) looks exactly the same. Runs in `FixedUpdate` before `SimSet` so
/// a pause takes effect before that tick's gameplay systems run; headless
/// builds have no `ScreenFade` (no UI), so it's read as optional.
///
/// # The `fade` read is tolerated, and here is exactly why
///
/// This is the one place in `src/game/` that reads a `UiPlugin`-owned
/// resource and *branches* on it. Everywhere else that is the determinism
/// bug `tests/windowed_shape.rs` hunts (see its module comment, and the port
/// checklist's rule 1): the windowed build has a `ScreenFade` and the
/// verifier has none, so the two disagree about what the player was allowed
/// to do.
///
/// It is safe here only because of rule 8. `replay::recorder::push` masks
/// `Buttons::PAUSE` out of `held` and `latched` before a tick is recorded,
/// and `replay::feeder` masks it out again on the way back in — so under the
/// verifier `input.pause_just_pressed` is false on *every* tick of *every*
/// replay. The `!input.pause_just_pressed` clause alone is therefore enough
/// to return early on every verified tick, whatever the fade would have
/// said: the fade can only change the outcome on a tick where pause was
/// actually pressed, and no replay carries one. The builds disagree about a
/// branch no replay can take.
///
/// Three things hold that up, and all three must survive a port: this system
/// runs **outside** `SimSet`; the pause edge alone is sufficient to make it
/// a no-op (the fade only ever strengthens a guard the masked pause already
/// forces — never a condition that could let something *through* headless);
/// and pause stays masked at both ends. Move the read into a sim system, or
/// make the fade decide anything on a non-pause tick, and it is the shipped
/// Sundae Shooter bug again.
///
/// The player's own pause is never the editor's quiet one: either press
/// clears `QuietPause`, so a pause the player makes after the editor's
/// timeline held the run shows its overlay.
fn toggle_pause(
    input: Res<gamebient_input::TickInput>,
    mut paused: ResMut<states::Paused>,
    mut quiet: ResMut<states::QuietPause>,
    fade: Option<Res<crate::ui::transition::ScreenFade>>,
    mut sfx: MessageWriter<audio::SfxEvent>,
) {
    if fade.as_ref().is_some_and(|f| !f.is_idle()) || !input.pause_just_pressed {
        return;
    }
    paused.0 = !paused.0;
    quiet.set_if_neq(states::QuietPause(false));
    sfx.write(audio::SfxEvent::Pause);
}

/// Shows or hides the pause overlay whenever `Paused` changes, whoever
/// changed it (player input or a host command): the run dimmed behind a
/// card with the game's themed pause word and the two hints.
///
/// Fonts are read as `Option<Res<UiFonts>>`: this lives in game code, and
/// the `tests/` harnesses build `GamePlugin` without `UiPlugin`.
///
/// TEMPLATE NOTE: the word and the card are themed in `src/ui/theme.rs`
/// (`PAUSE_WORD`, `CARD`); keep ESC resume / ENTER quit.
fn sync_pause_overlay(
    mut commands: Commands,
    paused: Res<states::Paused>,
    quiet: Res<states::QuietPause>,
    fonts: Option<Res<crate::ui::fonts::UiFonts>>,
    overlay_query: Query<Entity, With<PauseOverlay>>,
) {
    use crate::ui::card::CardLookExt as _;
    use crate::ui::{card, fonts, theme};

    if !paused.is_changed() && !quiet.is_changed() {
        return;
    }
    // The editor's timeline pauses quietly: the frame stays in view.
    if paused.0 && !quiet.0 {
        if !overlay_query.is_empty() {
            return;
        }
        let fonts = fonts.as_deref();
        commands
            .spawn((
                PauseOverlay,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    position_type: PositionType::Absolute,
                    ..default()
                },
                BackgroundColor(theme::INK.with_alpha(0.62)),
                LookColour::new("ink").alpha(0.62),
                GlobalZIndex(100),
            ))
            .with_children(|parent| {
                parent
                    .spawn((
                        card::card_with(
                            &theme::CARD,
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                padding: UiRect::axes(Val::Px(card::S6), Val::Px(card::S4)),
                                row_gap: Val::Px(card::S2),
                                ..default()
                            },
                        ),
                        card::intro(),
                    ))
                    .card_look(&theme::CARD, &theme::CARD_ROLES)
                    .with_children(|card| {
                        card.spawn((
                            Text::new(theme::PAUSE_WORD),
                            fonts::display_or_default(fonts, 60.0),
                            LookText("pause"),
                            LookColour::new("paper"),
                            TextColor(theme::PAPER),
                            TextShadow {
                                offset: Vec2::new(0.0, 5.0),
                                color: theme::TITLE_SHADOW,
                            },
                        ));
                        card.spawn((
                            Node {
                                width: Val::Px(card::S6 + card::S2),
                                height: Val::Px(4.0),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(theme::CORAL),
                            LookColour::new("coral"),
                        ));
                        card.spawn((
                            Text::new(theme::PAUSE_RESUME),
                            fonts::body_or_default(fonts, 22.0),
                            LookText("pause.resume"),
                            crate::ui::first_play::KeyCopy::default(),
                            LookColour::new("paper"),
                            TextColor(theme::PAPER),
                        ));
                        card.spawn((
                            Text::new(theme::PAUSE_QUIT),
                            fonts::body_or_default(fonts, 18.0),
                            LookText("pause.quit"),
                            // Start or B quits (`pause_quit`), and a gamepad
                            // has no Start: it reads `B: QUIT TO TITLE`.
                            crate::ui::first_play::KeyCopy::enter_is(
                                crate::ui::first_play::PadEnter::B,
                            ),
                            LookColour::new("muted"),
                            TextColor(theme::MUTED),
                        ));
                    });
            });
    } else {
        for entity in &overlay_query {
            commands.entity(entity).despawn();
        }
    }
}

/// While paused, Start (Enter / pad Start) or B (X / gamepad East) quits
/// back to the title screen through the fade. Run state resets on the next
/// Playing entry (`reset_paused`); OnExit(Playing) systems handle cleanup.
/// Not under the editor timeline's hold (`QuietPause`): no overlay offers
/// the quit there, and it would throw the timeline away.
fn pause_quit(
    input: Res<input::GameInput>,
    paused: Res<states::Paused>,
    quiet: Res<states::QuietPause>,
    mut fade: ResMut<crate::ui::transition::ScreenFade>,
) {
    if !paused.0 || quiet.0 || !fade.is_idle() {
        return;
    }
    if input.start_just_pressed || input.secondary_just_pressed {
        let _ = fade.request(GameState::Menu);
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::InputPlugin;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    fn count_things(world: &mut World) -> usize {
        let mut q = world.query_filtered::<(), With<content::kit::Thing>>();
        q.iter(world).count()
    }

    /// Start or B on a paused run quits to the title, unless the editor's
    /// timeline holds the pause: its frame shows no overlay, so a stray
    /// Enter would throw the timeline away unseen.
    #[test]
    fn start_quits_the_players_pause_but_not_the_timelines() {
        use bevy::ecs::system::RunSystemOnce;
        for (quiet, quits) in [(false, true), (true, false)] {
            let mut world = World::new();
            world.insert_resource(input::GameInput {
                start_just_pressed: true,
                ..Default::default()
            });
            world.insert_resource(states::Paused(true));
            world.insert_resource(states::QuietPause(quiet));
            world.init_resource::<crate::ui::transition::ScreenFade>();
            world.run_system_once(pause_quit).unwrap();
            let idle = world
                .resource::<crate::ui::transition::ScreenFade>()
                .is_idle();
            assert_eq!(!idle, quits, "quiet pause {quiet}");
        }
    }

    /// What time travel's seek does: the run's entities gone, then the
    /// run-start chain again on the same seed, with no state transition.
    #[test]
    fn the_begin_run_schedule_restarts_a_run_in_place() {
        let mut app = crate::game::replay::build_builtin_app();
        app.world_mut().resource_mut::<sim::PendingSeed>().0 = Some([7u8; 32]);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update();
        let at_start = count_things(app.world_mut());
        for _ in 0..30 {
            app.update();
        }
        assert!(app.world().resource::<sim::SimTick>().0 > 0);
        app.world_mut().resource_mut::<states::Paused>().0 = true;
        app.world_mut().resource_mut::<states::QuietPause>().0 = true;
        let run: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<Entity, With<GameEntity>>();
            q.iter(world).collect()
        };
        for e in run {
            let _ = app.world_mut().try_despawn(e);
        }
        app.world_mut().resource_mut::<sim::PendingSeed>().0 = Some([7u8; 32]);
        app.world_mut().run_schedule(BeginRun);
        assert_eq!(app.world().resource::<sim::SimTick>().0, 0);
        assert_eq!(app.world().resource::<sim::RunSeed>().bytes, [7u8; 32]);
        assert_eq!(
            count_things(app.world_mut()),
            at_start,
            "the level is back, once"
        );
        assert!(!app.world().resource::<states::Paused>().0);
        assert!(!app.world().resource::<states::QuietPause>().0);
        assert_eq!(app.world().resource::<scoring::GameData>().score, 0);
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );
    }

    /// Boots `GamePlugin { headless: true }` under `MinimalPlugins` (no
    /// window, no audio, no renderer) exactly as the future replay verifier
    /// will, and proves the fixed-tick chain actually runs: `SimTick`
    /// advances and `Checksum` moves off its default once a run starts.
    ///
    /// `InputPlugin` is added alongside `MinimalPlugins`: it owns
    /// `ButtonInput<KeyCode>` / `ButtonInput<GamepadButton>`, which
    /// `gamebient_input`'s `accumulate_input`/`collect_input` read
    /// unconditionally (headless or not, so a replay feeder can sit
    /// alongside live input) and which `MinimalPlugins` alone does not
    /// provide. It's a plain resource/event registration with no window or
    /// OS dependency, so it's headless-safe.
    #[test]
    fn headless_game_plugin_boots_and_ticks_on_minimal_plugins() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(StatesPlugin)
            .add_plugins(InputPlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(sim::tick_duration()))
            .add_plugins(GamePlugin { headless: true });
        app.update(); // first frame: zero delta, no fixed tick
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update(); // transition applies; OnEnter(Playing) runs begin_run + spawn_level
        for _ in 0..10 {
            app.update();
        }
        let tick = app.world().resource::<sim::SimTick>().0;
        assert!(
            tick >= 10,
            "sim ticks should advance under the manual clock, got {tick}"
        );
        assert_ne!(
            app.world().resource::<sim::Checksum>().0,
            sim::Checksum::default().0
        );
    }

    /// The template's kinds: one Player per level, Coins without limit;
    /// nothing resizes. The grid suits the template's small world units.
    #[test]
    fn the_template_kinds_carry_their_edit_rules() {
        use content::kit::{EditRules, Kinds, LevelGrid};
        let app = replay::build_headless_app();
        let kinds = app.world().resource::<Kinds>();
        let rules = |name: &str| kinds.props(kinds.index(name).unwrap()).unwrap().edit;
        assert_eq!(
            rules("Player"),
            EditRules {
                resizable: false,
                max: Some(1),
                placeable: true,
            }
        );
        assert_eq!(rules("Coin"), EditRules::default());
        assert_eq!(*app.world().resource::<LevelGrid>(), LevelGrid(1.0));
    }
}
