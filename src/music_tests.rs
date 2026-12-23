//! Headless tests for `game-template`'s `GameMusic` integration: the shipped song and
//! sine bank load, match start seeks or requests the slot, banking a coin triggers
//! `"coin"`, the pause overlay jams `"menu"`, beats ripple the grid only while playing,
//! and a missing bank leaves the game silent while counting refused triggers.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use engine_core::prelude::*;
use engine_core::test_support::{GameHarness, InputEvent};

use crate::music::SONG_PATH;
use crate::types::TemplateGame;

const FRAME: f32 = 1.0 / 60.0;
const DRAINED: Duration = Duration::from_secs(3);

fn asset_base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn title_harness() -> GameHarness<TemplateGame> {
    let base = asset_base();
    let config = crate::game_config(base.to_str().expect("the asset path is UTF-8"));
    let mut harness = GameHarness::new(TemplateGame::default(), config);
    harness.step(FRAME, &[]);
    harness
}

fn playing_harness() -> GameHarness<TemplateGame> {
    let mut harness = title_harness();
    harness.context(|game, ctx| game.start_game(ctx));
    harness.step(FRAME, &[]);
    harness
}

fn conductor_snapshot(harness: &GameHarness<TemplateGame>) -> (u64, u64, u64, u64) {
    let snapshot = harness
        .audio()
        .song_snapshot()
        .expect("a song is in the slot")
        .conductor;
    (
        snapshot.blocks_rendered,
        snapshot.reconstructions,
        snapshot.accepted_triggers,
        snapshot.live_sources,
    )
}

fn settle(harness: &mut GameHarness<TemplateGame>) {
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(3));
        harness.step(FRAME, &[]);
    }
}

fn poll(
    harness: &mut GameHarness<TemplateGame>,
    limit: Duration,
    what: &str,
    done: impl Fn(&GameHarness<TemplateGame>) -> bool,
) {
    let started = Instant::now();
    while !done(harness) {
        assert!(started.elapsed() < limit, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(3));
        harness.step(FRAME, &[]);
    }
}

fn press_and_release(harness: &mut GameHarness<TemplateGame>, key: KeyCode) {
    harness.step(FRAME, &[InputEvent::KeyPressed(key)]);
    harness.step(FRAME, &[InputEvent::KeyReleased(key)]);
}

fn beats_into_song(harness: &GameHarness<TemplateGame>) -> u64 {
    harness.audio().song_position().expect("song playing").beat
}

#[test]
fn the_song_plays_after_init_and_a_match_start_requests_or_seeks_to_the_top() {
    let mut harness = title_harness();
    let own = format!("{}/{SONG_PATH}", asset_base().display());
    assert!(!harness.game().music.game.song_failed());
    assert_eq!(harness.audio().song_label(), Some(own.as_str()));

    let (before_blocks, _, _, _) = conductor_snapshot(&harness);
    settle(&mut harness);
    let (after_blocks, _, _, _) = conductor_snapshot(&harness);
    assert!(after_blocks > before_blocks, "the virtual clock renders the song");

    harness.audio_mut().stop_song();
    harness.context(|game, ctx| game.start_game(ctx));
    assert_eq!(
        harness.audio().song_label(),
        Some(own.as_str()),
        "an empty slot is requested again on match start"
    );

    poll(&mut harness, DRAINED, "the song past its first beat", |candidate| {
        beats_into_song(candidate) >= 1
    });
    let (_, seeks_before, _, _) = conductor_snapshot(&harness);
    harness.context(|game, ctx| game.start_game(ctx));
    settle(&mut harness);
    let (_, seeks_after, _, _) = conductor_snapshot(&harness);
    assert_eq!(seeks_after, seeks_before + 1, "start_game seeks the slot back to the top");
    let position = harness.audio().song_position().expect("song playing");
    assert_eq!(position.bar, 0, "a restarted match begins in bar 0");
}

#[test]
fn banking_a_coin_triggers_the_coin_binding_and_the_conductor_accepts_it() {
    let mut harness = playing_harness();
    settle(&mut harness);
    let (_, _, accepted_before, live_before) = conductor_snapshot(&harness);
    let coin_entity = harness.game().coin.expect("the shipped scene has a Coin");

    harness.context(|game, context| {
        let player = context
            .world
            .entity_ids()
            .find(|entity| context.world.get::<Name>(*entity).is_some_and(|name| name.as_str() == "Player"))
            .expect("the shipped scene has a Player");
        let coin = game.coin.expect("Coin entity");
        let overlap = context
            .world
            .get::<Transform2D>(coin)
            .expect("Coin transform")
            .position;
        context
            .world
            .get_mut::<Transform2D>(player)
            .expect("Player transform")
            .position = overlap;
    });

    let mut triggered_coin = false;
    for _ in 0..10 {
        harness.step(FRAME, &[]);
        if harness.game().music.counts.coins == 1 {
            triggered_coin = harness.game().music.triggered.contains(&"coin");
            break;
        }
    }
    assert_eq!(harness.game().music.counts.coins, 1, "banking one coin counts one cue");
    assert!(triggered_coin, "banking a coin triggered the coin binding");
    assert!(
        harness.sound_sources().source_of(coin_entity).is_some(),
        "the Coin entity owns an active sound source"
    );

    poll(&mut harness, DRAINED, "the conductor accepts the coin trigger", |candidate| {
        let (_, _, accepted_now, live_now) = conductor_snapshot(candidate);
        accepted_now == accepted_before + 1 && live_now == live_before + 1
    });
}

#[test]
fn the_pause_state_jams_one_unit_per_move_and_nothing_on_open_or_resume() {
    let mut harness = playing_harness();
    let jams = |candidate: &GameHarness<TemplateGame>| candidate.game().music.game.jam_units();

    harness.step(
        FRAME,
        &[InputEvent::KeyPressed(KeyCode::Escape), InputEvent::KeyPressed(KeyCode::KeyW)],
    );
    harness.step(
        FRAME,
        &[InputEvent::KeyReleased(KeyCode::Escape), InputEvent::KeyReleased(KeyCode::KeyW)],
    );
    assert!(harness.game().pause.is_active());
    assert_eq!(jams(&harness), 0, "the opening frame jams nothing");

    let (_, _, accepted_before, _) = conductor_snapshot(&harness);
    harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::KeyS)]);
    assert_eq!(jams(&harness), 1, "one Up/Down move jams one unit");
    assert_eq!(harness.game().music.triggered, ["menu"]);
    harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::KeyS)]);
    assert!(harness.game().music.triggered.is_empty());
    poll(&mut harness, DRAINED, "the conductor accepts the menu jam", |candidate| {
        let (_, _, accepted_now, _) = conductor_snapshot(candidate);
        accepted_now == accepted_before + 1
    });

    press_and_release(&mut harness, KeyCode::Escape);
    assert!(!harness.game().pause.is_active());
    assert_eq!(jams(&harness), 1, "resuming jams nothing");

    harness.step(
        FRAME,
        &[InputEvent::KeyPressed(KeyCode::Escape), InputEvent::KeyPressed(KeyCode::KeyS)],
    );
    harness.step(
        FRAME,
        &[InputEvent::KeyReleased(KeyCode::Escape), InputEvent::KeyReleased(KeyCode::KeyS)],
    );
    assert!(harness.game().pause.is_active());
    assert_eq!(jams(&harness), 1, "re-entering pause jams nothing on the opening frame");
}

#[test]
fn a_beat_ripples_the_grid_while_playing_and_never_while_paused() {
    let mut harness = playing_harness();
    poll(&mut harness, DRAINED, "first beat pulse while playing", |candidate| {
        candidate.game().music.game.pulsed() > 0
    });

    press_and_release(&mut harness, KeyCode::Escape);
    assert!(harness.game().pause.is_active());
    let pulsed_at_pause = harness.game().music.game.pulsed();
    let beat_at_pause = beats_into_song(&harness);

    poll(&mut harness, DRAINED, "two beats crossed while paused", |candidate| {
        assert_eq!(
            candidate.game().music.game.pulsed(),
            pulsed_at_pause,
            "the frozen grid never pulses while paused"
        );
        beats_into_song(candidate) >= beat_at_pause + 2
    });
}

#[test]
fn screen_shake_off_leaves_the_grid_unrippled_on_a_beat() {
    let mut harness = playing_harness();
    harness.context(|_, ctx| ctx.settings.set_screen_shake(ScreenShakeLevel::Off));
    let still = harness.game().grid.as_ref().expect("init builds the grid").total_energy();
    poll(&mut harness, DRAINED, "a beat with the shake off", |candidate| candidate.game().music.game.pulsed() > 0);
    let pulsed = harness.game().grid.as_ref().expect("the grid").total_energy();
    assert!((pulsed - still).abs() < 1e-3, "energy went from {still} to {pulsed}");
}

#[cfg(unix)]
struct AssetsWithoutBank {
    root: PathBuf,
}

#[cfg(unix)]
impl AssetsWithoutBank {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("game-template-no-bank-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let assets = root.join("assets");
        std::fs::create_dir_all(assets.join("ai")).expect("scratch asset dir");
        for directory in ["fonts", "scenes", "scripts", "sprites", "ai/music"] {
            std::os::unix::fs::symlink(asset_base().join(directory), assets.join(directory))
                .expect("symlink template asset dir");
        }
        Self { root }
    }
}

#[cfg(unix)]
impl Drop for AssetsWithoutBank {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

#[cfg(unix)]
#[test]
fn without_its_bank_the_game_runs_silent_and_counts_refused_triggers() {
    let scratch = AssetsWithoutBank::new();
    let assets = scratch.root.join("assets");
    let config = crate::game_config(assets.to_str().expect("UTF-8"));
    let mut harness = GameHarness::new(TemplateGame::default(), config);
    harness.step(FRAME, &[]);

    assert!(harness.game().music.game.song_failed(), "missing bank fails song load");
    assert_eq!(harness.game().music.game.failures(), 1);
    assert_eq!(harness.audio().song_label(), None);

    harness.context(|game, ctx| game.start_game(ctx));
    assert_eq!(harness.game().music.game.failures(), 2);

    let refused_before = harness.sound_sources().refused_triggers();
    press_and_release(&mut harness, KeyCode::Escape);
    assert!(harness.game().pause.is_active());
    harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::KeyS)]);
    assert_eq!(harness.game().music.triggered, ["menu"]);
    harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::KeyS)]);
    assert_eq!(
        harness.sound_sources().refused_triggers(),
        refused_before + 1,
        "triggers without a loaded song are refused and counted"
    );
}
