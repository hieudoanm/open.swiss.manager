# packages/apps — open.swiss.manager applications

Desktop clients for the chess tournament manager — Swiss pairing, brackets and
standings.

## Platforms

| Path                              | App                                    | Status |
| --------------------------------- | -------------------------------------- | ------ |
| [`desktop/rune`](desktop/rune/)   | Native Rust/Rune tournament controller | active |
| [`desktop/tauri`](desktop/tauri/) | Tauri desktop shell                    | active |

Future platforms slot in as sibling directories — `apps/mobile/…`,
`apps/desktop/<toolkit>/` — without touching shared logic.

## Conventions

- Apps consume the shared Rust crates in [`crates/`](../../crates/) by path
  dependency; domain logic lives there, never in the clients.
- Desktop packaging artifacts (`.app` bundles, DMGs, installers) are built
  per-app and published through the repo's release automation.
- Branding comes from the canonical sources in
  [`assets/branding/`](../../../assets/branding/) — never hand-edit generated
  icons or hand-draw replacements.
- No telemetry or analytics in any client.

## See also

- [`crates/`](../../crates/) — the shared Rust workspace
- [`packages/landing/`](../landing/) — the product landing site
