# OpenSwissManager

[![CI](https://github.com/hieudoanm/open.swiss.manager/actions/workflows/ci-data.yaml/badge.svg?branch=master)](https://github.com/hieudoanm/open.swiss.manager/actions/workflows/ci-data.yaml?branch=master)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Topics: `chess`, `tournament`, `swiss-system`, `pairing`, `rust`, `tauri`, `cli`

> A chess tournament manager in Rust — Swiss/team-Swiss,
> round-robin/team-round-robin, elimination and group-stage formats, FIDE-style
> reporting, Buchholz / Sonneborn-Berger / average tiebreaks, SQLite
> persistence, a `swiss-manager` CLI, and a Tauri 2 desktop app.

OpenSwissManager is an open-source alternative to
[swiss-manager.at](https://swiss-manager.at/) for running chess tournaments from
the terminal or a cross-platform desktop application.

**Live site:** <https://hieudoanm.github.io/open.swiss.manager/>

## Table of Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Repository layout](#repository-layout)
- [Installation](#installation)
- [CLI quick start](#cli-quick-start)
- [CLI reference](#cli-reference)
- [Packages](#packages)
- [Development](#development)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Tournament formats** — individual and team Swiss, individual and team
  round-robin, single/double elimination, group-stage + knockout, and multi-leg
  round-robin scheduling.
- **Swiss pairing workflow** — exact FIDE Dutch pairing through the external
  Apache-2.0 bbpPairings engine (or JaVaFo when configured), plus a
  deterministic built-in Dutch-style fallback with top-half/bottom-half first
  round, score-group transpositions, downfloat handling, color-preference
  allocation, repeat-pairing avoidance, forfeit-aware pairing history,
  configurable round counts up to 23, optional FIDE Baku acceleration, manual
  pairing overrides, manual byes, withdrawals, and re-entry.
- **Player/rating-list workflows** — header-based CSV, FIDE-style XML,
  fixed-width TRF16 player records, and chess-results.com alphabetic XML
  (including the server `Uid` required for result upload); direct managed
  downloads of documented FIDE standard/rapid/blitz, ECF, DSB DWZ, and KNSB
  rating-list sources with provenance, freshness probes, cancellation, immutable
  retained versions, activation/rollback, indexed
  text/ID/federation/rating-range search, and previewed tournament-player
  refresh; metadata for national ratings, K-factor, clubs, player types,
  board/team numbers, rank corrections, and additional points.
- **Team events** — team Swiss and team round-robin formats with configurable
  board counts, structured independent roster-player identities, board-order
  validation, color-alternating board-level match sheets, played/forfeit board
  results, optional board movetext, substitution-preserving individual board
  histories, board-score aggregation, configurable team bye points, and either
  2/1/0 match-point or aggregate game-point scoring.
- **Tournament splitting** — split a seeded participant list into contiguous
  strength-band or snake-balanced draft section tournaments before play begins.
- **FIDE reports & exports** — TRF16 fixed-width rating reports (including Baku
  virtual-point `XXA` records), print-ready text/HTML/Excel-compatible ranking
  reports with round-by-round result matrices, arbiter pairing sheets and player
  result slips, PGN export with optional SAN movetext, documented Swiss-Manager
  player/result XML interchange files, German DSB DWZ XML, English ECF text
  files, Dutch KNSB fixed-width files, Irish ICU foreign-tournament CSV files,
  and US Chess draft-2C DBF upload archives.
- **Tournament administration** — city, federation, start/end dates, arbiters,
  time control, remarks, sites, round dates, age-group cutoffs, rating
  categories, structured money/non-money prize rules, configurable
  individual/team bye points, team scoring basis, and printable status lines.
- **Configurable FIDE 2026 tiebreaks** — tournament score is always primary,
  followed by user-selected Buchholz/median/cut variants, Fore Buchholz
  (counterfactual final-round draws), Sonneborn-Berger, average opponent
  Buchholz/rating, Koya for round-robins, perfect tournament performance (PTP),
  average/perfect opponent performance (APRO/APPO), match points (MPvGP) for
  team events, progress, direct encounter, wins/games won, black-game
  statistics, FIDE-table tournament performance, games played, rating/national
  rating, additional points, and manual rank corrections. Direct Encounter uses
  recursive tied-subgroup resolution, average scores for repeated encounters,
  the Swiss guaranteed-top procedure for incomplete pools, and configurable
  forfeit inclusion. Buchholz-family and Sonneborn-Berger calculations implement
  Article 16 dummy opponents and requested/terminal bye adjustment; implemented
  Buchholz cut/median modifiers apply the voluntary-unplayed-round cut
  exception. The engine also supports late-entry/withdrawal zero-point-bye
  synthesis, configurable bye/forfeit exclusion policies, team match/game-point
  scales, round-robin withdrawal status markers, and validated custom scoring
  scales.
- **Administrative print repertoire** — alphabetical and starting-rank lists,
  pairing/result lists, Swiss and round-robin cross-tables, match cards,
  category/prize-allocation lists, prize audits and certificates, pairing
  checklists, team-composition and board-performance lists, team board-order
  validation, indicative title-norm tables, batch printing, and reusable
  structured print templates for page setup, typography, headers/footers,
  metadata, column subsets/order, and pagination.
- **Offline tournament state** — implementation-neutral JSON export/import,
  deterministic merge with player-ID remapping, human-readable diffs, and
  desktop/CLI round-trips without a live service.
- **Scale validation** — automated stress/regression coverage for a
  2,000-player/23-round Swiss simulation, large team events, 150-round
  round-robin calendars, pairing validity invariants, SQLite result
  entry/standings recalculation, administrative reports, offline packages,
  indexed rating refresh, large desktop participant/pairing rendering, and
  end-to-end desktop report generation.
- **PGN utilities** — annotation-preserving parsing/export of comments,
  rest-of-line comments, NAGs, suffix annotations, symbols, and recursive
  variations; legal chess move generation with SAN, ambiguity, check/checkmate,
  en-passant, promotion, castling, and FEN validation; strict/lenient multi-game
  import into matching pairings; metadata correction;
  duplicate/reversed-color/result/round mismatch diagnostics; and validated
  desktop movetext entry.
- **SQLite storage** — All tournaments, players, rounds, and games are persisted
  in a single SQLite database (`swiss-manager.db` by default, configurable via
  `--db`).
- **CLI (`swiss-manager`)** — Fast static Rust binary for tournament
  administration, rating lists, offline state, PGN workflows,
  pairing/results/standings, reports, and JSON/TRF/XML/PGN export.
- **Desktop app** — Cross-platform Tauri 2 + Next.js 16 application backed by
  SQLite via `tauri-plugin-sql`, with manual pairing/bye controls,
  walkovers/double forfeits, withdrawal/re-entry, participant chess/federation
  metadata editing, validated KNSB/ICU/USCF federation-export controls, local
  rating-library search/import, configurable tournament templates, persistent
  print-template management with preview/import/export and per-report
  assignments, report downloads/printing/batch printing, offline-state
  synchronization, PGN import/adjustment, chess-results round-HTML
  synchronization, cross-window data refresh, tournament cloning/splitting, and
  a 40-language machine-assisted UI catalogue with English fallback for
  untranslated specialist chess-administration strings.
- **Seed data & landing site** — CSV seed data with a Python (`uv`) SQLite port,
  plus a Next.js static-export landing page deployed to GitHub Pages.

## Screenshots

| Dashboard                                                                               | Create tournament                                                                         |
| --------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| ![Tournament dashboard](packages/apps/cross/tauri/screenshots/01-dashboard.png)         | ![Create tournament wizard](packages/apps/cross/tauri/screenshots/02-create.png)          |
| **Swiss tournament**                                                                    | **Participants**                                                                          |
| ![Swiss tournament view](packages/apps/cross/tauri/screenshots/05-tournament-swiss.png) | ![Participant list management](packages/apps/cross/tauri/screenshots/07-participants.png) |
| **Matches**                                                                             | **Standings**                                                                             |
| ![Round pairings and match entry](packages/apps/cross/tauri/screenshots/08-matches.png) | ![Standings with tiebreaks](packages/apps/cross/tauri/screenshots/09-standings.png)       |
| **Knockout bracket**                                                                    | **Projector**                                                                             |
| ![Elimination bracket view](packages/apps/cross/tauri/screenshots/10-bracket.png)       | ![Projector display for venues](packages/apps/cross/tauri/screenshots/12-projector.png)   |

## Repository layout

| Path                        | Component                                                                                   | Stack                                   |
| --------------------------- | ------------------------------------------------------------------------------------------- | --------------------------------------- |
| `crates/swiss-core`         | Pairing engine, tiebreaks, schedule resolution, SQLite store                                | Rust                                    |
| `crates/swiss-cli`          | `swiss-manager` CLI binary                                                                  | Rust, Clap                              |
| `packages/data`             | CSV seed data (source of truth), DBML schema, `uv`/SQLite port                              | Python, `uv`, SQLite                    |
| `packages/apps/cross/tauri` | Cross-platform desktop application                                                          | Tauri 2, Next.js 16, `tauri-plugin-sql` |
| `packages/landing`          | Static-export landing site → GitHub Pages                                                   | Next.js, TypeScript                     |
| `assets/`                   | Branding, piece SVGs, demo assets, and sync scripts                                         | SVG, PNG, Shell                         |
| `scripts/`                  | CLI/pairing-engine installers (`install.sh`, `install-local.sh`, `install-bbp-pairings.sh`) | Shell                                   |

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

Desktop bundles (Tauri) are published per target as
`desktop-swiss-manager-<target-triple>.{dmg,deb,rpm,AppImage,msi,-setup.exe}`.

### CLI (build from source)

```sh
./scripts/install-local.sh
# or
cargo install --path crates/swiss-cli
```

### Exact FIDE Dutch pairing engine

The built-in engine remains useful as a dependency-free fallback, but exact FIDE
Dutch pairing is delegated to external engines used by FIDE-endorsed tournament
programs. OpenSwissManager auto-detects the managed bbpPairings installation,
`bbpPairings`/`bbpPairings.exe` on `PATH`, `$BBP_PAIRINGS`/`$BBP_PAIRINGS_EXE`,
or `$JAVAFO_JAR` for JaVaFo:

```sh
./scripts/install-bbp-pairings.sh
swiss-manager pair 1 --engine bbp
# or explicitly select a binary/JAR:
swiss-manager pair 1 --engine bbp --engine-path /path/to/bbpPairings.exe
swiss-manager pair 1 --engine javafo --engine-path /path/to/javafo.jar
```

`--engine auto` is the default: it uses bbpPairings or JaVaFo when configured
and otherwise falls back to the internal approximation. External Dutch pairing
is available for individual Swiss tournaments and requires all earlier rounds to
have completed results, because the engines consume the tournament's full TRF(x)
history.
`swiss-manager pairing-input TOURNAMENT_ID [--round N] [--engine bbp|javafo]`
prints the deterministic interchange input without changing the tournament,
which is useful for auditing engine behavior or reporting an upstream pairing
issue.

The desktop app exposes the same integration in **Settings → Swiss Pairing
Engine**:

- **Automatic** probes the managed installation, `PATH`, and environment
  overrides, uses bbpPairings before JaVaFo when available, and displays a
  warning whenever it must use the built-in approximation.
- **bbpPairings** or **JaVaFo** is an explicit exact-engine selection. If the
  executable/JAR/Java runtime is missing or the engine fails, pairing stops with
  an actionable error; it never silently falls back.
- **Built-in approximation** forces the dependency-free internal engine.
- Optional path overrides can be configured for `bbpPairings.exe`, `javafo.jar`,
  and the Java executable. The managed-installation button uses
  checksum-verified official Linux/Windows release archives where available and
  otherwise compiles the pinned upstream source release in the per-user
  OpenSwissManager data directory. JaVaFo requires a Java 7+ runtime and
  `javafo.jar` from `http://www.rrweb.org/javafo/current/javafo.jar`.
- Swiss rounds are shown in a read-only preview before publication. Publishing
  reuses the exact plan already reviewed instead of invoking the external engine
  a second time; once a round is manual or has results, later synchronization
  preserves it instead of recomputing it.

Exact interchange preserves completed pairing history, colors, played/forfeit
result kinds, pairing-allocated and requested bye values, withdrawals/inactive
players, Baku acceleration records, configured scoring scales (including the
pairing-allocated-bye value), and fixed initial pairing numbers. Administrative
rank corrections remain tie-break/display metadata and deliberately do not
rewrite those fixed engine pairing numbers. The integration rejects manual
additional/free points because bbpPairings v6 and JaVaFo 2.x cannot represent
those TRF abnormal-assignment adjustments; accepting them would silently pair
incorrect score groups. It also rejects Baku acceleration when the configured
scoring scale violates the FIDE precondition that a win equal two draws.
External Dutch pairing remains individual-Swiss-only: team Swiss events use the
built-in team pairing engine with an explanatory warning.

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
swiss-manager report 1 --format cross-table   # administrative cross-table
swiss-manager report 1 --format batch         # combined print document
swiss-manager report 1 --format cross-table \
  --print-template print-templates.json       # standalone template or exported library
swiss-manager report 1 --format dwz           # German DSB DWZ XML
swiss-manager report 1 --format ecf --event-code ABTEST26 \
  --results-officer "Chief Arbiter" \
  --results-officer-address chief@example.org \
  --treasurer Treasurer --treasurer-address treasurer@example.org
swiss-manager report 1 --format knsb \
  --federation-options-json '{"contact":"Arbiter <arbiter@example.org>"}'
swiss-manager report 1 --format icu \
  --federation-options-json '{"website":"https://example.org/event"}'
swiss-manager report 1 --format uscf --output uscf.zip \
  --federation-options-json '{"eventId":"202506030001","affiliateId":"12345678","state":"TX","zipCode":"78701","country":"USA","chiefTdId":"12345678","ratingSystem":"R"}'
swiss-manager export-pgn 1                    # PGN export (moves when recorded)
swiss-manager export-state 1 > state.json     # offline tournament package
swiss-manager import-state state.json         # import as a new local tournament
swiss-manager export-swiss-manager-xml 1 --kind players
swiss-manager export-swiss-manager-xml 1 --kind results
swiss-manager export-chess-results-xml 1 1 \
  --tournament-number 27289 --security-id SECURITY_ID
# or explicitly post the round to chess-results.com:
swiss-manager upload-chess-results 1 1 \
  --tournament-number 27289 --security-id SECURITY_ID
swiss-manager export 1                        # JSON dump
```

Data is stored in a SQLite file (`--db`, default `swiss-manager.db` in the
current working directory). Supported tournament formats are `swiss`,
`team-swiss`, `round-robin`, `team-round-robin`, `single-elimination`,
`double-elimination`, `group-stage`, and `double-round-robin`.

## CLI reference

```text
Usage: swiss-manager [OPTIONS] <COMMAND>

Options:
      --db <DB>  SQLite database path [default: swiss-manager.db]
  -h, --help     Print help
  -V, --version  Print version
```

| Command                     | Description                                                                                                                   |
| --------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `new`                       | Create a tournament with format, administration JSON, round/acceleration/group/leg, and metadata options                      |
| `list`                      | List tournaments                                                                                                              |
| `show`                      | Show tournament info                                                                                                          |
| `add`                       | Add a player with identity, rating, federation, club, board/team, rank-correction, and source metadata                        |
| `import-players`            | Import players from CSV, FIDE-style XML, TRF16, or chess-results alphabetic XML                                               |
| `exclude`                   | Withdraw/exclude a player from future rounds while retaining history                                                          |
| `continue`                  | Re-include a withdrawn player                                                                                                 |
| `set-pairing`               | Manually set one pairing before automatic pairing fills the round                                                             |
| `assign-bye`                | Manually assign a configurable-score bye                                                                                      |
| `pair`                      | Generate pairings using an external FIDE engine when configured or the built-in fallback                                      |
| `games`                     | Show pairings of a round                                                                                                      |
| `result`                    | Record played/forfeit results, optional SAN moves, exact aggregate team points, and validated board sheets                    |
| `set-roster`                | Replace a team participant's structured independent board-player roster from JSON                                             |
| `show-roster`               | Print one team participant's structured roster as JSON                                                                        |
| `validate-teams`            | Validate structured team rosters, board numbering, and configured board-order policy                                          |
| `standings`                 | Standings using the tournament's configured tie-break sequence                                                                |
| `schedule`                  | Show the planned schedule (slots may be unresolved)                                                                           |
| `set-tournament-admin`      | Replace tournament administration metadata from inline/file JSON                                                              |
| `set-player-admin`          | Replace player administration metadata from inline/file JSON                                                                  |
| `rating-sources`            | List the registry of publicly documented managed rating-list sources                                                          |
| `rating-source-probe`       | Probe remote publication metadata and compare installed-version freshness                                                     |
| `rating-list-download`      | Download and atomically install the newest version of a documented source                                                     |
| `rating-list-activate`      | Activate or roll back to a retained immutable rating-list version                                                             |
| `rating-list-import`        | Install a local/offline rating-list file as an immutable managed version                                                      |
| `rating-lists`              | List locally installed rating-list versions, activation state, age, and provenance                                            |
| `rating-list-entries`       | Print entries of one rating-list version as JSON                                                                              |
| `rating-list-search`        | Search local rating lists by name, FIDE ID, national ID, federation, or inclusive rating range                                |
| `rating-list-update`        | Preview or apply identity-safe tournament player metadata refresh from a rating-list version                                  |
| `export-state`              | Export the complete implementation-neutral offline tournament package                                                         |
| `import-state`              | Import an offline tournament-state package as a new tournament                                                                |
| `diff-state`                | Compare local state with an offline package without changing data                                                             |
| `validate-pgn`              | Validate multi-game PGN structure, annotations, FEN positions, and SAN moves with line/column diagnostics                     |
| `import-pgn`                | Strictly or leniently import validated annotation-preserving movetext into matching existing pairings                         |
| `adjust-pgn`                | Correct PGN metadata/results against tournament data and print annotation-preserving PGN                                      |
| `export-trf`                | Export tournament as FIDE TRF16 fixed-width text                                                                              |
| `report`                    | Print text, detailed HTML/Excel, administrative, prize, validation, DWZ, ECF, KNSB, ICU, USCF, pairing-sheet, or slip reports |
| `prizes`                    | Allocate configured prizes and print either the recipient table or complete allocation/audit JSON                             |
| `export-pgn`                | Export completed games as annotation-preserving PGN, including recorded SAN movetext                                          |
| `export-swiss-manager-xml`  | Export documented Swiss-Manager player or result XML interchange data                                                         |
| `export-chess-results-xml`  | Export one round in the chess-results.com result-upload XML shape                                                             |
| `download-chess-results`    | Download public chess-results round results and merge them into matching local pairings                                       |
| `upload-chess-results`      | Explicitly POST one round to chess-results.com through the documented XML interface                                           |
| `publish-chess-results-xml` | POST an already prepared tournament XML file to chess-results.com's public UploadXml.aspx form                                |
| `export`                    | Export tournament as JSON                                                                                                     |
| `help`                      | Print help for `swiss-manager` or a subcommand                                                                                |

## Administration, rating lists, offline state, and PGN

Tournament administration metadata is structured JSON. It can be supplied at
creation with `--admin-json` or replaced later:

```sh
swiss-manager set-tournament-admin 1 --file tournament-admin.json
swiss-manager set-player-admin 1 "Hikaru" --json '{"player_type":"U20","source":"FID"}'
```

The administration document controls tie-break order and regulations,
individual/team bye points, team match-points/game-points, rating sorting, age
groups/cutoff, rating categories, structured prize rules, sites, round dates,
remarks, and print status lines. Tie-break regulations include per-criterion
unplayed-round policies, direct-encounter forfeit policy, round-robin
withdrawal-status interpretation, and explicit win/draw scoring scales. Invalid
partial scoring scales are rejected at the CLI/persistence/desktop boundary
instead of being silently reinterpreted.

Prize definitions support overall/category places,
rating/type/sex/group/federation/club eligibility, optional unrated-player
exclusion, adjacent-place series, equal sharing, tie-break-order allocation,
manual exact allocations, one-prize-per-player conflict resolution,
next-eligible/share-among-tied/withheld redistribution, non-money awards,
currencies, deterministic audit rows, printable certificates, and structured
JSON export. A prize `place`/`category_place` selects the nth distinct score
group inside the eligible candidate pool, so tied participants are evaluated as
one prize group before the configured tie policy is applied. In an
adjacent-place series, the lowest configured place selects the first occupied
score group and the series rows then form the adjacent prize slots in
place/priority/input order. `swiss-manager prizes <tournament>` prints the
allocation table, `--json` emits the complete allocation/audit document, and the
desktop creation form plus the post-creation overview prize editor accept either
the legacy compact prize lines or one structured JSON prize object per line. For
example:

```json
{
  "name": "Best U20",
  "amount": 150,
  "currency": "EUR",
  "priority": 2,
  "series": "overall",
  "tie_policy": "share_adjacent_places",
  "eligibility": {
    "category_place": 1,
    "max_rating": 2000,
    "player_types": ["U20"],
    "include_unrated": false
  }
}
```

Structurally invalid prize definitions—negative amounts, non-positive or
reversed place/rating bounds, unknown tie policies, empty manual recipients, or
non-money prizes without printable award text—are rejected before persistence
rather than silently reinterpreted. Allocation-time ambiguities that require
arbiter review (for example mixed currencies, inconsistent series eligibility,
manual rows under a non-manual policy, or manual totals differing from the prize
pool) are emitted as explicit warnings/audit rows.

Team participants remain the entities paired and ranked, while `roster` entries
are independent team-local players with stable IDs, ratings, federation
identifiers, birth data, board numbers, and active flags. Board sheets store
color-accurate independent player IDs plus result kind and optional SAN
movetext; team colors alternate down the sheet, with the first/aggregate-white
team having White on odd boards. The CLI validates roster membership, duplicate
use, active status, board completeness/order, reciprocal individual points,
board movetext, and consistency with the entered team outcome before
persistence. In game-points team tournaments the validated sheet
supplies/preserves the exact aggregate score; in match-points team tournaments
the exact board sheet is retained while team standings remain on the configured
match-point scale. Historical substituted players remain in independent board
histories after later roster removal. The desktop Participants tab provides a
structured roster editor, and the match page provides roster selectors,
alternating-color forfeit entry, per-board movetext validation, and core
validation diagnostics. Example:

```sh
swiss-manager set-roster 1 "Team A" --file team-a-roster.json
swiss-manager validate-teams 1
swiss-manager result 1 3 "Team A" "Team B" 1 \
  --white-points 4.5 --black-points 3.5 --boards-file round3-boards.json
```

CLI report kinds include `alphabetical`, `starting-rank`, `pairings`, `results`,
`cross-table`, `round-robin-cross-table`, `match-cards`, `category-prizes`,
`money-prizes`, `prize-audit`, `prize-certificates`, `pairing-checklist`,
`team-composition`, `board-performance`, `team-validation`, `title-norms`, and
`batch`.

Generated HTML reports and print layouts can be customized without editing raw
HTML/CSS. A structured print-template document controls page size
(A4/A5/Letter), orientation, individual margins, font family/size, relative
table-font scale, repeated table headers, row/card page-break avoidance,
optional level-two/three section breaks, running header/footer content,
tournament-metadata visibility/order, column visibility/order, and batch-report
page boundaries. Header/footer text is plain escaped text with `{{tournament}}`,
`{{report}}`, `{{round}}`, `{{date}}`, `{{site}}`, and `{{generated}}`
placeholders; arbitrary markup and injection-sensitive CSS are rejected before
rendering. The immutable `standard` template preserves the pre-existing
generated layout.

The desktop Reports tab includes a persistent print-template library with
create/edit/duplicate/delete, structured controls, validation errors,
preview-before-printing, JSON import/export, automatic report-kind use, a
default assignment, and per-report overrides. Detailed HTML reports,
administrative reports, pairing sheets, result slips, downloads, individual
print previews, and batch printing use the same WASM/core renderer. Batch
composition first applies applicable per-report templates for structural content
shaping and then applies the batch template for page/running-header behavior,
preserving one-report-per-page boundaries by default. Exported desktop template
libraries can also be supplied directly to the CLI:

```sh
swiss-manager report 1 --format cross-table --print-template print-templates.json
swiss-manager report 1 --format pairing-sheet --round 3 --print-template portrait-template.json
```

The CLI accepts either one standalone template JSON object or an exported
library containing `templates` and `assignments`; for a library it applies the
same precedence as the desktop app (exact report assignment,
report-kind/wildcard template, default assignment, then standard). Passing
`--print-template` for a non-HTML export is an explicit error rather than a
silent no-op.

Managed rating-list versions are immutable and offline-first. Documented public
sources can be downloaded directly, while manually exported files remain
supported:

```sh
swiss-manager rating-sources
swiss-manager rating-source-probe fide-standard
swiss-manager rating-list-download fide-standard
swiss-manager rating-lists
swiss-manager rating-list-activate 1          # roll back/select a retained version
swiss-manager rating-list-import FIDE players.csv --source FIDE
swiss-manager rating-list-search "Carlsen" --limit 10
swiss-manager rating-list-search "" --min-rating 2200 --max-rating 2600
swiss-manager rating-list-update 1 1 --preview
swiss-manager rating-list-update 1 1
```

The managed source registry currently covers the official FIDE
standard/rapid/blitz ZIPs, the ECF rating API exports, the DSB DWZ player CSV
archive, and the KNSB classical/rapid/blitz archives. Every installed version
stores source URL, publisher homepage, licence/attribution text, publication
metadata, remote validators, byte size, and SHA-256 provenance. Update probes
compare strong validators where publishers expose them; the small ECF API
payloads are content-fingerprinted because their publication filename does not
change when nightly revised ratings change. Downloads use HTTPS, size/type
validation, streaming parsing, cancellation, and atomic version activation. A
failed or cancelled download is discarded cleanly and older ready versions are
never mutated.

Tournament refresh is review-first. Players are matched in strict stages by FIDE
ID, national ID, chess-results UID, and finally exact normalized identity;
multiple distinct candidates are reported as ambiguous rather than guessed. The
preview separates updated, unchanged, ambiguous, and unmatched players. Sparse
list fields never erase local corrections, and conflicting federation
identifiers are preserved unless the arbiter explicitly enables identifier
overwrite after reviewing the conflicts. The desktop modal applies exactly the
reviewed rows rather than silently replanning them.

The desktop rating library uses indexed storage rather than scanning serialized
JSON rows. In the Tauri SQLite backend, exact FIDE IDs, national IDs,
chess-results UIDs, federation/rating filters, exact name keys, and substring
trigram postings are indexed; the browser-development IndexedDB fallback uses
equivalent object-store indexes. Rating files are read in fixed-size chunks,
parsed and written in batches, and staged under an invisible `importing` version
until a single atomic commit activates the complete immutable version.
Cancellation, parse failure, or storage failure therefore never exposes a
partial list version to participants or search. Substring queries of at least
three characters use the trigram index; shorter substring queries remain
available but use the deliberate scan fallback because dense one/two-character
posting lists would make large imports substantially slower.

List precedence is explicit and persistent: the participant-page rating-library
panel can move installed versions up or down, and exact participant refresh
resolves external IDs before falling back to national IDs or normalized names
within that configured order. Changed participant rows are written back in
bounded bulk batches rather than one document write/render per player. Existing
pre-indexing desktop rows migrate in bounded batches into immutable versions
without discarding sparse metadata. Regression benchmarks cover end-to-end
import of a 50,000-row synthetic list, exact/partial/filter lookups, precedence,
migration, cancellation, sparse-row refresh, and snapshot restore.

Offline tournament packages preserve complete metadata, player administration,
game results, movetext, and custom aggregate team scores. Merges remap
package-local player ids before integrating game histories:

```sh
swiss-manager export-state 1 > tournament-state.json
swiss-manager diff-state 1 tournament-state.json
swiss-manager import-state tournament-state.json
```

PGN workflows are offline as well and do not flatten game annotations. The
parser preserves brace/rest-of-line comments, NAGs, suffix annotations, common
assessment symbols, recursive variations, move numbers, escaped tag values, and
multi-game databases; byte-order marks and percent escape lines are accepted as
container data. SAN is validated against a legal chess position rather than
treated as plain text: the engine handles ordinary legal move generation,
castling, en passant, promotion, ambiguity/disambiguation, check/checkmate
markers, move-number consistency, terminal checkmate/stalemate results, and
structural FEN validation. Diagnostics carry line and column positions where
practical.

```sh
swiss-manager validate-pgn games.pgn
swiss-manager import-pgn 1 games.pgn           # strict: reject invalid/mismatched games
swiss-manager import-pgn 1 games.pgn --lenient # import matching games despite validation errors
swiss-manager import-pgn 1 games.pgn --overwrite # explicitly replace existing annotated movetext
swiss-manager adjust-pgn 1 games.pgn > adjusted.pgn
swiss-manager export-pgn 1 > tournament.pgn
```

Generated PGN uses deterministic tag ordering and token-boundary line wrapping
without splitting brace comments or moving text onto the wrong side of
newline-sensitive rest-of-line comments. Strict `import-pgn` rejects games with
PGN/SAN errors or tournament-data mismatches. Lenient mode still reports those
problems but imports games that can be matched safely. In both modes the
importer detects duplicate games, unknown or ambiguous roster names, reversed
colors, missing/incorrect rounds, ambiguous repeated pairings, and conflicts
with already recorded tournament results. Only movetext matched to an existing
oriented pairing is stored; result-only games cannot overwrite existing
movetext. Pairings that already contain movetext are skipped unless the CLI
`--overwrite` flag or the desktop overwrite checkbox is explicitly enabled,
preventing accidental loss of existing comments/variations/NAGs. Comments,
variations, NAGs, and annotations round-trip through import/export. `adjust-pgn`
corrects authoritative pairing and tournament metadata (event, site, dates,
names, round, ratings, and result) for matched games without stripping
annotations; unmatched games are retained and receive only missing defaults. The
desktop Reports tab shows the same validation plan before/while merging games,
including ready, rejected, duplicate, warning, overwrite, and
local-update-failure details. The desktop score editor validates entered SAN
continuously, checks it against the entered game result, and refuses to silently
save illegal movetext. CLI `result --moves` applies the same validation before
storage, and recording or correcting a result does not erase movetext that was
imported separately.

## chess-results.com workflow

1. Download the tournament's alphabetic XML from chess-results.com
   (`xml.aspx?tnr=<database-key>&key1=Alphabetic`).
2. Import it with `swiss-manager import-players <id> <file>` or the desktop
   rating-list import. The importer stores each player's chess-results `Uid`,
   which is intentionally distinct from the starting rank; already registered
   players are matched by starting rank or normalized name rather than
   duplicated.
3. Enter results as usual, then export one round:

   ```sh
   swiss-manager export-chess-results-xml <tournament-id> <round> \
     --tournament-number <database-key> --security-id <32-char-security-id>
   ```

4. Either post the XML yourself to
   `https://chess-results.com/xml.aspx?key1=UpdResult` or explicitly upload it
   with:

   ```sh
   swiss-manager upload-chess-results <tournament-id> <round> \
     --tournament-number <database-key> --security-id <32-char-security-id>
   ```

   The upload command uses the system `curl` binary and the interface's required
   angle-bracket-to-brace transport encoding. Use
   `export-chess-results-xml --transport-encoded` (or the desktop "Export POST
   body" button) when you want to review or post the body manually; the plain
   XML export remains valid XML for archival.

5. To synchronize results entered online back into OpenSwissManager, either
   download and merge the public board-pairings page directly:

   ```sh
   swiss-manager download-chess-results <tournament-id> <round> \
     --tournament-number <database-key>
   ```

   or save that page as HTML and use the desktop Reports tab's **Import round
   HTML** control. Rows are matched by starting number and must correspond to
   existing local pairings.

6. For initial publication, `publish-chess-results-xml <file>` automates the
   public `UploadXml.aspx` multipart form, including ASP.NET view-state/cookie
   handling:

   ```sh
   swiss-manager publish-chess-results-xml prepared-tournament.xml
   ```

   chess-results.com does not publicly document the complete initial tournament
   XML schema. OpenSwissManager therefore exports the documented Swiss-Manager
   player/result XML interchange shapes for review/manual workflows, but does
   not pretend that those files are the proprietary initial-upload schema. Use
   `publish-chess-results-xml` with an already prepared compatible XML file;
   first publication remains a live server mutation and should normally be
   tested under the chess-results `XXX` test federation.

The desktop Reports tab provides the round-upload fields/downloads,
Swiss-Manager interchange XML exports, and saved round-HTML synchronization.
Uploads are never implicit: the security ID authorizes mutation of the published
tournament, so mutation only occurs when the user explicitly runs
`upload-chess-results`, posts the exported body, or runs
`publish-chess-results-xml`.

## National and professional rating reports

- **FIDE** — TRF16 fixed-width export, including Baku acceleration `XXA`
  records.
- **Germany (DSB)** — `--format dwz` emits schema-oriented DWZ XML v2.5.3. The
  exporter validates the required tournament dates, birth years, player count,
  and played-game data; alphanumeric `national_id` values are emitted as DSB
  person IDs, numeric values as club-member numbers, and five-character `group`
  values as club VKZ when present. Byes/forfeits are omitted because they are
  not DWZ-rated.
- **England (ECF)** — `--format ecf` emits the public ECF text submission field
  format. Player ECF codes are stored in the generic `national_id` player field.
  The exporter validates the public six-digit-plus-check-letter shape and
  requires every player to have either an ECF code or a structurally valid
  four-character club code; club-code correctness still needs organizer review
  before submission, matching the ECF/Swiss-Manager manual workflow.
- **Netherlands (KNSB)** — `--format knsb` emits the KNSB fixed-width TRF
  variant. Dutch players use their KNSB relation number in `national_id` and
  their KNSB rating in `national_rating`; foreign players are identified by FIDE
  ID/rating rather than having an unrelated home-federation ID mistaken for a
  KNSB number. The exporter requires valid event dates, host location/country,
  time control, a contact e-mail, complete per-round dates, reciprocal
  played-game records, federation codes, and birth dates where the KNSB
  specification requires them. Only played games and played-game points are
  emitted; forfeits, regulatory points, and unplayed rounds are blank.
  Structured team board players are exported for team events.
- **Ireland (ICU)** — `--format icu` emits the ICU foreign-tournament CSV. Only
  players with federation `IRL` receive `Player` blocks, and they must store
  their numeric ICU number in `national_id`; opponents remain opponent rows even
  when they do not request ICU rating. The exporter writes FIDE
  ratings/titles/federations, uses `=` for draws, and marks
  byes/defaults/unrateable games with `-`. Games against opponents without a
  FIDE rating are deliberately marked unrateable rather than emitted as
  malformed opponent rows. The total is the score attributed for the tournament,
  including any score explicitly attributed for a default/bye as required by the
  ICU format.
- **USA (US Chess)** — `--format uscf --output uscf.zip` writes a deterministic
  ZIP containing `THEXPORT.DBF`, `TSEXPORT.DBF`, and `TDEXPORT.DBF` in the
  supported one-section individual-Swiss subset of the US Chess draft 2C upload
  format. The exporter validates assigned 12-digit event IDs (including their
  tournament-ending-date prefix), eight-digit player/TD/affiliate IDs, uppercase
  two-letter state codes, rating-system/section/Grand-Prix codes, reciprocal
  results, and at most 32 rounds. USCF ratings come only from `national_rating`;
  unrated or unknown players are emitted as zero because a FIDE rating is not a
  USCF-rating substitute. Round-robin, match, team, and multi-section events
  must be split or reviewed manually rather than silently exported as the wrong
  tournament type. Because the upstream format is a draft and MUIR acceptance
  behavior may change, the organizer must inspect the generated DBF files and
  MUIR validation response before final submission.
- **Print layouts** — `--format pairing-sheet` and `--format result-slips`
  produce print-ready HTML for a selected round, including pending games with
  blank result areas. The desktop Reports tab can download or print the same
  layouts.

Other national feeds are not invented where the authoritative schema is
proprietary or undocumented. Switzerland historically accepts pairing-program
CSV through its RSC, Canada requires `.ctr`/`.tms`, and Czech submissions use
proprietary Swiss-Manager data; exact current specifications for those formats
were not publicly available during implementation.

## Current limitations versus swiss-manager.at

OpenSwissManager now covers the main tournament-management workflows, but it is
not yet a feature-for-feature clone of the proprietary Windows program:

- Exact FIDE Dutch pairing is available through external bbpPairings/JaVaFo
  integration in both the CLI and Tauri desktop app. The no-dependency internal
  fallback remains an approximation and is used only in built-in mode or with a
  visible automatic-mode warning when neither external engine is
  installed/configured.
- chess-results.com round-result upload and public round-result download-back
  are implemented. Initial publication is automated only for an already prepared
  compatible XML file because chess-results.com does not publicly document the
  complete initial-upload schema; OpenSwissManager does not fabricate that
  schema.
- Managed rating-list downloads cover the documented FIDE/ECF/DSB/KNSB endpoints
  in the source registry. Federations without a stable publicly documented
  machine-readable endpoint still require manual file import, and publisher
  terms/rate limits remain the organizer’s responsibility.
- Desktop localization covers the 33-language swiss-manager.at catalogue plus
  additional languages (40 total), but translations beyond the core manually
  maintained dictionaries are machine-assisted drafts and need native
  chess-administration review.
- Germany (DWZ XML), England (ECF text), Netherlands (KNSB fixed-width), Ireland
  (ICU CSV), and FIDE TRF rating data use independent board-level player
  histories for structured team tournaments. The US Chess exporter currently
  supports one individual Swiss section only. Other national variants remain
  unsupported where authoritative current schemas are proprietary or
  undocumented. Players still need the required federation identifiers, birth
  data, exact federation-list spellings, state/region codes, club metadata, and
  manual organizer review before submission.
- Administrative printing now includes the main Swiss-Manager-style lists and
  batch output, but it does not reproduce every proprietary print-template
  customization, visual preview detail, or federation-specific form layout.
- The supported tie-break criteria now use hardened FIDE 2026 semantics, but the
  catalogue is not exhaustive: specialized FIDE criteria such as Koya, Fore
  Buchholz, tournament/perfect-opponent performance combinations, and
  team-knockout/SSSC compositions remain separate catalogue-expansion work
  rather than semantic corrections to the implemented criteria.
- Title-norm output is an indicative arbiter calculation aid, not an official
  FIDE norm certificate; all title-regulation conditions still require manual
  verification.
- The independent board-level team-player model preserves substitution history
  and supports federation rating exports, but federation-specific per-round
  eligibility windows, captain/lineup submission workflows, and more complex
  board-color allocation rules still require arbiter review or remain
  approximations.
- The desktop UX supports rapid entry, cross-window refresh, cloning, splitting,
  templates, and offline work, but it is still not a pixel- or
  workflow-identical clone of the proprietary Windows multi-window interface.

## Packages

- **`packages/apps/cross/tauri`** — Tauri 2 + Next.js 16 desktop app using
  `tauri-plugin-sql` for local SQLite persistence, with Jest unit tests and
  Playwright E2E tests.
- **`packages/landing`** — Next.js static-export site deployed to GitHub Pages.
- **`packages/data`** — Canonical CSV seed data, DBML schema (`schema.dbml`),
  and a Python/`uv` SQLite port.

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

The `Makefile` also provides shortcuts: `make build`, `make test`, `make fmt`,
`make clippy`, `make check`, `make release`, and `make ci`.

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

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions and pull request
checks.

## License

[MIT](LICENSE)
