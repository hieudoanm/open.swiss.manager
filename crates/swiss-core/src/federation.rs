//! National federation rating-report exporters.
//!
//! The formats in this module are deliberately validated locally before any
//! bytes are produced. They are federation adapters, not generic tournament
//! reports: missing member identifiers, impossible reciprocal results, and
//! incomplete event metadata are treated as export errors rather than being
//! silently propagated to a rating officer.

use crate::report::TournamentMeta;
use crate::types::{Color, Format, GameRecord, GameResultKind, Player, Standing, TournamentPlayer};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Binary output file produced by a federation exporter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryFile {
    pub filename: String,
    #[serde(skip)]
    pub data: Vec<u8>,
}

/// KNSB-specific options. `contact` must contain the name and e-mail address
/// of the tournament director or, when different, the person submitting the
/// file in OLA/by mail.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnsbReportOptions {
    pub contact: String,
}

/// ICU foreign-tournament CSV options. The website is required by the ICU so
/// its rating officer can independently verify the event.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IcuReportOptions {
    pub website: String,
}

/// US Chess draft-format 2C upload options. One OpenSwissManager tournament
/// is exported as one USCF section; multi-section events must be split into
/// separate tournament records before export.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UscfReportOptions {
    pub event_id: String,
    pub affiliate_id: String,
    pub state: String,
    pub zipcode: String,
    pub country: String,
    pub send_crosstable: String,
    pub chief_td_id: String,
    pub assistant_td_id: String,
    pub other_td_ids: String,
    pub section_name: String,
    /// R = regular, D = dual, Q = quick.
    pub rating_system: String,
    /// N = non-scholastic, P = primary, J = in-school JTP, S = scholastic.
    pub section_type: String,
    /// N = not grand prix, G = grand prix, E = enhanced grand prix.
    pub grand_prix_status: String,
    pub grand_prix_points: String,
    pub fide_rated: bool,
    pub fide_chief_arbiter_id: String,
    pub fide_deputy_arbiter_id: String,
}

fn ascii(input: &str) -> String {
    input
        .chars()
        .map(|c| if c.is_ascii() { c } else { '?' })
        .collect()
}

fn fit(input: &str, width: usize) -> String {
    let mut out: String = ascii(input).chars().take(width).collect();
    while out.len() < width {
        out.push(' ');
    }
    out
}

fn fit_right(input: &str, width: usize) -> String {
    let out = ascii(input);
    if out.len() >= width {
        return out.chars().take(width).collect();
    }
    format!("{}{}", " ".repeat(width - out.len()), out)
}

fn leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn date_parts(value: &str) -> Option<(i64, u32, u32)> {
    let first = value
        .trim()
        .split(['T', ' '])
        .next()
        .unwrap_or_default()
        .trim();
    let separator = if first.contains('-') {
        '-'
    } else if first.contains('/') {
        '/'
    } else {
        return None;
    };
    let parts: Vec<&str> = first.split(separator).collect();
    if parts.len() != 3 {
        return None;
    }
    let year = parts[0].parse::<i64>().ok()?;
    let month = parts[1].parse::<u32>().ok()?;
    let day = parts[2].parse::<u32>().ok()?;
    if parts[0].len() != 4
        || parts[1].len() != 2
        || parts[2].len() != 2
        || !(1900..=2099).contains(&year)
        || !(1..=12).contains(&month)
    {
        return None;
    }
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year(year) => 29,
        2 => 28,
        _ => return None,
    };
    (day >= 1 && day <= days).then_some((year, month, day))
}

fn iso_date(value: &str) -> Option<String> {
    date_parts(value).map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}"))
}

fn slash_date(value: &str) -> Option<String> {
    date_parts(value).map(|(y, m, d)| format!("{y:04}/{m:02}/{d:02}"))
}

fn compact_date(value: &str) -> Option<String> {
    date_parts(value).map(|(y, m, d)| format!("{y:04}{m:02}{d:02}"))
}

fn short_date(value: &str) -> Option<String> {
    date_parts(value).map(|(y, m, d)| format!("{:02}/{m:02}/{d:02}", y % 100))
}

fn start_numbers(players: &[TournamentPlayer]) -> HashMap<i64, usize> {
    let seeds: Vec<Option<i64>> = players.iter().map(|player| player.player.seed).collect();
    let mut seed_counts = HashMap::new();
    for seed in seeds.iter().flatten() {
        *seed_counts.entry(*seed).or_insert(0_usize) += 1;
    }
    let mut assigned = vec![None::<usize>; seeds.len()];
    let mut used = std::collections::HashSet::new();
    for (index, seed) in seeds.iter().enumerate() {
        if let Some(seed) = seed.filter(|seed| *seed > 0) {
            if seed_counts.get(&seed).copied() == Some(1) {
                let seed = seed as usize;
                if used.insert(seed) {
                    assigned[index] = Some(seed);
                }
            }
        }
    }
    for (index, slot) in assigned.iter_mut().enumerate() {
        if slot.is_none() {
            let mut candidate = index + 1;
            while used.contains(&candidate) {
                candidate += 1;
            }
            used.insert(candidate);
            *slot = Some(candidate);
        }
    }
    assigned
        .into_iter()
        .enumerate()
        .map(|(index, start)| (players[index].player.id, start.unwrap_or(0)))
        .collect()
}

fn materialize_rating_players(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    federation: &str,
) -> Result<Vec<TournamentPlayer>> {
    if meta.format.is_some_and(Format::is_team) {
        let board_players = crate::team::board_level_players(players);
        if board_players.is_empty() {
            bail!(
                "{} export for team tournaments requires structured team rosters and board results",
                federation
            );
        }
        Ok(board_players)
    } else {
        Ok(players.to_vec())
    }
}

fn split_name(player: &Player) -> (String, String) {
    let family = player.admin.family_name.as_deref().unwrap_or("").trim();
    let given = player.admin.given_name.as_deref().unwrap_or("").trim();
    if !family.is_empty() || !given.is_empty() {
        return (family.to_string(), given.to_string());
    }
    let name = player.name.trim();
    if let Some((family, given)) = name.split_once(',') {
        return (family.trim().to_string(), given.trim().to_string());
    }
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        (
            words[words.len() - 1].to_string(),
            words[..words.len() - 1].join(" "),
        )
    } else {
        (name.to_string(), String::new())
    }
}

fn rating_points(games: &[GameRecord]) -> f64 {
    games
        .iter()
        .filter(|game| game.kind == GameResultKind::Played && game.opponent_id > 0)
        .map(|game| game.points)
        .sum()
}

fn knsb_relation_number(player: &Player) -> Option<&str> {
    if !player
        .federation
        .as_deref()
        .is_some_and(|federation| federation.eq_ignore_ascii_case("NED"))
    {
        return None;
    }
    player
        .national_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn reciprocal_result_errors(players: &[TournamentPlayer], federation: &str) -> Vec<String> {
    let by_id: HashMap<i64, &TournamentPlayer> = players
        .iter()
        .map(|player| (player.player.id, player))
        .collect();
    let mut errors = Vec::new();
    for player in players {
        for game in &player.games {
            if game.kind != GameResultKind::Played || game.opponent_id <= 0 {
                continue;
            }
            if ![0.0, 0.5, 1.0].contains(&game.points) {
                errors.push(format!(
                    "{}: {} round {} uses non-standard individual points {}",
                    federation, player.player.name, game.round, game.points
                ));
            }
            let Some(opponent) = by_id.get(&game.opponent_id).copied() else {
                errors.push(format!(
                    "{}: {} round {} references an unknown opponent id {}",
                    federation, player.player.name, game.round, game.opponent_id
                ));
                continue;
            };
            let reciprocal = opponent.games.iter().find(|candidate| {
                candidate.round == game.round && candidate.opponent_id == player.player.id
            });
            let Some(reciprocal) = reciprocal else {
                errors.push(format!(
                    "{}: {} round {} against {} has no reciprocal result",
                    federation, player.player.name, game.round, opponent.player.name
                ));
                continue;
            };
            if reciprocal.kind != GameResultKind::Played {
                errors.push(format!(
                    "{}: {} round {} against {} is played on one side only",
                    federation, player.player.name, game.round, opponent.player.name
                ));
            }
            if reciprocal.color == game.color {
                errors.push(format!(
                    "{}: {} round {} against {} has conflicting colors",
                    federation, player.player.name, game.round, opponent.player.name
                ));
            }
            if (game.points + reciprocal.points - 1.0).abs() > 0.001 {
                errors.push(format!(
                    "{}: {} round {} against {} has inconsistent scores",
                    federation, player.player.name, game.round, opponent.player.name
                ));
            }
        }
    }
    errors.sort();
    errors.dedup();
    errors
}

fn tournament_round_dates(meta: &TournamentMeta) -> Result<Vec<String>, String> {
    let rounds = meta.rounds;
    if rounds == 0 {
        return Err("tournament round count must be positive".to_string());
    }
    let start = meta
        .start_date
        .as_deref()
        .and_then(iso_date)
        .ok_or_else(|| "tournament start date is missing or invalid".to_string())?;
    let end = meta
        .end_date
        .as_deref()
        .and_then(iso_date)
        .ok_or_else(|| "tournament end date is missing or invalid".to_string())?;
    let single_day = start == end;
    let mut out = Vec::new();
    for round in 1..=rounds {
        if let Some(configured) = meta.admin.round_dates.get((round - 1) as usize) {
            if let Some(date) = iso_date(configured) {
                out.push(date);
                continue;
            }
            return Err(format!("round {round} has an invalid configured date"));
        }
        if single_day {
            out.push(start.clone());
        } else {
            return Err(format!(
                "round {round} date is missing; configure per-round dates for a multi-day event"
            ));
        }
    }
    Ok(out)
}

fn federation_code(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_alphabetic())
    })
}

fn contact_has_name_and_email(contact: &str) -> bool {
    let contact = contact.trim();
    let Some(at) = contact.find('@') else {
        return false;
    };
    let email_start = contact[..at]
        .rfind(|character: char| character.is_whitespace() || character == '<')
        .map(|index| index + 1)
        .unwrap_or(0);
    let email_end = contact[at..]
        .find(|character: char| character.is_whitespace() || character == '>')
        .map(|index| at + index)
        .unwrap_or(contact.len());
    let local = contact[email_start..at].trim_matches('<');
    let domain = contact[at + 1..email_end].trim_matches('>');
    if local.is_empty() || domain.is_empty() {
        return false;
    }
    let mut outside = String::new();
    outside.push_str(&contact[..email_start]);
    outside.push_str(&contact[email_end..]);
    outside.chars().any(|character| character.is_alphabetic())
}

fn valid_date_order(start: Option<&str>, end: Option<&str>) -> bool {
    match (start, end) {
        (Some(start), Some(end)) => start <= end,
        _ => false,
    }
}

fn push_required(errors: &mut Vec<String>, label: &str, value: Option<&str>) {
    if value.is_none_or(|value| value.trim().is_empty()) {
        errors.push(format!("{label} is required"));
    }
}

/// Validate the data needed by the KNSB fixed-width rating report. The report
/// is intentionally stricter than TRF16: KNSB requires event location/country,
/// dates, contact e-mail, time control, round dates, federation codes, and
/// either a KNSB relation number or FIDE id for every player.
pub fn validate_knsb_report(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    options: &KnsbReportOptions,
) -> Vec<String> {
    let players = match materialize_rating_players(meta, players, "KNSB") {
        Ok(players) => players,
        Err(error) => return vec![error.to_string()],
    };
    let mut errors = Vec::new();
    push_required(&mut errors, "KNSB tournament name", Some(&meta.name));
    push_required(&mut errors, "KNSB city", meta.city.as_deref());
    push_required(&mut errors, "KNSB host country", meta.federation.as_deref());
    push_required(
        &mut errors,
        "KNSB time control",
        meta.time_control.as_deref(),
    );
    if meta.start_date.as_deref().and_then(slash_date).is_none() {
        errors.push("KNSB start date must be a valid YYYY/MM/DD or YYYY-MM-DD date".into());
    }
    if meta.end_date.as_deref().and_then(slash_date).is_none() {
        errors.push("KNSB end date must be a valid YYYY/MM/DD or YYYY-MM-DD date".into());
    }
    if !contact_has_name_and_email(&options.contact) {
        errors.push(
            "KNSB contact must contain the tournament director/submitter name and e-mail address"
                .into(),
        );
    }
    if meta
        .federation
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
        && !federation_code(meta.federation.as_deref())
    {
        errors.push("KNSB host country must be a three-letter federation code".into());
    }
    let knsb_start = meta.start_date.as_deref().and_then(iso_date);
    let knsb_end = meta.end_date.as_deref().and_then(iso_date);
    if knsb_start.is_some()
        && knsb_end.is_some()
        && !valid_date_order(knsb_start.as_deref(), knsb_end.as_deref())
    {
        errors.push("KNSB end date must not precede the start date".into());
    }
    if let Err(error) = tournament_round_dates(meta) {
        errors.push(format!("KNSB round dates are incomplete: {error}"));
    }
    if players.is_empty() {
        errors.push("KNSB export requires at least one player".into());
    }
    for player in &players {
        let p = &player.player;
        if p.name.trim().is_empty() {
            errors.push(format!("KNSB player id {} has no name", p.id));
        }
        if !federation_code(p.federation.as_deref()) {
            errors.push(format!(
                "KNSB player {} needs a three-letter federation code",
                p.name
            ));
        }
        let knsb_id = knsb_relation_number(p);
        let fide_id = p.fide_id.filter(|id| *id > 0);
        if knsb_id.is_none() && fide_id.is_none() {
            errors.push(format!(
                "KNSB player {} needs a KNSB relation number or FIDE id",
                p.name
            ));
        }
        if knsb_id.is_none() && p.birth_date.as_deref().and_then(slash_date).is_none() {
            errors.push(format!(
                "KNSB player {} needs a full birth date when no KNSB relation number is known",
                p.name
            ));
        }
        let points = rating_points(&player.games);
        if points < 0.0 || points >= 100.0 {
            errors.push(format!(
                "KNSB player {} played-points total {points:.1} does not fit the fixed-width field",
                p.name
            ));
        }
    }
    errors.extend(reciprocal_result_errors(&players, "KNSB"));
    errors
}

fn knsb_round_block(game: Option<&GameRecord>, starts: &HashMap<i64, usize>) -> String {
    let Some(game) =
        game.filter(|game| game.kind == GameResultKind::Played && game.opponent_id > 0)
    else {
        return "          ".to_string();
    };
    let opponent = starts.get(&game.opponent_id).copied().unwrap_or(0);
    let color = match game.color {
        Color::White => 'w',
        Color::Black => 'b',
    };
    let result = if game.points == 1.0 {
        '1'
    } else if game.points == 0.5 {
        '='
    } else {
        '0'
    };
    format!("  {:04} {} {}", opponent, color, result)
}

fn round_dates_line(dates: &[String]) -> String {
    let mut line = "132".to_string();
    while line.len() < 91 {
        line.push(' ');
    }
    for date in dates {
        line.push_str(&short_date(date).unwrap_or_else(|| "  /  /  ".to_string()));
        line.push_str("  ");
    }
    line
}

/// Serialize the KNSB national rating report. This is a TRF-positioned ASCII
/// file with KNSB relation numbers/ratings in the national-id/rating fields,
/// while players without KNSB data may be represented by FIDE id/rating as
/// expressly permitted by the KNSB specification. Regulatory/forfeited points
/// are omitted from both round rows and the total.
pub fn knsb_rating_file(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    standings: &[Standing],
    options: &KnsbReportOptions,
) -> Result<String> {
    let errors = validate_knsb_report(meta, players, options);
    if !errors.is_empty() {
        bail!("KNSB export validation failed: {}", errors.join("; "));
    }
    let players = materialize_rating_players(meta, players, "KNSB")?;
    let dates = tournament_round_dates(meta).map_err(anyhow::Error::msg)?;
    let start = slash_date(meta.start_date.as_deref().unwrap_or_default())
        .expect("validated KNSB start date");
    let end =
        slash_date(meta.end_date.as_deref().unwrap_or_default()).expect("validated KNSB end date");
    let mut lines = vec![
        format!("012 {}", ascii(meta.name.trim())),
        format!(
            "022 {}",
            ascii(meta.city.as_deref().unwrap_or_default().trim())
        ),
        format!(
            "032 {}",
            ascii(meta.federation.as_deref().unwrap_or_default().trim()).to_uppercase()
        ),
        format!("042 {start}"),
        format!("052 {end}"),
        format!("062 {}", players.len()),
        format!(
            "072 {}",
            players
                .iter()
                .filter(|player| {
                    player.player.admin.national_rating.is_some() || player.player.rating.is_some()
                })
                .count()
        ),
    ];
    let teams = if meta.format.is_some_and(Format::is_team) {
        players
            .iter()
            .filter_map(|player| player.player.group.as_deref())
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    } else {
        0
    };
    lines.push(format!("082 {teams}"));
    lines.push(format!(
        "092 {}",
        match meta.format.unwrap_or(Format::Swiss) {
            Format::RoundRobin | Format::TeamRoundRobin => "Round Robin",
            Format::DoubleRoundRobin => "Double Round Robin",
            _ => "Swiss Dutch",
        }
    ));
    lines.push(format!("102 {}", ascii(options.contact.trim())));
    if let Some(deputy) = meta
        .deputy_arbiter
        .as_deref()
        .filter(|v| !v.trim().is_empty())
    {
        lines.push(format!("112 {}", ascii(deputy.trim())));
    }
    lines.push(format!(
        "122 {}",
        ascii(meta.time_control.as_deref().unwrap_or_default().trim())
    ));
    lines.push(round_dates_line(&dates));

    let starts = start_numbers(&players);
    let ranks: HashMap<i64, usize> = standings
        .iter()
        .map(|standing| (standing.player.id, standing.rank))
        .collect();
    for (tournament_player, start_number) in pairing_numbered_players(&players) {
        let player = &tournament_player.player;
        let sex = player
            .sex
            .as_deref()
            .and_then(|value| value.chars().next())
            .unwrap_or(' ')
            .to_ascii_lowercase();
        let title = player.title.as_deref().unwrap_or_default().to_uppercase();
        let national_id = knsb_relation_number(player);
        let identifier = national_id
            .map(ToString::to_string)
            .or_else(|| player.fide_id.map(|id| id.to_string()))
            .unwrap_or_default();
        let rating = if national_id.is_some() {
            player.admin.national_rating.or(player.rating)
        } else {
            player.rating
        };
        let federation = player
            .federation
            .as_deref()
            .unwrap_or_default()
            .to_uppercase();
        let birth = player
            .birth_date
            .as_deref()
            .and_then(slash_date)
            .unwrap_or_default();
        let points = format!("{:.1}", rating_points(&tournament_player.games));
        let rank = ranks
            .get(&player.id)
            .map(|rank| rank.to_string())
            .unwrap_or_default();
        let mut line = String::new();
        line.push_str("001 ");
        line.push_str(&fit_right(&start_number.to_string(), 4));
        line.push(' ');
        line.push(match sex {
            'm' => 'm',
            'w' | 'f' => 'w',
            _ => ' ',
        });
        line.push_str(&fit_right(&title, 3));
        line.push(' ');
        line.push_str(&fit(&player.name, 33));
        line.push(' ');
        line.push_str(&fit_right(
            &rating.map(|value| value.to_string()).unwrap_or_default(),
            4,
        ));
        line.push(' ');
        line.push_str(&fit(&federation, 3));
        line.push(' ');
        line.push_str(&fit(&identifier, 11));
        line.push(' ');
        line.push_str(&fit(&birth, 10));
        line.push(' ');
        line.push_str(&fit_right(&points, 4));
        line.push(' ');
        line.push_str(&fit_right(&rank, 4));
        for round in 1..=meta.rounds {
            let game = tournament_player
                .games
                .iter()
                .find(|game| game.round == round);
            line.push_str(&knsb_round_block(game, &starts));
        }
        lines.push(line);
    }
    let mut output = lines.join("\r\n");
    output.push_str("\r\n");
    Ok(output)
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) || value.starts_with(' ') || value.ends_with(' ') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_line(fields: &[String]) -> String {
    fields
        .iter()
        .map(|field| csv_cell(field))
        .collect::<Vec<_>>()
        .join(",")
}

fn score_text(points: f64) -> String {
    if (points - 0.5).abs() < 0.001 {
        "=".to_string()
    } else if (points - points.round()).abs() < 0.001 {
        format!("{}", points.round() as i64)
    } else {
        format!("{points:.1}")
    }
}

fn trim_total(points: f64) -> String {
    if (points - points.round()).abs() < 0.001 {
        format!("{}", points.round() as i64)
    } else {
        format!("{points:.1}")
    }
}

/// Validate the ICU foreign-tournament CSV. Irish players are identified by
/// federation `IRL` and must carry their ICU number in the federation-specific
/// national identifier field. Foreign opponents remain opponent data and do
/// not receive player blocks unless they are Irish/reporting players.
pub fn validate_icu_report(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    options: &IcuReportOptions,
) -> Vec<String> {
    let players = match materialize_rating_players(meta, players, "ICU") {
        Ok(players) => players,
        Err(error) => return vec![error.to_string()],
    };
    let mut errors = Vec::new();
    push_required(&mut errors, "ICU tournament name", Some(&meta.name));
    if meta.start_date.as_deref().and_then(iso_date).is_none() {
        errors.push("ICU start date must be a valid YYYY-MM-DD date".into());
    }
    if meta.end_date.as_deref().and_then(iso_date).is_none() {
        errors.push("ICU end date must be a valid YYYY-MM-DD date".into());
    }
    let icu_start = meta.start_date.as_deref().and_then(iso_date);
    let icu_end = meta.end_date.as_deref().and_then(iso_date);
    if icu_start.is_some()
        && icu_end.is_some()
        && !valid_date_order(icu_start.as_deref(), icu_end.as_deref())
    {
        errors.push("ICU end date must not precede the start date".into());
    }
    if meta.rounds == 0 {
        errors.push("ICU round count must be positive".into());
    }
    if options.website.trim().is_empty() {
        errors.push("ICU tournament website is required for rating-officer verification".into());
    }
    let irish: Vec<&TournamentPlayer> = players
        .iter()
        .filter(|player| {
            player
                .player
                .federation
                .as_deref()
                .is_some_and(|federation| federation.eq_ignore_ascii_case("IRL"))
        })
        .collect();
    if irish.is_empty() {
        errors.push("ICU export contains no Irish player blocks".into());
    }
    for player in irish {
        let valid_id = player
            .player
            .national_id
            .as_deref()
            .map(str::trim)
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()));
        if !valid_id {
            errors.push(format!(
                "ICU player {} needs a numeric ICU number in the national identifier field",
                player.player.name
            ));
        }
    }
    for player in &players {
        for game in &player.games {
            if game.kind != GameResultKind::Played || game.opponent_id <= 0 {
                continue;
            }
            let opponent = players
                .iter()
                .find(|candidate| candidate.player.id == game.opponent_id);
            if let Some(opponent) = opponent {
                if !federation_code(opponent.player.federation.as_deref()) {
                    errors.push(format!(
                        "ICU opponent {} needs a three-letter federation code",
                        opponent.player.name
                    ));
                }
            }
        }
    }
    errors.extend(reciprocal_result_errors(&players, "ICU"));
    errors.sort();
    errors.dedup();
    errors
}

/// Serialize the current ICU foreign-tournament CSV format. Only players with
/// federation `IRL` receive `Player` blocks; all participants remain available
/// as opponents. Byes, defaults, forfeits, and otherwise unplayed rounds are
/// emitted with `-` in the colour field as required by the ICU specification.
pub fn icu_rating_file(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    options: &IcuReportOptions,
) -> Result<String> {
    let errors = validate_icu_report(meta, players, options);
    if !errors.is_empty() {
        bail!("ICU export validation failed: {}", errors.join("; "));
    }
    let players = materialize_rating_players(meta, players, "ICU")?;
    let by_id: HashMap<i64, &TournamentPlayer> = players
        .iter()
        .map(|player| (player.player.id, player))
        .collect();
    let start =
        iso_date(meta.start_date.as_deref().unwrap_or_default()).expect("validated ICU start date");
    let end =
        iso_date(meta.end_date.as_deref().unwrap_or_default()).expect("validated ICU end date");
    let mut lines = vec![
        csv_line(&["Event".into(), meta.name.trim().to_string()]),
        csv_line(&["Start".into(), start]),
        csv_line(&["End".into(), end]),
        csv_line(&["Rounds".into(), meta.rounds.to_string()]),
        csv_line(&["Website".into(), options.website.trim().to_string()]),
    ];
    for player in players.iter().filter(|player| {
        player
            .player
            .federation
            .as_deref()
            .is_some_and(|federation| federation.eq_ignore_ascii_case("IRL"))
    }) {
        lines.push(String::new());
        let (family, given) = split_name(&player.player);
        lines.push(csv_line(&[
            "Player".into(),
            player
                .player
                .national_id
                .clone()
                .unwrap_or_default()
                .trim()
                .to_string(),
            family,
            given,
        ]));
        for round in 1..=meta.rounds {
            let game = player.games.iter().find(|game| game.round == round);
            let Some(game) = game else {
                lines.push(csv_line(&[round.to_string(), "0".into(), "-".into()]));
                continue;
            };
            let score = score_text(game.points);
            if game.kind != GameResultKind::Played || game.opponent_id <= 0 {
                lines.push(csv_line(&[round.to_string(), score, "-".into()]));
                continue;
            }
            let opponent = by_id
                .get(&game.opponent_id)
                .copied()
                .expect("validated ICU opponent");
            if opponent.player.rating.is_none_or(|rating| rating <= 0) {
                lines.push(csv_line(&[round.to_string(), score, "-".into()]));
                continue;
            }
            let (family, given) = split_name(&opponent.player);
            lines.push(csv_line(&[
                round.to_string(),
                score,
                match game.color {
                    Color::White => "W".into(),
                    Color::Black => "B".into(),
                },
                family,
                given,
                opponent
                    .player
                    .rating
                    .map(|rating| rating.to_string())
                    .unwrap_or_default(),
                opponent
                    .player
                    .title
                    .clone()
                    .unwrap_or_default()
                    .to_uppercase(),
                opponent
                    .player
                    .federation
                    .clone()
                    .unwrap_or_default()
                    .to_uppercase(),
            ]));
        }
        lines.push(csv_line(&[
            "Total".into(),
            trim_total(player.games.iter().map(|game| game.points).sum()),
        ]));
    }
    let mut output = lines.join("\n");
    output.push('\n');
    Ok(output)
}

fn valid_member_id(value: &str) -> bool {
    value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) && value != "00000000"
}

fn normalize_uscf_options(options: &UscfReportOptions) -> UscfReportOptions {
    let mut out = options.clone();
    if out.send_crosstable.trim().is_empty() {
        out.send_crosstable = "N".into();
    }
    if out.section_type.trim().is_empty() {
        out.section_type = "N".into();
    }
    if out.grand_prix_status.trim().is_empty() {
        out.grand_prix_status = "N".into();
    }
    if out.grand_prix_points.trim().is_empty() {
        out.grand_prix_points = "0".into();
    }
    out
}

/// Validate the one-section Swiss subset of the US Chess draft 2C DBF upload
/// format implemented here. The format itself is a draft and requires exact
/// member/TD/affiliate identifiers, so incomplete identifying data is rejected
/// rather than producing a file that MUIR cannot rate.
pub fn validate_uscf_report(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    input_options: &UscfReportOptions,
) -> Vec<String> {
    let options = normalize_uscf_options(input_options);
    let mut errors = Vec::new();
    if meta.format.unwrap_or(Format::Swiss) != Format::Swiss {
        errors.push(
            "USCF DBF export currently supports individual Swiss tournaments only; split/export other schedules separately"
                .into(),
        );
    }
    push_required(&mut errors, "USCF tournament name", Some(&meta.name));
    push_required(&mut errors, "USCF city", meta.city.as_deref());
    push_required(
        &mut errors,
        "USCF time control",
        meta.time_control.as_deref(),
    );
    if meta.start_date.as_deref().and_then(compact_date).is_none()
        || meta.end_date.as_deref().and_then(compact_date).is_none()
    {
        errors.push("USCF start and end dates must be valid tournament dates".into());
    }
    let uscf_start = meta.start_date.as_deref().and_then(compact_date);
    let uscf_end = meta.end_date.as_deref().and_then(compact_date);
    if uscf_start.is_some()
        && uscf_end.is_some()
        && !valid_date_order(uscf_start.as_deref(), uscf_end.as_deref())
    {
        errors.push("USCF end date must not precede the start date".into());
    }
    if ![0.0, 0.5, 1.0].contains(&meta.admin.bye_points) {
        errors.push("USCF export supports zero-, half-point, and full-point byes only".into());
    }
    if meta.rounds == 0 || meta.rounds > 32 {
        errors.push("USCF draft 2C supports at most 32 rounds".into());
    }
    if !(options.event_id.len() == 12 && options.event_id.bytes().all(|byte| byte.is_ascii_digit()))
    {
        errors.push("USCF event id must be the assigned 12-digit yyyymmddnnnn identifier".into());
    } else if let Some(end) = meta.end_date.as_deref().and_then(compact_date) {
        if !options.event_id.starts_with(&end) {
            errors.push(
                "USCF event id must use the tournament ending date in its yyyymmdd prefix".into(),
            );
        }
    }
    if !valid_member_id(&options.affiliate_id) {
        errors.push("USCF affiliate id must be an eight-digit id".into());
    }
    if !valid_member_id(&options.chief_td_id) {
        errors.push("USCF chief TD id must be an eight-digit member id".into());
    }
    for (label, value, required) in [
        ("assistant TD", options.assistant_td_id.as_str(), false),
        (
            "FIDE chief arbiter",
            options.fide_chief_arbiter_id.as_str(),
            options.fide_rated,
        ),
        (
            "FIDE deputy arbiter",
            options.fide_deputy_arbiter_id.as_str(),
            false,
        ),
    ] {
        if value.trim().is_empty() {
            if required {
                errors.push(format!(
                    "USCF {label} id is required for a FIDE-rated event"
                ));
            }
        } else if !valid_member_id(value.trim()) {
            errors.push(format!("USCF {label} id must be an eight-digit member id"));
        }
    }
    for id in options
        .other_td_ids
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        if !valid_member_id(id) {
            errors.push(format!(
                "USCF other TD id '{id}' is not an eight-digit member id"
            ));
        }
    }
    if !(options.state.len() == 2 && options.state.bytes().all(|byte| byte.is_ascii_uppercase())) {
        errors.push("USCF event state must be a two-letter uppercase state code".into());
    }
    if options.zipcode.trim().is_empty() || options.zipcode.len() > 10 {
        errors.push("USCF ZIP code is required and must fit ten characters".into());
    }
    if options.country.trim().is_empty() {
        errors.push("USCF event country is required".into());
    } else if options.country.trim().eq_ignore_ascii_case("US") {
        errors.push(
            "USCF country must be 'USA', not 'US', for events held in the United States".into(),
        );
    }
    if !matches!(options.send_crosstable.as_str(), "T" | "A" | "N") {
        errors.push("USCF crosstable recipient must be T, A, or N".into());
    }
    if !matches!(options.rating_system.as_str(), "R" | "D" | "Q") {
        errors.push("USCF rating system must be R (regular), D (dual), or Q (quick)".into());
    }
    if !matches!(options.section_type.as_str(), "N" | "P" | "J" | "S") {
        errors.push("USCF section type must be N, P, J, or S".into());
    }
    if !matches!(options.grand_prix_status.as_str(), "N" | "G" | "E") {
        errors.push("USCF Grand Prix status must be N, G, or E".into());
    }
    if !(options
        .grand_prix_points
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        && !options.grand_prix_points.is_empty()
        && options.grand_prix_points.len() <= 3)
    {
        errors.push("USCF Grand Prix points must be numeric and fit three characters".into());
    }
    if options.grand_prix_status == "N" && options.grand_prix_points != "0" {
        errors.push("USCF non-Grand-Prix events must use zero Grand Prix points".into());
    }
    if matches!(options.grand_prix_status.as_str(), "G" | "E")
        && options.grand_prix_points.parse::<u32>().unwrap_or(0) == 0
    {
        errors.push("USCF Grand Prix events must declare a positive Grand Prix point total".into());
    }
    if options.fide_rated {
        if let Err(error) = tournament_round_dates(meta) {
            errors.push(format!("USCF FIDE round dates are incomplete: {error}"));
        }
    }
    if players.is_empty() {
        errors.push("USCF export requires at least one player".into());
    }
    for player in players {
        if player.player.name.trim().is_empty() {
            errors.push(format!("USCF player id {} has no name", player.player.id));
        }
        let member_id = player
            .player
            .national_id
            .as_deref()
            .unwrap_or_default()
            .trim();
        if !valid_member_id(member_id) {
            errors.push(format!(
                "USCF player {} needs a valid eight-digit USCF member id",
                player.player.name
            ));
        }
        let region = player
            .player
            .admin
            .region
            .as_deref()
            .unwrap_or_default()
            .trim();
        if !(region.len() == 2 && region.bytes().all(|byte| byte.is_ascii_uppercase())) {
            errors.push(format!(
                "USCF player {} needs a two-letter uppercase state/region code",
                player.player.name
            ));
        }
        if player
            .player
            .admin
            .national_rating
            .is_some_and(|rating| !(0..=9999).contains(&rating))
        {
            errors.push(format!(
                "USCF player {} rating does not fit the four-character field",
                player.player.name
            ));
        }
    }
    errors.extend(reciprocal_result_errors(players, "USCF"));
    errors.sort();
    errors.dedup();
    errors
}

#[derive(Clone)]
struct DbfField {
    name: String,
    kind: u8,
    length: u8,
}

fn dbf_field(name: impl Into<String>, kind: u8, length: u8) -> DbfField {
    DbfField {
        name: name.into(),
        kind,
        length,
    }
}

fn dbf_value(value: &str, length: u8) -> Vec<u8> {
    let mut bytes = ascii(value).into_bytes();
    bytes.truncate(length as usize);
    while bytes.len() < length as usize {
        bytes.push(b' ');
    }
    bytes
}

fn dbf_file(fields: &[DbfField], rows: &[Vec<String>], stamp: (i64, u32, u32)) -> Result<Vec<u8>> {
    let header_len = 32 + fields.len() * 32 + 1;
    let record_len = 1 + fields
        .iter()
        .map(|field| field.length as usize)
        .sum::<usize>();
    if header_len > u16::MAX as usize || record_len > u16::MAX as usize {
        bail!("DBF structure is too large");
    }
    let mut out = vec![
        0x03, // dBase III without memo fields
        (stamp.0 - 1900).clamp(0, 255) as u8,
        stamp.1 as u8,
        stamp.2 as u8,
    ];
    out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    out.extend_from_slice(&(header_len as u16).to_le_bytes());
    out.extend_from_slice(&(record_len as u16).to_le_bytes());
    out.resize(32, 0);
    for field in fields {
        let mut descriptor = vec![0_u8; 32];
        let name = field.name.as_bytes();
        if name.len() > 10 {
            bail!("DBF field name {} is too long", field.name);
        }
        descriptor[..name.len()].copy_from_slice(name);
        descriptor[11] = field.kind;
        descriptor[16] = field.length;
        out.extend_from_slice(&descriptor);
    }
    out.push(0x0d);
    for row in rows {
        if row.len() != fields.len() {
            bail!("DBF row field count mismatch");
        }
        out.push(b' ');
        for (field, value) in fields.iter().zip(row) {
            out.extend_from_slice(&dbf_value(value, field.length));
        }
    }
    out.push(0x1a);
    Ok(out)
}

fn pairing_numbered_players(players: &[TournamentPlayer]) -> Vec<(&TournamentPlayer, usize)> {
    let starts = start_numbers(players);
    let mut out: Vec<(&TournamentPlayer, usize)> = players
        .iter()
        .map(|player| {
            (
                player,
                starts.get(&player.player.id).copied().unwrap_or_default(),
            )
        })
        .collect();
    out.sort_by_key(|(player, start)| (*start, player.player.id));
    out
}

fn uscf_bye_code(points: f64) -> char {
    if points <= 0.0 {
        'U'
    } else if points + 0.001 >= 1.0 {
        'B'
    } else {
        'H'
    }
}

fn uscf_result_field(game: Option<&GameRecord>, starts: &HashMap<i64, usize>) -> String {
    let Some(game) = game else {
        return "U0".to_string();
    };
    if game.opponent_id == -1 {
        return format!("{}0", uscf_bye_code(game.points));
    }
    if game.kind != GameResultKind::Played || game.opponent_id <= 0 {
        let code = if game.points >= 1.0 {
            'X'
        } else if game.points >= 0.5 {
            'Z'
        } else {
            'F'
        };
        return format!("{code}0");
    }
    let result = if game.points == 1.0 {
        'W'
    } else if game.points == 0.5 {
        'D'
    } else {
        'L'
    };
    let opponent = starts.get(&game.opponent_id).copied().unwrap_or(0);
    let color = match game.color {
        Color::White => 'W',
        Color::Black => 'B',
    };
    format!("{result}{opponent}{color}")
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = 0_u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Build a deterministic uncompressed ZIP archive. This small writer is used
/// instead of a dependency because the USCF upload is a fixed set of three
/// binary DBF files and desktop/CLI distribution needs only stored entries.
pub fn zip_binary_files(files: &[BinaryFile]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for file in files {
        if file.filename.is_empty()
            || file.filename.len() > u16::MAX as usize
            || !file
                .filename
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b'\\')
        {
            bail!("invalid ZIP entry filename '{}'", file.filename);
        }
        if file.data.len() > u32::MAX as usize || out.len() > u32::MAX as usize {
            bail!("ZIP archive is too large");
        }
        let name = file.filename.as_bytes();
        let crc = crc32(&file.data);
        let size = file.data.len() as u32;
        let offset = out.len() as u32;
        // DOS date: 1980-01-01 00:00; deterministic archives make golden-file
        // and regression comparisons meaningful.
        let dos_time = 0_u16;
        let dos_date = (1 << 5) | 1;

        push_u32(&mut out, 0x0403_4b50);
        push_u16(&mut out, 20);
        push_u16(&mut out, 0);
        push_u16(&mut out, 0);
        push_u16(&mut out, dos_time);
        push_u16(&mut out, dos_date);
        push_u32(&mut out, crc);
        push_u32(&mut out, size);
        push_u32(&mut out, size);
        push_u16(&mut out, name.len() as u16);
        push_u16(&mut out, 0);
        out.extend_from_slice(name);
        out.extend_from_slice(&file.data);

        push_u32(&mut central, 0x0201_4b50);
        push_u16(&mut central, 20);
        push_u16(&mut central, 20);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, dos_time);
        push_u16(&mut central, dos_date);
        push_u32(&mut central, crc);
        push_u32(&mut central, size);
        push_u32(&mut central, size);
        push_u16(&mut central, name.len() as u16);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0);
        push_u32(&mut central, offset);
        central.extend_from_slice(name);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    push_u32(&mut out, 0x0605_4b50);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, files.len() as u16);
    push_u16(&mut out, files.len() as u16);
    push_u32(&mut out, central_size);
    push_u32(&mut out, central_offset);
    push_u16(&mut out, 0);
    Ok(out)
}

/// Produce the three US Chess draft-format 2C dBase III upload files:
/// `THEXPORT.DBF`, `TSEXPORT.DBF`, and `TDEXPORT.DBF`.
pub fn uscf_dbf_files(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    input_options: &UscfReportOptions,
) -> Result<Vec<BinaryFile>> {
    let errors = validate_uscf_report(meta, players, input_options);
    if !errors.is_empty() {
        bail!("USCF export validation failed: {}", errors.join("; "));
    }
    let options = normalize_uscf_options(input_options);
    let start_parts = date_parts(meta.start_date.as_deref().unwrap_or_default())
        .expect("validated USCF start date");
    let start = compact_date(meta.start_date.as_deref().unwrap_or_default())
        .expect("validated USCF start date");
    let end = compact_date(meta.end_date.as_deref().unwrap_or_default())
        .expect("validated USCF end date");
    let section_name = if options.section_name.trim().is_empty() {
        meta.name.trim()
    } else {
        options.section_name.trim()
    };
    let header_fields = vec![
        dbf_field("H_FORMAT", b'C', 5),
        dbf_field("H_PROGRAM", b'C', 10),
        dbf_field("H_EVENT_ID", b'C', 12),
        dbf_field("H_NAME", b'C', 35),
        dbf_field("H_TOT_SECT", b'C', 2),
        dbf_field("H_BEG_DATE", b'D', 8),
        dbf_field("H_END_DATE", b'D', 8),
        dbf_field("H_AFF_ID", b'C', 8),
        dbf_field("H_CITY", b'C', 21),
        dbf_field("H_STATE", b'C', 2),
        dbf_field("H_ZIPCODE", b'C', 10),
        dbf_field("H_COUNTRY", b'C', 21),
        dbf_field("H_SENDCROS", b'C', 1),
        dbf_field("H_CTD_ID", b'C', 8),
        dbf_field("H_ATD_ID", b'C', 8),
        dbf_field("H_OTHER_TD", b'C', 255),
    ];
    let header_row = vec![
        "2C".into(),
        concat!("OSM ", env!("CARGO_PKG_VERSION")).into(),
        options.event_id.clone(),
        meta.name.trim().to_string(),
        "1".into(),
        start.clone(),
        end.clone(),
        options.affiliate_id.clone(),
        meta.city.clone().unwrap_or_default(),
        options.state.clone(),
        options.zipcode.clone(),
        options.country.clone(),
        options.send_crosstable.clone(),
        options.chief_td_id.clone(),
        options.assistant_td_id.clone(),
        options.other_td_ids.clone(),
    ];
    let header = dbf_file(&header_fields, &[header_row], start_parts)?;

    let mut section_fields = vec![
        dbf_field("S_EVENT_ID", b'C', 12),
        dbf_field("S_SEC_NUM", b'C', 2),
        dbf_field("S_SEC_NAME", b'C', 30),
        dbf_field("S_R_SYSTEM", b'C', 1),
        dbf_field("S_TIMECTL", b'C', 40),
        dbf_field("S_CTD_ID", b'C', 8),
        dbf_field("S_ATD_ID", b'C', 8),
        dbf_field("S_TRN_TYPE", b'C', 1),
        dbf_field("S_TOT_RNDS", b'C', 2),
        dbf_field("S_LST_PAIR", b'C', 4),
        dbf_field("S_BEG_DATE", b'D', 8),
        dbf_field("S_END_DATE", b'D', 8),
        dbf_field("S_SCH_LVL", b'C', 1),
        dbf_field("S_GR_PRIX", b'C', 1),
        dbf_field("S_GP_PTS", b'C', 3),
        dbf_field("S_FIDE", b'C', 1),
        dbf_field("S_F_ARB1", b'C', 8),
        dbf_field("S_F_ARB2", b'C', 8),
    ];
    let round_dates = if options.fide_rated {
        tournament_round_dates(meta).map_err(anyhow::Error::msg)?
    } else {
        Vec::new()
    };
    let mut section_row = vec![
        options.event_id.clone(),
        "1".into(),
        section_name.to_string(),
        options.rating_system.clone(),
        meta.time_control.clone().unwrap_or_default(),
        options.chief_td_id.clone(),
        options.assistant_td_id.clone(),
        "S".into(),
        meta.rounds.to_string(),
        players.len().to_string(),
        start,
        end,
        options.section_type.clone(),
        options.grand_prix_status.clone(),
        options.grand_prix_points.clone(),
        if options.fide_rated { "Y" } else { "N" }.into(),
        options.fide_chief_arbiter_id.clone(),
        options.fide_deputy_arbiter_id.clone(),
    ];
    for (round, date) in round_dates.iter().enumerate() {
        section_fields.push(dbf_field(format!("S_F_RND{}", round + 1), b'D', 8));
        section_row.push(compact_date(date).expect("validated round date"));
    }
    let section = dbf_file(&section_fields, &[section_row], start_parts)?;

    let mut detail_fields = vec![
        dbf_field("D_EVENT_ID", b'C', 12),
        dbf_field("D_SEC_NUM", b'C', 2),
        dbf_field("D_PAIR_NUM", b'C', 4),
        dbf_field("D_MEM_ID", b'C', 8),
        dbf_field("D_NAME", b'C', 30),
        dbf_field("D_STATE", b'C', 2),
        dbf_field("D_RATING", b'C', 4),
    ];
    for round in 1..=meta.rounds {
        detail_fields.push(dbf_field(format!("D_RND{round:02}"), b'C', 7));
    }
    let starts = start_numbers(players);
    let mut detail_rows = Vec::new();
    for (player, pairing_number) in pairing_numbered_players(players) {
        let (family, given) = split_name(&player.player);
        let name = if given.is_empty() {
            family
        } else {
            format!("{family}, {given}")
        };
        let mut row = vec![
            options.event_id.clone(),
            "1".into(),
            pairing_number.to_string(),
            player.player.national_id.clone().unwrap_or_default(),
            name,
            player.player.admin.region.clone().unwrap_or_default(),
            player.player.admin.national_rating.unwrap_or(0).to_string(),
        ];
        for round in 1..=meta.rounds {
            let game = player.games.iter().find(|game| game.round == round);
            row.push(uscf_result_field(game, &starts));
        }
        detail_rows.push(row);
    }
    let detail = dbf_file(&detail_fields, &detail_rows, start_parts)?;

    Ok(vec![
        BinaryFile {
            filename: "THEXPORT.DBF".into(),
            data: header,
        },
        BinaryFile {
            filename: "TSEXPORT.DBF".into(),
            data: section,
        },
        BinaryFile {
            filename: "TDEXPORT.DBF".into(),
            data: detail,
        },
    ])
}

/// Produce the three USCF DBF upload files as one uncompressed ZIP archive.
pub fn uscf_zip(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    options: &UscfReportOptions,
) -> Result<Vec<u8>> {
    zip_binary_files(&uscf_dbf_files(meta, players, options)?)
}
