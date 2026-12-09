#!/usr/bin/env bash
# Build a FluidR3 GM subset bank in assets/soundfonts/ and its LICENSE through the
# engine's scripts/prepare_game_soundfont.sh.
#
# Usage: scripts/prepare_soundfont.sh [--bank path/to/FluidR3_GM.sf2]
#   The engine's script documents the fetch, the sha256 check and the 4 MiB cap.
#
# The shipped template uses the generated sine bank (assets/soundfonts/sine.sf2) so a
# fresh clone works with no download. When replacing the template's song with a General
# MIDI arrangement, update the stem and bank:program presets below and run this script.
set -euo pipefail

GAME_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ENGINE_DIR="$(cd "$GAME_DIR/../../insiculous_2d" && pwd)"
OUTPUT_DIR="$GAME_DIR/assets/soundfonts"

exec "$ENGINE_DIR/scripts/prepare_game_soundfont.sh" "$@" --max-mib 4 "$OUTPUT_DIR" template 0:0
