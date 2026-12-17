//! Swiss-Manager-style tournament administration reports and calculations.
//!
//! These are local/offline implementations. Federation-specific submission
//! adapters remain responsible for validating their authoritative external
//! schemas; the calculations here are deliberately transparent and printable.

use crate::report::TournamentMeta;
use crate::tiebreak;
use crate::types::{Color, GameRecord, GameResultKind, Player, RatingCategory, TournamentPlayer};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

fn ordered_admin_standings(
    meta: &crate::report::TournamentMeta,
    players: &[TournamentPlayer],
) -> Vec<crate::types::Standing> {
    let current_round = players
        .iter()
        .flat_map(|player| player.games.iter().map(|game| game.round))
        .max()
        .unwrap_or(0);
    tiebreak::ordered_standings_with_context(
        players,
        &meta.admin.tiebreaks,
        meta.tiebreak_context(current_round),
    )
}

fn esc(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn display_name(player: &Player) -> &str {
    player.admin.short_name.as_deref().unwrap_or(&player.name)
}

fn rating(player: &Player, sorting: &str) -> i64 {
    if sorting == "national" {
        player.admin.national_rating.or(player.rating).unwrap_or(0)
    } else {
        player.rating.or(player.admin.national_rating).unwrap_or(0)
    }
}

fn points_text(points: f64) -> String {
    if (points.fract() - 0.5).abs() < 0.001 {
        format!("{points:.1}")
    } else {
        format!("{}", points.round() as i64)
    }
}

fn html_page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font-family:system-ui,-apple-system,Segoe UI,sans-serif;margin:18px;color:#111}}table{{border-collapse:collapse;width:100%;margin:8px 0 18px}}th,td{{border:1px solid #999;padding:4px 6px;font-size:11px}}th{{background:#e9eef5}}h1{{font-size:22px}}h2{{font-size:17px;margin-top:20px}}.meta td{{border:0;padding:2px 8px 2px 0}}.card{{display:inline-block;vertical-align:top;width:48%;min-width:300px;border:1px solid #333;margin:5px;padding:10px;page-break-inside:avoid}}.card table{{font-size:12px}}.pagebreak{{page-break-before:always}}@media print{{body{{margin:8mm}}thead{{display:table-header-group}}tr,.card{{page-break-inside:avoid}}@page{{size:A4 landscape;margin:9mm}}}}</style></head><body><h1>{}</h1>{}</body></html>",
        esc(title),
        esc(title),
        body
    )
}

fn meta_table(meta: &TournamentMeta) -> String {
    let mut rows = String::from("<table class=\"meta\"><tbody>");
    for (label, value) in [
        ("City", meta.city.as_deref()),
        ("Federation", meta.federation.as_deref()),
        ("Dates", meta.start_date.as_deref()),
        ("End", meta.end_date.as_deref()),
        ("Chief arbiter", meta.chief_arbiter.as_deref()),
        ("Deputy arbiter", meta.deputy_arbiter.as_deref()),
        ("Time control", meta.time_control.as_deref()),
    ] {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            let _ = write!(
                rows,
                "<tr><th>{}</th><td>{}</td></tr>",
                esc(label),
                esc(value)
            );
        }
    }
    if let Some(line) = meta.admin.statusline.as_deref() {
        let _ = write!(rows, "<tr><th>Status line</th><td>{}</td></tr>", esc(line));
    }
    rows.push_str("</tbody></table>");
    rows
}

fn player_link(player: &Player) -> String {
    let mut out = esc(display_name(player));
    if let Some(title) = player.title.as_deref().filter(|v| !v.is_empty()) {
        out = format!("{} {}", esc(title), out);
    }
    out
}

fn sorted_players(players: &[TournamentPlayer], meta: &TournamentMeta) -> Vec<TournamentPlayer> {
    let mut players = players.to_vec();
    players.sort_by(|a, b| {
        a.player
            .seed
            .unwrap_or(i64::MAX)
            .cmp(&b.player.seed.unwrap_or(i64::MAX))
            .then_with(|| {
                rating(&b.player, &meta.admin.sorting).cmp(&rating(&a.player, &meta.admin.sorting))
            })
            .then_with(|| a.player.name.cmp(&b.player.name))
    });
    players
}

fn base_list(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    title: &str,
    alphabetical: bool,
) -> String {
    let mut rows = players.to_vec();
    if alphabetical {
        rows.sort_by(|a, b| {
            let an = a
                .player
                .admin
                .family_name
                .as_deref()
                .unwrap_or(&a.player.name);
            let bn = b
                .player
                .admin
                .family_name
                .as_deref()
                .unwrap_or(&b.player.name);
            an.cmp(bn).then_with(|| a.player.name.cmp(&b.player.name))
        });
    } else {
        rows = sorted_players(&rows, meta);
    }
    let mut body = meta_table(meta);
    body.push_str("<table><thead><tr><th>Start rank</th><th>Player</th><th>Title</th><th>FIDE rating</th><th>National rating</th><th>Federation</th><th>Club</th><th>Type</th><th>FIDE ID</th><th>National ID</th></tr></thead><tbody>");
    for p in rows {
        let player = &p.player;
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            player.seed.map(|v| v.to_string()).unwrap_or_default(),
            player_link(player),
            esc(player.title.as_deref().unwrap_or("")),
            player.rating.map(|v| v.to_string()).unwrap_or_default(),
            player
                .admin
                .national_rating
                .map(|v| v.to_string())
                .unwrap_or_default(),
            esc(player.federation.as_deref().unwrap_or("")),
            esc(player
                .admin
                .club_name
                .as_deref()
                .or(player.club.as_deref())
                .unwrap_or("")),
            esc(player.admin.player_type.as_deref().unwrap_or("")),
            player.fide_id.map(|v| v.to_string()).unwrap_or_default(),
            esc(player.national_id.as_deref().unwrap_or(""))
        );
    }
    body.push_str("</tbody></table>");
    html_page(title, &body)
}

fn parse_year_month_day(input: &str) -> Option<(i64, u32, u32)> {
    let clean = input.trim().replace(['/', '.'], "-");
    let parts: Vec<&str> = clean.split('-').filter(|part| !part.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    let year = parts[0].parse::<i64>().ok()?;
    if parts.len() == 1 {
        return Some((year, 1, 1));
    }
    if parts.len() >= 3 {
        return Some((
            year,
            parts[1].parse::<u32>().ok()?,
            parts[2].parse::<u32>().ok()?,
        ));
    }
    None
}

fn age_on(date: (i64, u32, u32), birth: (i64, u32, u32)) -> i64 {
    let mut age = date.0 - birth.0;
    if (date.1, date.2) < (birth.1, birth.2) {
        age -= 1;
    }
    age
}

/// Infer a configured age-category/type (`U12`, `U20`, `S50`, …) from a birth
/// date and cutoff date. Groups are considered in configured order, allowing
/// federations to override priority/custom labels. This deliberately does not
/// append sex; sex is stored separately in the player record.
pub fn infer_player_type(
    birth_date: Option<&str>,
    cutoff_date: Option<&str>,
    age_groups: &[String],
) -> Option<String> {
    let birth = parse_year_month_day(birth_date?)?;
    let cutoff = cutoff_date.and_then(parse_year_month_day)?;
    let age = age_on(cutoff, birth);
    for group in age_groups {
        let normalized = group.trim().to_ascii_uppercase();
        if let Some(limit) = normalized
            .strip_prefix('U')
            .and_then(|v| v.parse::<i64>().ok())
        {
            if age <= limit {
                return Some(group.trim().to_string());
            }
        } else if let Some(limit) = normalized
            .strip_prefix('S')
            .and_then(|v| v.parse::<i64>().ok())
        {
            if age >= limit {
                return Some(group.trim().to_string());
            }
        }
    }
    None
}

/// Automatically fill missing player type/category values from tournament age
/// groups. Existing manual/federation values are never overwritten.
pub fn assign_player_types(meta: &TournamentMeta, players: &mut [TournamentPlayer]) -> usize {
    let mut assigned = 0usize;
    for player in players {
        if player.player.admin.player_type.is_some() {
            continue;
        }
        if let Some(inferred) = infer_player_type(
            player.player.birth_date.as_deref(),
            meta.admin.cutoff_date.as_deref(),
            &meta.admin.age_groups,
        ) {
            player.player.admin.player_type = Some(inferred);
            assigned += 1;
        }
    }
    assigned
}

pub fn alphabetical_list(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    base_list(meta, players, "Alphabetical player list", true)
}

pub fn starting_rank_list(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    base_list(meta, players, "Starting-rank list", false)
}

fn game_result_text(game: &GameRecord) -> String {
    match game.kind {
        GameResultKind::WhiteForfeitWin => {
            if game.color == Color::White {
                "+".into()
            } else {
                "-".into()
            }
        }
        GameResultKind::BlackForfeitWin => {
            if game.color == Color::Black {
                "+".into()
            } else {
                "-".into()
            }
        }
        GameResultKind::DoubleForfeit => "D".into(),
        GameResultKind::Pending => "*".into(),
        GameResultKind::Played => points_text(game.points),
    }
}

fn pair_score_text(game: &GameRecord, players: &[TournamentPlayer], owner_id: i64) -> String {
    if game.kind != GameResultKind::Played || game.opponent_id < 0 {
        return game_result_text(game);
    }
    let Some(opponent) = players
        .iter()
        .find(|candidate| candidate.player.id == game.opponent_id)
    else {
        return points_text(game.points);
    };
    let Some(reciprocal) = opponent
        .games
        .iter()
        .find(|reciprocal| reciprocal.round == game.round && reciprocal.opponent_id == owner_id)
    else {
        return points_text(game.points);
    };
    format!(
        "{} - {}",
        points_text(game.points),
        points_text(reciprocal.points)
    )
}

fn round_rows(
    players: &[TournamentPlayer],
    round: u32,
) -> Vec<(Player, Option<Player>, Option<GameRecord>)> {
    let by_id: HashMap<i64, Player> = players
        .iter()
        .map(|p| (p.player.id, p.player.clone()))
        .collect();
    let mut rows = Vec::new();
    for player in players {
        for game in player.games.iter().filter(|g| g.round == round) {
            if game.color != Color::White && game.opponent_id >= 0 {
                continue;
            }
            let black = if game.opponent_id >= 0 {
                by_id.get(&game.opponent_id).cloned()
            } else {
                None
            };
            rows.push((player.player.clone(), black, Some(game.clone())));
        }
    }
    rows.sort_by(|a, b| {
        a.0.admin
            .pairing_order
            .unwrap_or_else(|| a.0.seed.unwrap_or(i64::MAX))
            .cmp(
                &b.0.admin
                    .pairing_order
                    .unwrap_or_else(|| b.0.seed.unwrap_or(i64::MAX)),
            )
    });
    rows
}

fn pairing_table(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    round: u32,
    results: bool,
) -> String {
    let mut body = meta_table(meta);
    let _ = write!(body, "<h2>Round {}</h2>", round);
    body.push_str("<table><thead><tr><th>Board</th><th>White</th><th>Black</th>");
    if results {
        body.push_str("<th>Result</th><th>Kind</th>");
    }
    body.push_str("</tr></thead><tbody>");
    for (board, (white, black, game)) in round_rows(players, round).iter().enumerate() {
        let result = game
            .as_ref()
            .map(|game| pair_score_text(game, players, white.id))
            .unwrap_or_default();
        let kind = game
            .as_ref()
            .map(|g| match g.kind {
                GameResultKind::Played => "played",
                GameResultKind::WhiteForfeitWin | GameResultKind::BlackForfeitWin => "forfeit",
                GameResultKind::DoubleForfeit => "double forfeit",
                GameResultKind::Pending => "pending",
            })
            .unwrap_or("");
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td>",
            board + 1,
            player_link(white),
            black
                .as_ref()
                .map(player_link)
                .unwrap_or_else(|| "bye".into())
        );
        if results {
            let _ = write!(body, "<td>{}</td><td>{}</td>", esc(&result), kind);
        }
        body.push_str("</tr>");
    }
    body.push_str("</tbody></table>");
    body
}

pub fn pairing_list(meta: &TournamentMeta, players: &[TournamentPlayer], round: u32) -> String {
    let body = pairing_table(meta, players, round, false);
    html_page(&format!("Pairings — round {round}"), &body)
}

pub fn result_list(meta: &TournamentMeta, players: &[TournamentPlayer], round: u32) -> String {
    let body = pairing_table(meta, players, round, true);
    html_page(&format!("Results — round {round}"), &body)
}

/// Round-by-round cross table. Cells contain score, color and opponent start
/// number, mirroring the compact notation used by arbiters.
pub fn cross_table(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let ordered = ordered_admin_standings(meta, players);
    let by_id: HashMap<i64, &TournamentPlayer> = players.iter().map(|p| (p.player.id, p)).collect();
    let rounds = players
        .iter()
        .flat_map(|p| p.games.iter().map(|g| g.round))
        .max()
        .unwrap_or(0);
    let mut body = meta_table(meta);
    body.push_str("<table><thead><tr><th>Rank</th><th>Player</th><th>Pts</th>");
    for round in 1..=rounds {
        let _ = write!(body, "<th>R{}</th>", round);
    }
    body.push_str("</tr></thead><tbody>");
    for standing in ordered {
        let Some(player) = by_id.get(&standing.player.id) else {
            continue;
        };
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td>",
            standing.rank_label(),
            player_link(&player.player),
            points_text(player.points)
        );
        for round in 1..=rounds {
            let cell = player
                .games
                .iter()
                .find(|g| g.round == round)
                .map(|game| {
                    if game.opponent_id < 0 {
                        format!("{} bye", game_result_text(game))
                    } else {
                        let opponent = by_id
                            .get(&game.opponent_id)
                            .and_then(|p| p.player.seed)
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "?".into());
                        let color = if game.color == Color::White { "w" } else { "b" };
                        format!("{}{} {}", opponent, color, game_result_text(game))
                    }
                })
                .unwrap_or_default();
            let _ = write!(body, "<td>{}</td>", esc(&cell));
        }
        body.push_str("</tr>");
    }
    body.push_str("</tbody></table>");
    html_page("Ranking cross table", &body)
}

/// Player-versus-player matrix normally used for round-robin tournaments.
pub fn round_robin_cross_table(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let players = sorted_players(players, meta);
    let by_id: HashMap<i64, &TournamentPlayer> = players.iter().map(|p| (p.player.id, p)).collect();
    let mut body = meta_table(meta);
    body.push_str("<table><thead><tr><th>#</th><th>Player</th>");
    for (i, _) in players.iter().enumerate() {
        let _ = write!(body, "<th>{}</th>", i + 1);
    }
    body.push_str("<th>Pts</th></tr></thead><tbody>");
    for (i, player) in players.iter().enumerate() {
        let _ = write!(
            body,
            "<tr><th>{}</th><td>{}</td>",
            i + 1,
            player_link(&player.player)
        );
        for (j, opponent) in players.iter().enumerate() {
            if i == j {
                body.push_str("<td>×</td>");
                continue;
            }
            let mut cells: Vec<String> = player
                .games
                .iter()
                .filter(|g| g.opponent_id == opponent.player.id)
                .map(game_result_text)
                .collect();
            if cells.is_empty() {
                cells.push(String::new());
            }
            let _ = write!(body, "<td>{}</td>", esc(&cells.join("<br>")));
        }
        let _ = write!(body, "<td>{}</td></tr>", points_text(player.points));
    }
    body.push_str("</tbody></table>");
    // Keep by_id alive in type checking for future direct styling; underscore avoids noise.
    let _ = by_id;
    html_page("Round-robin cross table", &body)
}

pub fn match_cards(meta: &TournamentMeta, players: &[TournamentPlayer], round: u32) -> String {
    let mut body = meta_table(meta);
    let _ = write!(body, "<h2>Match cards — round {}</h2>", round);
    for (board, (white, black, game)) in round_rows(players, round).iter().enumerate() {
        let score = game
            .as_ref()
            .map(|game| pair_score_text(game, players, white.id))
            .unwrap_or_default();
        let _ = write!(
            body,
            "<section class=\"card\"><h3>Board {}</h3><table><tbody><tr><th>White</th><td>{}</td><td>{}</td></tr><tr><th>Black</th><td>{}</td><td>{}</td></tr><tr><th>Result</th><td colspan=\"2\">{}</td></tr><tr><th>Signatures</th><td colspan=\"2\"><br><br>White ____________ &nbsp; Black ____________</td></tr></tbody></table></section>",
            board + 1,
            player_link(white),
            white.rating.map(|v| v.to_string()).unwrap_or_default(),
            black.as_ref().map(player_link).unwrap_or_else(|| "bye".into()),
            black.as_ref().and_then(|p| p.rating).map(|v| v.to_string()).unwrap_or_default(),
            esc(&score)
        );
    }
    html_page(&format!("Match cards — round {round}"), &body)
}

fn category_matches(player: &Player, category: &RatingCategory, sorting: &str) -> bool {
    let rating = rating(player, sorting);
    if category.min_rating.is_some_and(|min| rating < min)
        || category.max_rating.is_some_and(|max| rating > max)
    {
        return false;
    }
    if !category.types.is_empty() {
        let Some(kind) = player.admin.player_type.as_deref() else {
            return false;
        };
        return category.types.iter().any(|expected| expected == kind);
    }
    true
}

fn default_categories() -> Vec<RatingCategory> {
    vec![
        RatingCategory {
            name: "Up to 1400".into(),
            min_rating: None,
            max_rating: Some(1400),
            types: vec![],
            lines: 3,
        },
        RatingCategory {
            name: "1401–1800".into(),
            min_rating: Some(1401),
            max_rating: Some(1800),
            types: vec![],
            lines: 3,
        },
        RatingCategory {
            name: "1801–2100".into(),
            min_rating: Some(1801),
            max_rating: Some(2100),
            types: vec![],
            lines: 3,
        },
    ]
}

pub fn category_prize_list(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let mut players = players.to_vec();
    assign_player_types(meta, &mut players);
    let players = players.as_slice();
    let standings = ordered_admin_standings(meta, players);
    let categories = if meta.admin.rating_categories.is_empty() {
        default_categories()
    } else {
        meta.admin.rating_categories.clone()
    };
    let mut body = meta_table(meta);
    for category in categories {
        let _ = write!(body, "<h2>{}</h2>", esc(&category.name));
        body.push_str("<table><thead><tr><th>Cat. rank</th><th>Overall rank</th><th>Player</th><th>Rating</th><th>Type</th><th>Points</th></tr></thead><tbody>");
        let mut count = 0usize;
        for standing in standings
            .iter()
            .filter(|s| category_matches(&s.player, &category, &meta.admin.sorting))
        {
            count += 1;
            if count > category.lines.max(1) {
                break;
            }
            let _ = write!(
                body,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                count,
                standing.rank_label(),
                player_link(&standing.player),
                rating(&standing.player, &meta.admin.sorting),
                esc(standing.player.admin.player_type.as_deref().unwrap_or("")),
                points_text(standing.points)
            );
        }
        body.push_str("</tbody></table>");
    }
    html_page("Category prizes", &body)
}

fn prize_amount_text(amount: f64, currency: Option<&str>) -> String {
    match currency.filter(|currency| !currency.trim().is_empty()) {
        Some(currency) => format!("{amount:.2} {currency}"),
        None => format!("{amount:.2}"),
    }
}

pub fn money_prize_list(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let report = crate::prizes::allocate_prizes(meta, players);
    let mut body = meta_table(meta);
    if !report.warnings.is_empty() {
        body.push_str("<section><h2>Prize warnings</h2><ul>");
        for warning in &report.warnings {
            let _ = write!(body, "<li>{}</li>", esc(warning));
        }
        body.push_str("</ul></section>");
    }
    body.push_str("<table><thead><tr><th>Prize</th><th>Series</th><th>Winner/recipient</th><th>Kind</th><th>Amount</th><th>Award</th><th>Status</th><th>Reason</th></tr></thead><tbody>");
    let mut total = 0.0;
    for row in &report.allocations {
        if row.status == crate::prizes::PrizeAllocationStatus::Awarded
            && row.kind == crate::types::PrizeKind::Money
        {
            total += row.amount;
        }
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&row.prize_name),
            esc(row.series.as_deref().unwrap_or("")),
            esc(row.player_name.as_deref().unwrap_or("—")),
            row.kind.as_str(),
            esc(&prize_amount_text(row.amount, row.currency.as_deref())),
            esc(row.award.as_deref().unwrap_or("")),
            row.status.as_str(),
            esc(&row.reason)
        );
    }
    let _ = write!(
        body,
        "<tr><th colspan=\"4\">Total awarded money</th><th>{total:.2}</th><td colspan=\"3\"></td></tr>"
    );
    body.push_str("</tbody></table><p><em>Prize allocation is deterministic but remains an arbiter aid; verify tournament regulations, eligibility evidence, payment instructions, and local tax/compliance rules before payment.</em></p>");
    html_page("Money prizes", &body)
}

/// Detailed prize allocation audit showing why participants were awarded,
/// skipped, rejected, tied out, redistributed, or left unassigned.
pub fn prize_audit_report(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let report = crate::prizes::allocate_prizes(meta, players);
    let mut body = meta_table(meta);
    if !report.warnings.is_empty() {
        body.push_str("<section><h2>Warnings</h2><ul>");
        for warning in &report.warnings {
            let _ = write!(body, "<li>{}</li>", esc(warning));
        }
        body.push_str("</ul></section>");
    }
    body.push_str("<table><thead><tr><th>Prize</th><th>Player</th><th>Outcome</th><th>Reason</th></tr></thead><tbody>");
    for row in &report.audit {
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&row.prize_name),
            esc(row.player_name.as_deref().unwrap_or("—")),
            row.outcome.as_str(),
            esc(&row.reason)
        );
    }
    body.push_str("</tbody></table>");
    html_page("Prize allocation audit", &body)
}

/// Print-friendly certificate foundation for every awarded prize share. It is
/// intentionally simple HTML so organizers can copy the structure into their
/// own certificate templates without reverse-engineering a binary report.
pub fn prize_certificates(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let report = crate::prizes::allocate_prizes(meta, players);
    let mut body = meta_table(meta);
    for row in report
        .allocations
        .iter()
        .filter(|row| row.status == crate::prizes::PrizeAllocationStatus::Awarded)
    {
        let award_text = if row.kind == crate::types::PrizeKind::Money {
            prize_amount_text(row.amount, row.currency.as_deref())
        } else {
            row.award.clone().unwrap_or_else(|| row.prize_name.clone())
        };
        let _ = write!(
            body,
            "<section class=\"card\"><h2>Prize certificate</h2><table><tbody><tr><th>Tournament</th><td>{}</td></tr><tr><th>Prize</th><td>{}</td></tr><tr><th>Recipient</th><td>{}</td></tr><tr><th>Award</th><td>{}</td></tr><tr><th>Basis</th><td>{}</td></tr><tr><th>Chief arbiter</th><td><br><br>____________</td></tr></tbody></table></section>",
            esc(&meta.name),
            esc(&row.prize_name),
            esc(row.player_name.as_deref().unwrap_or("")),
            esc(&award_text),
            esc(&row.reason)
        );
    }
    html_page("Prize certificates", &body)
}

pub fn pairing_checklist(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let mut rows = sorted_players(players, meta);
    rows.retain(|p| p.player.active);
    let mut body = meta_table(meta);
    body.push_str("<table><thead><tr><th>Start rank</th><th>Player</th><th>Score</th><th>Rating</th><th>Opponents</th><th>Colors</th><th>Last color</th><th>Up/down float candidates</th></tr></thead><tbody>");
    for p in rows {
        let opponents = p
            .games
            .iter()
            .filter_map(|g| {
                players
                    .iter()
                    .find(|candidate| candidate.player.id == g.opponent_id)
                    .and_then(|candidate| candidate.player.seed)
                    .map(|seed| seed.to_string())
            })
            .collect::<Vec<_>>()
            .join(" ");
        let colors = p
            .games
            .iter()
            .map(|g| if g.color == Color::White { "w" } else { "b" })
            .collect::<String>();
        let last = colors
            .chars()
            .last()
            .map(|c| c.to_string())
            .unwrap_or_default();
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td></td></tr>",
            p.player.seed.map(|v| v.to_string()).unwrap_or_default(),
            player_link(&p.player),
            points_text(p.points),
            rating(&p.player, &meta.admin.sorting),
            esc(&opponents),
            esc(&colors),
            esc(&last)
        );
    }
    body.push_str("</tbody></table>");
    html_page("Pairing checklist", &body)
}

fn team_key(player: &Player) -> String {
    player
        .admin
        .team_number
        .map(|n| n.to_string())
        .or_else(|| player.group.clone())
        .unwrap_or_else(|| "Unassigned".into())
}

pub fn team_composition(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let mut body = meta_table(meta);

    if crate::team::has_structured_rosters(players) {
        let board_players = crate::team::board_level_players(players);
        let mut roster_offset = 0usize;
        for team in players {
            let _ = write!(body, "<h2>{}</h2>", esc(&team.player.name));
            body.push_str("<table><thead><tr><th>Board</th><th>Player</th><th>Rating</th><th>Points</th><th>Played</th><th>Status</th></tr></thead><tbody>");
            let roster = crate::team::sorted_roster(&team.player);
            for (member_index, member) in roster.iter().enumerate() {
                // board_level_players materializes current roster entries in
                // exactly this team/sorted-roster order before appending any
                // historical identities. Positional alignment therefore keeps
                // statistics attached to the stable roster identity even when
                // two players share a name or a substitute shares a board.
                let stats = board_players
                    .get(roster_offset + member_index)
                    .filter(|candidate| {
                        candidate.player.group.as_deref() == Some(team.player.name.as_str())
                    });
                let points = stats.map(|p| p.points).unwrap_or(0.0);
                let played = stats.map(|p| p.games.len()).unwrap_or(0);
                let _ =
                    write!(
                    body,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    member.board_number.map(|v| v.to_string()).unwrap_or_default(),
                    esc(&member.name),
                    member
                        .rating
                        .or(member.national_rating)
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    points_text(points),
                    played,
                    if member.active { "active" } else { "inactive" }
                );
            }
            body.push_str("</tbody></table>");
            roster_offset += roster.len();
        }
        return html_page("Team composition", &body);
    }

    // Legacy fallback for old tournaments in which board players were stored as
    // flat participants carrying team_number/board_number attributes.
    let mut teams: BTreeMap<String, Vec<&TournamentPlayer>> = BTreeMap::new();
    for player in players {
        teams
            .entry(team_key(&player.player))
            .or_default()
            .push(player);
    }
    for (team, members) in teams {
        let mut members = members;
        members.sort_by_key(|p| p.player.admin.board_number.unwrap_or(u32::MAX));
        let _ = write!(body, "<h2>Team {}</h2>", esc(&team));
        body.push_str("<table><thead><tr><th>Board</th><th>Player</th><th>Rating</th><th>Points</th><th>Played</th></tr></thead><tbody>");
        for member in members {
            let _ = write!(
                body,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                member
                    .player
                    .admin
                    .board_number
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                player_link(&member.player),
                rating(&member.player, &meta.admin.sorting),
                points_text(member.points),
                member.games.len()
            );
        }
        body.push_str("</tbody></table>");
    }
    html_page("Team composition", &body)
}

pub fn board_performance_list(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let mut body = meta_table(meta);
    if crate::team::has_structured_rosters(players) {
        let mut rows = crate::team::board_performance_rows(players);
        rows.retain(|row| row.played >= meta.admin.min_games_board_list);
        rows.sort_by(|a, b| {
            a.board.cmp(&b.board).then(
                b.performance
                    .partial_cmp(&a.performance)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(
                        b.score
                            .partial_cmp(&a.score)
                            .unwrap_or(std::cmp::Ordering::Equal),
                    )
                    .then(a.player_name.cmp(&b.player_name)),
            )
        });
        body.push_str("<table><thead><tr><th>Board</th><th>Player</th><th>Team</th><th>Played</th><th>Score</th><th>%</th><th>Performance</th></tr></thead><tbody>");
        for row in rows {
            let percentage = if row.played == 0 {
                0.0
            } else {
                row.score / row.played as f64 * 100.0
            };
            let _ = write!(
                body,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.1}</td><td>{:.0}</td></tr>",
                row.board,
                esc(&row.player_name),
                esc(&row.team_name),
                row.played,
                points_text(row.score),
                percentage,
                row.performance
            );
        }
        body.push_str("</tbody></table>");
        return html_page("Board performance list", &body);
    }

    let mut boards: BTreeMap<u32, Vec<&TournamentPlayer>> = BTreeMap::new();
    let mut unassigned = Vec::new();
    for player in players {
        if let Some(board) = player.player.admin.board_number {
            boards.entry(board).or_default().push(player);
        } else {
            unassigned.push(player);
        }
    }
    if !unassigned.is_empty() {
        boards.entry(u32::MAX).or_default().extend(unassigned);
    }
    body.push_str("<table><thead><tr><th>Board</th><th>Player</th><th>Team</th><th>Played</th><th>Score</th><th>%</th><th>Performance</th></tr></thead><tbody>");
    for (board, members) in boards {
        let mut members = members;
        members.retain(|p| p.games.len() >= meta.admin.min_games_board_list);
        members.sort_by(|a, b| {
            let pa = tiebreak::performance_rating(a, players);
            let pb = tiebreak::performance_rating(b, players);
            pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
        });
        for member in members {
            let percentage = if member.games.is_empty() {
                0.0
            } else {
                member.points / member.games.len() as f64 * 100.0
            };
            let _ = write!(
                body,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.1}</td><td>{:.0}</td></tr>",
                if board == u32::MAX { "-".into() } else { board.to_string() },
                player_link(&member.player),
                esc(&team_key(&member.player)),
                member.games.len(),
                points_text(member.points),
                percentage,
                tiebreak::performance_rating(member, players)
            );
        }
    }
    body.push_str("</tbody></table>");
    html_page("Board performance list", &body)
}

/// Structural validation for team rosters. Returns human-readable problems;
/// an empty vector means the roster data is internally consistent.
pub fn validate_team_rosters(players: &[TournamentPlayer]) -> Vec<String> {
    validate_team_rosters_with_options(players, None, false)
}

/// Validate structured rosters when present, with a legacy flat-player
/// fallback for old data. Board count/order policy is supplied explicitly by
/// report/store callers that know the tournament configuration.
pub fn validate_team_rosters_with_options(
    players: &[TournamentPlayer],
    board_count: Option<u32>,
    enforce_board_order: bool,
) -> Vec<String> {
    if crate::team::has_structured_rosters(players) {
        return crate::team::validate_rosters(players, board_count, enforce_board_order);
    }

    let mut teams: BTreeMap<String, Vec<&Player>> = BTreeMap::new();
    for player in players {
        teams
            .entry(team_key(&player.player))
            .or_default()
            .push(&player.player);
    }
    let mut problems = Vec::new();
    for (team, members) in teams {
        let mut seen = BTreeSet::new();
        for member in members {
            match member.admin.board_number {
                Some(board) if !seen.insert(board) => problems.push(format!(
                    "team {team}: duplicate board number {board} ({})",
                    member.name
                )),
                None => problems.push(format!("team {team}: {} has no board number", member.name)),
                _ => {}
            }
        }
        if let Some(max) = seen.iter().max().copied() {
            for board in 1..max {
                if !seen.contains(&board) {
                    problems.push(format!("team {team}: missing board number {board}"));
                }
            }
        }
    }
    problems
}

pub fn team_validation_report(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let problems = validate_team_rosters_with_options(
        players,
        meta.admin.board_count,
        meta.admin.check_board_order,
    );
    let mut body = meta_table(meta);
    if problems.is_empty() {
        body.push_str("<p><strong>Board test passed:</strong> no duplicate, missing, or non-contiguous board numbers were found.</p>");
    } else {
        body.push_str("<h2>Board test problems</h2><ul>");
        for problem in problems {
            let _ = write!(body, "<li>{}</li>", esc(&problem));
        }
        body.push_str("</ul>");
    }
    html_page("Team board test", &body)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TitleNormRow {
    pub player: String,
    pub games: usize,
    pub score: f64,
    pub percentage: f64,
    pub average_opponent_rating: f64,
    pub performance_rating: f64,
    pub opponent_federations: usize,
    pub titled_opponents: usize,
    pub foreign_opponents: usize,
    pub indicative_norm_level: String,
}

/// Indicative title-norm statistics. This intentionally does not certify a
/// norm: FIDE title regulations include tournament-type, host/foreign player,
/// rating-cap, zero-tolerance and federation-count rules that require arbiter
/// review. The table supplies the underlying calculations in one place.
pub fn title_norm_rows(meta: &TournamentMeta, players: &[TournamentPlayer]) -> Vec<TitleNormRow> {
    // Title norms are individual achievements. In team tournaments the paired
    // entities are teams, so use the materialized independent board-player
    // histories rather than meaningless team-versus-team aggregate games.
    let board_players;
    let source: &[TournamentPlayer] = if meta.format.is_some_and(|format| format.is_team())
        && crate::team::has_board_games(players)
    {
        board_players = crate::team::board_level_players(players);
        &board_players
    } else {
        players
    };
    source
        .iter()
        .map(|player| {
            let mut opponent_federations = BTreeSet::new();
            let mut titled = 0usize;
            let mut foreign = 0usize;
            let mut games = 0usize;
            let mut score = 0.0;
            for game in &player.games {
                if game.opponent_id < 0 || game.kind != GameResultKind::Played {
                    continue;
                }
                let Some(opponent) = source.iter().find(|p| p.player.id == game.opponent_id) else {
                    continue;
                };
                games += 1;
                score += game.points;
                if let Some(fed) = opponent.player.federation.as_deref() {
                    opponent_federations.insert(fed.to_ascii_uppercase());
                    if meta
                        .federation
                        .as_deref()
                        .is_some_and(|host| !host.eq_ignore_ascii_case(fed))
                    {
                        foreign += 1;
                    }
                }
                if opponent.player.title.as_deref().is_some_and(|title| {
                    matches!(title, "GM" | "IM" | "FM" | "WGM" | "WIM" | "WFM")
                }) {
                    titled += 1;
                }
            }
            let percentage = if games == 0 {
                0.0
            } else {
                score / games as f64 * 100.0
            };
            let performance = tiebreak::performance_rating(player, source);
            let indicative_norm_level = if games >= 9 && performance >= 2600.0 {
                "possible GM-level performance".into()
            } else if games >= 9 && performance >= 2450.0 {
                "possible IM-level performance".into()
            } else if games >= 7 && performance >= 2450.0 {
                "possible reduced-round IM-level performance".into()
            } else {
                "no obvious norm-level performance".into()
            };
            TitleNormRow {
                player: player.player.name.clone(),
                games,
                score,
                percentage,
                average_opponent_rating: tiebreak::average_opponent_rating(player, source),
                performance_rating: performance,
                opponent_federations: opponent_federations.len(),
                titled_opponents: titled,
                foreign_opponents: foreign,
                indicative_norm_level,
            }
        })
        .collect()
}

pub fn title_norm_report(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let mut body = meta_table(meta);
    body.push_str("<p><strong>Indicative calculation only.</strong> Verify every FIDE title-regulation condition before issuing a norm certificate.</p>");
    body.push_str("<table><thead><tr><th>Player</th><th>Games</th><th>Score</th><th>%</th><th>Avg. opp. rating</th><th>Performance</th><th>Federations</th><th>Titled opp.</th><th>Foreign opp.</th><th>Assessment</th></tr></thead><tbody>");
    for row in title_norm_rows(meta, players) {
        let _ = write!(
            body,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.1}</td><td>{:.0}</td><td>{:.0}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&row.player),
            row.games,
            points_text(row.score),
            row.percentage,
            row.average_opponent_rating,
            row.performance_rating,
            row.opponent_federations,
            row.titled_opponents,
            row.foreign_opponents,
            esc(&row.indicative_norm_level)
        );
    }
    body.push_str("</tbody></table>");
    html_page("FIDE title-norm information", &body)
}

/// Compose several reports into one print document with page breaks.
pub fn batch_print(reports: &[(&str, String)]) -> String {
    let body = reports
        .iter()
        .enumerate()
        .map(|(index, (title, report))| {
            // Report fragments produced here are complete documents only for
            // standalone use. For batching, extract their body content when present.
            let content = report
                .split_once("<body>")
                .and_then(|(_, rest)| rest.split_once("</body>"))
                .map(|(body, _)| body)
                .unwrap_or(report);
            format!(
                "{}<h1 class=\"print-title\">{}</h1>{}",
                if index == 0 {
                    ""
                } else {
                    "<div class=\"pagebreak\"></div>"
                },
                esc(title),
                content
            )
        })
        .collect::<String>();
    html_page("Batch print", &body)
}

/// Dispatch used by CLI/WASM/desktop. Unknown kinds return None so callers can
/// retain their existing legacy report handling.
pub fn report_by_kind(
    kind: &str,
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    round: u32,
) -> Option<String> {
    Some(match kind {
        "alphabetical" | "alphabetical-list" => alphabetical_list(meta, players),
        "starting-rank" | "start-rank" => starting_rank_list(meta, players),
        "pairings" | "pairing-list" => pairing_list(meta, players, round),
        "results" | "result-list" => result_list(meta, players, round),
        "cross-table" | "crosstable" | "ranking-crosstable" => cross_table(meta, players),
        "round-robin-cross-table" | "rr-crosstable" => round_robin_cross_table(meta, players),
        "match-cards" => match_cards(meta, players, round),
        "category-prizes" | "category-prize-list" => category_prize_list(meta, players),
        "money-prizes" | "prize-list" => money_prize_list(meta, players),
        "prize-audit" | "prize-audit-report" => prize_audit_report(meta, players),
        "prize-certificates" | "certificates" => prize_certificates(meta, players),
        "pairing-checklist" | "check" => pairing_checklist(meta, players),
        "team-composition" => team_composition(meta, players),
        "board-performance" | "player-performance" => board_performance_list(meta, players),
        "team-validation" | "board-test" => team_validation_report(meta, players),
        "title-norms" | "fide-title" => title_norm_report(meta, players),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Format, Player};

    fn tp(id: i64, board: Option<u32>, team: Option<u32>) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: format!("Player {id}"),
                seed: Some(id),
                admin: crate::types::PlayerAdmin {
                    board_number: board,
                    team_number: team,
                    ..Default::default()
                },
                ..Default::default()
            },
            points: 0.0,
            games: vec![],
        }
    }

    #[test]
    fn infers_age_group_without_overwriting_manual_type() {
        assert_eq!(
            infer_player_type(
                Some("2014-05-02"),
                Some("2026-01-01"),
                &["U12".into(), "U20".into()]
            ),
            Some("U12".to_string())
        );
        assert_eq!(
            infer_player_type(
                Some("1970-05-02"),
                Some("2026-01-01"),
                &["U20".into(), "S50".into()]
            ),
            Some("S50".to_string())
        );
        let meta = TournamentMeta {
            admin: crate::types::TournamentAdmin {
                age_groups: vec!["U20".into()],
                cutoff_date: Some("2026-01-01".into()),
                ..Default::default()
            },
            ..TournamentMeta::new("Types", crate::types::Format::Swiss, 1)
        };
        let mut manual = tp(1, None, None);
        manual.player.birth_date = Some("2010-01-01".into());
        manual.player.admin.player_type = Some("manual".into());
        let mut players = vec![manual];
        assert_eq!(assign_player_types(&meta, &mut players), 0);
    }

    #[test]
    fn board_validation_finds_duplicate_and_gap() {
        let players = vec![
            tp(1, Some(1), Some(1)),
            tp(2, Some(1), Some(1)),
            tp(3, Some(3), Some(1)),
        ];
        let problems = validate_team_rosters(&players);
        assert!(problems
            .iter()
            .any(|p| p.contains("duplicate board number 1")));
        assert!(problems
            .iter()
            .any(|p| p.contains("missing board number 2")));
    }

    #[test]
    fn admin_reports_render() {
        let players = vec![tp(1, Some(1), Some(1)), tp(2, Some(2), Some(1))];
        let mut meta = TournamentMeta::new("Test", Format::Swiss, 1);
        meta.admin.money_prizes = vec![crate::types::MoneyPrize {
            name: "First".into(),
            amount: 100.0,
            category: None,
            place: Some(1),
            ties: None,
            kind: crate::types::PrizeKind::Money,
            award: None,
            currency: Some("EUR".into()),
            priority: None,
            series: None,
            tie_policy: None,
            eligibility: Default::default(),
            one_per_player: None,
            redistribution: None,
            manual_allocations: vec![],
            manual_winners: vec![],
        }];
        for kind in [
            "alphabetical",
            "starting-rank",
            "cross-table",
            "team-composition",
            "board-test",
            "title-norms",
            "money-prizes",
            "prize-audit",
            "prize-certificates",
        ] {
            assert!(report_by_kind(kind, &meta, &players, 1)
                .unwrap()
                .contains("<html"));
        }
        assert!(report_by_kind("money-prizes", &meta, &players, 1)
            .unwrap()
            .contains("50.00 EUR"));
        assert!(report_by_kind("prize-certificates", &meta, &players, 1)
            .unwrap()
            .contains("Prize certificate"));
    }
}
