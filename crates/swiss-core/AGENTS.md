# AGENTS.md — swiss-core

Pure Rust library: tournament types, schedule/pairing engines, tiebreaks,
SQLite store. No binary of its own.

## Structure

- `src/types.rs` — `Format`, `Acceleration`, `Player` (chess metadata,
  national rating ID, and chess-results UID), `TournamentPlayer` (player +
  points + `GameRecord`s, including result kind and optional SAN movetext),
  `Standing`, `Pairing`, `Bracket`, `GameResultKind`, prizes/categories
- `src/admin.rs` — administrative/print lists, prize report rendering, team
  validation, board-performance reports, and indicative title-norm calculations
- `src/prizes.rs` — deterministic prize eligibility, tie-sharing,
  one-prize-per-player redistribution, manual allocations, and audit output
- `src/offline.rs` / `src/pgn.rs` / `src/chess.rs` — offline state
  packages/merges, annotation-preserving PGN parse/import/adjustment utilities,
  and the internal legal-chess/SAN validation engine
- `src/print_template.rs` — structured print-template validation, template
  library selection, and conservative controlled-HTML report transformation
- `src/federation.rs` — validated KNSB fixed-width, ICU foreign-tournament CSV,
  and one-section US Chess draft-2C DBF/ZIP national federation exports
- `src/schedule.rs` — `schedule(format, players, opts) -> Schedule`:
  `PlannedRound`s of `PlannedPair`s whose `Slot`s (`player` / `winner` /
  `loser` / `group_top`) resolve via `Ctx::resolve` against recorded games.
  Swiss delegates per-round pairing to `pairing::pair_round` on simulated
  history
- `src/pairing.rs` — deterministic built-in Dutch-style Swiss pairing (score
  groups, transpositions, downfloats, colour allocation, optional Baku
  acceleration) + circle-method round-robin; exact FIDE Dutch pairing is
  delegated through `external_pairing.rs` to bbpPairings/JaVaFo
- `src/tiebreak.rs` — configurable Buchholz family (including Fore
  Buchholz counterfactual final-round draws), Sonneborn-Berger, Koya,
  perfect/opponent performance ratings (PTP/APRO/APPO), team match points
  (MPvGP), direct-encounter/progress/black-game/rating tiebreaks; team
  scores are classified scale-independently using reciprocal game records
- `src/db.rs` — `Store` (rusqlite, `cfg(not(wasm32))`): tournaments, players,
  games, schedule-driven `pair_round`, `record_result`, `standings`, `export`

## Conventions

- Everything is index-based: `Slot::Player.index` and `GroupPlan.members`
  refer to the `players` slice order passed to `schedule()`.
- Individual scores are traditionally `f64` points (1 / 0.5 / 0). Team events
  may use 2/1/0 match points or arbitrary aggregate game points, so result
  classification must use reciprocal game records rather than hard-coded
  equality with `1.0`/`0.5`; elimination formats treat draws as unresolved.
- `rusqlite` must stay behind `cfg(not(target_arch = "wasm32"))` —
  `swiss-wasm` builds this crate for wasm32.
- Keep it dependency-light; serde/serde_json/anyhow only.

## Validation

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p swiss-core
```

Schedule tests live in `src/schedule.rs` (`#[cfg(test)]`): single/double
elimination, group stage, Swiss next-round emission.
