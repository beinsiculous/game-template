//! The template game's music over `engine_core::prelude::GameMusic`.
//!
//! Ships with the engine's licensed one-bar demo song (`assets/ai/music/ai_template.mid`)
//! and sine bank (`assets/soundfonts/sine.sf2`), wired to two moments: banking a coin
//! triggers `"coin"` on the coin's source, and moving in the pause screen jams `"menu"`
//! on the menu source. Every running gameplay frame pulses the spring-mass backdrop grid
//! on bar lines and beats.

use engine_core::prelude::*;

/// The song under the asset base: the engine's licensed fixture song, under `ai/music`
/// until replaced with an original arrangement.
pub(crate) const SONG_PATH: &str = "ai/music/ai_template.mid";
pub(crate) const COIN_BINDING: &str = "coin";
pub(crate) const MENU_BINDING: &str = "menu";

const BEAT_PULSE_STRENGTH: f32 = 220.0;
const BEAT_PULSE_RADIUS: f32 = 140.0;
const BEAT_PULSE_FRACTION: f32 = 0.25;

/// Counts sent by the game itself beside the conductor's counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct MusicCounts {
    pub(crate) coins: u64,
}

/// Music state and trigger helpers for `TemplateGame`.
#[derive(Debug, Clone)]
pub(crate) struct Music {
    pub(crate) game: GameMusic,
    pub(crate) counts: MusicCounts,
    #[cfg(test)]
    pub(crate) triggered: Vec<&'static str>,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            game: GameMusic::new(SONG_PATH, "game template", "GAME_TEMPLATE_TELEMETRY"),
            counts: MusicCounts::default(),
            #[cfg(test)]
            triggered: Vec::new(),
        }
    }
}

impl Music {
    /// Request the song at `init`; on the web it waits for the first gesture.
    pub(crate) fn start(&mut self, ctx: &mut GameContext) {
        self.game.start(ctx);
    }

    /// Re-aim the music slot at match start using the engine's identity rule.
    pub(crate) fn restart(&mut self, ctx: &mut GameContext) {
        self.game.restart(ctx);
    }

    /// Trigger the `"coin"` binding when a coin is banked, on the Coin entity's source
    /// when present or the game source if an export has no Coin entity.
    pub(crate) fn coin(&mut self, ctx: &mut GameContext, coin: Option<EntityId>) {
        self.counts.coins += 1;
        #[cfg(test)]
        self.triggered.push(COIN_BINDING);
        let source = coin
            .map(|entity| ctx.sources.entity(entity))
            .unwrap_or_else(|| ctx.sources.game());
        ctx.sources.trigger(ctx.audio, COIN_BINDING, source);
    }

    /// Forward live pause state so Up/Down moves in the pause overlay jam `"menu"`.
    pub(crate) fn follow_pause(&mut self, ctx: &mut GameContext, paused: bool) {
        if self.game.follow_pause(ctx, paused, MENU_BINDING) {
            #[cfg(test)]
            self.triggered.push(MENU_BINDING);
        }
    }

    /// Pulse the backdrop grid on crossed bar lines and beats while gameplay is active.
    pub(crate) fn pulse(&mut self, ctx: &mut GameContext, grid: Option<&mut GridMesh>, anchor: Vec2) {
        let strength = match self.game.beat_pulse(ctx) {
            Some(BeatPulse::Bar) => BEAT_PULSE_STRENGTH,
            Some(BeatPulse::Beat) => BEAT_PULSE_STRENGTH * BEAT_PULSE_FRACTION,
            None => return,
        };
        if let Some(grid) = grid {
            grid.apply_impulse(&GridImpulse::Radial {
                position: anchor,
                strength: strength * ctx.settings.screen_shake_multiplier(),
                radius: BEAT_PULSE_RADIUS,
                attractive: false,
            });
        }
    }

    /// Advance `GameMusic`'s frame ring, telemetry timer, and refusal checks.
    pub(crate) fn update(&mut self, ctx: &mut GameContext) {
        #[cfg(test)]
        self.triggered.clear();
        let (counts, jam_units, pulsed) = (self.counts, self.game.jam_units(), self.game.pulsed());
        self.game.update(ctx, || {
            format!(
                "coins={} jam_units={jam_units} pulsed={pulsed}",
                counts.coins
            )
        });
    }
}
