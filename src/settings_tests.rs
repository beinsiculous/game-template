//! The shared Settings menu as the template carries it: opened from both menus, its preferences felt
//! in play and kept across a restart, and out of a Party Room guest's reach.

use std::path::PathBuf;

use engine_core::prelude::*;
use engine_core::test_support::{with_settings_saved_in, GameHarness, InputEvent};

use crate::menu::TITLE_ITEMS;
use crate::types::*;

type Harness = GameHarness<TemplateGame>;

const FRAME: f32 = 1.0 / 60.0;

/// Player one's shipped key for `Move Left`.
const MOVE_LEFT_KEY: KeyCode = KeyCode::KeyA;

fn config() -> GameConfig {
    crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")))
}

/// The game booted with its preferences saved in `directory`: twice over the same one is a restart.
fn booted_in(directory: &std::path::Path) -> Harness {
    let mut harness = GameHarness::new(TemplateGame::default(), with_settings_saved_in(config(), directory));
    harness.step(FRAME, &[]);
    harness
}

fn title_harness() -> Harness {
    let mut harness = GameHarness::new(TemplateGame::default(), config());
    harness.step(FRAME, &[]);
    harness
}

fn start_playing(harness: &mut Harness) {
    harness.context(|game, ctx| game.start_game(ctx));
    harness.step(FRAME, &[]);
}

fn in_a_match() -> Harness {
    let mut harness = title_harness();
    start_playing(&mut harness);
    harness
}

fn player_x(harness: &mut Harness) -> f32 {
    harness.context(|_, ctx| {
        let player = ctx
            .world
            .entities()
            .into_iter()
            .find(|&entity| ctx.world.get::<Name>(entity).is_some_and(|name| name.as_str() == "Player"))
            .expect("the scene has a Player");
        ctx.world.get::<Transform2D>(player).expect("the Player has a transform").position.x
    })
}

/// Whether holding `key` for ten frames drives the script's Player left.
fn move_left_answers(harness: &mut Harness, key: KeyCode) -> bool {
    let before = player_x(harness);
    harness.step(FRAME, &[InputEvent::KeyPressed(key)]);
    harness.steps(9, FRAME);
    harness.step(FRAME, &[InputEvent::KeyReleased(key)]);
    player_x(harness) < before
}

fn title_row(label: &str) -> u8 {
    TITLE_ITEMS.iter().position(|item| *item == label).expect("the title offers it") as u8
}

fn highlight(harness: &mut Harness, label: &str) {
    harness.game_mut().state = GameState::TitleScreen { selection: title_row(label) };
}

fn open_from_title(harness: &mut Harness) {
    highlight(harness, "Settings");
    harness.tap(KeyCode::Enter);
}

fn open_from_pause(harness: &mut Harness) {
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
}

/// A directory of this test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("game_template_settings_{name}_{}", std::process::id()));
    std::fs::remove_dir_all(&directory).ok();
    directory
}

#[test]
fn the_title_menu_opens_settings_with_this_games_action_names_and_escape_returns_to_it() {
    let mut harness = title_harness();
    open_from_title(&mut harness);
    assert!(harness.draws_text("SETTINGS"));

    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::Tab);
    for label in ["Move Up", "Move Down", "Move Left"] {
        assert!(harness.draws_text(label), "the Controls tab names {label}");
    }

    harness.tap(KeyCode::Escape);
    assert!(!harness.draws_text("SETTINGS"));
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: title_row("Settings") });
}

#[test]
fn the_pause_menu_opens_settings_and_the_match_stays_frozen_beneath_it() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    assert!(harness.draws_text("SETTINGS"));
    assert!(!move_left_answers(&mut harness, MOVE_LEFT_KEY), "the match is frozen");

    harness.tap(KeyCode::Escape);
    assert!(harness.draws_text("PAUSED"), "closing Settings returns to the pause menu");
    harness.tap(KeyCode::Escape);
    assert!(move_left_answers(&mut harness, MOVE_LEFT_KEY), "and resuming returns to the match");
}

#[test]
fn a_key_remapped_in_settings_drives_play_and_the_old_key_no_longer_does() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Move Left", KeyCode::KeyI);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);

    assert!(!move_left_answers(&mut harness, MOVE_LEFT_KEY));
    assert!(move_left_answers(&mut harness, KeyCode::KeyI));
}

#[test]
fn preferences_and_a_remapped_key_survive_a_restart_and_apply_before_play() {
    let directory = scratch("restart");
    {
        let mut harness = booted_in(&directory);
        open_from_title(&mut harness);
        // The first Audio row is the per-game override switch, the second the master volume.
        harness.tap(KeyCode::ArrowDown);
        harness.tap(KeyCode::ArrowLeft);
        harness.rebind_in_settings("Move Left", KeyCode::KeyI);
        harness.context(|_, ctx| {
            ctx.settings.set_muted(true);
            ctx.settings.set_bloom_enabled(false);
            ctx.settings.set_screen_shake(ScreenShakeLevel::Off);
        });
        harness.step(FRAME, &[]);
    }

    let mut restarted = booted_in(&directory);
    assert!((restarted.audio().master_volume() - 0.95).abs() < 1e-3, "the saved volume reached the mixer");
    restarted.context(|_, ctx| {
        let effective = ctx.settings.effective();
        assert!(effective.muted && !effective.bloom_enabled);
        assert_eq!(ctx.settings.screen_shake_multiplier(), 0.0);
    });
    start_playing(&mut restarted);
    assert!(move_left_answers(&mut restarted, KeyCode::KeyI), "the saved key still drives play");
    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_party_room_guest_can_open_settings_from_neither_menu() {
    let mut harness = title_harness();
    highlight(&mut harness, "Settings");
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(!harness.draws_text("SETTINGS"));
    harness.game_mut().state = GameState::TitleScreen { selection: 0 };
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(!matches!(harness.game().state, GameState::TitleScreen { .. }), "the guest's press does arrive");

    start_playing(&mut harness);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_MENU);
    assert!(!harness.draws_text("PAUSED"), "a guest cannot pause the host");
}

#[test]
fn a_party_room_guest_cannot_steer_settings_the_host_has_open() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.tap(KeyCode::ArrowDown);
    let preferences = |harness: &mut Harness| {
        harness.context(|_, ctx| {
            (ctx.settings.effective(), ctx.players.action_summary(PlayerId::P1, GameAction::MoveLeft))
        })
    };
    let before = preferences(&mut harness);

    for buttons in [
        REMOTE_ACTION_MOVE_LEFT,
        REMOTE_ACTION_MOVE_DOWN,
        REMOTE_ACTION_1,
        REMOTE_ACTION_CANCEL,
        REMOTE_ACTION_KNOWN_MASK,
    ] {
        harness.tap_remote(PlayerId::P2, buttons);
    }
    assert!(harness.draws_text("SETTINGS"), "still open");
    assert_eq!(preferences(&mut harness), before);
}

#[test]
fn a_key_swapped_onto_player_two_is_dead_for_the_lone_player() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Move Left", KeyCode::ArrowLeft);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);

    assert!(move_left_answers(&mut harness, KeyCode::ArrowLeft));
    assert!(!move_left_answers(&mut harness, MOVE_LEFT_KEY), "the old key is gone");
}
