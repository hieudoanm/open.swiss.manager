use swiss_core::import;
use swiss_core::pairing;
use swiss_core::report::{self, TournamentMeta};
use swiss_core::schedule::{self, Ctx};
use swiss_core::tiebreak;
use swiss_core::types::{
    Acceleration, Format, Player, Standing, TeamBoardGame, TiebreakContext, TiebreakKey,
    TournamentPlayer,
};
use wasm_bindgen::prelude::*;

/// Deserialize players and recompute points from their game history —
/// `points` in the input is ignored (games are the source of truth).
fn load_players(json: &str) -> Result<Vec<TournamentPlayer>, JsValue> {
    let mut players: Vec<TournamentPlayer> =
        serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    for p in &mut players {
        p.points = p.games.iter().map(|g| g.points).sum();
    }
    Ok(players)
}

fn standings_of(players: &[TournamentPlayer]) -> Vec<Standing> {
    tiebreak::ordered_standings(players, &swiss_core::types::default_tiebreaks())
}

fn standings_with_meta(meta: &TournamentMeta, players: &[TournamentPlayer]) -> Vec<Standing> {
    let standings_round = players
        .iter()
        .flat_map(|player| player.games.iter().map(|game| game.round))
        .max()
        .unwrap_or(0);
    tiebreak::ordered_standings_with_context(
        players,
        &meta.admin.tiebreaks,
        meta.tiebreak_context(standings_round),
    )
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, JsValue> {
    serde_json::to_string(v).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn parse_format(s: &str) -> Result<Format, JsValue> {
    Format::parse(s).ok_or_else(|| JsValue::from_str("unknown format"))
}

fn parse_tiebreak_context(json: &str) -> Result<TiebreakContext, JsValue> {
    let mut context = if json.trim().is_empty() {
        TiebreakContext::default()
    } else {
        serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?
    };
    context
        .rules
        .validate_point_overrides(context.win_points, context.draw_points)
        .map_err(|error| JsValue::from_str(&error))?;
    context.apply_rule_point_overrides();
    if !context.win_points.is_finite()
        || context.win_points <= 0.0
        || !context.draw_points.is_finite()
        || context.draw_points < 0.0
        || context.draw_points > context.win_points
    {
        return Err(JsValue::from_str(
            "invalid tie-break scoring scale: require 0 <= draw points <= win points",
        ));
    }
    Ok(context)
}

/// Pair the next Swiss round.
/// Input: JSON array of TournamentPlayer { player, points, games }.
/// Output: JSON array of Pairing { round, white_id, black_id, bye }.
#[wasm_bindgen]
pub fn pair_round_json(players_json: &str, round: u32) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    to_json(&pairing::pair_round(&players, round))
}

/// Pair a Swiss round with explicit options.
/// `acceleration`: none | baku. `total_rounds` is required for Baku virtual points.
#[wasm_bindgen]
pub fn pair_round_options_json(
    players_json: &str,
    round: u32,
    total_rounds: u32,
    acceleration: &str,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let acceleration = Acceleration::parse(acceleration)
        .ok_or_else(|| JsValue::from_str("unknown acceleration"))?;
    to_json(&pairing::pair_round_with_options(
        &players,
        round,
        pairing::PairingOptions {
            acceleration,
            total_rounds,
            ..Default::default()
        },
    ))
}

/// Generate the deterministic TRF(x) interchange input consumed by an exact
/// external Dutch pairing engine. `unavailable_ids_json` contains core player
/// ids that must receive a no-pairing target-round cell (withdrawn/inactive or
/// otherwise unavailable players). `engine` is `bbp` or `javafo` and selects
/// the small result-code compatibility differences between those engines.
#[wasm_bindgen]
pub fn external_pairing_input_json(
    meta_json: &str,
    players_json: &str,
    target_round: u32,
    unavailable_ids_json: &str,
    engine: &str,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let unavailable: std::collections::HashSet<i64> = serde_json::from_str(unavailable_ids_json)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let javafo_compatible = match engine {
        "bbp" | "bbppairings" | "bbp-pairings" => false,
        "javafo" | "javafo-jar" => true,
        _ => return Err(JsValue::from_str("unknown external pairing engine")),
    };
    swiss_core::external_pairing::pairing_trfx(
        &meta,
        &players,
        target_round,
        &unavailable,
        javafo_compatible,
    )
    .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Validate and parse the simple white/black pairing-list output produced by
/// bbpPairings or JaVaFo. Output is a JSON array of core Pairing objects with
/// external pairing numbers translated back to the input player ids.
#[wasm_bindgen]
pub fn external_pairing_parse_json(
    output: &str,
    players_json: &str,
    target_round: u32,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let starts = swiss_core::external_pairing::pairing_numbers(&players);
    let pairings =
        swiss_core::external_pairing::parse_pairing_output(output, &starts, target_round)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_json(&pairings)
}

/// Full round-robin schedule (circle method).
/// Output: JSON array of Pairing for rounds 1..=rounds.
#[wasm_bindgen]
pub fn round_robin_json(players_json: &str, rounds: u32) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    to_json(&pairing::round_robin(&players, rounds))
}

/// Standings with Buchholz / Sonneborn-Berger / average / progress tiebreaks
/// plus played/won/drawn/lost. Output: JSON array of Standing sorted by rank.
#[wasm_bindgen]
pub fn standings_json(players_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    to_json(&standings_of(&players))
}

/// Standings using a caller-selected tie-break sequence. `tiebreaks_json` is a
/// JSON array of snake_case TiebreakKey strings; an empty array uses defaults.
#[wasm_bindgen]
pub fn standings_config_json(players_json: &str, tiebreaks_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let order: Vec<TiebreakKey> = if tiebreaks_json.trim().is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(tiebreaks_json).map_err(|e| JsValue::from_str(&e.to_string()))?
    };
    to_json(&tiebreak::ordered_standings(&players, &order))
}

/// Standings with an explicit tie-break regulation context (pairing scheme,
/// unplayed-round policy, withdrawal semantics, scheduled rounds, and scoring
/// scale). `context_json` may be empty for the default FIDE individual Swiss
/// rules.
#[wasm_bindgen]
pub fn standings_context_json(
    players_json: &str,
    tiebreaks_json: &str,
    context_json: &str,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let order: Vec<TiebreakKey> = if tiebreaks_json.trim().is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(tiebreaks_json).map_err(|e| JsValue::from_str(&e.to_string()))?
    };
    let context = parse_tiebreak_context(context_json)?;
    to_json(&tiebreak::ordered_standings_with_context(
        &players, &order, context,
    ))
}

/// Render one of the local administration/print reports:
/// alphabetical, starting-rank, pairings, results, cross-table,
/// round-robin-cross-table, match-cards, category-prizes, money-prizes,
/// pairing-checklist, team-composition, board-performance, team-validation,
/// or title-norms.
#[wasm_bindgen]
pub fn admin_report_json(
    kind: &str,
    meta_json: &str,
    players_json: &str,
    round: u32,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    if matches!(
        kind,
        "money-prizes"
            | "prize-list"
            | "prize-audit"
            | "prize-audit-report"
            | "prize-certificates"
            | "certificates"
    ) {
        meta.admin
            .validate_prize_configuration()
            .map_err(|error| JsValue::from_str(&error))?;
    }
    swiss_core::admin::report_by_kind(kind, &meta, &players, round)
        .ok_or_else(|| JsValue::from_str("unknown administration report kind"))
}

/// Validate structured team rosters in a TournamentPlayer array. Returns a
/// JSON array of human-readable problems; an empty array means validation passed.
#[wasm_bindgen]
pub fn team_rosters_validate_json(
    players_json: &str,
    board_count: Option<u32>,
    enforce_board_order: bool,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    to_json(&swiss_core::team::validate_rosters(
        &players,
        board_count,
        enforce_board_order,
    ))
}

/// Validate one structured color-accurate team-match sheet. Inputs are the
/// first/white-on-board-one team Player object, second team Player object, and
/// a TeamBoardGame array. Output is a JSON array of validation problems.
#[wasm_bindgen]
pub fn team_board_match_validate_json(
    first_player_json: &str,
    second_player_json: &str,
    boards_json: &str,
    board_count: Option<u32>,
    enforce_board_order: bool,
    expected_first_points: Option<f64>,
    expected_second_points: Option<f64>,
) -> Result<String, JsValue> {
    let first: Player =
        serde_json::from_str(first_player_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let second: Player =
        serde_json::from_str(second_player_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let boards: Vec<TeamBoardGame> =
        serde_json::from_str(boards_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let expected = expected_first_points.zip(expected_second_points);
    to_json(&swiss_core::team::validate_board_match(
        &first,
        &second,
        &boards,
        board_count,
        enforce_board_order,
        expected,
    ))
}

/// Calculate aggregate first/second team points from color-accurate board
/// games using alternating team colors down the match sheet.
#[wasm_bindgen]
pub fn team_board_totals_json(boards_json: &str) -> Result<String, JsValue> {
    let boards: Vec<TeamBoardGame> =
        serde_json::from_str(boards_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_json(&swiss_core::team::team_board_totals(&boards))
}

/// Materialize independent board-level players and individual game histories
/// from structured team rosters/results. Output is a TournamentPlayer array
/// suitable for federation rating exports and board-performance calculations.
#[wasm_bindgen]
pub fn team_board_level_players_json(players_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    to_json(&swiss_core::team::board_level_players(&players))
}

/// Allocate configured prizes and return the complete structured allocation
/// and audit document as JSON.
#[wasm_bindgen]
pub fn prize_allocation_json(meta_json: &str, players_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    meta.admin
        .validate_prize_configuration()
        .map_err(|error| JsValue::from_str(&error))?;
    to_json(&swiss_core::prizes::allocate_prizes(&meta, &players))
}

/// Parse and validate PGN into annotation-preserving game/tag JSON.
#[wasm_bindgen]
pub fn pgn_parse_json(input: &str) -> Result<String, JsValue> {
    to_json(&swiss_core::pgn::parse_pgn(input))
}

/// Validate one standalone movetext fragment and return its structured game,
/// diagnostics, and canonical annotation-preserving text as JSON.
#[wasm_bindgen]
pub fn pgn_validate_movetext_json(input: &str) -> Result<String, JsValue> {
    to_json(&swiss_core::pgn::validate_movetext(input))
}

/// Validate standalone movetext against an externally supplied tournament
/// result and return the structured game/diagnostics as JSON.
#[wasm_bindgen]
pub fn pgn_validate_movetext_for_result_json(
    input: &str,
    expected_result: &str,
) -> Result<String, JsValue> {
    let expected = (!expected_result.trim().is_empty()).then_some(expected_result);
    to_json(&swiss_core::pgn::validate_movetext_for_result(
        input, expected,
    ))
}

/// Build a structured, validated PGN import plan against tournament game
/// histories (including pending pairings when supplied by the caller).
#[wasm_bindgen]
pub fn pgn_import_plan_json(
    players_json: &str,
    input: &str,
    lenient: bool,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let mode = if lenient {
        swiss_core::pgn::PgnImportMode::Lenient
    } else {
        swiss_core::pgn::PgnImportMode::Strict
    };
    to_json(&swiss_core::pgn::parse_and_plan_pgn_import(
        &players, input, mode,
    ))
}

/// Adjust PGN metadata against a tournament and return annotation-preserving PGN text.
#[wasm_bindgen]
pub fn pgn_adjust_text(
    meta_json: &str,
    players_json: &str,
    input: &str,
    ignore_round: bool,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(swiss_core::pgn::adjust_pgn(
        &meta,
        &players,
        input,
        ignore_round,
    ))
}

/// Encode a complete offline tournament-state package.
#[wasm_bindgen]
pub fn offline_package_json(meta_json: &str, players_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    swiss_core::offline::encode_package(&meta, &players)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Encode a complete offline tournament-state package including deterministic
/// schedule creation options. `options_json` is an object with optional
/// `groups`, `third_place`, and `legs` fields.
#[wasm_bindgen]
pub fn offline_package_with_options_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    #[derive(serde::Deserialize)]
    struct Options {
        groups: Option<usize>,
        third_place: Option<bool>,
        legs: Option<u32>,
    }
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let options: Options =
        serde_json::from_str(options_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    swiss_core::offline::encode_package_with_options(
        &meta,
        &players,
        options.groups,
        options.third_place,
        options.legs,
    )
    .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Merge remote/offline player state into local state. Input is a JSON object
/// `{ "local": [...], "remote": [...] }` and output is the merged player array.
#[wasm_bindgen]
pub fn offline_merge_json(input_json: &str) -> Result<String, JsValue> {
    #[derive(serde::Deserialize)]
    struct MergeInput {
        local: Vec<TournamentPlayer>,
        remote: Vec<TournamentPlayer>,
    }
    let input: MergeInput =
        serde_json::from_str(input_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let mut local = input.local;
    let mut remote = input.remote;
    for players in [&mut local, &mut remote] {
        for player in players.iter_mut() {
            player.points = player.games.iter().map(|g| g.points).sum();
        }
    }
    to_json(&swiss_core::offline::merge_players(&local, &remote))
}

/// Diff local/remote player histories. Input shape is the same as offline_merge_json.
#[wasm_bindgen]
pub fn offline_diff_json(input_json: &str) -> Result<String, JsValue> {
    #[derive(serde::Deserialize)]
    struct MergeInput {
        local: Vec<TournamentPlayer>,
        remote: Vec<TournamentPlayer>,
    }
    let input: MergeInput =
        serde_json::from_str(input_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_json(&swiss_core::offline::diff_players(
        &input.local,
        &input.remote,
    ))
}

/// Full planned schedule for any format.
/// `format`: swiss | round_robin | single_elimination | double_elimination |
/// group_stage | double_round_robin. `opts_json`: ScheduleOpts { rounds, groups,
/// third_place, legs, current_round }.
/// Output: Schedule { rounds: [{round, bracket?, pairs: [{white, black?,
/// bye, third_place?, group?}]}], groups: [{name, members}] } where slots
/// are {kind:"player",index} | {kind:"winner",round,index} |
/// {kind:"loser",round,index} | {kind:"group_top",group,rank}.
#[wasm_bindgen]
pub fn schedule_json(format: &str, players_json: &str, opts_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let opts: schedule::ScheduleOpts = if opts_json.is_empty() {
        Default::default()
    } else {
        serde_json::from_str(opts_json).map_err(|e| JsValue::from_str(&e.to_string()))?
    };
    to_json(&schedule::schedule(parse_format(format)?, &players, &opts))
}

/// Resolve one slot to a player index (into the `players` array) or null
/// while its feeders are incomplete. `slot_json` is a Slot object as
/// produced by `schedule_json`; `format`/`players_json`/`opts_json` must
/// match the schedule the slot came from.
#[wasm_bindgen]
pub fn resolve_slot_json(
    slot_json: &str,
    format: &str,
    players_json: &str,
    opts_json: &str,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let slot: schedule::Slot =
        serde_json::from_str(slot_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let opts: schedule::ScheduleOpts = if opts_json.is_empty() {
        Default::default()
    } else {
        serde_json::from_str(opts_json).map_err(|e| JsValue::from_str(&e.to_string()))?
    };
    let sched = schedule::schedule(parse_format(format)?, &players, &opts);
    let ctx = Ctx {
        players: &players,
        sched: &sched,
    };
    match ctx.resolve(&slot) {
        Some(i) => Ok(i.to_string()),
        None => Ok("null".to_string()),
    }
}

/// Parse a rating-list/player import (auto-detects FIDE-style XML, TRF16, or CSV)
/// and serialize the normalized player records as JSON.
#[wasm_bindgen]
pub fn import_players_json(input: &str) -> Result<String, JsValue> {
    serde_json::to_string(&import::parse_players(input))
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Serialize players and tournament metadata as FIDE TRF16 fixed-width text.
#[wasm_bindgen]
pub fn trf16_json(meta_json: &str, players_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(report::trf16(
        &meta,
        &players,
        &standings_with_meta(&meta, &players),
    ))
}

/// Serialize completed games as annotation-preserving PGN.
#[wasm_bindgen]
pub fn pgn_json(meta_json: &str, players_json: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(report::pgn_export(&meta, &players))
}

/// Serialize one round as chess-results.com result-upload XML.
/// Players must carry chess_results_uid values (importable from the server's
/// alphabetic XML export).
#[wasm_bindgen]
pub fn chess_results_xml_json(
    players_json: &str,
    tournament_number: &str,
    security_id: &str,
    round: u32,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    Ok(report::chess_results_xml(
        &players,
        tournament_number,
        security_id,
        round,
    ))
}

/// Parse publicly visible chess-results.com pairing/result HTML for one round.
/// Returns JSON rows keyed by the displayed starting numbers so callers can
/// merge online-entered results back into local pairings.
#[wasm_bindgen]
pub fn chess_results_results_json(html: &str, round: u32) -> Result<String, JsValue> {
    let rows = swiss_core::chess_results::parse_pairing_results_html(html, round)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&rows).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Generate an English Chess Federation text rating report. `options_json`
/// contains eventCode/officer/treasurer contact data and optional time-control
/// overrides using the camelCase desktop field names.
#[wasm_bindgen]
pub fn ecf_report_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let raw: serde_json::Value =
        serde_json::from_str(options_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let text = |camel: &str, snake: &str| {
        raw.get(camel)
            .or_else(|| raw.get(snake))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let number = |camel: &str, snake: &str| {
        raw.get(camel)
            .or_else(|| raw.get(snake))
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
    };
    let options = report::EcfReportOptions {
        event_code: text("eventCode", "event_code"),
        results_officer: text("resultsOfficer", "results_officer"),
        results_officer_address: text("resultsOfficerAddress", "results_officer_address"),
        treasurer: text("treasurer", "treasurer"),
        treasurer_address: text("treasurerAddress", "treasurer_address"),
        minutes_for_game: number("minutesForGame", "minutes_for_game"),
        seconds_per_move: number("secondsPerMove", "seconds_per_move"),
    };
    report::ecf_rating_file(&meta, &players, &options)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

fn option_text(raw: &serde_json::Value, camel: &str, snake: &str) -> String {
    raw.get(camel)
        .or_else(|| raw.get(snake))
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn option_bool(raw: &serde_json::Value, camel: &str, snake: &str) -> bool {
    raw.get(camel)
        .or_else(|| raw.get(snake))
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

fn parse_options_json(options_json: &str) -> Result<serde_json::Value, JsValue> {
    if options_json.trim().is_empty() {
        return Ok(serde_json::json!({}));
    }
    let value: serde_json::Value =
        serde_json::from_str(options_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    if !value.is_object() {
        return Err(JsValue::from_str("options must be a JSON object"));
    }
    Ok(value)
}

fn uscf_options_from_value(raw: &serde_json::Value) -> swiss_core::federation::UscfReportOptions {
    let text = |camel: &str, snake: &str| option_text(raw, camel, snake);
    swiss_core::federation::UscfReportOptions {
        event_id: text("eventId", "event_id"),
        affiliate_id: text("affiliateId", "affiliate_id"),
        state: text("state", "state"),
        zipcode: text("zipCode", "zipcode"),
        country: text("country", "country"),
        send_crosstable: text("sendCrosstable", "send_crosstable"),
        chief_td_id: text("chiefTdId", "chief_td_id"),
        assistant_td_id: text("assistantTdId", "assistant_td_id"),
        other_td_ids: text("otherTdIds", "other_td_ids"),
        section_name: text("sectionName", "section_name"),
        rating_system: text("ratingSystem", "rating_system"),
        section_type: text("sectionType", "section_type"),
        grand_prix_status: text("grandPrixStatus", "grand_prix_status"),
        grand_prix_points: text("grandPrixPoints", "grand_prix_points"),
        fide_rated: option_bool(raw, "fideRated", "fide_rated"),
        fide_chief_arbiter_id: text("fideChiefArbiterId", "fide_chief_arbiter_id"),
        fide_deputy_arbiter_id: text("fideDeputyArbiterId", "fide_deputy_arbiter_id"),
    }
}

fn federation_inputs(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<(TournamentMeta, Vec<TournamentPlayer>, serde_json::Value), JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let options = parse_options_json(options_json)?;
    Ok((meta, players, options))
}

/// Validate and generate the KNSB national fixed-width rating report.
/// `options_json` uses `contact` for the required director/submitter name and
/// e-mail address.
#[wasm_bindgen]
pub fn knsb_report_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let (meta, players, raw) = federation_inputs(meta_json, players_json, options_json)?;
    let standings = standings_with_meta(&meta, &players);
    let options = swiss_core::federation::KnsbReportOptions {
        contact: option_text(&raw, "contact", "contact"),
    };
    swiss_core::federation::knsb_rating_file(&meta, &players, &standings, &options)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Validate KNSB export data and return a JSON array of local validation errors.
#[wasm_bindgen]
pub fn knsb_validate_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let (meta, players, raw) = federation_inputs(meta_json, players_json, options_json)?;
    let options = swiss_core::federation::KnsbReportOptions {
        contact: option_text(&raw, "contact", "contact"),
    };
    to_json(&swiss_core::federation::validate_knsb_report(
        &meta, &players, &options,
    ))
}

/// Validate and generate the ICU foreign-tournament CSV report. `options_json`
/// uses `website` for the publicly verifiable tournament address.
#[wasm_bindgen]
pub fn icu_report_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let (meta, players, raw) = federation_inputs(meta_json, players_json, options_json)?;
    let options = swiss_core::federation::IcuReportOptions {
        website: option_text(&raw, "website", "website"),
    };
    swiss_core::federation::icu_rating_file(&meta, &players, &options)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Validate ICU export data and return a JSON array of local validation errors.
#[wasm_bindgen]
pub fn icu_validate_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let (meta, players, raw) = federation_inputs(meta_json, players_json, options_json)?;
    let options = swiss_core::federation::IcuReportOptions {
        website: option_text(&raw, "website", "website"),
    };
    to_json(&swiss_core::federation::validate_icu_report(
        &meta, &players, &options,
    ))
}

/// Validate and generate a ZIP archive containing the three US Chess draft-2C
/// DBF upload files. The returned byte array is binary ZIP data.
#[wasm_bindgen]
pub fn uscf_report_zip(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<Vec<u8>, JsValue> {
    let (meta, players, raw) = federation_inputs(meta_json, players_json, options_json)?;
    let options = uscf_options_from_value(&raw);
    swiss_core::federation::uscf_zip(&meta, &players, &options)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Validate USCF export data and return a JSON array of local validation errors.
#[wasm_bindgen]
pub fn uscf_validate_json(
    meta_json: &str,
    players_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let (meta, players, raw) = federation_inputs(meta_json, players_json, options_json)?;
    let options = uscf_options_from_value(&raw);
    to_json(&swiss_core::federation::validate_uscf_report(
        &meta, &players, &options,
    ))
}

/// Generate documented Swiss-Manager XML interchange data.
/// `kind`: players | results.
#[wasm_bindgen]
pub fn swiss_manager_xml_json(players_json: &str, kind: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    match kind {
        "players" | "player" => Ok(report::swiss_manager_players_xml(&players)),
        "results" | "result" | "games" => Ok(report::swiss_manager_results_xml(&players)),
        _ => Err(JsValue::from_str("unknown Swiss-Manager XML kind")),
    }
}

/// Generate round-specific professional print layouts.
/// `kind`: pairing-sheet | result-slips.
#[wasm_bindgen]
pub fn print_layout_json(
    meta_json: &str,
    players_json: &str,
    kind: &str,
    round: u32,
) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    match kind {
        "pairing-sheet" | "pairings-html" => Ok(report::html_pairing_sheet(&meta, &players, round)),
        "result-slips" | "slips" => Ok(report::html_result_slips(&meta, &players, round)),
        _ => Err(JsValue::from_str("unknown print layout kind")),
    }
}

/// Validate a structured print template and return `{ valid, errors }` JSON.
#[wasm_bindgen]
pub fn print_template_validate_json(template_json: &str) -> Result<String, JsValue> {
    let template: swiss_core::print_template::PrintTemplate =
        serde_json::from_str(template_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let errors = template.validation_errors();
    to_json(&serde_json::json!({
        "valid": errors.is_empty(),
        "errors": errors,
    }))
}

/// Return the standard print-template document as JSON. It preserves the
/// existing generated report layout and acts as the migration/default template.
#[wasm_bindgen]
pub fn print_template_default_json() -> Result<String, JsValue> {
    to_json(&swiss_core::print_template::default_print_template())
}

/// Apply a structured print template to generated report HTML. The template
/// controls page setup, typography, headers/footers, metadata rows, column
/// visibility/order, and pagination behavior without accepting arbitrary CSS.
#[wasm_bindgen]
pub fn print_template_apply_json(
    html: &str,
    template_json: &str,
    context_json: &str,
) -> Result<String, JsValue> {
    let template: swiss_core::print_template::PrintTemplate =
        serde_json::from_str(template_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let context: swiss_core::print_template::PrintTemplateContext =
        if context_json.trim().is_empty() {
            Default::default()
        } else {
            serde_json::from_str(context_json).map_err(|e| JsValue::from_str(&e.to_string()))?
        };
    swiss_core::print_template::apply_print_template(html, &template, &context)
        .map_err(|error| JsValue::from_str(&error))
}

/// Generate a print-friendly report. `kind`: text | html | excel | dwz.
#[wasm_bindgen]
pub fn report_json(meta_json: &str, players_json: &str, kind: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let standings = standings_with_meta(&meta, &players);
    match kind {
        "text" | "txt" => Ok(report::text_report(&meta, &standings)),
        "html" | "excel" | "xls" => Ok(report::html_report_detailed(&meta, &standings, &players)),
        "dwz" | "dwz-xml" | "dsb" => {
            report::dwz_xml(&meta, &players).map_err(|e| JsValue::from_str(&e.to_string()))
        }
        _ => Err(JsValue::from_str("unknown report kind")),
    }
}
