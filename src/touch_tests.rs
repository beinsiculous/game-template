//! The template with fingers alone, through the engine's real frame. A copy of this file is
//! the start of a new game's own: keep it, and swap in the new game's rows.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, GameHarness, PhoneScreen};

use crate::menu::title_panel;
use crate::types::*;

const FRAME: f32 = 1.0 / 60.0;

fn player_x(harness: &GameHarness<TemplateGame>) -> f32 {
    let world = harness.world();
    let player = world
        .entities()
        .into_iter()
        .find(|&entity| world.get::<Name>(entity).is_some_and(|name| name.as_str() == "Player"))
        .expect("the scene has a Player");
    world.get::<Transform2D>(player).expect("the player has a transform").position.x
}

#[test]
fn a_run_starts_steers_pauses_and_resumes_by_touch_alone() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let config = crate::game_config(assets.to_str().expect("the asset path is UTF-8"));
    for screen in [PhoneScreen::Portrait, PhoneScreen::Landscape] {
        let mut harness = GameHarness::new(TemplateGame::default(), config.clone());
        harness.use_phone(screen);
        harness.step(FRAME, &[]);
        let play = harness.context(|_, ctx| {
            row_centre(&title_panel("", ctx.window_size, ctx.touch.menu_scale()), 0)
        });
        harness.tap_window(play);
        assert_eq!(harness.game().state, GameState::Playing, "{screen:?}");

        let from = player_x(&harness);
        let left = harness.control_for(GameAction::MoveLeft);
        harness.finger(1, TouchPhase::Started, left);
        for _ in 0..30 {
            harness.step(FRAME, &[]);
        }
        harness.finger(1, TouchPhase::Ended, left);
        assert!(player_x(&harness) < from, "{screen:?}: the pad moves the player");

        harness.tap_control(GameAction::Menu);
        assert!(harness.game().pause.is_active(), "{screen:?}: Menu pauses");
        harness.tap_control(GameAction::Menu);
        assert!(!harness.game().pause.is_active(), "{screen:?}: Menu resumes");
    }
}
