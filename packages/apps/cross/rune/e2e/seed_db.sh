#!/usr/bin/env bash
# Seeds e2e/fixtures/db/swiss-manager.db — a deterministic mock tournament
# (20 players, 2 completed rounds, round-3 pairings pending). Uses the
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

add() { "$CLI" --db "$DB" add 1 "$1" --title "$2" --rating "$3" --federation "$4" >/dev/null; }

players=(
    "Mock Alpha|GM|2650|SUI"
    "Mock Bravo|IM|2540|GER"
    "Mock Kilo|IM|2490|HUN"
    "Mock Charlie|FM|2480|FRA"
    "Mock Delta|IM|2410|NED"
    "Mock Echo|WGM|2380|SUI"
    "Mock Lima|WGM|2360|SUI"
    "Mock Foxtrot|CM|2300|ENG"
    "Mock Mike|FM|2280|GER"
    "Mock Golf|FM|2240|NOR"
    "Mock November|CM|2210|FRA"
    "Mock Hotel|WIM|2180|SWE"
    "Mock Oscar|IM|2160|NED"
    "Mock India|CM|2120|DEN"
    "Mock Papa|WIM|2100|ENG"
    "Mock Juliett|FM|2050|CRO"
    "Mock Quebec|FM|2040|NOR"
    "Mock Romeo|CM|1980|SWE"
    "Mock Sierra|WIM|1940|DEN"
    "Mock Tango|FM|1900|CRO"
)
for player in "${players[@]}"; do
    IFS='|' read -r name title rating federation <<<"$player"
    add "$name" "$title" "$rating" "$federation"
done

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
