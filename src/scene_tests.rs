//! Headless tests over the assets, which is where this game's behaviour lives.
//!
//! The base is `CARGO_MANIFEST_DIR`-anchored because the engine's games gate
//! runs `cargo test` from the engine root, where a relative base finds
//! nothing.
//!
//! The two tests that instantiate the scene need a texture resolver, and the
//! headless one lives in `editor_integration` — so they run behind the
//! `editor` feature, which the games gate exercises.

use engine_core::prelude::*;

fn asset_base() -> String {
    format!("{}/assets", env!("CARGO_MANIFEST_DIR"))
}

fn scene_path() -> std::path::PathBuf {
    let scenes = std::path::Path::new(&asset_base()).join("scenes");
    SceneLoader::first_scene_in(&scenes).expect("the crate ships a scene")
}

#[test]
fn the_shipped_scene_is_found_by_discovery_and_parses() {
    // Discovery, not a hard-coded name: this is the call an exported project
    // with its own scene name relies on.
    let path = scene_path();
    let data = SceneLoader::load_from_file(&path).expect("the scene parses");
    assert_eq!(data.name, "Game Template");
}

#[test]
fn every_shipped_script_passes_the_engine_check() {
    let scripts_dir = std::path::Path::new(&asset_base()).join("scripts");
    let mut checked = 0;
    for entry in std::fs::read_dir(&scripts_dir).expect("scripts dir exists") {
        let path = entry.expect("readable entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rhai") {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("script is readable");
        engine_core::scripting::check_source(&source)
            .unwrap_or_else(|error| panic!("{} is rejected: {error}", path.display()));
        checked += 1;
    }
    assert_eq!(checked, 2, "player.rhai and coin.rhai are the shipped scripts");
}

#[test]
fn either_keyboard_layout_moves_the_player_at_the_same_speed() {
    use engine_core::test_support::{GameHarness, InputEvent};

    let movement_keys: &[&[KeyCode]] = &[
        &[KeyCode::KeyD, KeyCode::KeyW],
        &[KeyCode::ArrowRight, KeyCode::ArrowUp],
        &[
            KeyCode::KeyD,
            KeyCode::KeyW,
            KeyCode::ArrowRight,
            KeyCode::ArrowUp,
        ],
    ];
    for &keys in movement_keys {
        let game = crate::TemplateGame {
            state: crate::types::GameState::Playing,
            ..Default::default()
        };
        let mut harness = GameHarness::new(game, crate::game_config(&asset_base()));
        harness.steps(2, 1.0 / 60.0);
        let player = harness.context(|_, context| {
            context
                .world
                .entities()
                .into_iter()
                .find(|entity| {
                    context.world.get::<Name>(*entity).is_some_and(|name| name.as_str() == "Player")
                })
                .expect("the shipped scene has a Player")
        });
        let position = |world: &World| world.get::<Transform2D>(player).expect("Player transform").position;
        let before = position(harness.world());
        let events: Vec<_> = keys.iter().copied().map(InputEvent::KeyPressed).collect();
        harness.step(1.0 / 60.0, &events);
        harness.context(|_, context| {
            assert!(context.scripts.errors().is_empty(), "{:?}", context.scripts.errors());
        });

        let movement = position(harness.world()) - before;
        assert!(
            movement.abs_diff_eq(Vec2::splat(5.0), 0.001),
            "{keys:?} moved the Player by {movement:?}"
        );
    }
}

#[test]
fn an_export_without_physics_runs_scripts_without_reporting_contacts() {
    use engine_core::test_support::{GameHarness, InputEvent};
    use std::fs;

    let export = std::env::temp_dir().join(format!("template-without-physics-{}", std::process::id()));
    for directory in ["scenes", "scripts", "sprites"] {
        fs::create_dir_all(export.join(directory)).expect("export asset directory");
    }
    let mut scene = SceneLoader::load_from_file(scene_path()).expect("the scene parses");
    scene.physics = None;
    let exported_scene = export.join("scenes/export.scene.ron");
    engine_core::save_scene_to_file(&scene, &exported_scene).expect("save the export without physics");
    assert!(SceneLoader::load_from_file(&exported_scene)
        .expect("the export parses")
        .physics
        .is_none());
    for asset in ["scripts/player.rhai", "sprites/ball_8px.png"] {
        fs::copy(std::path::Path::new(&asset_base()).join(asset), export.join(asset))
            .expect("copy the template asset");
    }
    fs::write(
        export.join("scripts/coin.rhai"),
        r#"
            fn update(me, view, params, cmd, dt) {
                cmd.set_blackboard_int("updated", 1);
                if view.has_collision_started(me, "Player") {
                    cmd.set_blackboard_int("coins", 1);
                }
            }
        "#,
    )
    .expect("write the collision probe");

    let game = crate::TemplateGame {
        state: crate::types::GameState::Playing,
        ..Default::default()
    };
    let mut harness = GameHarness::new(game, crate::game_config(export.to_str().expect("export path")));
    let (player, overlap) = harness.context(|game, context| {
        let player = context
            .world
            .entity_ids()
            .find(|entity| context.world.get::<Name>(*entity).is_some_and(|name| name.as_str() == "Player"))
            .expect("the export has a Player");
        let coin = game.coin.expect("the export has a Coin");
        let overlap = context.world.get::<Transform2D>(coin).expect("Coin transform").position;
        context
            .world
            .get_mut::<Transform2D>(player)
            .expect("Player transform")
            .position = overlap;
        (player, overlap)
    });
    harness.steps(5, 1.0 / 60.0);
    harness.step(1.0 / 60.0, &[InputEvent::KeyPressed(KeyCode::ArrowUp)]);
    fs::remove_dir_all(export).expect("remove the test export");
    harness.context(|_, context| {
        assert!(context.scripts.errors().is_empty(), "{:?}", context.scripts.errors());
    });

    let world = harness.world();
    assert_eq!(crate::gameplay::current_coins(world), 0);
    let blackboard = world.resource::<Blackboard>().expect("script blackboard");
    assert_eq!(blackboard.get("updated"), Some(&ScriptValue::I32(1)));
    let moved = world.get::<Transform2D>(player).expect("Player transform").position;
    assert_eq!(moved, overlap + Vec2::new(0.0, 5.0));
}

#[cfg(feature = "editor")]
#[test]
fn the_scene_instantiates_the_entities_the_readme_lists() {
    use editor_integration::HeadlessAssets;
    use engine_core::prelude::World;

    let data = SceneLoader::load_from_file(scene_path()).expect("the scene parses");
    let mut world = World::new();
    let mut assets = HeadlessAssets::new();
    let instance =
        SceneLoader::instantiate(&data, &mut world, &mut assets).expect("the scene instantiates");

    let mut names: Vec<&str> = instance.named_entities.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "Background",
            "Bottom Wall",
            "Camera",
            "Coin",
            "Left Wall",
            "Player",
            "Right Wall",
            "Top Wall",
        ]
    );
    assert!(instance.load_warnings.is_empty(), "{:?}", instance.load_warnings);
}

#[cfg(feature = "editor")]
#[test]
fn ten_frames_of_the_runner_leave_the_player_in_bounds_and_the_scripts_quiet() {
    use editor_integration::HeadlessAssets;
    use engine_core::prelude::World;
    use engine_core::ScriptRunner;

    let data = SceneLoader::load_from_file(scene_path()).expect("the scene parses");
    let mut world = World::new();
    let mut assets = HeadlessAssets::new();
    let instance =
        SceneLoader::instantiate(&data, &mut world, &mut assets).expect("the scene instantiates");
    let player = instance.named_entities["Player"];

    let mut runner = ScriptRunner::new();
    runner.reset(&mut world, &asset_base());

    let settings = instance.physics.as_ref().expect("the shipped scene declares physics");
    let mut physics = crate::spawning::physics_for(settings);
    // `InputHandler` is not in the prelude and the template depends on
    // `engine_core` alone; inference from the runner's signature names it.
    let input = Default::default();
    let players = InputSettings::default();
    let delta_time = 1.0 / 60.0;

    for _ in 0..10 {
        runner.early_update(&mut world, &input, &players, delta_time, Some(&mut physics));
        physics.update(&mut world, delta_time);
        let collisions = physics.take_collision_events();
        runner.update(
            &mut world,
            &input,
            &players,
            delta_time,
            &collisions,
            Some(&mut physics),
        );
    }

    let position = world.get::<Transform2D>(player).expect("the player has a transform").position;
    assert!(position.x.abs() <= 370.0, "player left its x bound: {position:?}");
    assert!(position.y.abs() <= 270.0, "player left its y bound: {position:?}");
    assert!(runner.errors().is_empty(), "{:?}", runner.errors());
}

/// The coin's body type is load-bearing, not decoration: rapier reports no
/// intersection between two non-dynamic bodies, so a kinematic sensor coin
/// touched by the kinematic Player would fire nothing and the count would
/// never move. This is the pair the whole template rests on.
#[cfg(feature = "editor")]
#[test]
fn a_player_sitting_on_the_coin_banks_it() {
    use editor_integration::HeadlessAssets;
    use engine_core::prelude::World;
    use engine_core::ScriptRunner;

    let data = SceneLoader::load_from_file(scene_path()).expect("the scene parses");
    let mut world = World::new();
    let mut assets = HeadlessAssets::new();
    let instance =
        SceneLoader::instantiate(&data, &mut world, &mut assets).expect("the scene instantiates");
    let player = instance.named_entities["Player"];
    let coin = instance.named_entities["Coin"];

    let coin_position = world.get::<Transform2D>(coin).expect("the coin has a transform").position;
    world
        .get_mut::<Transform2D>(player)
        .expect("the player has a transform")
        .position = coin_position;

    let mut runner = ScriptRunner::new();
    runner.reset(&mut world, &asset_base());

    let settings = instance.physics.as_ref().expect("the shipped scene declares physics");
    let mut physics = crate::spawning::physics_for(settings);
    let input = Default::default();
    let players = InputSettings::default();
    let delta_time = 1.0 / 60.0;

    for _ in 0..5 {
        runner.early_update(&mut world, &input, &players, delta_time, Some(&mut physics));
        physics.update(&mut world, delta_time);
        let collisions = physics.take_collision_events();
        runner.update(
            &mut world,
            &input,
            &players,
            delta_time,
            &collisions,
            Some(&mut physics),
        );
    }

    let blackboard = world.resource::<Blackboard>().expect("the runner installs a blackboard");
    assert_eq!(blackboard.get("coins"), Some(&ScriptValue::I32(1)));
    // Banked coin number 1 hops to spot 1, the opposite corner in x.
    let moved = world.get::<Transform2D>(coin).expect("the coin has a transform").position;
    assert_eq!(moved, Vec2::new(-200.0, 150.0));
    assert!(runner.errors().is_empty(), "{:?}", runner.errors());
}

/// An exported scene brings its own physics block, and the desktop must obey
/// it as the playground does: a scene that declares gravity falls here too.
/// The shipped scene declares zero gravity, so the movement and coin tests
/// alone cannot tell whether the helper honors a different gravity setting.
#[test]
fn a_scene_that_declares_gravity_falls_on_the_desktop_too() {
    let declared = PhysicsSettings { gravity: (0.0, -980.0), pixels_per_meter: 100.0, timestep: 1.0 / 60.0 };
    let mut physics = crate::spawning::physics_for(&declared);
    let mut world = World::new();
    let body = world.create_entity();
    world.add_component(&body, Transform2D::new(Vec2::ZERO)).expect("transform");
    world.add_component(&body, RigidBody::new_dynamic()).expect("body");
    world
        .add_component(&body, Collider::new(ColliderShape::Circle { radius: 5.0 }))
        .expect("collider");

    for _ in 0..30 {
        physics.update(&mut world, 1.0 / 60.0);
    }

    let fallen = world.get::<Transform2D>(body).expect("transform").position;
    assert!(fallen.y < -1.0, "a dynamic body under declared gravity fell: {fallen:?}");
}
