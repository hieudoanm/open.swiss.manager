use swiss_core::import;
use swiss_core::pairing;
use swiss_core::report::{self, TournamentMeta};
use swiss_core::schedule::{self, Ctx};
use swiss_core::tiebreak;
use swiss_core::types::{Acceleration, Format, Standing, TournamentPlayer};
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
    let out: Vec<Standing> = players
        .iter()
        .map(|p| Standing {
            player: p.player.clone(),
            points: p.points,
            buchholz: tiebreak::buchholz(p, players),
            sonneborn_berger: tiebreak::sonneborn_berger(p, players),
            average: tiebreak::average(p, players),
            progress: tiebreak::progress(p),
            played: p.games.len(),
            won: p.won(),
            drawn: p.drawn(),
            lost: p.lost(),
            rank: 0,
        })
        .collect();
    let keys: Vec<_> = out
        .iter()
        .map(|s| {
            (
                s.points,
                s.buchholz,
                s.sonneborn_berger,
                s.average,
                s.progress,
                s.player.rating.unwrap_or(0),
            )
        })
        .collect();
    let mut idx: Vec<usize> = (0..out.len()).collect();
    idx.sort_by(|&a, &b| {
        keys[b]
            .partial_cmp(&keys[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    idx.iter()
        .enumerate()
        .map(|(rank, &i)| {
            let mut s = out[i].clone();
            s.rank = rank + 1;
            s
        })
        .collect()
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, JsValue> {
    serde_json::to_string(v).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn parse_format(s: &str) -> Result<Format, JsValue> {
    Format::parse(s).ok_or_else(|| JsValue::from_str("unknown format"))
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
    Ok(report::trf16(&meta, &players, &standings_of(&players)))
}

/// Serialize completed games as result-only PGN.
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

/// Generate a print-friendly report. `kind`: text | html | excel | dwz.
#[wasm_bindgen]
pub fn report_json(meta_json: &str, players_json: &str, kind: &str) -> Result<String, JsValue> {
    let players = load_players(players_json)?;
    let meta: TournamentMeta =
        serde_json::from_str(meta_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let standings = standings_of(&players);
    match kind {
        "text" | "txt" => Ok(report::text_report(&meta, &standings)),
        "html" | "excel" | "xls" => Ok(report::html_report_detailed(&meta, &standings, &players)),
        "dwz" | "dwz-xml" | "dsb" => {
            report::dwz_xml(&meta, &players).map_err(|e| JsValue::from_str(&e.to_string()))
        }
        _ => Err(JsValue::from_str("unknown report kind")),
    }
}
