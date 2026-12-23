# AGENTS.md — packages/apps/desktop/rune (`swiss-manager-rune` binary)

OpenSwissManager native desktop app: the swiss-manager.at workflow — dense
data grids, keyboard-first result entry — as a single native Rust binary.
Rune + rune-kit UI (git-pinned rev `080b6271e3f0d3e15b2d7c0a718265217a6a8084`,
features `shell-layout`, `table`), `swiss-core` for all tournament logic and
SQLite persistence. No webview, no JavaScript.

## Commands

```bash
cargo run                                        # the app
cargo test                                       # workflow + view-tree tests
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
./package-app.sh                               # release .app + zip in target/dist/
```

## Conventions

- All tournament logic lives in `swiss-core` — pairing, scoring, tiebreaks,
  standings. Never reimplement chess rules here; the app is a thin UI over
  `swiss_core::db::Store`.
- The UI/UX follows the original Swiss-Manager (swiss-manager.at): light
  classic theme by default (dark follows the system), dense rows
  (`views::ROW_H` = 23pt), continuous row rules, monospace right-aligned
  numerics, menu-strip navigation (Players / Pairings / Standings). Do not
  reintroduce the Linear dark theme the sibling hardware apps use — the
  palette in `theme.rs` is the classic paper-and-blue look.
- Keyboard-first result entry is the signature workflow: on the pairings
  grid 1 = white wins, 0 = black wins, 5/D = draw, arrows move between
  boards, entry auto-advances to the next unfinished board. The pairings
  screen must stay free of text inputs so the global `AppSpec::on_key`
  handler never conflicts with typing.
- `state.rs` owns one `State`; views read cached snapshots, never query the
  store directly. Mutations run in `data.rs` inside event handlers on the UI
  thread (SQLite is local, queries are tiny) and reload the affected
  snapshots immediately after.
- Text inputs are `rune::TextEdit` models, not `String` — read/write their
  public `.text` field.
- The database lives in the platform data dir (`~/Library/Application
Support/OpenSwissManager/swiss-manager.db` on macOS); tests use
  `State::test()` backed by a temporary file.
- The crate is lib + bin: `src/lib.rs` exposes the modules so `tests/` can
  drive the workflow headlessly; `src/main.rs` is only the `AppSpec` entry.
- Cargo workspace member (like `colors-vision` in open.colors): root
  `cargo test --workspace` includes it. The `tests/view.rs` contract is that
  every screen builds its `El` tree without a running app.
- The view keeps traffic-light clearance unnecessary — the app has a real
  header row, unlike the sibling frameless utility apps.

## Validation

`cargo test -p swiss-manager-rune`, `cargo clippy -p swiss-manager-rune
--all-targets -- -D warnings`, `cargo fmt --all -- --check` must pass.
`tests/workflow.rs` covers the arbiter workflow end-to-end through the data
layer; `tests/view.rs` covers view-tree construction for every screen in
both themes.
