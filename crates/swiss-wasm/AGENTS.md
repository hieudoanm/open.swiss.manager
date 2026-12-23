# AGENTS.md — swiss-wasm

wasm-bindgen crate over `swiss-core`. Produces the committed `pkg/` consumed
by `packages/apps/desktop/tauri` as `@swiss-manager/wasm`.

## Conventions

- Exports are thin: parse JSON in, call `swiss-core`, serialize out. No logic
  here — keep it that way.
- `pkg/` is generated (`make build-wasm`) and **committed on purpose** so
  desktop/CI builds need no wasm toolchain. Always rebuild + commit `pkg/`
  after changing `swiss-core` or this crate.
- After `make build-wasm`, format `pkg/swiss_wasm.js`, `pkg/swiss_wasm.d.ts`,
  and `pkg/swiss_wasm_bg.wasm.d.ts` with the desktop Prettier config so the
  committed generated files do not acquire formatting-only churn.
- wasm32 has no filesystem — `swiss-core`'s `db` module is cfg-gated; only
  pure functions are exported.
- `initSync` must stay exported alongside the default async `init`.

## Validation

```bash
cargo build -p swiss-wasm --target wasm32-unknown-unknown
make -C crates/swiss-wasm build-wasm
cargo clippy --workspace --all-targets -- -D warnings
cd packages/apps/desktop/tauri && pnpm typecheck && pnpm jest
```
