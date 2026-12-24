#!/usr/bin/env bash
# Seeds e2e/fixtures/db/swiss-manager.db — a deterministic mock tournament
# (10 players, 2 completed rounds, round-3 pairings pending). Uses the
# builtin pairing engine so no external bbpPairings/JaVaFo install is needed.
#
# Requires the swiss-cli binary: `cargo build -p swiss-cli` from the repo
# root (uses target/debug/swiss-manager).
set -euo pipefail

APP_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_ROOT="$(cd "$APP_DIR/../../../.." && pwd)"
CLI="$REPO_ROOT/target/debug/swiss-manager"
DB_DIR="$APP_DIR/e2e/fixtures/db"
DB="$DB_DIR/swiss-manager.db"

if [[ ! -x "$CLI" ]]; then
    echo "error: $CLI not found — run 'cargo build -p swiss-cli' first" >&2
    exit 1
fi

mkdir -p "$DB_DIR"
rm -f "$DB"

"$CLI" --db "$DB" new "Mock Open Swiss" --rounds 7 --format swiss \
    --city "Mock City" --federation SUI \
    --chief-arbiter "A. Arbiter" --deputy-arbiter "B. Deputy" \
    --time-control "90min+30s" >/dev/null

add() { "$CLI" --db "$DB" add 1 "$1" --title "$2" --rating "$3" --federation SUI >/dev/null; }
add "Mock Alpha"   GM 2650
add "Mock Bravo"   IM 2540
add "Mock Charlie" FM 2480
add "Mock Delta"   IM 2410
add "Mock Echo"    WGM 2380
add "Mock Foxtrot" CM 2300
add "Mock Golf"    FM 2240
add "Mock Hotel"   WIM 2180
add "Mock India"   CM 2120
add "Mock Juliett" FM 2050

# Pair a round, then record a deterministic score pattern (1 / 0.5 / 0)
# against whatever pairings the engine produced.
play_round() {
    local round="$1"
    local i=0
    local scores=(1 0.5 0)
    "$CLI" --db "$DB" pair 1 --engine builtin | grep " vs " | while read -r line; do
        local white="${line%% vs *}"
        local black="${line##* vs }"
        local score="${scores[$((i % 3))]}"
        "$CLI" --db "$DB" result 1 "$round" "$white" "$black" "$score" >/dev/null
        i=$((i + 1))
    done
}

play_round 1
play_round 2

echo "seeded $DB"
