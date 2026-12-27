# crates/ — open.swiss.manager Rust workspace

The Rust workspace behind the Swiss tournament manager — pairing/standings core
consumed by the CLI, TUI and wasm surface.

Members of the root Cargo workspace. Clients (CLI, desktop, extensions, landing)
never reimplement shared logic — they consume these crates.

| Crate                       | Kind                     | Purpose                                                                    |
| --------------------------- | ------------------------ | -------------------------------------------------------------------------- |
| [`swiss-cli`](swiss-cli/)   | binary (`swiss-manager`) | OpenSwissManager CLI: tournament administration and pairing                |
| [`swiss-core`](swiss-core/) | library                  | OpenSwissManager core: tournaments, Swiss pairing, tiebreaks, SQLite store |
| [`swiss-tui`](swiss-tui/)   | binary (`swiss-tui`)     | OpenSwissManager terminal UI                                               |
| [`swiss-wasm`](swiss-wasm/) | library                  | OpenSwissManager wasm bindings (pairing, tiebreaks)                        |

## Layering

```
swiss-cli  ──┐
swiss-tui  ──┼─▶ swiss-core
swiss-wasm ──┘
```

`swiss-core` owns the shared logic; consumers stay thin shells over it.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p swiss-cli      # run the CLI
```

The Rune desktop app under `packages/apps/desktop/rune` is deliberately
**excluded** from this workspace — it pins the Rune framework by git revision
and carries its own lockfile.
