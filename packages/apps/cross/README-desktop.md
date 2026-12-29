# packages/apps/desktop — OpenSwissManager desktop apps

Two desktop implementations of the Swiss-system tournament manager
([swiss-manager.at](https://swiss-manager.at) workflow — dense data grids,
keyboard-first result entry):

- `tauri/` (`swiss-manager-landing/tauri`) — Tauri 2 shell + Next.js 16 static
  export; persistence via SQLite (`tauri-plugin-sql`, IndexedDB fallback in
  browser dev); structured-JSON print templates.
- `rune/` (`swiss-manager-rune`) — native Rust binary, no webview: Rune +
  rune-kit UI over `swiss-core` (all tournament logic + SQLite persistence).

See each subdirectory's `AGENTS.md` for details.

## Commands

Tauri (`tauri/`):

```bash
pnpm install && pnpm dev        # Next.js dev server
pnpm build                      # static export -> out/
pnpm tauri:dev                  # desktop shell
```

Rune (`rune/`):

```bash
cargo run                       # the app (debug)
cargo test                      # workflow + view-tree tests
./package-app.sh                # release .app + DMG in target/dist/
```

## Conventions

- All tournament logic lives in `swiss-core` — pairing, scoring, tiebreaks,
  standings, reports. The apps are thin UIs over `swiss_core::db::Store`; never
  reimplement chess rules.
- Keyboard-first result entry is the signature workflow (1/0/5/D result keys,
  shift for forfeits, arrows between boards, auto-advance).
- The Rune app follows the original Swiss-Manager look — light classic theme,
  dense 23pt rows — not the Linear dark theme of sibling hardware apps.
- The `rune/` crate is standalone (own `Cargo.lock`, git-pinned Rune/rune-kit);
  run cargo commands from that directory.
