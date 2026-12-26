# OpenSwissManager (Rune)

Native desktop Swiss-system tournament manager — the classic
[swiss-manager.at](https://swiss-manager.at) workflow as a single native
Rust binary, built with [Rune](https://github.com/anomalyco/rune) +
`rune-kit` on top of `swiss-core`. No webview, no JavaScript.

## In use

![OpenSwissManager workflow: open a tournament, pair a round, enter results, and review standings, projector mode, and reports](e2e/screenshots/workflow.gif)

The animation is a deterministic headless capture against the mock fixture in
`e2e/fixtures/db/`; regenerate it and the stills below with
`python3 e2e/capture.py` after `cargo build` (GIF encoding requires `ffmpeg`).

## Screenshots

| Tournaments                                                               | Players                                                            | Pairings                                                             |
| ------------------------------------------------------------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------- |
| ![Tournament list, light theme](e2e/screenshots/light/01-tournaments.png) | ![Players grid, light theme](e2e/screenshots/light/02-players.png) | ![Pairings grid, light theme](e2e/screenshots/light/03-pairings.png) |

| Standings                                                              | Reports                                                                   | Projector                                                                 |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| ![Standings grid, light theme](e2e/screenshots/light/04-standings.png) | ![Reports and exports, light theme](e2e/screenshots/light/05-reports.png) | ![Projector display, light theme](e2e/screenshots/light/06-projector.png) |

<details>
<summary>Dark theme captures</summary>

| Tournaments                                                             | Players                                                          | Pairings                                                           |
| ----------------------------------------------------------------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------ |
| ![Tournament list, dark theme](e2e/screenshots/dark/01-tournaments.png) | ![Players grid, dark theme](e2e/screenshots/dark/02-players.png) | ![Pairings grid, dark theme](e2e/screenshots/dark/03-pairings.png) |

| Standings                                                            | Reports                                                                 | Projector                                                               |
| -------------------------------------------------------------------- | ----------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| ![Standings grid, dark theme](e2e/screenshots/dark/04-standings.png) | ![Reports and exports, dark theme](e2e/screenshots/dark/05-reports.png) | ![Projector display, dark theme](e2e/screenshots/dark/06-projector.png) |

</details>

## Features

- **Tournament list** — dense table of all tournaments with format, round
  progress, and player counts; create Swiss, round-robin, single-elimination
  or double-round-robin tournaments in two fields
- **Tournament deletion** — two-click confirm from the list, cascading
- **Players grid** — Nr / Name / Title / Rating / Federation, rapid entry
  row with submit-on-Enter, in-place editing (the entry row becomes a
  save/cancel editor), withdraw/re-enter
- **Pairings grid with keyboard-first result entry** — the signature
  Swiss-Manager workflow: the cursor sits on the next unfinished board,
  `1` = white wins, `0` = black wins, `5`/`D` = draw, `↑`/`↓` move between
  boards, entry auto-advances. Mouse users click the `1:0` / `½:½` / `0:1`
  buttons on each row. Finished results stay correctable — press one to
  re-open its board — and forfeits enter from the `+−`/`−+` buttons or
  shift+1/shift+0
- **Round navigation** — numbered round strip, pair the next round once the
  active round is complete (exact FIDE Dutch pairing through the managed
  bbpPairings engine when installed, deterministic built-in otherwise)
- **Round unpairing** — the latest round can be unpaired while it has no
  recorded results, rolling the tournament back for re-pairing
- **Color swap** — the `⇄` button on an unfinished board exchanges its
  colors, the standard manual pairing correction for wrong color
  allocations; locked once a result exists
- **Player substitution** — pressing a player name on an unfinished board
  arms the substitution panel; the replacement comes from the players free
  in the round (the bye player included — their bye, points and all,
  transfers to the substituted player)
- **Game notation** — the `♪` button on a finished board opens the SAN
  movetext editor, validated against the board's result before saving;
  notation lands in the PGN export
- **Requested byes** — players marked as requesting a half/full-point bye
  are excluded from the next pairing and scored the tournament's configured
  bye points automatically
- **Team competitions** — Team Swiss and Team round-robin formats with a
  configurable lineup size. Each team carries a board-ordered roster
  (add/remove/reorder members in the players list); match results are
  entered board by board on the match sheet with alternating colors, and
  the core validates lineups, board order, and the aggregate before
  anything is persisted. Reserves cycle into the per-round lineup with the
  `⇄` buttons (rating-ordered lineups are enforced), and boards record
  forfeits with the `+−`/`−+` buttons
- **Print sheets (PDF)** — pairings, round results, standings,
  starting-rank and alphabetical lists, and the round-by-round cross table
  export as fixed-width PDF printouts in the Swiss-Manager layout, written
  next to the other exports
- **chess-results.com upload** — per-tournament tournament number and
  security id plus one-click live upload of the active round's results;
  players carry their chess-results Uid through the CR-Uid column.
  Prepared initial-upload XML files publish through the same panel
- **Player import** — TRF, CSV, Swiss-Manager and chess-results XML files
  dropped into `~/Documents/OpenSwissManager/import/` bulk-register the
  player list in one click, duplicates skipped
- **Group stage** — group-stage tournaments with a configurable group
  count; players carry their group letter through the entry/edit row
- **Venue table numbers** — a first-table offset per tournament for
  multi-section halls; the pairings grid shows physical table numbers
- **Standings grid** — rank, P/W/D/L, points and the tournament's
  configured tiebreak chain as columns (the full FIDE 2026 catalogue of
  `swiss-core`, including Fore Buchholz, Koya and the performance systems)
- **Reports tab** — tournament information (city, federation, dates,
  arbiters, time control) plus one-click FIDE TRF16, PGN and Swiss-Manager
  XML exports to `~/Documents/OpenSwissManager/`
- **Projector mode** — large-type live hall display of the active round,
  scaled rendering, Escape exits
- Light classic theme by default; dark follows the system appearance

## Usage

```sh
cargo run                              # from this directory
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
- `e2e/` — deterministic mock fixture and headless screenshot/GIF capture
  pipeline
