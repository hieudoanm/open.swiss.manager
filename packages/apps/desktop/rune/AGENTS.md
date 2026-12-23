# AGENTS.md — packages/apps/desktop/rune (`swiss-manager-rune` binary)

OpenSwissManager native desktop app: the swiss-manager.at workflow — dense
data grids, keyboard-first result entry — as a single native Rust binary.
Rune + rune-kit UI (git-pinned rev `080b6271e3f0d3e15b2d7c0a718265217a6a8084`,
features `shell-layout`, `table`), `swiss-core` for all tournament logic and
SQLite persistence. No webview, no JavaScript.

## Commands

```bash
cargo run                              # the app (debug)
cargo test                             # workflow + view-tree tests
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
./package-app.sh                       # release .app + zip in target/dist/
```

The crate is standalone — intentionally excluded from the root Cargo
workspace because Rune is pinned by git revision and workspace-wide CI must
stay free of the framework build. It has its own committed `Cargo.lock`;
`-p` flags do not apply — run cargo commands from this directory.

## Conventions

- All tournament logic lives in `swiss-core` — pairing, scoring, tiebreaks,
  standings, reports. Never reimplement chess rules here; the app is a thin
  UI over `swiss_core::db::Store`.
- The UI/UX follows the original Swiss-Manager (swiss-manager.at): light
  classic theme by default (dark follows the system), dense rows
  (`views::ROW_H` = 23pt), continuous row rules, right-aligned numerics,
  menu-strip navigation (Players / Pairings / Standings / Reports). Do not
  reintroduce the Linear dark theme the sibling hardware apps use.
- Keyboard-first result entry is the signature workflow: on the pairings
  grid 1 = white wins, 0 = black wins, 5/D = draw, shift+1/shift+0 enter
  forfeits, arrows move between boards, entry auto-advances.
  `AppSpec::on_key` is the bubble-phase hook — keys a focused text input
  consumes never reach it, so the first-table input on the grid is safe.
- Results are correctable until export: pressing a finished result arms the
  board (`correcting_board`) and re-renders the entry buttons; entry
  overwrites through `record_result_with_kind`. Never block re-entry on
  `finished()`.
- Destructive actions use the arm-then-confirm pattern (`confirm_delete` /
  `confirm_unpair`), never modals. Rounds unpair only while result-less —
  `unpair_round` in core refuses once any result exists, making correction
  the single supported path from there.
- The standings grid's trailing columns are driven by the tournament's
  configured tiebreak chain (`state.tiebreaks`, aligned 1:1 with
  `Standing::tiebreak_values`) — never hardcode tiebreak columns.
- Venue table numbers are a view-layer concern: board order is the table
  order, plus a per-tournament first-table offset persisted in
  `<db-stem>.venue.txt` next to the database file — never in the swiss-core
  schema.
- Projector mode renders the workspace through `Kit::with_text_scale(1.9)`;
  grid metrics scale with `k.text_scale()` so rows stay proportional. It is
  display-only and swallows the result-entry keys while active.
- The root view keeps a 30pt spacer above all content to clear the macOS
  traffic lights — same convention as the sibling rune apps; do not remove
  or shrink it. Scrolling lives on the page-level column only: nested grow
  chains do not distribute height to inner scroll viewports in Rune.
- `state.rs` owns one `State`; views read cached snapshots, never query the
  store directly. Mutations run in `data.rs` inside event handlers on the UI
  thread and reload the affected snapshots immediately.
- Text inputs are `rune::TextEdit` models, not `String` — read/write their
  public `.text` field.
- The database lives in the platform data dir (`~/Library/Application
Support/OpenSwissManager/swiss-manager.db` on macOS); tests use
  `State::test()` backed by a temporary file whose name carries an atomic
  sequence — parallel test threads must never share a database file.
- `packaging/OpenSwissManager.icns` is generated from
  `assets/branding/svg/square.svg` at the repo root (rsvg-convert +
  iconutil); regenerate it when the brand mark changes.
- Exports write to `~/Documents/OpenSwissManager/` — predictable and outside
  the database — because Rune has no file-save dialog.
- Manual pairing corrections follow Swiss-Manager practice: color swap
  (`swiss-core`'s `swap_colors`, locked once a result exists) is the
  supported in-place edit; requested byes go through `assign_bye` before
  pairing and `remove_bye` to withdraw. Full player substitution is
  deliberately not implemented — it needs drag-and-drop-class UX.

## Validation

`cargo test`, `cargo clippy --all-targets -- -D warnings`, and
`cargo fmt -- --check` from this directory must pass. `tests/workflow.rs`
covers the arbiter workflow end-to-end through the data layer;
`tests/view.rs` covers view-tree construction for every screen in both
themes. `./package-app.sh` must produce a signed `OpenSwissManager.app`.
