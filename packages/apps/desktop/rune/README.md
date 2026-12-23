# OpenSwissManager (Rune)

Native desktop Swiss-system tournament manager — the classic
[swiss-manager.at](https://swiss-manager.at) workflow as a single native
Rust binary, built with [Rune](https://github.com/anomalyco/rune) +
`rune-kit` on top of `swiss-core`. No webview, no JavaScript.

## Features

- **Tournament list** — dense table of all tournaments with format, round
  progress, and player counts; create Swiss, round-robin, single-elimination
  or double-round-robin tournaments in two fields
- **Players grid** — Nr / Name / Title / Rating / Federation, rapid entry
  row with submit-on-Enter, withdraw/re-enter
- **Pairings grid with keyboard-first result entry** — the signature
  Swiss-Manager workflow: the cursor sits on the next unfinished board,
  `1` = white wins, `0` = black wins, `5`/`D` = draw, `↑`/`↓` move between
  boards, entry auto-advances. Mouse users click the `1:0` / `½:½` / `0:1`
  buttons on each row
- **Round navigation** — numbered round strip, pair the next round once the
  active round is complete (exact FIDE Dutch pairing through the managed
  bbpPairings engine when installed, deterministic built-in otherwise)
- **Standings grid** — rank, P/W/D/L, points, Buchholz, Sonneborn-Berger,
  progress — the full configurable tiebreak catalogue of `swiss-core`
- Light classic theme by default; dark follows the system appearance

## Usage

```sh
cargo run -p swiss-manager-rune        # from the repository root
```

Data persists in the platform data directory
(`~/Library/Application Support/OpenSwissManager/swiss-manager.db` on macOS),
shared schema with the `swiss-manager` CLI — tournaments created in one are
visible in the other when pointed at the same database file.

## Layout

- `src/main.rs` — `AppSpec` wiring, global keyboard-first entry handler
- `src/state.rs` — the one `State`: store handle, cached snapshots, inputs
- `src/data.rs` — all store mutations and snapshot reloading
- `src/theme.rs` — classic swiss-manager.at palette through rune-kit
- `src/views/` — tournament list, workspace shell (menu strip), players,
  pairings, standings grids
