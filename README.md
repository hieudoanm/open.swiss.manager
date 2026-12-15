# OpenSwissManager

[![CI](https://github.com/hieudoanm/open.swiss.manager/actions/workflows/ci.yaml/badge.svg?branch=master)](https://github.com/hieudoanm/open.swiss.manager/actions/workflows/ci.yaml?branch=master) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Topics: `chess`, `tournament`, `swiss-system`, `pairing`, `rust`, `tauri`, `cli`

> A chess tournament manager in Rust — Swiss/team-Swiss, round-robin/team-round-robin, elimination and group-stage formats, FIDE-style reporting, Buchholz / Sonneborn-Berger / average tiebreaks, SQLite persistence, a `swiss-manager` CLI, and a Tauri 2 desktop app.

OpenSwissManager is an open-source alternative to [swiss-manager.at](https://swiss-manager.at/) for running chess tournaments from the terminal or a cross-platform desktop application.

**Live site:** <https://hieudoanm.github.io/open.swiss.manager/>

## Table of Contents

- [Features](#features)
- [Repository layout](#repository-layout)
- [Installation](#installation)
- [CLI quick start](#cli-quick-start)
- [CLI reference](#cli-reference)
- [Packages](#packages)
- [Development](#development)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Tournament formats** — individual and team Swiss, individual and team round-robin, single/double elimination, group-stage + knockout, and multi-leg round-robin scheduling.
- **Swiss pairing workflow** — deterministic Dutch-style Swiss pairings with top-half/bottom-half first round, score-group transpositions, downfloat handling, color-preference allocation, repeat-pairing avoidance, forfeit-aware pairing history, configurable round counts up to 23, optional FIDE Baku acceleration, manual pairing overrides, manual byes, withdrawals, and re-entry.
- **Player/rating-list import** — header-based CSV, FIDE-style XML, fixed-width TRF16 player records, and chess-results.com alphabetic XML (including the server `Uid` required for result upload), with title, rating, federation, sex, birth date, FIDE ID, and club metadata.
- **Team events** — team Swiss and team round-robin formats with configurable board counts, team rosters, board-level match sheets, half-point board results, board-score aggregation, and match-point standings.
- **Tournament splitting** — split a seeded participant list into contiguous strength-band or snake-balanced draft section tournaments before play begins.
- **FIDE reports & exports** — TRF16 fixed-width rating reports (including Baku virtual-point `XXA` records), print-ready text/HTML/Excel-compatible ranking reports, result-only PGN export, and chess-results.com result-upload XML.
- **Tournament metadata** — city, federation, start/end dates, chief/deputy arbiter, and time control are stored and included in TRF/report output.
- **Tiebreaks** — Buchholz, Sonneborn-Berger (SB), average Buchholz, progress, and configurable desktop tiebreak priority including head-to-head.
- **SQLite storage** — All tournaments, players, rounds, and games are persisted in a single SQLite database (`swiss-manager.db` by default, configurable via `--db`).
- **CLI (`swiss-manager`)** — Fast static Rust binary for creating tournaments, importing/registering players, generating pairings, recording results, viewing standings, and exporting JSON/TRF/reports/PGN.
- **Desktop app** — Cross-platform Tauri 2 + Next.js 16 application backed by SQLite via `tauri-plugin-sql`, with manual pairing/bye controls, walkovers/double forfeits, withdrawal/re-entry, rating-list import, report downloads/printing, and English/German/Spanish/French UI localization.
- **Seed data & landing site** — CSV seed data with a Python (`uv`) SQLite port, plus a Next.js static-export landing page deployed to GitHub Pages.

## Repository layout

| Path                | Component                                                      | Stack                                   |
| ------------------- | -------------------------------------------------------------- | --------------------------------------- |
| `crates/swiss-core` | Pairing engine, tiebreaks, schedule resolution, SQLite store   | Rust                                    |
| `crates/swiss-cli`  | `swiss-manager` CLI binary                                     | Rust, Clap                              |
| `packages/data`     | CSV seed data (source of truth), DBML schema, `uv`/SQLite port | Python, `uv`, SQLite                    |
| `packages/desktop`  | Cross-platform desktop application                             | Tauri 2, Next.js 16, `tauri-plugin-sql` |
| `packages/landing`  | Static-export landing site → GitHub Pages                      | Next.js, TypeScript                     |
| `assets/`           | Branding, piece SVGs, demo assets, and sync scripts            | SVG, PNG, Shell                         |
| `scripts/`          | CLI installers (`install.sh`, `install-local.sh`)              | Shell                                   |

## Installation

### CLI (prebuilt release)

```sh
./scripts/install.sh
```

Prebuilt CLI binaries are published per target on GitHub Releases:

| Platform            | Asset                                           |
| ------------------- | ----------------------------------------------- |
| Linux x86_64        | `cli-swiss-manager-x86_64-unknown-linux-gnu`    |
| Linux ARM64         | `cli-swiss-manager-aarch64-unknown-linux-gnu`   |
| macOS Apple Silicon | `cli-swiss-manager-aarch64-apple-darwin`        |
| macOS Intel         | `cli-swiss-manager-x86_64-apple-darwin`         |
| Windows x86_64      | `cli-swiss-manager-x86_64-pc-windows-msvc.exe`  |
| Windows ARM64       | `cli-swiss-manager-aarch64-pc-windows-msvc.exe` |

Desktop bundles (Tauri) are published per target as `desktop-swiss-manager-<target-triple>.{dmg,app.zip,deb,rpm,AppImage,msi,-setup.exe}`.

### CLI (build from source)

```sh
./scripts/install-local.sh
# or
cargo install --path crates/swiss-cli
```

## CLI quick start

```sh
swiss-manager new MyOpen --rounds 7 --acceleration baku --city Vienna \
  --federation AUT --start-date 2025/06/01 --end-date 2025/06/03 \
  --time-control 90+30
swiss-manager add 1 "Hikaru" --title GM --rating 2800 --federation USA
swiss-manager add 1 "Giri" --title GM --rating 2750 --federation NED
swiss-manager pair 1                          # pair the next round
swiss-manager result 1 1 "Hikaru" "Giri" 1    # record a score (1 / 0.5 / 0)
swiss-manager standings 1                     # points + tiebreaks
swiss-manager export-trf 1                    # FIDE TRF16 fixed-width export
swiss-manager report 1 --format html          # print/HTML ranking report
swiss-manager export-pgn 1                    # result-only PGN export
swiss-manager export-chess-results-xml 1 1 \
  --tournament-number 27289 --security-id SECURITY_ID
swiss-manager export 1                        # JSON dump
```

Data is stored in a SQLite file (`--db`, default `swiss-manager.db` in the current working directory). Supported tournament formats are `swiss`, `team-swiss`, `round-robin`, `team-round-robin`, `single-elimination`, `double-elimination`, `group-stage`, and `double-round-robin`.

## CLI reference

```text
Usage: swiss-manager [OPTIONS] <COMMAND>

Options:
      --db <DB>  SQLite database path [default: swiss-manager.db]
  -h, --help     Print help
  -V, --version  Print version
```

| Command                    | Description                                                                                           |
| -------------------------- | ----------------------------------------------------------------------------------------------------- |
| `new`                      | Create a tournament with format, round/acceleration/group/leg options, and arbiter/date/site metadata |
| `list`                     | List tournaments                                                                                      |
| `show`                     | Show tournament info                                                                                  |
| `add`                      | Add a player with title/rating/FIDE ID/seed/group/federation/sex/birth date/club metadata             |
| `import-players`           | Import players from CSV, FIDE-style XML, or TRF16 player records                                      |
| `exclude`                  | Withdraw/exclude a player from future rounds while retaining history                                  |
| `continue`                 | Re-include a withdrawn player                                                                         |
| `set-pairing`              | Manually set one pairing before automatic pairing fills the round                                     |
| `assign-bye`               | Manually assign a 1, 0.5, or 0 point bye                                                              |
| `pair`                     | Generate pairings for the next round and print them                                                   |
| `games`                    | Show pairings of a round                                                                              |
| `result`                   | Record a played/forfeit result: `1`, `0.5`, `0`, `+`, `-`, or `D`                                     |
| `standings`                | Standings with Buchholz / Sonneborn-Berger / average tiebreaks                                        |
| `schedule`                 | Show the planned schedule (slots may be unresolved)                                                   |
| `export-trf`               | Export tournament as FIDE TRF16 fixed-width text                                                      |
| `report`                   | Print a text, HTML, or Excel-compatible ranking report to stdout                                      |
| `export-pgn`               | Export completed games as result-only PGN                                                             |
| `export-chess-results-xml` | Export one round in the chess-results.com result-upload XML shape                                     |
| `export`                   | Export tournament as JSON                                                                             |
| `help`                     | Print help for `swiss-manager` or a subcommand                                                        |

## chess-results.com workflow

1. Download the tournament's alphabetic XML from chess-results.com (`xml.aspx?tnr=<database-key>&key1=Alphabetic`).
2. Import it with `swiss-manager import-players <id> <file>` or the desktop rating-list import. The importer stores each player's chess-results `Uid`, which is intentionally distinct from the starting rank; already registered players are matched by starting rank or normalized name rather than duplicated.
3. Enter results as usual, then export one round:

   ```sh
   swiss-manager export-chess-results-xml <tournament-id> <round> \
     --tournament-number <database-key> --security-id <32-char-security-id>
   ```

4. Post the XML to `https://chess-results.com/xml.aspx?key1=UpdResult`. Use `--transport-encoded` (or the desktop "Export POST body" button) to produce the interface's required body with `<`/`>` replaced by `{`/`}`; the plain XML export remains valid XML for review and archival.

The desktop Reports tab provides the same fields and download. OpenSwissManager deliberately does not upload automatically because the security ID authorizes mutation of the published tournament.

## Current limitations versus swiss-manager.at

OpenSwissManager now covers the main tournament-management workflows, but it is not yet a feature-for-feature clone of the proprietary Windows program:

- Swiss pairing is substantially closer to the FIDE Dutch system but remains a deterministic approximation, not the certified JaVaFo/FIDE Dutch engine.
- PGN export contains results and metadata but no moves.
- chess-results.com integration is an export workflow, not a one-click authenticated upload: import the server's alphabetic XML so player `Uid`s are stored, export either valid round XML or the encoded POST body, and post it to the documented endpoint. Played and forfeit result codes (`1`/`x`/`0` and `+`/`-`/`D`) are preserved.
- Desktop localization currently covers English, German, Spanish, and French rather than swiss-manager.at's full language catalogue.
- Some national rating-report variants, deep tournament-template customization, and the full professional print-layout repertoire remain future work.

## Packages

- **`packages/desktop`** — Tauri 2 + Next.js 16 desktop app using `tauri-plugin-sql` for local SQLite persistence, with Jest unit tests and Playwright E2E tests.
- **`packages/landing`** — Next.js static-export site deployed to GitHub Pages.
- **`packages/data`** — Canonical CSV seed data, DBML schema (`schema.dbml`), and a Python/`uv` SQLite port.

## Development

### Prerequisites

- Rust toolchain (`cargo`, `rustfmt`, `clippy`)
- Node.js (`26.14.0`, see `.nvmrc` / `.node-version`) and `pnpm` (`12.26.0`)

### Rust workspace

```bash
cargo build                     # build crates/swiss-core and crates/swiss-cli
cargo test                      # run Rust tests
cargo run -p swiss-cli -- --help
```

The `Makefile` also provides shortcuts: `make build`, `make test`, `make fmt`, `make clippy`, `make check`, `make release`, and `make ci`.

### JavaScript / TypeScript workspace

```bash
pnpm install
pnpm build                      # turbo run build
pnpm dev                        # turbo run dev
pnpm --filter swiss-manager-landing build
```

### Pre-PR checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm typecheck && pnpm lint
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions and pull request checks.

## License

[MIT](LICENSE)
