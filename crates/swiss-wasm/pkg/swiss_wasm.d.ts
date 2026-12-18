/* tslint:disable */
/* eslint-disable */

/**
 * Render one of the local administration/print reports:
 * alphabetical, starting-rank, pairings, results, cross-table,
 * round-robin-cross-table, match-cards, category-prizes, money-prizes,
 * pairing-checklist, team-composition, board-performance, team-validation,
 * or title-norms.
 */
export function admin_report_json(
  kind: string,
  meta_json: string,
  players_json: string,
  round: number
): string;

/**
 * Parse publicly visible chess-results.com pairing/result HTML for one round.
 * Returns JSON rows keyed by the displayed starting numbers so callers can
 * merge online-entered results back into local pairings.
 */
export function chess_results_results_json(html: string, round: number): string;

/**
 * Serialize one round as chess-results.com result-upload XML.
 * Players must carry chess_results_uid values (importable from the server's
 * alphabetic XML export).
 */
export function chess_results_xml_json(
  players_json: string,
  tournament_number: string,
  security_id: string,
  round: number
): string;

/**
 * Generate an English Chess Federation text rating report. `options_json`
 * contains eventCode/officer/treasurer contact data and optional time-control
 * overrides using the camelCase desktop field names.
 */
export function ecf_report_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

/**
 * Generate the deterministic TRF(x) interchange input consumed by an exact
 * external Dutch pairing engine. `unavailable_ids_json` contains core player
 * ids that must receive a no-pairing target-round cell (withdrawn/inactive or
 * otherwise unavailable players). `engine` is `bbp` or `javafo` and selects
 * the small result-code compatibility differences between those engines.
 */
export function external_pairing_input_json(
  meta_json: string,
  players_json: string,
  target_round: number,
  unavailable_ids_json: string,
  engine: string
): string;

/**
 * Validate and parse the simple white/black pairing-list output produced by
 * bbpPairings or JaVaFo. Output is a JSON array of core Pairing objects with
 * external pairing numbers translated back to the input player ids.
 */
export function external_pairing_parse_json(
  output: string,
  players_json: string,
  target_round: number
): string;

/**
 * Validate and generate the ICU foreign-tournament CSV report. `options_json`
 * uses `website` for the publicly verifiable tournament address.
 */
export function icu_report_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

/**
 * Validate ICU export data and return a JSON array of local validation errors.
 */
export function icu_validate_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

/**
 * Parse a rating-list/player import (auto-detects FIDE-style XML, TRF16, or CSV)
 * and serialize the normalized player records as JSON.
 */
export function import_players_json(input: string): string;

/**
 * Validate and generate the KNSB national fixed-width rating report.
 * `options_json` uses `contact` for the required director/submitter name and
 * e-mail address.
 */
export function knsb_report_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

/**
 * Validate KNSB export data and return a JSON array of local validation errors.
 */
export function knsb_validate_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

/**
 * Diff local/remote player histories. Input shape is the same as offline_merge_json.
 */
export function offline_diff_json(input_json: string): string;

/**
 * Merge remote/offline player state into local state. Input is a JSON object
 * `{ "local": [...], "remote": [...] }` and output is the merged player array.
 */
export function offline_merge_json(input_json: string): string;

/**
 * Encode a complete offline tournament-state package.
 */
export function offline_package_json(
  meta_json: string,
  players_json: string
): string;

/**
 * Encode a complete offline tournament-state package including deterministic
 * schedule creation options. `options_json` is an object with optional
 * `groups`, `third_place`, and `legs` fields.
 */
export function offline_package_with_options_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

/**
 * Pair the next Swiss round.
 * Input: JSON array of TournamentPlayer { player, points, games }.
 * Output: JSON array of Pairing { round, white_id, black_id, bye }.
 */
export function pair_round_json(players_json: string, round: number): string;

/**
 * Pair a Swiss round with explicit options.
 * `acceleration`: none | baku. `total_rounds` is required for Baku virtual points.
 */
export function pair_round_options_json(
  players_json: string,
  round: number,
  total_rounds: number,
  acceleration: string
): string;

/**
 * Adjust PGN metadata against a tournament and return annotation-preserving PGN text.
 */
export function pgn_adjust_text(
  meta_json: string,
  players_json: string,
  input: string,
  ignore_round: boolean
): string;

/**
 * Build a structured, validated PGN import plan against tournament game
 * histories (including pending pairings when supplied by the caller).
 */
export function pgn_import_plan_json(
  players_json: string,
  input: string,
  lenient: boolean
): string;

/**
 * Serialize completed games as annotation-preserving PGN.
 */
export function pgn_json(meta_json: string, players_json: string): string;

/**
 * Parse and validate PGN into annotation-preserving game/tag JSON.
 */
export function pgn_parse_json(input: string): string;

/**
 * Validate standalone movetext against an externally supplied tournament
 * result and return the structured game/diagnostics as JSON.
 */
export function pgn_validate_movetext_for_result_json(
  input: string,
  expected_result: string
): string;

/**
 * Validate one standalone movetext fragment and return its structured game,
 * diagnostics, and canonical annotation-preserving text as JSON.
 */
export function pgn_validate_movetext_json(input: string): string;

/**
 * Generate round-specific professional print layouts.
 * `kind`: pairing-sheet | result-slips.
 */
export function print_layout_json(
  meta_json: string,
  players_json: string,
  kind: string,
  round: number
): string;

/**
 * Apply a structured print template to generated report HTML. The template
 * controls page setup, typography, headers/footers, metadata rows, column
 * visibility/order, and pagination behavior without accepting arbitrary CSS.
 */
export function print_template_apply_json(
  html: string,
  template_json: string,
  context_json: string
): string;

/**
 * Return the standard print-template document as JSON. It preserves the
 * existing generated report layout and acts as the migration/default template.
 */
export function print_template_default_json(): string;

/**
 * Validate a structured print template and return `{ valid, errors }` JSON.
 */
export function print_template_validate_json(template_json: string): string;

/**
 * Allocate configured prizes and return the complete structured allocation
 * and audit document as JSON.
 */
export function prize_allocation_json(
  meta_json: string,
  players_json: string
): string;

/**
 * Generate a print-friendly report. `kind`: text | html | excel | dwz.
 */
export function report_json(
  meta_json: string,
  players_json: string,
  kind: string
): string;

/**
 * Resolve one slot to a player index (into the `players` array) or null
 * while its feeders are incomplete. `slot_json` is a Slot object as
 * produced by `schedule_json`; `format`/`players_json`/`opts_json` must
 * match the schedule the slot came from.
 */
export function resolve_slot_json(
  slot_json: string,
  format: string,
  players_json: string,
  opts_json: string
): string;

/**
 * Full round-robin schedule (circle method).
 * Output: JSON array of Pairing for rounds 1..=rounds.
 */
export function round_robin_json(players_json: string, rounds: number): string;

/**
 * Full planned schedule for any format.
 * `format`: swiss | round_robin | single_elimination | double_elimination |
 * group_stage | double_round_robin. `opts_json`: ScheduleOpts { rounds, groups,
 * third_place, legs, current_round }.
 * Output: Schedule { rounds: [{round, bracket?, pairs: [{white, black?,
 * bye, third_place?, group?}]}], groups: [{name, members}] } where slots
 * are {kind:"player",index} | {kind:"winner",round,index} |
 * {kind:"loser",round,index} | {kind:"group_top",group,rank}.
 */
export function schedule_json(
  format: string,
  players_json: string,
  opts_json: string
): string;

/**
 * Standings using a caller-selected tie-break sequence. `tiebreaks_json` is a
 * JSON array of snake_case TiebreakKey strings; an empty array uses defaults.
 */
export function standings_config_json(
  players_json: string,
  tiebreaks_json: string
): string;

/**
 * Standings with an explicit tie-break regulation context (pairing scheme,
 * unplayed-round policy, withdrawal semantics, scheduled rounds, and scoring
 * scale). `context_json` may be empty for the default FIDE individual Swiss
 * rules.
 */
export function standings_context_json(
  players_json: string,
  tiebreaks_json: string,
  context_json: string
): string;

/**
 * Standings with Buchholz / Sonneborn-Berger / average / progress tiebreaks
 * plus played/won/drawn/lost. Output: JSON array of Standing sorted by rank.
 */
export function standings_json(players_json: string): string;

/**
 * Generate documented Swiss-Manager XML interchange data.
 * `kind`: players | results.
 */
export function swiss_manager_xml_json(
  players_json: string,
  kind: string
): string;

/**
 * Materialize independent board-level players and individual game histories
 * from structured team rosters/results. Output is a TournamentPlayer array
 * suitable for federation rating exports and board-performance calculations.
 */
export function team_board_level_players_json(players_json: string): string;

/**
 * Validate one structured color-accurate team-match sheet. Inputs are the
 * first/white-on-board-one team Player object, second team Player object, and
 * a TeamBoardGame array. Output is a JSON array of validation problems.
 */
export function team_board_match_validate_json(
  first_player_json: string,
  second_player_json: string,
  boards_json: string,
  board_count: number | null | undefined,
  enforce_board_order: boolean,
  expected_first_points?: number | null,
  expected_second_points?: number | null
): string;

/**
 * Calculate aggregate first/second team points from color-accurate board
 * games using alternating team colors down the match sheet.
 */
export function team_board_totals_json(boards_json: string): string;

/**
 * Validate structured team rosters in a TournamentPlayer array. Returns a
 * JSON array of human-readable problems; an empty array means validation passed.
 */
export function team_rosters_validate_json(
  players_json: string,
  board_count: number | null | undefined,
  enforce_board_order: boolean
): string;

/**
 * Serialize players and tournament metadata as FIDE TRF16 fixed-width text.
 */
export function trf16_json(meta_json: string, players_json: string): string;

/**
 * Validate and generate a ZIP archive containing the three US Chess draft-2C
 * DBF upload files. The returned byte array is binary ZIP data.
 */
export function uscf_report_zip(
  meta_json: string,
  players_json: string,
  options_json: string
): Uint8Array;

/**
 * Validate USCF export data and return a JSON array of local validation errors.
 */
export function uscf_validate_json(
  meta_json: string,
  players_json: string,
  options_json: string
): string;

export type InitInput =
  RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly admin_report_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number
  ) => [number, number, number, number];
  readonly chess_results_results_json: (
    a: number,
    b: number,
    c: number
  ) => [number, number, number, number];
  readonly chess_results_xml_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number
  ) => [number, number, number, number];
  readonly ecf_report_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly external_pairing_input_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
    h: number,
    i: number
  ) => [number, number, number, number];
  readonly external_pairing_parse_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number
  ) => [number, number, number, number];
  readonly icu_report_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly icu_validate_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly import_players_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly knsb_report_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly knsb_validate_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly offline_diff_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly offline_merge_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly offline_package_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly offline_package_with_options_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly pair_round_json: (
    a: number,
    b: number,
    c: number
  ) => [number, number, number, number];
  readonly pair_round_options_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly pgn_adjust_text: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number
  ) => [number, number, number, number];
  readonly pgn_import_plan_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number
  ) => [number, number, number, number];
  readonly pgn_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly pgn_parse_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly pgn_validate_movetext_for_result_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly pgn_validate_movetext_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly print_layout_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number
  ) => [number, number, number, number];
  readonly print_template_apply_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly print_template_default_json: () => [number, number, number, number];
  readonly print_template_validate_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly prize_allocation_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly report_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly resolve_slot_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
    h: number
  ) => [number, number, number, number];
  readonly round_robin_json: (
    a: number,
    b: number,
    c: number
  ) => [number, number, number, number];
  readonly schedule_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly standings_config_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly standings_context_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly standings_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly swiss_manager_xml_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly team_board_level_players_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly team_board_match_validate_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
    h: number,
    i: number,
    j: number,
    k: number,
    l: number
  ) => [number, number, number, number];
  readonly team_board_totals_json: (
    a: number,
    b: number
  ) => [number, number, number, number];
  readonly team_rosters_validate_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly trf16_json: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => [number, number, number, number];
  readonly uscf_report_zip: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly uscf_validate_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number
  ) => [number, number, number, number];
  readonly __wbindgen_externrefs: WebAssembly.Table;
  readonly __wbindgen_malloc: (a: number, b: number) => number;
  readonly __wbindgen_realloc: (
    a: number,
    b: number,
    c: number,
    d: number
  ) => number;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __externref_table_dealloc: (a: number) => void;
  readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(
  module: { module: SyncInitInput } | SyncInitInput
): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init(
  module_or_path?:
    | { module_or_path: InitInput | Promise<InitInput> }
    | InitInput
    | Promise<InitInput>
): Promise<InitOutput>;
