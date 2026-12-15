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
- **Swiss pairing workflow** — exact FIDE Dutch pairing through the external Apache-2.0 bbpPairings engine (or JaVaFo when configured), plus a deterministic built-in Dutch-style fallback with top-half/bottom-half first round, score-group transpositions, downfloat handling, color-preference allocation, repeat-pairing avoidance, forfeit-aware pairing history, configurable round counts up to 23, optional FIDE Baku acceleration, manual pairing overrides, manual byes, withdrawals, and re-entry.
- **Player/rating-list import** — header-based CSV, FIDE-style XML, fixed-width TRF16 player records, and chess-results.com alphabetic XML (including the server `Uid` required for result upload), with title, rating, federation, sex, birth date, FIDE ID, and club metadata.
- **Team events** — team Swiss and team round-robin formats with configurable board counts, team rosters, board-level match sheets, half-point board results, board-score aggregation, and match-point standings.
- **Tournament splitting** — split a seeded participant list into contiguous strength-band or snake-balanced draft section tournaments before play begins.
- **FIDE reports & exports** — TRF16 fixed-width rating reports (including Baku virtual-point `XXA` records), print-ready text/HTML/Excel-compatible ranking reports with round-by-round result matrices, arbiter pairing sheets and player result slips, PGN export with optional SAN movetext, documented Swiss-Manager player/result XML interchange files, German DSB DWZ XML, and English ECF text rating files.
- **Tournament metadata** — city, federation, start/end dates, chief/deputy arbiter, and time control are stored and included in TRF/report output.
- **Tiebreaks** — Buchholz, Sonneborn-Berger (SB), average Buchholz, progress, and configurable desktop tiebreak priority including head-to-head.
- **SQLite storage** — All tournaments, players, rounds, and games are persisted in a single SQLite database (`swiss-manager.db` by default, configurable via `--db`).
- **CLI (`swiss-manager`)** — Fast static Rust binary for creating tournaments, importing/registering players, generating pairings, recording results, viewing standings, and exporting JSON/TRF/reports/PGN.
- **Desktop app** — Cross-platform Tauri 2 + Next.js 16 application backed by SQLite via `tauri-plugin-sql`, with manual pairing/bye controls, walkovers/double forfeits, withdrawal/re-entry, participant chess/federation metadata editing, rating-list import, report downloads/printing, chess-results round-HTML synchronization, and a 40-language machine-assisted UI catalogue with English fallback for untranslated specialist chess-administration strings.
- **Seed data & landing site** — CSV seed data with a Python (`uv`) SQLite port, plus a Next.js static-export landing page deployed to GitHub Pages.

## Repository layout

| Path                | Component                                                                                   | Stack                                   |
| ------------------- | ------------------------------------------------------------------------------------------- | --------------------------------------- |
| `crates/swiss-core` | Pairing engine, tiebreaks, schedule resolution, SQLite store                                | Rust                                    |
| `crates/swiss-cli`  | `swiss-manager` CLI binary                                                                  | Rust, Clap                              |
| `packages/data`     | CSV seed data (source of truth), DBML schema, `uv`/SQLite port                              | Python, `uv`, SQLite                    |
| `packages/desktop`  | Cross-platform desktop application                                                          | Tauri 2, Next.js 16, `tauri-plugin-sql` |
| `packages/landing`  | Static-export landing site → GitHub Pages                                                   | Next.js, TypeScript                     |
| `assets/`           | Branding, piece SVGs, demo assets, and sync scripts                                         | SVG, PNG, Shell                         |
| `scripts/`          | CLI/pairing-engine installers (`install.sh`, `install-local.sh`, `install-bbp-pairings.sh`) | Shell                                   |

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

### Exact FIDE Dutch pairing engine

The built-in engine remains useful as a dependency-free fallback, but exact FIDE Dutch pairing is delegated to external engines used by FIDE-endorsed tournament programs. OpenSwissManager auto-detects the managed bbpPairings installation, `bbpPairings`/`bbpPairings.exe` on `PATH`, `$BBP_PAIRINGS`/`$BBP_PAIRINGS_EXE`, or `$JAVAFO_JAR` for JaVaFo:

```sh
./scripts/install-bbp-pairings.sh
swiss-manager pair 1 --engine bbp
# or explicitly select a binary/JAR:
swiss-manager pair 1 --engine bbp --engine-path /path/to/bbpPairings.exe
swiss-manager pair 1 --engine javafo --engine-path /path/to/javafo.jar
```

`--engine auto` is the default: it uses bbpPairings or JaVaFo when configured and otherwise falls back to the internal approximation. External Dutch pairing is available for individual Swiss tournaments and requires all earlier rounds to have completed results, because the engines consume the tournament's full TRF(x) history.

## CLI quick start

```sh
swiss-manager new MyOpen --rounds 7 --acceleration baku --city Vienna \
  --federation AUT --start-date 2025/06/01 --end-date 2025/06/03 \
  --time-control 90+30
swiss-manager add 1 "Hikaru" --title GM --rating 2800 --federation USA \
  --birth-date 1990/01/01 --national-id 123456A
swiss-manager add 1 "Giri" --title GM --rating 2750 --federation NED \
  --birth-date 1991/01/01 --national-id 234567B
swiss-manager pair 1                          # pair the next round
swiss-manager result 1 1 "Hikaru" "Giri" 1 \
  --moves "1. e4 e5 2. Nf3 Nc6"       # record score + optional SAN moves
swiss-manager standings 1                     # points + tiebreaks
swiss-manager export-trf 1                    # FIDE TRF16 fixed-width export
swiss-manager report 1 --format html          # detailed print/HTML report
swiss-manager report 1 --format pairing-sheet --round 1
swiss-manager report 1 --format result-slips --round 1
swiss-manager report 1 --format dwz           # German DSB DWZ XML
swiss-manager report 1 --format ecf --event-code ABTEST26 \
  --results-officer "Chief Arbiter" \
  --results-officer-address chief@example.org \
  --treasurer Treasurer --treasurer-address treasurer@example.org
swiss-manager export-pgn 1                    # PGN export (moves when recorded)
swiss-manager export-swiss-manager-xml 1 --kind players
swiss-manager export-swiss-manager-xml 1 --kind results
swiss-manager export-chess-results-xml 1 1 \
  --tournament-number 27289 --security-id SECURITY_ID
# or explicitly post the round to chess-results.com:
swiss-manager upload-chess-results 1 1 \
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

| Command                     | Description                                                                                           |
| --------------------------- | ----------------------------------------------------------------------------------------------------- |
| `new`                       | Create a tournament with format, round/acceleration/group/leg options, and arbiter/date/site metadata |
| `list`                      | List tournaments                                                                                      |
| `show`                      | Show tournament info                                                                                  |
| `add`                       | Add a player with title/rating/FIDE ID/seed/group/federation/sex/birth date/club/national-ID metadata |
| `import-players`            | Import players from CSV, FIDE-style XML, or TRF16 player records                                      |
| `exclude`                   | Withdraw/exclude a player from future rounds while retaining history                                  |
| `continue`                  | Re-include a withdrawn player                                                                         |
| `set-pairing`               | Manually set one pairing before automatic pairing fills the round                                     |
| `assign-bye`                | Manually assign a 1, 0.5, or 0 point bye                                                              |
| `pair`                      | Generate pairings for the next round and print them                                                   |
| `games`                     | Show pairings of a round                                                                              |
| `result`                    | Record a played/forfeit result: `1`, `0.5`, `0`, `+`, `-`, or `D`                                     |
| `standings`                 | Standings with Buchholz / Sonneborn-Berger / average tiebreaks                                        |
| `schedule`                  | Show the planned schedule (slots may be unresolved)                                                   |
| `export-trf`                | Export tournament as FIDE TRF16 fixed-width text                                                      |
| `report`                    | Print text, detailed HTML/Excel, DSB DWZ XML, ECF text, pairing-sheet, or result-slip reports         |
| `export-pgn`                | Export completed games as PGN, including recorded SAN movetext                                        |
| `export-swiss-manager-xml`  | Export documented Swiss-Manager player or result XML interchange data                                 |
| `export-chess-results-xml`  | Export one round in the chess-results.com result-upload XML shape                                     |
| `download-chess-results`    | Download public chess-results round results and merge them into matching local pairings               |
| `upload-chess-results`      | Explicitly POST one round to chess-results.com through the documented XML interface                   |
| `publish-chess-results-xml` | POST an already prepared tournament XML file to chess-results.com's public UploadXml.aspx form        |
| `export`                    | Export tournament as JSON                                                                             |
| `help`                      | Print help for `swiss-manager` or a subcommand                                                        |

## chess-results.com workflow

1. Download the tournament's alphabetic XML from chess-results.com (`xml.aspx?tnr=<database-key>&key1=Alphabetic`).
2. Import it with `swiss-manager import-players <id> <file>` or the desktop rating-list import. The importer stores each player's chess-results `Uid`, which is intentionally distinct from the starting rank; already registered players are matched by starting rank or normalized name rather than duplicated.
3. Enter results as usual, then export one round:

   ```sh
   swiss-manager export-chess-results-xml <tournament-id> <round> \
     --tournament-number <database-key> --security-id <32-char-security-id>
   ```

4. Either post the XML yourself to `https://chess-results.com/xml.aspx?key1=UpdResult` or explicitly upload it with:

   ```sh
   swiss-manager upload-chess-results <tournament-id> <round> \
     --tournament-number <database-key> --security-id <32-char-security-id>
   ```

   The upload command uses the system `curl` binary and the interface's required angle-bracket-to-brace transport encoding. Use `export-chess-results-xml --transport-encoded` (or the desktop "Export POST body" button) when you want to review or post the body manually; the plain XML export remains valid XML for archival.

5. To synchronize results entered online back into OpenSwissManager, either download and merge the public board-pairings page directly:

   ```sh
   swiss-manager download-chess-results <tournament-id> <round> \
     --tournament-number <database-key>
   ```

   or save that page as HTML and use the desktop Reports tab's **Import round HTML** control. Rows are matched by starting number and must correspond to existing local pairings.

6. For initial publication, `publish-chess-results-xml <file>` automates the public `UploadXml.aspx` multipart form, including ASP.NET view-state/cookie handling:

   ```sh
   swiss-manager publish-chess-results-xml prepared-tournament.xml
   ```

   chess-results.com does not publicly document the complete initial tournament XML schema. OpenSwissManager therefore exports the documented Swiss-Manager player/result XML interchange shapes for review/manual workflows, but does not pretend that those files are the proprietary initial-upload schema. Use `publish-chess-results-xml` with an already prepared compatible XML file; first publication remains a live server mutation and should normally be tested under the chess-results `XXX` test federation.

The desktop Reports tab provides the round-upload fields/downloads, Swiss-Manager interchange XML exports, and saved round-HTML synchronization. Uploads are never implicit: the security ID authorizes mutation of the published tournament, so mutation only occurs when the user explicitly runs `upload-chess-results`, posts the exported body, or runs `publish-chess-results-xml`.

## National and professional rating reports

- **FIDE** — TRF16 fixed-width export, including Baku acceleration `XXA` records.
- **Germany (DSB)** — `--format dwz` emits schema-oriented DWZ XML v2.5.3. The exporter validates the required tournament dates, birth years, player count, and played-game data; alphanumeric `national_id` values are emitted as DSB person IDs, numeric values as club-member numbers, and five-character `group` values as club VKZ when present. Byes/forfeits are omitted because they are not DWZ-rated.
- **England (ECF)** — `--format ecf` emits the public ECF text submission field format. Player ECF codes are stored in the generic `national_id` player field. The exporter validates the public six-digit-plus-check-letter shape and requires every player to have either an ECF code or a structurally valid four-character club code; club-code correctness still needs organizer review before submission, matching the ECF/Swiss-Manager manual workflow.
- **Print layouts** — `--format pairing-sheet` and `--format result-slips` produce print-ready HTML for a selected round, including pending games with blank result areas. The desktop Reports tab can download or print the same layouts.

Other national feeds are not invented where the authoritative schema is proprietary or undocumented. Switzerland historically accepts pairing-program CSV through its RSC, Canada requires `.ctr`/`.tms`, and Czech submissions use proprietary Swiss-Manager data; exact current specifications for those formats were not publicly available during implementation.

## Current limitations versus swiss-manager.at

OpenSwissManager now covers the main tournament-management workflows, but it is not yet a feature-for-feature clone of the proprietary Windows program:

- Exact FIDE Dutch pairing is available through external bbpPairings/JaVaFo integration, but the no-dependency internal fallback remains an approximation and is what `auto` uses when neither external engine is installed/configured.
- chess-results.com round-result upload and public round-result download-back are implemented. Initial publication is automated only for an already prepared compatible XML file because chess-results.com does not publicly document the complete initial-upload schema; OpenSwissManager does not fabricate that schema.
- Desktop localization covers the 33-language swiss-manager.at catalogue plus additional languages (40 total), but translations beyond the core manually maintained dictionaries are machine-assisted drafts. Specialist chess-administration terms may intentionally remain in English, and the fallback is English key-by-key.
- Germany (DWZ XML) and England (ECF text) are implemented; some other national rating-report variants remain unsupported where authoritative current schemas are proprietary or undocumented.
- Deep tournament-template customization and the complete proprietary print-layout repertoire remain future work, although professional pairing sheets, result slips, metadata-rich ranking reports, landscape print CSS, and round matrices are implemented.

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
