mod figlet;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use swiss_core::db::Store;
use swiss_core::external_pairing::ExternalPairingEngine;
use swiss_core::import::parse_players;
use swiss_core::report::{self, EcfReportOptions, TournamentMeta};
use swiss_core::types::{
    Acceleration, DirectEncounterForfeitPolicy, Format, GameResultKind, Player, PlayerAdmin,
    RatingListEntry, RoundRobinWithdrawalPolicy, TeamBoardGame, TeamPlayer, TiebreakKey,
    TiebreakRules, UnplayedRoundPolicy,
};

#[derive(Parser)]
#[command(
    name = "swiss-manager",
    version,
    about = "OpenSwissManager — Swiss-system tournament manager"
)]
struct Cli {
    /// SQLite database path (default: swiss-manager.db in cwd)
    #[arg(long, global = true, default_value = "swiss-manager.db")]
    db: String,

    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Args, Clone, Default)]
struct TiebreakRuleFlags {
    /// Unplayed-round policy for Buchholz/cuts/median: fide2026 | actual_opponent_score | exclude_unplayed | exclude_byes | exclude_forfeits
    #[arg(long)]
    tiebreak_buchholz_unplayed: Option<String>,
    /// Unplayed-round policy for Sonneborn-Berger
    #[arg(long)]
    tiebreak_sonneborn_berger_unplayed: Option<String>,
    /// Unplayed-round policy for average opponent Buchholz
    #[arg(long)]
    tiebreak_average_opponent_buchholz_unplayed: Option<String>,
    /// Direct-encounter forfeits: fide | include | exclude
    #[arg(long)]
    tiebreak_direct_encounter_forfeits: Option<String>,
    /// Round-robin withdrawal status handling: status_markers | count_normally
    #[arg(long)]
    tiebreak_round_robin_withdrawals: Option<String>,
    /// Federation/team win-point scale used for tournament scores and unplayed-round tie-break rules
    #[arg(long)]
    tiebreak_win_points: Option<f64>,
    /// Federation/team draw-point scale used for tournament scores and unplayed-round tie-break rules
    #[arg(long)]
    tiebreak_draw_points: Option<f64>,
}

fn parse_unplayed_policy(input: &str) -> Result<UnplayedRoundPolicy> {
    UnplayedRoundPolicy::parse(input).ok_or_else(|| {
        anyhow::anyhow!(
            "unknown unplayed-round policy '{}' (use fide2026, actual_opponent_score, exclude_unplayed, exclude_byes, or exclude_forfeits)",
            input
        )
    })
}

fn apply_tiebreak_rule_flags(rules: &mut TiebreakRules, flags: &TiebreakRuleFlags) -> Result<()> {
    if let Some(value) = flags.tiebreak_buchholz_unplayed.as_deref() {
        rules.unplayed.buchholz = parse_unplayed_policy(value)?;
    }
    if let Some(value) = flags.tiebreak_sonneborn_berger_unplayed.as_deref() {
        rules.unplayed.sonneborn_berger = parse_unplayed_policy(value)?;
    }
    if let Some(value) = flags.tiebreak_average_opponent_buchholz_unplayed.as_deref() {
        rules.unplayed.average_opponent_buchholz = parse_unplayed_policy(value)?;
    }
    if let Some(value) = flags.tiebreak_direct_encounter_forfeits.as_deref() {
        rules.direct_encounter_forfeits = DirectEncounterForfeitPolicy::parse(value)
            .ok_or_else(|| anyhow::anyhow!("unknown direct-encounter forfeit policy '{value}'"))?;
    }
    if let Some(value) = flags.tiebreak_round_robin_withdrawals.as_deref() {
        rules.round_robin_withdrawals = RoundRobinWithdrawalPolicy::parse(value)
            .ok_or_else(|| anyhow::anyhow!("unknown round-robin withdrawal policy '{value}'"))?;
    }
    if let Some(points) = flags.tiebreak_win_points {
        if points <= 0.0 {
            anyhow::bail!("--tiebreak-win-points must be positive");
        }
        rules.win_points = Some(points);
    }
    if let Some(points) = flags.tiebreak_draw_points {
        if points < 0.0 {
            anyhow::bail!("--tiebreak-draw-points must not be negative");
        }
        rules.draw_points = Some(points);
    }
    if let (Some(win), Some(draw)) = (rules.win_points, rules.draw_points) {
        if draw > win {
            anyhow::bail!("draw points must not exceed win points");
        }
    }
    Ok(())
}

fn federation_options_value<'a>(
    json: &'a serde_json::Value,
    camel: &str,
    snake: &str,
) -> Option<&'a serde_json::Value> {
    json.get(camel).or_else(|| json.get(snake))
}

fn federation_options_string(json: &serde_json::Value, camel: &str, snake: &str) -> String {
    federation_options_value(json, camel, snake)
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn federation_options_bool(json: &serde_json::Value, camel: &str, snake: &str) -> bool {
    federation_options_value(json, camel, snake)
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

fn parse_federation_options_json(input: Option<&str>) -> anyhow::Result<serde_json::Value> {
    match input.map(str::trim).filter(|input| !input.is_empty()) {
        None => Ok(serde_json::json!({})),
        Some(input) => {
            let value: serde_json::Value = serde_json::from_str(input)
                .context("--federation-options-json must be a JSON object")?;
            if !value.is_object() {
                anyhow::bail!("--federation-options-json must be a JSON object");
            }
            Ok(value)
        }
    }
}

fn uscf_options_from_json(json: &serde_json::Value) -> swiss_core::federation::UscfReportOptions {
    let text = |camel: &str, snake: &str| federation_options_string(json, camel, snake);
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
        fide_rated: federation_options_bool(json, "fideRated", "fide_rated"),
        fide_chief_arbiter_id: text("fideChiefArbiterId", "fide_chief_arbiter_id"),
        fide_deputy_arbiter_id: text("fideDeputyArbiterId", "fide_deputy_arbiter_id"),
    }
}

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
enum Commands {
    /// Create a tournament
    New {
        name: String,
        /// swiss | team-swiss | round-robin | team-round-robin | single-elimination | double-elimination | group-stage | double-round-robin
        #[arg(long, default_value = "swiss")]
        format: String,
        /// Number of rounds (Swiss only; other formats derive it)
        #[arg(long, default_value_t = 7)]
        rounds: u32,
        /// Swiss acceleration method: none | baku
        #[arg(long, default_value = "none")]
        acceleration: String,
        /// Group-stage group count
        #[arg(long, default_value_t = 4)]
        groups: usize,
        /// Play a third-place match (elimination formats)
        #[arg(long)]
        third_place: bool,
        /// Double-round-robin legs
        #[arg(long, default_value_t = 2)]
        legs: u32,
        /// Tournament city for reports/TRF export
        #[arg(long)]
        city: Option<String>,
        /// Host federation code for reports/TRF export
        #[arg(long)]
        federation: Option<String>,
        /// Start date (YYYY/MM/DD)
        #[arg(long)]
        start_date: Option<String>,
        /// End date (YYYY/MM/DD)
        #[arg(long)]
        end_date: Option<String>,
        /// Chief arbiter name/title
        #[arg(long)]
        chief_arbiter: Option<String>,
        /// Deputy arbiter name/title
        #[arg(long)]
        deputy_arbiter: Option<String>,
        /// Time control description
        #[arg(long)]
        time_control: Option<String>,
        /// Comma-separated configurable tie-break order (points,buchholz,sonneborn_berger,...)
        #[arg(long)]
        tiebreaks: Option<String>,
        /// Board count used for team game-point scoring scale and validation metadata
        #[arg(long)]
        board_count: Option<u32>,
        /// Full tournament administration JSON (sites, prizes, categories, dates, tie-breaks, ...)
        #[arg(long)]
        admin_json: Option<String>,
        #[command(flatten)]
        tiebreak_rules: TiebreakRuleFlags,
    },
    /// List tournaments
    List,
    /// Show tournament info
    Show { id: i64 },
    /// Add a player: name [--title GM] [--rating 2500] [--fide-id 12345] [--seed 1] [--group A]
    Add {
        tournament: i64,
        name: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        rating: Option<i64>,
        #[arg(long)]
        fide_id: Option<i64>,
        #[arg(long)]
        seed: Option<i64>,
        #[arg(long)]
        group: Option<String>,
        #[arg(long)]
        federation: Option<String>,
        #[arg(long)]
        sex: Option<String>,
        #[arg(long)]
        birth_date: Option<String>,
        #[arg(long)]
        club: Option<String>,
        /// National federation rating/member identifier (ECF/DSB/Swiss/LOK/etc.)
        #[arg(long)]
        national_id: Option<String>,
        /// chess-results.com unique player id (Uid, not starting rank)
        #[arg(long)]
        chess_results_uid: Option<i64>,
        #[arg(long)]
        family_name: Option<String>,
        #[arg(long)]
        given_name: Option<String>,
        #[arg(long)]
        short_name: Option<String>,
        #[arg(long)]
        national_rating: Option<i64>,
        #[arg(long)]
        k_factor: Option<i64>,
        /// Age/sex/category type such as U12, U20, S50
        #[arg(long)]
        player_type: Option<String>,
        #[arg(long)]
        club_number: Option<String>,
        #[arg(long)]
        club_name: Option<String>,
        /// Federation-specific state/province/region code (for example a US state)
        #[arg(long)]
        region: Option<String>,
        #[arg(long)]
        board_number: Option<u32>,
        #[arg(long)]
        team_number: Option<u32>,
        #[arg(long)]
        rank_correction: Option<i64>,
        #[arg(long)]
        additional_points: Option<f64>,
        #[arg(long)]
        pairing_order: Option<i64>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        source: Option<String>,
        /// Full player administration JSON; explicit flags win when both are supplied
        #[arg(long)]
        admin_json: Option<String>,
    },
    /// Import players from CSV, FIDE-style XML, or TRF16 player records
    ImportPlayers { tournament: i64, path: String },
    /// Exclude/withdraw a player from future rounds (history is retained). The optional round is the first unplayed round; by default it is inferred from the currently incomplete/next round.
    Exclude {
        tournament: i64,
        player: String,
        #[arg(long)]
        round: Option<u32>,
    },
    /// Re-include a previously excluded player
    Continue { tournament: i64, player: String },
    /// Manually set a pairing before automatic pairing fills the round
    SetPairing {
        tournament: i64,
        round: u32,
        white: String,
        black: String,
    },
    /// Manually assign a configurable-score bye (for example 1, 0.5, 0, or team bye points)
    AssignBye {
        tournament: i64,
        round: u32,
        player: String,
        points: f64,
        /// Record the bye as pairing-allocated rather than requested when repairing generated rounds
        #[arg(long)]
        pairing_allocated: bool,
    },
    /// Export tournament as FIDE TRF16 fixed-width text
    ExportTrf { tournament: i64 },
    /// Export completed games as PGN, including optional recorded movetext
    ExportPgn { tournament: i64 },
    /// Export Swiss-Manager XML interchange data: players or results
    ExportSwissManagerXml {
        tournament: i64,
        /// players | results
        #[arg(long, default_value = "players")]
        kind: String,
    },
    /// Export one round as chess-results.com result-upload XML
    ExportChessResultsXml {
        tournament: i64,
        round: u32,
        /// chess-results.com tournament/database number
        #[arg(long)]
        tournament_number: String,
        /// 32-character chess-results.com security id
        #[arg(long)]
        security_id: String,
        /// Replace angle brackets with braces for direct use as the POST body
        #[arg(long)]
        transport_encoded: bool,
    },
    /// Download publicly visible chess-results.com results for one round and merge them into local pairings
    DownloadChessResults {
        tournament: i64,
        round: u32,
        /// chess-results.com tournament/database number
        #[arg(long)]
        tournament_number: String,
    },
    /// Directly POST one round's results to chess-results.com (live server mutation)
    UploadChessResults {
        tournament: i64,
        round: u32,
        /// chess-results.com tournament/database number
        #[arg(long)]
        tournament_number: String,
        /// 32-character chess-results.com security id
        #[arg(long)]
        security_id: String,
    },
    /// POST a prepared tournament XML file to chess-results.com's public UploadXml.aspx form
    PublishChessResultsXml {
        /// Existing chess-results.com tournament XML file; generation schema is not public
        path: String,
    },
    /// Allocate configured prizes and print recipients plus audit diagnostics
    Prizes {
        tournament: i64,
        /// Print the complete structured allocation/audit JSON document
        #[arg(long)]
        json: bool,
    },
    /// Print a text, HTML, or Excel-compatible report to stdout
    Report {
        tournament: i64,
        #[arg(long, default_value = "text")]
        format: String,
        /// Round used by pairing-sheet and result-slips print layouts
        #[arg(long)]
        round: Option<u32>,
        /// ECF event code, required for --format ecf
        #[arg(long)]
        event_code: Option<String>,
        /// ECF results officer (defaults to chief arbiter)
        #[arg(long)]
        results_officer: Option<String>,
        /// ECF results officer email/contact address
        #[arg(long)]
        results_officer_address: Option<String>,
        /// ECF treasurer/contact name
        #[arg(long)]
        treasurer: Option<String>,
        /// ECF treasurer email/contact address
        #[arg(long)]
        treasurer_address: Option<String>,
        /// Minutes for the whole game for ECF export (overrides parsed time control)
        #[arg(long)]
        minutes_for_game: Option<u32>,
        /// Increment in seconds per move for ECF export (overrides parsed time control)
        #[arg(long)]
        seconds_per_move: Option<u32>,
        /// Structured print-template JSON applied to generated HTML reports/layouts
        #[arg(long)]
        print_template: Option<String>,
        /// Federation exporter options as JSON (KNSB contact, ICU website, or USCF ids/section data)
        #[arg(long)]
        federation_options_json: Option<String>,
        /// Write the report to a file instead of stdout. Required for --format uscf, whose value is a ZIP archive.
        #[arg(long)]
        output: Option<String>,
    },
    /// Print the deterministic TRF(x) input used for external exact Dutch pairing without changing the tournament
    PairingInput {
        tournament: i64,
        /// Target round (defaults to the next round)
        #[arg(long)]
        round: Option<u32>,
        /// Interchange dialect: bbp | javafo
        #[arg(long, default_value = "bbp")]
        engine: String,
    },
    /// Generate pairings for the next round and print them
    Pair {
        tournament: i64,
        /// Pairing engine: auto | builtin | bbp | javafo
        #[arg(long, default_value = "auto")]
        engine: String,
        /// Path to bbpPairings(.exe) or javafo.jar; overrides environment detection
        #[arg(long)]
        engine_path: Option<String>,
        /// Java executable used with --engine javafo (default: java)
        #[arg(long)]
        java: Option<String>,
    },
    /// Show pairings of a round
    Games { tournament: i64, round: u32 },
    /// Record a result: swiss-manager result T R "White Name" "Black Name" 1|0.5|0|+|-|D
    Result {
        tournament: i64,
        round: u32,
        white: String,
        black: String,
        /// Score from White's perspective: 1, 0.5, 0, + (black forfeits), - (white forfeits), or D (double forfeit)
        score: String,
        /// Optional SAN movetext for PGN export, without or with the final result token
        #[arg(long)]
        moves: Option<String>,
        /// Exact aggregate white/team points, for example 4.5 in a game-points team match
        #[arg(long, requires = "black_points")]
        white_points: Option<f64>,
        /// Exact aggregate black/team points, for example 3.5 in a game-points team match
        #[arg(long, requires = "white_points")]
        black_points: Option<f64>,
        /// Inline JSON array of independent board-level TeamBoardGame results
        #[arg(long, conflicts_with = "boards_file")]
        boards_json: Option<String>,
        /// Path to a JSON array of independent board-level TeamBoardGame results
        #[arg(long)]
        boards_file: Option<String>,
    },
    /// Replace a team participant's independent board-level roster from JSON text or a file
    SetRoster {
        tournament: i64,
        team: String,
        /// Inline JSON array of TeamPlayer objects
        #[arg(long)]
        json: Option<String>,
        /// Path to a JSON array of TeamPlayer objects
        #[arg(long)]
        file: Option<String>,
    },
    /// Print a team participant's independent board-level roster as JSON
    ShowRoster { tournament: i64, team: String },
    /// Validate structured team rosters, board numbering, and configured board-order policy
    ValidateTeams { tournament: i64 },
    /// Standings using the tournament's configured tie-break sequence
    Standings { tournament: i64 },
    /// Show the planned schedule (slots may be unresolved)
    Schedule { tournament: i64 },
    /// Export tournament as JSON
    Export { tournament: i64 },
    /// Set federation/tournament-specific tie-break regulations without replacing other admin metadata
    SetTiebreakRules {
        tournament: i64,
        #[command(flatten)]
        tiebreak_rules: TiebreakRuleFlags,
    },
    /// Set complete tournament administration metadata from JSON text or a JSON file
    SetTournamentAdmin {
        tournament: i64,
        /// Inline TournamentAdmin JSON
        #[arg(long)]
        json: Option<String>,
        /// Path to TournamentAdmin JSON
        #[arg(long)]
        file: Option<String>,
    },
    /// Set complete player administration metadata from JSON text or a JSON file
    SetPlayerAdmin {
        tournament: i64,
        player: String,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        file: Option<String>,
    },
    /// Import a local/offline rating-list file as a managed immutable list version
    RatingListImport {
        name: String,
        path: String,
        #[arg(long)]
        source: Option<String>,
    },
    /// List locally installed rating-list versions
    RatingLists,
    /// Print entries of a locally installed rating-list version as JSON
    RatingListEntries { list: i64 },
    /// Search locally installed rating-list entries by name, FIDE id, national id, or federation
    RatingListSearch {
        query: String,
        #[arg(long)]
        list: Option<i64>,
        #[arg(long)]
        min_rating: Option<i64>,
        #[arg(long)]
        max_rating: Option<i64>,
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },
    /// List publicly documented direct rating-list sources as JSON
    RatingSources,
    /// Probe remote metadata and installed-version freshness for one source
    RatingSourceProbe { source: String },
    /// Download and atomically install the newest version of a documented rating-list source
    RatingListDownload { source: String },
    /// Activate/roll back to a retained immutable rating-list version
    RatingListActivate { list: i64 },
    /// Refresh tournament player metadata from a local rating-list version
    RatingListUpdate {
        tournament: i64,
        list: i64,
        /// Print the reviewable update plan without changing players
        #[arg(long)]
        preview: bool,
        /// Permit reviewed replacement of conflicting federation identifiers
        #[arg(long)]
        overwrite_identifiers: bool,
    },
    /// Export the complete offline tournament-state package
    ExportState { tournament: i64 },
    /// Import an offline tournament-state package as a new tournament
    ImportState { path: String },
    /// Compare local tournament state with an offline package without changing data
    DiffState { tournament: i64, path: String },
    /// Validate PGN structure, annotations, and SAN moves against chess rules
    ValidatePgn { path: String },
    /// Import validated SAN movetext from a PGN file into matching existing pairings
    ImportPgn {
        tournament: i64,
        path: String,
        /// Import games even when chess-rules validation fails; diagnostics are still reported
        #[arg(long)]
        lenient: bool,
        /// Replace existing movetext instead of skipping pairings that already have annotations
        #[arg(long)]
        overwrite: bool,
    },
    /// Adjust PGN metadata against this tournament and print the corrected PGN
    AdjustPgn {
        tournament: i64,
        path: String,
        #[arg(long)]
        ignore_round: bool,
    },
}

fn post_with_curl(url: &str, body: &str) -> Result<String> {
    let mut child = Command::new("curl")
        .args(["-sS", "-f", "-X", "POST", "--data-binary", "@-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to start curl; install curl or use export-chess-results-xml --transport-encoded")?;
    child
        .stdin
        .as_mut()
        .context("failed to open curl stdin")?
        .write_all(body.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("chess-results.com upload failed: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn html_tag_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{}=", name.to_ascii_lowercase());
    let start = lower.find(&needle)? + needle.len();
    let bytes = tag.as_bytes();
    if start >= bytes.len() {
        return None;
    }
    let quote = bytes[start];
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let end = tag[start + 1..].find(quote as char)? + start + 1;
    Some(decode_basic_entities(&tag[start + 1..end]))
}

fn decode_basic_entities(input: &str) -> String {
    let mut out = input
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    // ASP.NET view-state values are normally alphanumeric/+//= and do not
    // need a full HTML entity decoder. Decode numeric decimal entities that do
    // occur so the values round-trip faithfully.
    let mut idx = 0;
    while let Some(pos) = out[idx..].find("&#").map(|p| p + idx) {
        let digits = pos + 2;
        let mut end = digits;
        while end < out.len() && out.as_bytes()[end].is_ascii_digit() {
            end += 1;
        }
        if end > digits && end < out.len() && out.as_bytes()[end] == b';' {
            if let Ok(code) = out[digits..end].parse::<u32>() {
                if let Some(ch) = char::from_u32(code) {
                    out.replace_range(pos..=end, &ch.to_string());
                    idx = pos + 1;
                    continue;
                }
            }
        }
        idx = pos + 2;
    }
    out
}

fn hidden_inputs(html: &str) -> Vec<(String, String)> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(pos) = lower[offset..].find("<input").map(|p| p + offset) {
        let Some(end_rel) = lower[pos..].find('>') else {
            break;
        };
        let end = pos + end_rel + 1;
        let tag = &html[pos..end];
        if html_tag_attr(tag, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("hidden")) {
            if let (Some(name), Some(value)) = (
                html_tag_attr(tag, "name"),
                html_tag_attr(tag, "value").or(Some(String::new())),
            ) {
                out.push((name, value));
            }
        }
        offset = end;
    }
    out
}

fn html_text_preview(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                text.push(' ');
            }
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }
    decode_basic_entities(&text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(4000)
        .collect()
}

fn multipart_publish_with_curl(url: &str, path: &str) -> Result<String> {
    if !PathBuf::from(path).is_file() {
        anyhow::bail!("tournament XML file does not exist: {}", path);
    }
    let cookie = std::env::temp_dir().join(format!(
        "openswissmanager-chess-results-cookies-{}-{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default()
    ));
    let cookie_arg = cookie.to_string_lossy().to_string();
    let form = Command::new("curl")
        .args(["-sS", "-f", "-L", "-b", &cookie_arg, "-c", &cookie_arg, url])
        .output()
        .context("failed to start curl; install curl to publish chess-results data")?;
    if !form.status.success() {
        let _ = std::fs::remove_file(&cookie);
        let stderr = String::from_utf8_lossy(&form.stderr);
        anyhow::bail!(
            "could not load chess-results upload form: {}",
            stderr.trim()
        );
    }
    let form_html = String::from_utf8(form.stdout)
        .context("chess-results.com upload form returned non-UTF-8 HTML")?;
    let hidden = hidden_inputs(&form_html);
    if !hidden.iter().any(|(name, _)| name == "__VIEWSTATE") {
        let _ = std::fs::remove_file(&cookie);
        anyhow::bail!("chess-results upload form did not contain ASP.NET view state");
    }

    let mut args = vec![
        "-sS".to_string(),
        "-f".to_string(),
        "-L".to_string(),
        "-b".to_string(),
        cookie_arg.clone(),
        "-c".to_string(),
        cookie_arg,
    ];
    for (name, value) in hidden {
        args.push("-F".to_string());
        args.push(format!("{}={}", name, value));
    }
    args.push("-F".to_string());
    args.push(format!("txt_File=@{};type=text/xml", path));
    args.push("-F".to_string());
    args.push("cb_upload=Upload tournament".to_string());
    args.push(url.to_string());
    let output = Command::new("curl")
        .args(&args)
        .output()
        .context("failed to start curl; install curl to publish chess-results data")?;
    let _ = std::fs::remove_file(&cookie);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!(
            "chess-results.com XML publication failed: {}",
            stderr.trim()
        );
    }
    let html = String::from_utf8_lossy(&output.stdout);
    Ok(html_text_preview(&html))
}

fn path_exists(path: &str) -> bool {
    !path.trim().is_empty() && PathBuf::from(path).is_file()
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn managed_bbp_path() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
        })?;
    let candidate = xdg.join("openswissmanager/bbpPairings/bbpPairings.exe");
    candidate.is_file().then_some(candidate)
}

fn configured_bbp() -> Option<PathBuf> {
    for key in ["BBP_PAIRINGS", "BBP_PAIRINGS_EXE"] {
        if let Ok(value) = std::env::var(key) {
            if path_exists(&value) {
                return Some(PathBuf::from(value));
            }
        }
    }
    managed_bbp_path().or_else(|| find_on_path(&["bbpPairings", "bbpPairings.exe"]))
}

fn configured_java(java: Option<&str>) -> PathBuf {
    if let Some(java) = java.filter(|value| !value.trim().is_empty()) {
        return PathBuf::from(java);
    }
    if let Ok(value) = std::env::var("JAVAFO_JAVA") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        let candidate = PathBuf::from(java_home).join("bin/java");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("java")
}

fn configured_javafo(java: Option<&str>) -> Option<ExternalPairingEngine> {
    let jar = std::env::var("JAVAFO_JAR")
        .ok()
        .filter(|value| path_exists(value))?;
    Some(ExternalPairingEngine::JavaFo {
        java: configured_java(java),
        jar: PathBuf::from(jar),
    })
}

/// Resolve the requested pairing engine. `auto` uses bbpPairings when the
/// managed installation/PATH/env configuration is present, then JaVaFo, and
/// otherwise keeps the deterministic built-in fallback.
fn resolve_pairing_engine(
    kind: &str,
    path: Option<&str>,
    java: Option<&str>,
) -> Result<Option<ExternalPairingEngine>> {
    let explicit = path.filter(|value| !value.trim().is_empty());
    match kind {
        "builtin" | "internal" => Ok(None),
        "auto" => {
            if let Some(path) = explicit {
                if !path_exists(path) {
                    anyhow::bail!("pairing engine path does not exist: {}", path);
                }
                let path = PathBuf::from(path);
                if path.extension().is_some_and(|ext| ext == "jar") {
                    return Ok(Some(ExternalPairingEngine::JavaFo {
                        java: configured_java(java),
                        jar: path,
                    }));
                }
                return Ok(Some(ExternalPairingEngine::BbpPairings {
                    executable: path,
                }));
            }
            if let Some(executable) = configured_bbp() {
                return Ok(Some(ExternalPairingEngine::BbpPairings { executable }));
            }
            if let Some(engine) = configured_javafo(java) {
                return Ok(Some(engine));
            }
            Ok(None)
        }
        "bbp" | "bbppairings" | "bbp-pairings" => {
            let executable = if let Some(path) = explicit {
                if !path_exists(path) {
                    anyhow::bail!("bbpPairings executable does not exist: {}", path);
                }
                PathBuf::from(path)
            } else {
                configured_bbp().ok_or_else(|| {
                    anyhow::anyhow!(
                        "bbpPairings not found; run scripts/install-bbp-pairings.sh or set BBP_PAIRINGS"
                    )
                })?
            };
            Ok(Some(ExternalPairingEngine::BbpPairings { executable }))
        }
        "javafo" | "javafo-jar" => {
            let jar = if let Some(path) = explicit {
                if !path_exists(path) {
                    anyhow::bail!("javafo.jar does not exist: {}", path);
                }
                PathBuf::from(path)
            } else {
                PathBuf::from(std::env::var("JAVAFO_JAR").map_err(|_| {
                    anyhow::anyhow!(
                        "JAVAFO_JAR is not set; download javafo.jar from rrweb.org/javafo"
                    )
                })?)
            };
            if !jar.is_file() {
                anyhow::bail!("javafo.jar does not exist: {}", jar.display());
            }
            Ok(Some(ExternalPairingEngine::JavaFo {
                java: configured_java(java),
                jar,
            }))
        }
        other => anyhow::bail!(
            "unknown pairing engine '{}' (use auto, builtin, bbp, or javafo)",
            other
        ),
    }
}

fn get_with_curl(url: &str) -> Result<String> {
    let output = Command::new("curl")
        .args(["-sS", "-f", "-L", url])
        .output()
        .context("failed to start curl; install curl to download chess-results data")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("chess-results.com download failed: {}", stderr.trim());
    }
    String::from_utf8(output.stdout).context("chess-results.com returned non-UTF-8 HTML")
}

fn parse_format(s: &str) -> Result<Format> {
    Format::parse(s).ok_or_else(|| {
        anyhow::anyhow!(
            "unknown format '{}' (use swiss, team-swiss, round-robin, team-round-robin, single-elimination, double-elimination, group-stage, double-round-robin)",
            s
        )
    })
}

fn parse_result_score(input: &str) -> Result<(f64, GameResultKind)> {
    Ok(match input.to_ascii_lowercase().as_str() {
        "1" | "1-0" => (1.0, GameResultKind::Played),
        "0.5" | "1/2-1/2" | "draw" => (0.5, GameResultKind::Played),
        "0" | "0-1" => (0.0, GameResultKind::Played),
        "+" | "+:-" | "white-forfeit" => (1.0, GameResultKind::WhiteForfeitWin),
        "-" | "-:+" | "black-forfeit" => (0.0, GameResultKind::BlackForfeitWin),
        "d" | "-:-" | "double-forfeit" => (0.0, GameResultKind::DoubleForfeit),
        _ => anyhow::bail!("unknown result '{}' (use 1, 0.5, 0, +, -, or D)", input),
    })
}

fn validate_entered_movetext(moves: Option<&str>, points: f64, kind: GameResultKind) -> Result<()> {
    let Some(moves) = moves.filter(|moves| !moves.trim().is_empty()) else {
        return Ok(());
    };
    let expected = match (kind, points) {
        (GameResultKind::Played, 1.0) => Some("1-0"),
        (GameResultKind::Played, 0.5) => Some("1/2-1/2"),
        (GameResultKind::Played, 0.0) => Some("0-1"),
        _ => None,
    };
    let Some(game) = swiss_core::pgn::validate_movetext_for_result(moves, expected) else {
        return Ok(());
    };
    let mut errors = 0usize;
    for diagnostic in &game.diagnostics {
        eprintln!(
            "movetext {}:{}: {:?}{}: {}",
            diagnostic.line,
            diagnostic.column,
            diagnostic.severity,
            diagnostic
                .context
                .as_deref()
                .map(|context| format!(" [{}]", context))
                .unwrap_or_default(),
            diagnostic.message
        );
        if diagnostic.severity == swiss_core::pgn::PgnSeverity::Error {
            errors += 1;
        }
    }
    if errors > 0 {
        anyhow::bail!(
            "movetext contains {} validation error(s); use validate-pgn for details",
            errors
        );
    }
    Ok(())
}

fn generated_date_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn canonical_print_template_kind(format: &str) -> &str {
    match format {
        "pairings-html" => "pairing-sheet",
        "slips" => "result-slips",
        "excel" | "xls" => "html",
        "alphabetical-list" => "alphabetical",
        "start-rank" => "starting-rank",
        "pairing-list" => "pairings",
        "result-list" => "results",
        "crosstable" | "ranking-crosstable" => "cross-table",
        "rr-crosstable" => "round-robin-cross-table",
        "category-prize-list" => "category-prizes",
        "prize-list" => "money-prizes",
        "prize-audit-report" => "prize-audit",
        "certificates" => "prize-certificates",
        "check" => "pairing-checklist",
        "player-performance" => "board-performance",
        "board-test" => "team-validation",
        "fide-title" => "title-norms",
        other => other,
    }
}

fn print_template_effective_round(
    format: &str,
    requested_round: Option<u32>,
    current_round: u32,
) -> Option<u32> {
    match canonical_print_template_kind(format) {
        "pairing-sheet" | "result-slips" | "pairings" | "results" | "match-cards" => {
            Some(requested_round.unwrap_or(current_round.max(1)))
        }
        _ => None,
    }
}

fn apply_print_template_input(
    html: &str,
    input: &str,
    meta: &TournamentMeta,
    report_title: &str,
    round: Option<u32>,
    suppress_header_footer: bool,
) -> Result<String> {
    let template_kind = canonical_print_template_kind(report_title);
    let template = swiss_core::print_template::parse_print_template_document(input, template_kind)
        .map_err(anyhow::Error::msg)?;
    let context = swiss_core::print_template::PrintTemplateContext {
        tournament: meta.name.clone(),
        report: template_kind.to_string(),
        round,
        date: meta.start_date.clone().unwrap_or_default(),
        site: meta.city.clone().unwrap_or_default(),
        generated: generated_date_utc(),
        suppress_header_footer,
    };
    swiss_core::print_template::apply_print_template(html, &template, &context)
        .map_err(anyhow::Error::msg)
}

fn apply_print_template_file(
    html: &str,
    path: &str,
    meta: &TournamentMeta,
    report_title: &str,
    round: Option<u32>,
) -> Result<String> {
    let input = std::fs::read_to_string(path)
        .with_context(|| format!("could not read print template {}", path))?;
    apply_print_template_input(html, &input, meta, report_title, round, false)
}

fn json_input(json: Option<String>, file: Option<String>) -> Result<String> {
    match (json, file) {
        (Some(json), None) => Ok(json),
        (None, Some(file)) => std::fs::read_to_string(&file)
            .with_context(|| format!("could not read JSON file {}", file)),
        (None, None) => anyhow::bail!("pass either --json or --file"),
        _ => anyhow::bail!("pass only one of --json or --file"),
    }
}

fn validate_tiebreaks_for_format(format: Format, order: &[TiebreakKey]) -> Result<()> {
    if format.is_round_robin() {
        if let Some(key) = order.iter().find(|key| key.is_buchholz_family()) {
            anyhow::bail!(
                "{} is a Buchholz-family tie-break and cannot be used in round-robin tournaments under FIDE 2026 Article 8",
                key.as_str()
            );
        }
    }
    Ok(())
}

fn parse_tiebreak_order(input: &str) -> Result<Vec<TiebreakKey>> {
    input
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            TiebreakKey::parse(part).ok_or_else(|| {
                anyhow::anyhow!(
                    "unknown tie-break '{}' (examples: points,buchholz,sonneborn_berger,rating,direct_encounter)",
                    part
                )
            })
        })
        .collect()
}

fn rating_entry_from_imported(player: &swiss_core::import::ImportedPlayer) -> RatingListEntry {
    RatingListEntry {
        name: player.name.clone(),
        title: player.title.clone(),
        rating: player.rating,
        fide_id: player.fide_id,
        federation: player.federation.clone(),
        sex: player.sex.clone(),
        birth_date: player.birth_date.clone(),
        club: player.club.clone(),
        national_id: player.national_id.clone(),
        chess_results_uid: player.chess_results_uid,
        admin: player.admin.clone(),
        ..Default::default()
    }
}

fn player_from_imported(player: &swiss_core::import::ImportedPlayer, fallback_seed: i64) -> Player {
    Player {
        name: player.name.clone(),
        title: player.title.clone(),
        rating: player.rating,
        fide_id: player.fide_id,
        seed: player.seed.or(Some(fallback_seed)),
        group: player.group.clone(),
        federation: player.federation.clone(),
        sex: player.sex.clone(),
        birth_date: player.birth_date.clone(),
        club: player.club.clone(),
        national_id: player.national_id.clone(),
        chess_results_uid: player.chess_results_uid,
        admin: player.admin.clone(),
        ..Default::default()
    }
}

fn find_player_id(store: &Store, tournament: i64, name: &str) -> Result<i64> {
    store
        .players(tournament)?
        .into_iter()
        .find(|player| player.name.eq_ignore_ascii_case(name))
        .map(|player| player.id)
        .ok_or_else(|| anyhow::anyhow!("player '{}' not found", name))
}

fn main() -> Result<()> {
    eprintln!("{}", figlet::self_banner());
    let cli = Cli::parse();
    let store = Store::open(&cli.db)?;

    match cli.cmd {
        Commands::New {
            name,
            format,
            rounds,
            acceleration,
            groups,
            third_place,
            legs,
            city,
            federation,
            start_date,
            end_date,
            chief_arbiter,
            deputy_arbiter,
            time_control,
            tiebreaks,
            board_count,
            admin_json,
            tiebreak_rules,
        } => {
            let fmt = parse_format(&format)?;
            let acceleration_method = Acceleration::parse(&acceleration).ok_or_else(|| {
                anyhow::anyhow!("unknown acceleration '{}' (use none or baku)", acceleration)
            })?;
            let mut admin = if let Some(json) = admin_json {
                serde_json::from_str(&json).context("invalid tournament --admin-json")?
            } else {
                swiss_core::types::TournamentAdmin::default()
            };
            if let Some(count) = board_count {
                if count == 0 {
                    anyhow::bail!("--board-count must be positive");
                }
                admin.board_count = Some(count);
            }
            if let Some(order) = tiebreaks.as_deref() {
                admin.tiebreaks = parse_tiebreak_order(order)?;
            } else {
                admin.tiebreaks = swiss_core::types::default_tiebreaks_for_format(fmt);
            }
            validate_tiebreaks_for_format(fmt, &admin.tiebreaks)?;
            apply_tiebreak_rule_flags(&mut admin.tiebreak_rules, &tiebreak_rules)?;
            let meta = TournamentMeta {
                name: name.clone(),
                city,
                federation,
                start_date,
                end_date,
                chief_arbiter,
                deputy_arbiter,
                time_control,
                rounds,
                format: Some(fmt),
                acceleration: acceleration_method,
                admin,
            };
            meta.validate_tiebreak_rule_scale()
                .map_err(|error| anyhow::anyhow!(error))?;
            let id =
                store.create_tournament_with_meta(&meta, fmt, rounds, groups, third_place, legs)?;
            println!("created tournament {} ({})", id, name);
        }
        Commands::List => {
            for (id, name, fmt, rounds, current) in store.tournaments()? {
                println!(
                    "{}\t{}\t{}\t{}/{} rounds",
                    id,
                    name,
                    fmt_name(&fmt),
                    current,
                    rounds
                );
            }
        }
        Commands::Show { id } => {
            let (name, fmt, rounds, current) = store.tournament(id)?;
            let n = store.players(id)?.len();
            println!("{} ({})", name, fmt_name(&fmt));
            println!("  players: {}", n);
            println!("  round: {}/{}", current, rounds);
            if let Ok(meta) = store.tournament_meta(id) {
                println!("  acceleration: {}", meta.acceleration.as_str());
                let rules = meta.admin.tiebreak_rules;
                println!(
                    "  tie-break unplayed: bh={} sb={} aob={}",
                    rules.unplayed.buchholz.as_str(),
                    rules.unplayed.sonneborn_berger.as_str(),
                    rules.unplayed.average_opponent_buchholz.as_str()
                );
                println!(
                    "  direct-encounter forfeits: {}",
                    rules.direct_encounter_forfeits.as_str()
                );
                println!(
                    "  round-robin withdrawals: {}",
                    rules.round_robin_withdrawals.as_str()
                );
                if let Some(board_count) = meta.admin.board_count {
                    println!("  board count: {}", board_count);
                }
                if rules.win_points.is_some() || rules.draw_points.is_some() {
                    let context = meta.tiebreak_context(current);
                    println!(
                        "  scoring scale: win={} draw={}",
                        context.win_points, context.draw_points
                    );
                }
            }
        }
        Commands::Add {
            tournament,
            name,
            title,
            rating,
            fide_id,
            seed,
            group,
            federation,
            sex,
            birth_date,
            club,
            national_id,
            chess_results_uid,
            family_name,
            given_name,
            short_name,
            national_rating,
            k_factor,
            player_type,
            club_number,
            club_name,
            region,
            board_number,
            team_number,
            rank_correction,
            additional_points,
            pairing_order,
            status,
            source,
            admin_json,
        } => {
            let mut admin: PlayerAdmin = if let Some(json) = admin_json {
                serde_json::from_str(&json).context("invalid player --admin-json")?
            } else {
                PlayerAdmin::default()
            };
            macro_rules! override_admin {
                ($field:ident, $value:expr) => {
                    if $value.is_some() {
                        admin.$field = $value;
                    }
                };
            }
            override_admin!(family_name, family_name);
            override_admin!(given_name, given_name);
            override_admin!(short_name, short_name);
            override_admin!(national_rating, national_rating);
            override_admin!(k_factor, k_factor);
            override_admin!(player_type, player_type);
            override_admin!(club_number, club_number);
            override_admin!(club_name, club_name);
            override_admin!(region, region);
            override_admin!(board_number, board_number);
            override_admin!(team_number, team_number);
            override_admin!(rank_correction, rank_correction);
            override_admin!(additional_points, additional_points);
            override_admin!(pairing_order, pairing_order);
            override_admin!(status, status);
            override_admin!(source, source);
            let player = Player {
                name: name.clone(),
                title,
                rating,
                fide_id,
                seed,
                group,
                federation,
                sex,
                birth_date,
                club,
                national_id,
                chess_results_uid,
                admin,
                ..Default::default()
            };
            let id = store.add_player_record(tournament, &player)?;
            println!("added player {} ({})", id, name);
        }
        Commands::ImportPlayers { tournament, path } => {
            let text = std::fs::read_to_string(&path)?;
            let players = parse_players(&text);
            if players.is_empty() {
                anyhow::bail!("no players found in {}", path);
            }
            let existing = store.players(tournament)?.len() as i64;
            let mut imported = 0usize;
            let mut updated = 0usize;
            for (i, player) in players.iter().enumerate() {
                // chess-results.com alphabetic XML is often imported after the
                // initial start list. Merge by starting rank/name instead of
                // duplicating the player just to attach the upload Uid.
                if let Some(uid) = player.chess_results_uid {
                    if store.assign_chess_results_uid(
                        tournament,
                        player.seed,
                        &player.name,
                        uid,
                        player.national_id.as_deref(),
                    )? {
                        updated += 1;
                        continue;
                    }
                }
                let record = player_from_imported(player, existing + i as i64 + 1);
                store.add_player_record(tournament, &record)?;
                imported += 1;
            }
            println!(
                "imported {} players, updated {} existing",
                imported, updated
            );
        }
        Commands::Exclude {
            tournament,
            player,
            round,
        } => {
            store.exclude_player(tournament, &player, round)?;
            println!("excluded {} from future pairings", player);
        }
        Commands::Continue { tournament, player } => {
            store.continue_player(tournament, &player)?;
            println!("re-included {} in future pairings", player);
        }
        Commands::SetPairing {
            tournament,
            round,
            white,
            black,
        } => {
            store.set_pairing(tournament, round, &white, &black)?;
            println!("set pairing {} vs {} in round {}", white, black, round);
        }
        Commands::AssignBye {
            tournament,
            round,
            player,
            points,
            pairing_allocated,
        } => {
            store.assign_bye_with_type(
                tournament,
                round,
                &player,
                points,
                if pairing_allocated {
                    swiss_core::types::ByeType::PairingAllocated
                } else {
                    swiss_core::types::ByeType::Requested
                },
            )?;
            println!(
                "assigned {}-point bye to {} in round {}",
                points, player, round
            );
        }
        Commands::ExportTrf { tournament } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            let standings = store.standings(tournament)?;
            print!("{}", report::trf16(&meta, &players, &standings));
        }
        Commands::ExportPgn { tournament } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            print!("{}", report::pgn_export(&meta, &players));
        }
        Commands::ExportSwissManagerXml { tournament, kind } => {
            let players = store.tournament_players(tournament)?;
            match kind.as_str() {
                "players" | "player" => print!("{}", report::swiss_manager_players_xml(&players)),
                "results" | "result" | "games" => {
                    print!("{}", report::swiss_manager_results_xml(&players))
                }
                other => anyhow::bail!(
                    "unknown Swiss-Manager XML kind '{}' (use players or results)",
                    other
                ),
            }
        }
        Commands::ExportChessResultsXml {
            tournament,
            round,
            tournament_number,
            security_id,
            transport_encoded,
        } => {
            let players = store.tournament_players(tournament)?;
            let xml = report::chess_results_xml(&players, &tournament_number, &security_id, round);
            if transport_encoded {
                print!("{}", xml.replace('<', "{").replace('>', "}"));
            } else {
                print!("{}", xml);
            }
        }
        Commands::DownloadChessResults {
            tournament,
            round,
            tournament_number,
        } => {
            let url = format!(
                "https://chess-results.com/tnr{}.aspx?lan=1&art=2&rd={}",
                tournament_number, round
            );
            let html = get_with_curl(&url)?;
            let downloaded = swiss_core::chess_results::parse_pairing_results_html(&html, round)?;
            if downloaded.is_empty() {
                anyhow::bail!("no completed results found in the public chess-results round page");
            }
            let mut imported = 0usize;
            let mut failed = 0usize;
            for row in downloaded {
                match store.record_result_by_seeds(
                    tournament,
                    round,
                    row.white_seed,
                    row.black_seed,
                    row.score,
                    row.kind,
                ) {
                    Ok(()) => imported += 1,
                    Err(error) => {
                        failed += 1;
                        eprintln!(
                            "could not import board result {}-{}: {}",
                            row.white_seed, row.black_seed, error
                        );
                    }
                }
            }
            println!(
                "imported {} chess-results.com results for round {} ({} failed)",
                imported, round, failed
            );
            if imported == 0 {
                anyhow::bail!("no chess-results.com results could be merged");
            }
        }
        Commands::UploadChessResults {
            tournament,
            round,
            tournament_number,
            security_id,
        } => {
            let players = store.tournament_players(tournament)?;
            let xml = report::chess_results_xml(&players, &tournament_number, &security_id, round);
            let body = xml.replace('<', "{").replace('>', "}");
            let response =
                post_with_curl("https://chess-results.com/xml.aspx?key1=UpdResult", &body)?;
            println!(
                "uploaded round {} results for tournament {}",
                round, tournament_number
            );
            if !response.is_empty() {
                println!("{}", response);
            }
        }
        Commands::PublishChessResultsXml { path } => {
            let response =
                multipart_publish_with_curl("https://chess-results.com/UploadXml.aspx", &path)?;
            println!("chess-results.com XML upload response:");
            if response.is_empty() {
                println!("(empty response body)");
            } else {
                println!("{}", response);
            }
        }
        Commands::Prizes { tournament, json } => {
            let meta = store.tournament_meta(tournament)?;
            meta.admin
                .validate_prize_configuration()
                .map_err(|error| anyhow::anyhow!(error))?;
            let players = store.tournament_players(tournament)?;
            let report = swiss_core::prizes::allocate_prizes(&meta, &players);
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                for warning in &report.warnings {
                    eprintln!("warning: {warning}");
                }
                println!("prize\taward\tplace\tplayer\tamount\tstatus\treason");
                for row in &report.allocations {
                    println!(
                        "{}\t{}\t{}\t{}\t{:.2}\t{}\t{}",
                        row.prize_name,
                        row.award.as_deref().unwrap_or(match row.kind {
                            swiss_core::types::PrizeKind::Money => "money",
                            swiss_core::types::PrizeKind::NonMoney => "non-money",
                        }),
                        row.final_rank
                            .map(|place| place.to_string())
                            .unwrap_or_else(|| "-".into()),
                        row.player_name.as_deref().unwrap_or("-"),
                        row.amount,
                        row.status.as_str(),
                        row.reason
                    );
                }
                if report.allocations.is_empty() {
                    println!("no prize allocations");
                }
            }
        }
        Commands::Report {
            tournament,
            format,
            round,
            event_code,
            results_officer,
            results_officer_address,
            treasurer,
            treasurer_address,
            minutes_for_game,
            seconds_per_move,
            print_template,
            federation_options_json,
            output: output_path,
        } => {
            let meta = store.tournament_meta(tournament)?;
            let print_layout = matches!(
                format.as_str(),
                "pairing-sheet" | "pairings-html" | "result-slips" | "slips"
            );
            let players = if print_layout {
                store.tournament_players_with_pending(tournament)?
            } else {
                store.tournament_players(tournament)?
            };
            let standings = store.standings(tournament)?;
            let federation_options =
                parse_federation_options_json(federation_options_json.as_deref())?;
            if matches!(format.as_str(), "uscf" | "uscf-dbf" | "us-chess") {
                if print_template.is_some() {
                    anyhow::bail!(
                        "--print-template cannot be applied to the binary USCF DBF export"
                    );
                }
                let path = output_path.as_deref().ok_or_else(|| {
                    anyhow::anyhow!("--output path is required for the binary USCF ZIP export")
                })?;
                let options = uscf_options_from_json(&federation_options);
                let zip = swiss_core::federation::uscf_zip(&meta, &players, &options)?;
                std::fs::write(path, zip)
                    .with_context(|| format!("could not write USCF ZIP export to {path}"))?;
                return Ok(());
            }
            let mut output = match format.as_str() {
                "text" | "txt" => report::text_report(&meta, &standings),
                "html" | "excel" | "xls" => {
                    report::html_report_detailed(&meta, &standings, &players)
                }
                "dwz" | "dwz-xml" | "dsb" => report::dwz_xml(&meta, &players)?,
                "ecf" | "ecf-txt" | "eng" => {
                    let options = EcfReportOptions {
                        event_code: event_code.unwrap_or_default(),
                        results_officer: results_officer
                            .or_else(|| meta.chief_arbiter.clone())
                            .unwrap_or_default(),
                        results_officer_address: results_officer_address.unwrap_or_default(),
                        treasurer: treasurer.unwrap_or_default(),
                        treasurer_address: treasurer_address.unwrap_or_default(),
                        minutes_for_game,
                        seconds_per_move,
                    };
                    report::ecf_rating_file(&meta, &players, &options)?
                }
                "knsb" | "knsb-trf" | "ned" => {
                    let contact =
                        federation_options_string(&federation_options, "contact", "contact");
                    let options = swiss_core::federation::KnsbReportOptions {
                        contact: if contact.is_empty() {
                            meta.chief_arbiter.clone().unwrap_or_default()
                        } else {
                            contact
                        },
                    };
                    swiss_core::federation::knsb_rating_file(&meta, &players, &standings, &options)?
                }
                "icu" | "icu-csv" | "irl" => {
                    let options = swiss_core::federation::IcuReportOptions {
                        website: federation_options_string(
                            &federation_options,
                            "website",
                            "website",
                        ),
                    };
                    swiss_core::federation::icu_rating_file(&meta, &players, &options)?
                }
                "pairing-sheet" | "pairings-html" => {
                    let (_, _, _, current) = store.tournament(tournament)?;
                    let round = round.unwrap_or(current.max(1));
                    report::html_pairing_sheet(&meta, &players, round)
                }
                "result-slips" | "slips" => {
                    let (_, _, _, current) = store.tournament(tournament)?;
                    let round = round.unwrap_or(current.max(1));
                    report::html_result_slips(&meta, &players, round)
                }
                "batch" => {
                    let template_input = print_template
                        .as_deref()
                        .map(std::fs::read_to_string)
                        .transpose()
                        .with_context(|| {
                            format!(
                                "could not read print template {}",
                                print_template.as_deref().unwrap_or_default()
                            )
                        })?;
                    let mut reports = Vec::new();
                    for (title, kind) in [
                        ("Starting rank", "starting-rank"),
                        ("Standings cross table", "cross-table"),
                        ("Pairing checklist", "pairing-checklist"),
                        ("Category prizes", "category-prizes"),
                        ("Money prizes", "money-prizes"),
                        ("Prize audit", "prize-audit"),
                        ("Prize certificates", "prize-certificates"),
                        ("Team composition", "team-composition"),
                        ("Board performance", "board-performance"),
                        ("Title norms", "title-norms"),
                    ] {
                        if let Some(html) = swiss_core::admin::report_by_kind(
                            kind,
                            &meta,
                            &players,
                            round.unwrap_or(1),
                        ) {
                            let shaped = if let Some(input) = template_input.as_deref() {
                                apply_print_template_input(
                                    &html,
                                    input,
                                    &meta,
                                    kind,
                                    print_template_effective_round(kind, round, 1),
                                    true,
                                )?
                            } else {
                                html
                            };
                            reports.push((title, shaped));
                        }
                    }
                    swiss_core::admin::batch_print(&reports)
                }
                other => {
                    let (_, _, _, current) = store.tournament(tournament)?;
                    let round = round.unwrap_or(current.max(1));
                    if let Some(html) =
                        swiss_core::admin::report_by_kind(other, &meta, &players, round)
                    {
                        html
                    } else {
                        anyhow::bail!(
                            "unknown report format '{}' (use text, html, excel, dwz, ecf, knsb, icu, uscf, pairing-sheet, result-slips, alphabetical, starting-rank, pairings, results, cross-table, round-robin-cross-table, match-cards, category-prizes, money-prizes, prize-audit, prize-certificates, pairing-checklist, team-composition, board-performance, team-validation, title-norms, batch)",
                            other
                        )
                    }
                }
            };
            if let Some(path) = print_template.as_deref() {
                if !output
                    .trim_start()
                    .to_ascii_lowercase()
                    .starts_with("<!doctype html")
                {
                    anyhow::bail!(
                        "--print-template can only be applied to generated HTML reports/layouts"
                    );
                }
                let (_, _, _, current) = store.tournament(tournament)?;
                output = apply_print_template_file(
                    &output,
                    path,
                    &meta,
                    &format,
                    print_template_effective_round(&format, round, current),
                )?;
            }
            if let Some(path) = output_path.as_deref() {
                std::fs::write(path, output)
                    .with_context(|| format!("could not write report to {path}"))?;
            } else {
                print!("{}", output);
            }
        }
        Commands::PairingInput {
            tournament,
            round,
            engine,
        } => {
            let (_, _, _, current) = store.tournament(tournament)?;
            let javafo_compatible = match engine.as_str() {
                "bbp" | "bbppairings" | "bbp-pairings" => false,
                "javafo" | "javafo-jar" => true,
                other => anyhow::bail!(
                    "unknown pairing-input dialect '{}' (use bbp or javafo)",
                    other
                ),
            };
            print!(
                "{}",
                store.external_pairing_input(
                    tournament,
                    round.unwrap_or(current + 1),
                    javafo_compatible
                )?
            );
        }
        Commands::Pair {
            tournament,
            engine,
            engine_path,
            java,
        } => {
            let (_, _, _, current) = store.tournament(tournament)?;
            let external =
                resolve_pairing_engine(&engine, engine_path.as_deref(), java.as_deref())?;
            if let Some(external) = external {
                eprintln!("using {} for FIDE Dutch pairing", external.name());
                store.pair_round_external(tournament, current + 1, &external)?;
            } else {
                store.pair_round(tournament, current + 1)?;
            }
            for (w, b, _) in store.round_pairings(tournament, current + 1)? {
                match b {
                    Some(bn) => println!("{} vs {}", w, bn),
                    None => println!("{} — BYE", w),
                }
            }
        }
        Commands::Games { tournament, round } => {
            for (w, b, res) in store.round_pairings(tournament, round)? {
                match b {
                    Some(bn) => println!("{} - {}: {}", w, bn, res.unwrap_or_else(|| "*".into())),
                    None => println!("{} — BYE", w),
                }
            }
        }
        Commands::Result {
            tournament,
            round,
            white,
            black,
            score,
            moves,
            white_points,
            black_points,
            boards_json,
            boards_file,
        } => {
            let (points, kind) = parse_result_score(&score)?;
            validate_entered_movetext(moves.as_deref(), points, kind)?;
            let explicit_points = white_points.zip(black_points);
            let board_input = if boards_json.is_some() || boards_file.is_some() {
                json_input(boards_json, boards_file)?
            } else {
                String::new()
            };
            let boards: Option<Vec<TeamBoardGame>> = if board_input.trim().is_empty() {
                None
            } else {
                Some(
                    serde_json::from_str(&board_input)
                        .context("boards JSON must be an array of TeamBoardGame objects")?,
                )
            };
            store.record_result_with_kind_moves_points_and_boards(
                tournament,
                round,
                &white,
                &black,
                points,
                kind,
                moves.as_deref(),
                explicit_points,
                boards.as_deref(),
            )?;
            println!(
                "recorded {} - {} = {} in round {}",
                white, black, score, round
            );
        }
        Commands::SetRoster {
            tournament,
            team,
            json,
            file,
        } => {
            let input = json_input(json, file)?;
            if input.trim().is_empty() {
                anyhow::bail!("provide roster JSON with --json or --file");
            }
            let roster: Vec<TeamPlayer> = serde_json::from_str(&input)
                .context("roster JSON must be an array of TeamPlayer objects")?;
            let meta = store.tournament_meta(tournament)?;
            let player_id = find_player_id(&store, tournament, &team)?;
            let mut players = store.players(tournament)?;
            let player = players
                .iter_mut()
                .find(|player| player.id == player_id)
                .ok_or_else(|| anyhow::anyhow!("team/player not found: {team}"))?;
            let problems = swiss_core::team::validate_roster(
                &player.name,
                &roster,
                meta.admin.board_count,
                meta.admin.check_board_order,
            );
            if !problems.is_empty() {
                anyhow::bail!("invalid team roster: {}", problems.join("; "));
            }
            player.admin.roster = roster;
            store.update_player_record(player)?;
            println!("updated roster for {}", player.name);
        }
        Commands::ShowRoster { tournament, team } => {
            let player_id = find_player_id(&store, tournament, &team)?;
            let player = store
                .players(tournament)?
                .into_iter()
                .find(|player| player.id == player_id)
                .ok_or_else(|| anyhow::anyhow!("team/player not found: {team}"))?;
            println!("{}", serde_json::to_string_pretty(&player.admin.roster)?);
        }
        Commands::ValidateTeams { tournament } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            let problems = swiss_core::admin::validate_team_rosters_with_options(
                &players,
                meta.admin.board_count,
                meta.admin.check_board_order,
            );
            if problems.is_empty() {
                println!("team validation passed");
            } else {
                anyhow::bail!("team validation failed: {}", problems.join("; "));
            }
        }
        Commands::Standings { tournament } => {
            let standings = store.standings(tournament)?;
            println!(
                "{:>3}  {:<24} {:>4} {:>5} {:>4} {:>5} {:>7} {:>8} {:>7}",
                "#", "player", "W", "D", "L", "pts", "buchh.", "s-b", "avg"
            );
            for s in standings {
                println!(
                    "{:>3}  {:<24} {:>4} {:>5} {:>4} {:>5.1} {:>7.1} {:>8.1} {:>7.1}",
                    s.rank_label(),
                    s.player.name,
                    s.won,
                    s.drawn,
                    s.lost,
                    s.points,
                    s.buchholz,
                    s.sonneborn_berger,
                    s.average
                );
            }
        }
        Commands::Schedule { tournament } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.schedule_json(tournament)?)?
            );
        }
        Commands::Export { tournament } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.export(tournament)?)?
            );
        }
        Commands::SetTiebreakRules {
            tournament,
            tiebreak_rules,
        } => {
            let mut meta = store.tournament_meta(tournament)?;
            apply_tiebreak_rule_flags(&mut meta.admin.tiebreak_rules, &tiebreak_rules)?;
            meta.validate_tiebreak_rule_scale()
                .map_err(|error| anyhow::anyhow!(error))?;
            let json = serde_json::to_string(&meta.admin)?;
            store.update_tournament_admin_json(tournament, &json)?;
            println!("updated tournament {} tie-break regulations", tournament);
        }
        Commands::SetTournamentAdmin {
            tournament,
            json,
            file,
        } => {
            let input = json_input(json, file)?;
            store.update_tournament_admin_json(tournament, &input)?;
            println!("updated tournament {} administration metadata", tournament);
        }
        Commands::SetPlayerAdmin {
            tournament,
            player,
            json,
            file,
        } => {
            let input = json_input(json, file)?;
            let player_id = find_player_id(&store, tournament, &player)?;
            store.update_player_admin_json(player_id, &input)?;
            println!("updated administration metadata for {}", player);
        }
        Commands::RatingListImport { name, path, source } => {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("could not read rating list {}", path))?;
            let players = parse_players(&text);
            if players.is_empty() {
                anyhow::bail!("no rating-list players found in {}", path);
            }
            let entries: Vec<RatingListEntry> =
                players.iter().map(rating_entry_from_imported).collect();
            let id = store.create_rating_list(&name, source.as_deref(), &entries)?;
            println!("imported rating list {} with {} entries", id, entries.len());
        }
        Commands::RatingSources => {
            println!(
                "{}",
                serde_json::to_string_pretty(&swiss_core::rating_sources::rating_sources())?
            );
        }
        Commands::RatingSourceProbe { source } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&swiss_core::rating_download::probe_rating_source(
                    &store, &source
                )?)?
            );
        }
        Commands::RatingListDownload { source } => {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &swiss_core::rating_download::download_and_install_rating_source(
                        &store, &source
                    )?
                )?
            );
        }
        Commands::RatingListActivate { list } => {
            store.activate_rating_list(list)?;
            println!("activated rating-list version {}", list);
        }
        Commands::RatingLists => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.rating_list_infos()?)?
            );
        }
        Commands::RatingListEntries { list } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.rating_list_entries(list)?)?
            );
        }
        Commands::RatingListSearch {
            query,
            list,
            min_rating,
            max_rating,
            limit,
        } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.search_rating_entries_filtered(
                    &query, list, min_rating, max_rating, limit
                )?)?
            );
        }
        Commands::RatingListUpdate {
            tournament,
            list,
            preview,
            overwrite_identifiers,
        } => {
            let report = store.plan_rating_list_update(tournament, list, overwrite_identifiers)?;
            if preview {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                let count = store.apply_rating_refresh_report(&report)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "applied": count,
                        "summary": report.summary,
                        "conflicts": report.rows.iter().map(|row| row.conflicts.len()).sum::<usize>(),
                    }))?
                );
            }
        }
        Commands::ExportState { tournament } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            let (groups, third_place, legs) = store.schedule_options(tournament)?;
            print!(
                "{}",
                swiss_core::offline::encode_package_with_options(
                    &meta,
                    &players,
                    Some(groups),
                    Some(third_place),
                    Some(legs)
                )?
            );
        }
        Commands::ImportState { path } => {
            let input = std::fs::read_to_string(&path)
                .with_context(|| format!("could not read offline package {}", path))?;
            let package = swiss_core::offline::decode_package(&input)?;
            let id = store.import_offline_package(&package)?;
            println!("imported offline tournament state as tournament {}", id);
        }
        Commands::DiffState { tournament, path } => {
            let input = std::fs::read_to_string(&path)
                .with_context(|| format!("could not read offline package {}", path))?;
            let package = swiss_core::offline::decode_package(&input)?;
            let local = store.tournament_players(tournament)?;
            let differences = swiss_core::offline::diff_players(&local, &package.players);
            if differences.is_empty() {
                println!("no player/history differences found");
            } else {
                for difference in differences {
                    println!("{}", difference);
                }
            }
        }
        Commands::ValidatePgn { path } => {
            let input = std::fs::read_to_string(&path)
                .with_context(|| format!("could not read PGN file {}", path))?;
            let games = swiss_core::pgn::parse_pgn(&input);
            if games.is_empty() {
                anyhow::bail!("no PGN games found in {}", path);
            }
            let mut invalid = 0usize;
            let mut errors = 0usize;
            let mut warnings = 0usize;
            for (index, game) in games.iter().enumerate() {
                if !game.valid {
                    invalid += 1;
                }
                for diagnostic in &game.diagnostics {
                    match diagnostic.severity {
                        swiss_core::pgn::PgnSeverity::Error => errors += 1,
                        swiss_core::pgn::PgnSeverity::Warning => warnings += 1,
                    }
                    println!(
                        "game {} {}:{}: {:?}{}: {}",
                        index + 1,
                        diagnostic.line,
                        diagnostic.column,
                        diagnostic.severity,
                        diagnostic
                            .context
                            .as_deref()
                            .map(|context| format!(" [{}]", context))
                            .unwrap_or_default(),
                        diagnostic.message
                    );
                }
            }
            println!(
                "validated {} PGN games: {} valid, {} invalid, {} errors, {} warnings",
                games.len(),
                games.len() - invalid,
                invalid,
                errors,
                warnings
            );
            if invalid > 0 {
                anyhow::bail!("PGN validation failed");
            }
        }
        Commands::ImportPgn {
            tournament,
            path,
            lenient,
            overwrite,
        } => {
            let input = std::fs::read_to_string(&path)
                .with_context(|| format!("could not read PGN file {}", path))?;
            let players = store.tournament_players_with_pending(tournament)?;
            let mode = if lenient {
                swiss_core::pgn::PgnImportMode::Lenient
            } else {
                swiss_core::pgn::PgnImportMode::Strict
            };
            let plan = swiss_core::pgn::parse_and_plan_pgn_import(&players, &input, mode);
            if plan.total_games == 0 {
                anyhow::bail!("no PGN games found in {}", path);
            }
            let mut imported = 0usize;
            let mut store_failures = 0usize;
            let mut overwrite_skipped = 0usize;
            for item in &plan.items {
                for diagnostic in &item.diagnostics {
                    eprintln!(
                        "game {} {:?} {}:{}{}: {}",
                        item.game_index + 1,
                        diagnostic.severity,
                        diagnostic.line,
                        diagnostic.column,
                        diagnostic
                            .context
                            .as_deref()
                            .map(|context| format!(" [{}]", context))
                            .unwrap_or_default(),
                        diagnostic.message
                    );
                }
                if item.status != swiss_core::pgn::PgnImportStatus::Ready {
                    if let Some(reason) = &item.reason {
                        eprintln!("game {} skipped: {}", item.game_index + 1, reason);
                    }
                    continue;
                }
                let (Some(round), Some(white), Some(black)) =
                    (item.target_round, item.white_id, item.black_id)
                else {
                    store_failures += 1;
                    continue;
                };
                if item.overwrite_existing && !overwrite {
                    overwrite_skipped += 1;
                    eprintln!(
                        "game {} skipped: pairing already has movetext (pass --overwrite to replace it)",
                        item.game_index + 1
                    );
                    continue;
                }
                if store.update_game_moves(tournament, round, white, black, &item.movetext)? {
                    imported += 1;
                } else {
                    store_failures += 1;
                }
            }
            println!(
                "imported movetext for {} of {} games ({} ready, {} rejected invalid, {} mismatched, {} duplicate, {} unmatched players, {} unmatched pairings, {} ambiguous pairings, {} without movetext{}{})",
                imported,
                plan.total_games,
                plan.ready,
                plan.rejected_invalid,
                plan.rejected_mismatch,
                plan.duplicates,
                plan.unmatched_players,
                plan.unmatched_pairings,
                plan.ambiguous_pairings,
                plan.no_movetext,
                if overwrite_skipped > 0 {
                    format!(", {} existing movetext skipped", overwrite_skipped)
                } else {
                    String::new()
                },
                if store_failures > 0 {
                    format!(", {} store update failures", store_failures)
                } else {
                    String::new()
                }
            );
        }
        Commands::AdjustPgn {
            tournament,
            path,
            ignore_round,
        } => {
            let input = std::fs::read_to_string(&path)
                .with_context(|| format!("could not read PGN file {}", path))?;
            let validation = swiss_core::pgn::parse_pgn(&input);
            let mut errors = 0usize;
            for (index, game) in validation.iter().enumerate() {
                for diagnostic in &game.diagnostics {
                    eprintln!(
                        "game {} {}:{}: {:?}{}: {}",
                        index + 1,
                        diagnostic.line,
                        diagnostic.column,
                        diagnostic.severity,
                        diagnostic
                            .context
                            .as_deref()
                            .map(|context| format!(" [{}]", context))
                            .unwrap_or_default(),
                        diagnostic.message
                    );
                    if diagnostic.severity == swiss_core::pgn::PgnSeverity::Error {
                        errors += 1;
                    }
                }
            }
            if errors > 0 {
                anyhow::bail!(
                    "PGN adjustment refused because the input contains {} validation error(s)",
                    errors
                );
            }
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players_with_pending(tournament)?;
            print!(
                "{}",
                swiss_core::pgn::adjust_pgn(&meta, &players, &input, ignore_round)
            );
        }
    }
    Ok(())
}

fn fmt_name(f: &Format) -> &'static str {
    match f {
        Format::Swiss => "swiss",
        Format::RoundRobin => "round-robin",
        Format::TeamSwiss => "team-swiss",
        Format::TeamRoundRobin => "team-round-robin",
        Format::SingleElimination => "single-elimination",
        Format::DoubleElimination => "double-elimination",
        Format::GroupStage => "group-stage",
        Format::DoubleRoundRobin => "double-round-robin",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aspnet_hidden_upload_fields() {
        let html = r#"<form><input type="hidden" name="__VIEWSTATE" id="__VIEWSTATE" value="abc+def/=" /><input type="hidden" name="__EVENTVALIDATION" value="x&amp;y" /><input name="txt_File" type="file" /></form>"#;
        let hidden = hidden_inputs(html);
        assert_eq!(
            hidden,
            vec![
                ("__VIEWSTATE".to_string(), "abc+def/=".to_string()),
                ("__EVENTVALIDATION".to_string(), "x&y".to_string())
            ]
        );
    }

    #[test]
    fn html_preview_strips_tags_and_entities() {
        assert_eq!(
            html_text_preview("<h1>Upload</h1><p>One &amp; two</p>"),
            "Upload One & two"
        );
    }
}
