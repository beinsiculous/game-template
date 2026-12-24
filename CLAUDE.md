# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
cargo run                       # play the game
cargo run --features editor     # run the game inside the engine's scene editor
cargo test                      # the headless suite
cargo test --features editor    # adds the four tests that instantiate the scene
cargo clippy --all-targets      # must be clean, with and without the feature
```

The game depends on the `insiculous_2d` engine by relative path
(`../../insiculous_2d/crates/engine_core`); both checkouts must sit side by side or
nothing builds. Engine crates used: `engine_core` (always) and `editor_integration`
(only behind the `editor` feature, and only for its headless texture resolver in tests).

## Architecture

**The gameplay is data, not Rust.** `assets/scenes/main.scene.ron` spawns everything and
`assets/scripts/{player,coin}.rhai` moves it; `src/` only loads the scene, steps the
engine's script runner, and puts a menu and a coin counter around the result. That is the
whole design: a project exported from the Web Playground unzips over this tree and runs,
because nothing in the crate knows a scene's name or an entity's job.

**Nothing names a scene file.** `spawning::spawn_scene` loads whatever
`SceneLoader::first_scene_in(&base.join("scenes"))` returns — the first `.ron` in sorted
order. An export carries its own scene name, so a hard-coded `main.scene.ron` would crash
at `init` on the very drop-in the README promises.

**The game steps the runner around the optional physics step.**
`gameplay::update_playing` follows the engine's `docs/SCRIPTING.md` § "Running scripts outside
the editor". A scene that declares physics steps it between `early_update` and `update`, so
scripts receive the current frame's collision events. Without a physics block, both callbacks
still run, using transform-only movement and an empty collision list.

**Scripts own the state; Rust reads it.** The coin count lives on the engine's `Blackboard`
under `"coins"`, written by `coin.rhai`. `gameplay::current_coins` reads it and treats an
absent key as zero, so an exported project that has no coin at all runs without complaint.
`Blackboard` and `ScriptValue` come from `engine_core::prelude` — a game talks to
`engine_core` and nothing else.

**The coin's body type is load-bearing.** Rapier reports no intersection between two
non-dynamic bodies, so the Coin is a `Dynamic` body with `gravity_scale: 0.0` carrying a
sensor collider, touched by the `Kinematic` Player. A kinematic sensor would fire nothing
and the count would never move; `a_player_sitting_on_the_coin_banks_it` in
`src/scene_tests.rs` is the guard.

**Coordinate and scale conventions (the main trap):** world origin is screen center, the
window is 800×600, the renderer multiplies `Transform2D.scale` by `RENDER_UNIT = 80.0` to
get pixel size, and **collider shapes use absolute pixels and ignore scale entirely**.
Sprites and colliders are sized through different paths and can silently diverge.

**Chaos modes** (Normal / Insane / Ridiculous / Insiculous) all exist, and the only thing
that differs between them is the particle multiplier the engine's `ChaosTheme` carries.
Giving each mode a meaning of its own is the README's first exercise — and the line where a
template stops being a template.

## Touch

`with_touch_controls` in `lib.rs` is the whole declaration: a layout and the names of its buttons,
which press the `GameAction`s the game already reads. The engine draws them, keeps the picture
whole beside them, and turns a tap into a click. Three habits keep the rest right: menus take
`ctx.touch.menu_scale` (`MenuPanel::scaled`, `title_layout`), text that names a key goes through
`ctx.touch.wording` or `ctx.touch.label`, and `src/touch_tests.rs` plays a match by touch, on a
phone held each way. `insiculous_2d/docs/MOBILE.md` has the rest, native apps included.

## Music

`src/music.rs` wraps `engine_core::prelude::GameMusic`: it requests the fixture song
(`assets/ai/music/ai_template.mid` + `.mid.ron` sidecar, backed by the generated sine bank
`assets/soundfonts/sine.sf2`) at `init`, re-aims the slot via `restart` in `start_game`,
triggers `"coin"` on the `Coin` entity's source when a coin is banked, jams `"menu"` on
Up/Down moves on the pause menu (`follow_pause`, silent while Settings is open), pulses the grid on crossed bars/beats while
playing, and emits telemetry every five seconds (`GAME_TEMPLATE_TELEMETRY=1` natively or
`?telemetry=1` on the web). `scripts/prepare_soundfont.sh` wraps the engine's
`scripts/prepare_game_soundfont.sh` with a 4 MiB cap for building a FluidR3 GM subset bank
when replacing the sine fixture.

## Settings and pause

Escape opens the engine's `PauseMenu`, with the shared `SettingsMenu` in it; the title's Settings
row opens the same menu. Both are built from `settings_descriptor()` in `menu.rs`, which names what
each `GameAction` does: list the actions your scripts read. `main.rs` and the non-editor half of
`web_entry.rs` name the studio slot and this game's own slot. The title row answers to this
machine's devices only, never to a Party Room guest. A shake of your own multiplies by
`ctx.settings.screen_shake_multiplier()`, as the beat's ripple in `music.rs` does.
`settings_tests.rs` holds all of it.

## What to keep when you fork this

Rename the package, the config title, `SETTINGS_SLUG`, the four constants in `src/web_entry.rs`,
`project.ron`'s slug and title, and the save file names. Keep the scene discovery and the
runner block: those are what make the browser and the desktop the same game.
