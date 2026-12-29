# AGENTS.md — open.swiss.manager

OpenSwissManager — a Swiss-system chess tournament manager (like
swiss-manager.at) in a Rust Cargo workspace plus a Tauri desktop app and a
Next.js landing site.

## Structure

- `crates/swiss-core` (`swiss-core`) — pairing/reporting engine: built-in
  Dutch-style Swiss pairing plus external bbpPairings/JaVaFo TRF(x) pairing,
  round-robin circle method, configurable tiebreaks, tournament/player
  administration metadata, administrative/FIDE/national reports, rating-list
  storage, offline tournament-state packages, PGN utilities, chess-results
  synchronization, SQLite persistence via `rusqlite`
- `crates/swiss-cli` (`swiss-cli`) — `swiss-manager` binary: tournament/player/
  pair/result/standings/export commands
- `packages/data` — CSV seed data (source of truth for sample tournaments,
  players, matches, groups, federations) plus a Python/uv project that ports it
  into a normalized relational SQLite database; see its `README.md`
- `packages/apps/desktop/tauri` (`swiss-manager-desktop`) — Tauri 2 + Next.js 16
  static export; SQLite via `tauri-plugin-sql` (IndexedDB fallback in browser
  dev); `src-tauri/` Rust shell builds separately (own AGENTS.md)
- `packages/apps/cross/rune` (`swiss-manager-rune`) — native Rust desktop app
  (Rune + rune-kit, no webview): the swiss-manager.at workflow — dense grids,
  keyboard-first result entry — as a single binary over `swiss-core`; standalone
  crate outside the workspace with its own committed `Cargo.lock` (own
  AGENTS.md)
- `packages/landing` (`swiss-manager-landing`) — Next.js 16 static-export site →
  GitHub Pages at `https://hieudoanm.github.io/open.swiss.manager/`
  (`basePath: "/open.swiss.manager"`)
- `scripts/` — `install.sh` (prebuilt release) / `install-local.sh` (local
  build)

## Commands

```bash
cargo build && cargo test                 # Rust workspace
cargo run -p swiss-cli -- --help          # CLI
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings
cd packages/apps/desktop/tauri && pnpm typecheck && pnpm build && pnpm tauri:build
cd packages/landing && pnpm lint && pnpm typecheck && pnpm build
```

## Conventions

- Rust 2021 edition; workspace members live in `crates/`.
- `packages/apps/desktop/tauri/src-tauri` is excluded from the workspace and
  builds separately.
- `packages/apps/cross/rune` is likewise excluded: Rune is pinned by git
  revision and workspace-wide CI must stay free of the framework build. Validate
  it in place with `cargo test` / `cargo clippy --all-targets -- -D warnings`
  from its own directory.
- CLI data lives in a SQLite file (`--db`, default `swiss-manager.db`).
- Desktop talks to SQLite through `tauri-plugin-sql` from `src/lib/db.ts`; the
  exported `db` API is the only persistence surface — keep it stable.
- Landing: `output: "export"` must stay; `basePath`/`assetPrefix` are
  `/open.swiss.manager` in production.
- Release assets: `cli-swiss-manager-<target-triple>[.exe]` and
  `desktop-swiss-manager-<target-triple>.<ext>`.

## Validation

- `cargo fmt`/`clippy -D warnings`/`test` clean; `pnpm typecheck`/`lint`/`build`
  per package.

## Known limits

- Exact FIDE Dutch pairing is delegated to external bbpPairings/JaVaFo. The
  built-in fallback is still only an approximation;
  `scripts/install-bbp-pairings.sh` installs the managed external engine.
- chess-results.com's complete initial-upload XML schema is not public, so the
  CLI automates multipart upload only for an already prepared compatible XML
  file.
- `crates/swiss-wasm/pkg` is generated but committed. Rebuild it after every
  `swiss-core`/`swiss-wasm` change with `make -C crates/swiss-wasm build-wasm`.
- Desktop validation for engine/reporting changes: `pnpm run format`,
  `pnpm typecheck`, `pnpm lint`, `pnpm jest --runInBand`, and `pnpm build`.
