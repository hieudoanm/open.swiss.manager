use crate::pairing::baku_group_a_size;
use crate::types::{
    Acceleration, Color, Format, GameResultKind, Standing, TiebreakContext, TournamentAdmin,
    TournamentPlayer,
};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Tournament metadata used by FIDE TRF and print/HTML reports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentMeta {
    pub name: String,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub federation: Option<String>,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
    #[serde(default)]
    pub chief_arbiter: Option<String>,
    #[serde(default)]
    pub deputy_arbiter: Option<String>,
    #[serde(default)]
    pub time_control: Option<String>,
    #[serde(default)]
    pub rounds: u32,
    #[serde(default)]
    pub format: Option<Format>,
    /// Swiss acceleration method (currently none or the FIDE Baku method).
    #[serde(default)]
    pub acceleration: Acceleration,
    /// Configurable administration/print/tie-break/prize metadata.
    #[serde(default, flatten)]
    pub admin: TournamentAdmin,
}

impl TournamentMeta {
    fn default_point_scale(&self) -> (f64, f64) {
        let format = self.format.unwrap_or(Format::Swiss);
        if format.is_team() && self.admin.team_points != "gamepoints" {
            (2.0, 1.0)
        } else if format.is_team() {
            let boards = self.admin.board_count.unwrap_or(1).max(1) as f64;
            (boards, boards / 2.0)
        } else {
            (1.0, 0.5)
        }
    }

    /// Validate explicit scoring overrides in the administration document
    /// against the tournament's default match/game-point scale.
    pub fn validate_tiebreak_rule_scale(&self) -> Result<(), String> {
        let (win, draw) = self.default_point_scale();
        self.admin
            .tiebreak_rules
            .validate_point_overrides(win, draw)
    }

    /// Build the exact tie-break execution context implied by this tournament
    /// document. `standings_round` is the latest round included in the current
    /// table; it prevents withdrawal synthesis from extending into unplayed
    /// future rounds while the tournament is still in progress.
    pub fn tiebreak_context(&self, standings_round: u32) -> TiebreakContext {
        let format = self.format.unwrap_or(Format::Swiss);
        let team_match_points = format.is_team() && self.admin.team_points != "gamepoints";
        let team_game_points = format.is_team() && self.admin.team_points == "gamepoints";
        let mut context = if team_match_points {
            TiebreakContext::team_match_points(
                self.rounds,
                standings_round,
                self.admin.tiebreak_rules,
            )
        } else if team_game_points {
            let mut context = TiebreakContext::individual(
                self.rounds,
                standings_round,
                self.admin.tiebreak_rules,
            );
            let boards = self.admin.board_count.unwrap_or(1).max(1) as f64;
            context.win_points = boards;
            context.draw_points = boards / 2.0;
            context.apply_rule_point_overrides();
            context
        } else {
            TiebreakContext::individual(self.rounds, standings_round, self.admin.tiebreak_rules)
        };
        if format.is_round_robin() {
            context = context.round_robin();
        }
        context
    }

    pub fn new(name: impl Into<String>, format: Format, rounds: u32) -> Self {
        Self {
            name: name.into(),
            city: None,
            federation: None,
            start_date: None,
            end_date: None,
            chief_arbiter: None,
            deputy_arbiter: None,
            time_control: None,
            rounds,
            format: Some(format),
            acceleration: Acceleration::None,
            admin: TournamentAdmin::default(),
        }
    }
}

fn ascii(input: &str) -> String {
    input
        .chars()
        .map(|c| if c.is_ascii() { c } else { '?' })
        .collect()
}

fn fit(input: &str, width: usize) -> String {
    let mut s: String = ascii(input).chars().take(width).collect();
    while s.len() < width {
        s.push(' ');
    }
    s
}

fn fit_right(input: &str, width: usize) -> String {
    let s = ascii(input);
    if s.len() >= width {
        return s.chars().take(width).collect();
    }
    format!("{}{}", " ".repeat(width - s.len()), s)
}

fn points_text(points: f64) -> String {
    format!("{points:.1}")
}

fn tournament_type(format: Option<Format>) -> &'static str {
    match format {
        Some(Format::Swiss) => "Swiss Dutch",
        Some(Format::TeamSwiss) => "Team Swiss",
        Some(Format::RoundRobin) | Some(Format::TeamRoundRobin) => "Round Robin",
        Some(Format::DoubleRoundRobin) => "Double Round Robin",
        _ => "Swiss Dutch",
    }
}

fn start_number_sequence(seeds: &[Option<i64>]) -> Vec<usize> {
    let mut seed_counts = HashMap::new();
    for seed in seeds.iter().flatten() {
        *seed_counts.entry(*seed).or_insert(0_usize) += 1;
    }

    // Positive unique seeds are authoritative starting numbers. Duplicate,
    // missing, zero, and negative seeds fall back to input order, skipping
    // numbers already occupied by authoritative seeds. Assigning the seeds
    // must happen in a first pass: otherwise a fallback row could occupy a
    // later player's valid seed.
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
    assigned.into_iter().map(|seed| seed.unwrap_or(0)).collect()
}

fn start_numbers(players: &[TournamentPlayer]) -> HashMap<i64, usize> {
    let seeds: Vec<Option<i64>> = players.iter().map(|player| player.player.seed).collect();
    start_number_sequence(&seeds)
        .into_iter()
        .enumerate()
        .map(|(index, start)| (players[index].player.id, start))
        .collect()
}

fn result_code(
    owner: &TournamentPlayer,
    game: &crate::types::GameRecord,
    all: &[TournamentPlayer],
) -> char {
    match game.kind {
        GameResultKind::WhiteForfeitWin => {
            if game.color == Color::White {
                '+'
            } else {
                '-'
            }
        }
        GameResultKind::BlackForfeitWin => {
            if game.color == Color::Black {
                '+'
            } else {
                '-'
            }
        }
        // TRF16 has no distinct double-forfeit character; both sides receive
        // a forfeit loss marker rather than a played zero.
        GameResultKind::DoubleForfeit | GameResultKind::Pending => '-',
        GameResultKind::Played => {
            let fraction = crate::tiebreak::result_fraction(owner, game, all);
            if fraction == 1.0 {
                '1'
            } else if fraction == 0.5 {
                '='
            } else {
                '0'
            }
        }
    }
}

fn bye_code(points: f64, full_points: f64) -> char {
    if points <= 0.0 {
        'Z'
    } else if points + 0.001 >= full_points {
        'U'
    } else {
        'H'
    }
}

fn round_block(
    owner: &TournamentPlayer,
    game: Option<&crate::types::GameRecord>,
    starts: &HashMap<i64, usize>,
    all: &[TournamentPlayer],
    full_bye_points: f64,
) -> String {
    let Some(g) = game else {
        return "          ".to_string();
    };
    if g.opponent_id == -1 {
        return format!("  0000 - {}", bye_code(g.points, full_bye_points));
    }
    let opponent = starts.get(&g.opponent_id).copied().unwrap_or(0);
    let color = match g.color {
        Color::White => 'w',
        Color::Black => 'b',
    };
    format!("  {:04} {} {}", opponent, color, result_code(owner, g, all))
}

fn push_header(lines: &mut Vec<String>, code: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
        lines.push(format!("{code} {}", value.trim()));
    }
}

fn baku_xxa_lines(meta: &TournamentMeta, players: &[TournamentPlayer]) -> Vec<String> {
    if meta.acceleration != Acceleration::Baku || meta.rounds == 0 {
        return Vec::new();
    }
    let mut initial = players.to_vec();
    initial.sort_by(|a, b| {
        a.player
            .seed
            .unwrap_or(i64::MAX)
            .cmp(&b.player.seed.unwrap_or(i64::MAX))
            .then(
                b.player
                    .rating
                    .unwrap_or(0)
                    .cmp(&a.player.rating.unwrap_or(0)),
            )
            .then(a.player.id.cmp(&b.player.id))
    });
    let ga_size = baku_group_a_size(initial.len());
    let ga: std::collections::HashSet<i64> =
        initial.iter().take(ga_size).map(|p| p.player.id).collect();
    let starts = start_numbers(players);
    let accelerated_rounds = meta.rounds.div_ceil(2);
    let full_point_rounds = accelerated_rounds.div_ceil(2);
    let mut lines = Vec::new();
    for p in players {
        if !ga.contains(&p.player.id) {
            continue;
        }
        let start = starts.get(&p.player.id).copied().unwrap_or(0);
        let mut line = format!("XXA {:>4}", start);
        for round in 1..=meta.rounds {
            let points = if round <= full_point_rounds {
                1.0
            } else if round <= accelerated_rounds {
                0.5
            } else {
                0.0
            };
            line.push_str(&format!("{:>5}", format!("{points:.1}")));
        }
        lines.push(line);
    }
    lines
}

/// Serialize a tournament as FIDE TRF16 fixed-width text. The implementation
/// covers the standard tournament headers, player records, round results,
/// pairing-allocated/requested/zero byes, and the XXR round-count extension.
pub fn trf16(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    standings: &[Standing],
) -> String {
    if meta.format.is_some_and(|format| format.is_team())
        && crate::team::has_structured_rosters(players)
    {
        let board_players = crate::team::board_level_players(players);
        if !board_players.is_empty() {
            return trf16(meta, &board_players, &[]);
        }
    }
    let mut lines = Vec::new();
    push_header(&mut lines, "012", Some(&meta.name));
    push_header(&mut lines, "022", meta.city.as_deref());
    push_header(&mut lines, "032", meta.federation.as_deref());
    push_header(&mut lines, "042", meta.start_date.as_deref());
    push_header(&mut lines, "052", meta.end_date.as_deref());
    lines.push(format!("062 {}", players.len()));
    lines.push(format!(
        "072 {}",
        players.iter().filter(|p| p.player.rating.is_some()).count()
    ));
    let teams = players
        .iter()
        .filter_map(|p| p.player.group.as_deref())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    lines.push(format!("082 {}", teams));
    lines.push(format!("092 {}", tournament_type(meta.format)));
    push_header(&mut lines, "102", meta.chief_arbiter.as_deref());
    push_header(&mut lines, "112", meta.deputy_arbiter.as_deref());
    push_header(&mut lines, "122", meta.time_control.as_deref());
    if meta.rounds > 0 {
        lines.push(format!("XXR {}", meta.rounds));
    }
    lines.extend(baku_xxa_lines(meta, players));

    let starts = start_numbers(players);
    let ranks: HashMap<i64, usize> = standings.iter().map(|s| (s.player.id, s.rank)).collect();
    let max_round = players
        .iter()
        .flat_map(|p| p.games.iter().map(|g| g.round))
        .max()
        .unwrap_or(0)
        .max(meta.rounds);

    let full_bye_points = if meta.format.is_some_and(|format| format.is_team()) {
        meta.admin.team_bye_points
    } else {
        meta.admin.bye_points
    };
    for (idx, p) in players.iter().enumerate() {
        let player = &p.player;
        let start = starts.get(&player.id).copied().unwrap_or(idx + 1);
        let sex = player
            .sex
            .as_deref()
            .and_then(|s| s.chars().next())
            .unwrap_or(' ')
            .to_ascii_lowercase();
        let title = player.title.as_deref().unwrap_or("").to_uppercase();
        let rating = player.rating.map(|r| r.to_string()).unwrap_or_default();
        let federation = player.federation.as_deref().unwrap_or("").to_uppercase();
        let fide_id = player.fide_id.map(|f| f.to_string()).unwrap_or_default();
        let birth = player.birth_date.as_deref().unwrap_or("");
        let points = points_text(p.points);
        let rank = ranks
            .get(&player.id)
            .map(|r| r.to_string())
            .unwrap_or_default();
        let mut line = String::new();
        line.push_str("001 ");
        line.push_str(&fit_right(&start.to_string(), 4));
        line.push(' ');
        line.push(if sex == 'm' || sex == 'w' { sex } else { ' ' });
        line.push_str(&fit_right(&title, 3));
        line.push(' ');
        line.push_str(&fit(&player.name, 33));
        line.push(' ');
        line.push_str(&fit_right(&rating, 4));
        line.push(' ');
        line.push_str(&fit(&federation, 3));
        line.push(' ');
        line.push_str(&fit(&fide_id, 11));
        line.push(' ');
        line.push_str(&fit(birth, 10));
        line.push(' ');
        line.push_str(&fit_right(&points, 4));
        line.push(' ');
        line.push_str(&fit_right(&rank, 4));
        for round in 1..=max_round {
            let game = p.games.iter().find(|g| g.round == round);
            line.push_str(&round_block(p, game, &starts, players, full_bye_points));
        }
        lines.push(line);
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn one_decimal(value: f64) -> String {
    if value.abs() < 0.05 {
        "0.0".to_string()
    } else {
        format!("{value:.1}")
    }
}

/// Plain-text ranking list suitable for terminal output or a `.txt` file.
pub fn text_report(meta: &TournamentMeta, standings: &[Standing]) -> String {
    let mut out = String::new();
    out.push_str(&meta.name);
    out.push('\n');
    if let Some(city) = &meta.city {
        out.push_str(&format!("{city}\n"));
    }
    if let (Some(start), Some(end)) = (&meta.start_date, &meta.end_date) {
        out.push_str(&format!("{start} — {end}\n"));
    }
    out.push('\n');
    out.push_str(&format!(
        "{:>4}  {:<32} {:>5} {:>4} {:>4} {:>4} {:>8} {:>8} {:>8}\n",
        "Rank", "Player", "Pts", "W", "D", "L", "Buchholz", "S-B", "Progress"
    ));
    for s in standings {
        out.push_str(&format!(
            "{:>4}  {:<32} {:>5} {:>4} {:>4} {:>4} {:>8} {:>8} {:>8}\n",
            s.rank_label(),
            s.player.name,
            one_decimal(s.points),
            s.won,
            s.drawn,
            s.lost,
            one_decimal(s.buchholz),
            one_decimal(s.sonneborn_berger),
            one_decimal(s.progress)
        ));
    }
    out
}

fn player_result_marker(game: &crate::types::GameRecord, fraction: f64) -> &'static str {
    match game.kind {
        GameResultKind::Played => {
            if fraction == 1.0 {
                "1"
            } else if fraction == 0.5 {
                "½"
            } else {
                "0"
            }
        }
        GameResultKind::WhiteForfeitWin => match game.color {
            Color::White => "+",
            Color::Black => "-",
        },
        GameResultKind::BlackForfeitWin => match game.color {
            Color::White => "-",
            Color::Black => "+",
        },
        GameResultKind::DoubleForfeit => "D",
        GameResultKind::Pending => "*",
    }
}

fn report_meta_rows(meta: &TournamentMeta) -> String {
    [
        ("City", meta.city.as_deref()),
        ("Federation", meta.federation.as_deref()),
        ("Start date", meta.start_date.as_deref()),
        ("End date", meta.end_date.as_deref()),
        ("Chief arbiter", meta.chief_arbiter.as_deref()),
        ("Deputy arbiter", meta.deputy_arbiter.as_deref()),
        ("Time control", meta.time_control.as_deref()),
    ]
    .into_iter()
    .filter_map(|(label, value)| {
        value.map(|v| format!("<tr><th>{}</th><td>{}</td></tr>", label, escape_html(v)))
    })
    .collect()
}

fn report_ranking_rows(standings: &[Standing]) -> String {
    let mut rows = String::new();
    for s in standings {
        let inactive = if s.player.active {
            ""
        } else {
            " <em>(withdrawn)</em>"
        };
        rows.push_str(&format!(
            "<tr><td class=\"num\">{}</td><td class=\"player\">{}{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num points\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>\n",
            s.rank_label(),
            escape_html(&s.player.name),
            inactive,
            escape_html(s.player.title.as_deref().unwrap_or("")),
            s.player.rating.unwrap_or(0),
            one_decimal(s.points),
            s.played,
            s.won,
            s.drawn,
            s.lost,
            one_decimal(s.buchholz),
            one_decimal(s.sonneborn_berger),
            one_decimal(s.progress)
        ));
    }
    rows
}

fn report_document(
    meta: &TournamentMeta,
    standings: &[Standing],
    round_matrix: Option<&str>,
) -> String {
    let title = escape_html(&meta.name);
    let meta_rows = report_meta_rows(meta);
    let rows = report_ranking_rows(standings);
    let generated = "Generated by OpenSwissManager";
    let mut out = String::new();
    out.push_str("<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>");
    out.push_str(&title);
    out.push_str("</title><style>");
    out.push_str(
        ":root{color-scheme:light}body{font-family:Arial,Helvetica,sans-serif;margin:24px;color:#111;font-size:12px}.print-toolbar{display:flex;justify-content:flex-end;margin-bottom:12px}button{font:inherit;padding:6px 12px}h1{font-size:22px;margin:0 0 4px}h2{font-size:15px;margin:22px 0 8px}.subtitle{color:#555;margin:0 0 16px}table{border-collapse:collapse;width:100%}th,td{border:1px solid #999;padding:4px 6px;text-align:left;vertical-align:top}thead th{background:#e8e8e8;font-weight:700}.meta{width:auto;min-width:320px}.meta th{width:150px;background:#f2f2f2}.num{text-align:right;font-variant-numeric:tabular-nums}.player{font-weight:600}.points{font-weight:700}tbody tr:nth-child(even){background:#f7f7f7}.rounds td,.rounds th{white-space:nowrap}.legend{color:#555;font-size:11px;margin-top:6px}.footer{color:#666;font-size:10px;margin-top:18px}@page{size:A4 landscape;margin:10mm}@media print{.print-toolbar{display:none}body{margin:0}thead{display:table-header-group}tr{break-inside:avoid}h2{break-after:avoid}.rounds{break-inside:auto}}",
    );
    out.push_str("</style></head><body><div class=\"print-toolbar\"><button onclick=\"window.print()\">Print</button></div><header><h1>");
    out.push_str(&title);
    out.push_str("</h1><p class=\"subtitle\">Tournament ranking and round-by-round report</p>");
    if !meta_rows.is_empty() {
        out.push_str("<table class=\"meta\"><tbody>");
        out.push_str(&meta_rows);
        out.push_str("</tbody></table>");
    }
    out.push_str("</header><main><h2>Final / current ranking</h2><table class=\"ranking\"><thead><tr><th>Rank</th><th>Player</th><th>Title</th><th>Rating</th><th>Points</th><th>P</th><th>W</th><th>D</th><th>L</th><th>Buchholz</th><th>Sonneborn-Berger</th><th>Progress</th></tr></thead><tbody>");
    out.push_str(&rows);
    out.push_str("</tbody></table>");
    if let Some(matrix) = round_matrix {
        out.push_str(matrix);
    }
    out.push_str("</main><footer class=\"footer\">");
    out.push_str(generated);
    out.push_str("</footer></body></html>");
    out
}

/// Self-contained print-friendly HTML ranking report. The same markup opens
/// in spreadsheet applications when saved with an `.xls` extension.
pub fn html_report(meta: &TournamentMeta, standings: &[Standing]) -> String {
    report_document(meta, standings, None)
}

/// Detailed print report with a professional round-by-round result matrix.
/// Cells use the compact form `opponent-number color result` (for example
/// `12w+`) and byes use the TRF bye letters U/H/Z.
pub fn html_report_detailed(
    meta: &TournamentMeta,
    standings: &[Standing],
    players: &[TournamentPlayer],
) -> String {
    let starts = start_numbers(players);
    let max_round = players
        .iter()
        .flat_map(|p| p.games.iter().map(|g| g.round))
        .max()
        .unwrap_or(0);
    if max_round == 0 {
        return report_document(meta, standings, None);
    }

    let mut matrix = String::new();
    matrix.push_str("<h2>Round-by-round results</h2><table class=\"rounds\"><thead><tr><th>Rank</th><th>Player</th>");
    for round in 1..=max_round {
        matrix.push_str(&format!("<th>R{}</th>", round));
    }
    matrix.push_str("</tr></thead><tbody>");
    for standing in standings {
        let Some(tp) = players.iter().find(|p| p.player.id == standing.player.id) else {
            continue;
        };
        matrix.push_str(&format!(
            "<tr><td class=\"num\">{}</td><td class=\"player\">{}</td>",
            standing.rank_label(),
            escape_html(&standing.player.name)
        ));
        for round in 1..=max_round {
            let cell = match tp.games.iter().find(|g| g.round == round) {
                None => String::new(),
                Some(game) if game.opponent_id == -1 => {
                    let full_bye_points = if meta.format.is_some_and(|format| format.is_team()) {
                        meta.admin.team_bye_points
                    } else {
                        meta.admin.bye_points
                    };
                    format!("bye {}", bye_code(game.points, full_bye_points))
                }
                Some(game) => {
                    let opponent = starts.get(&game.opponent_id).copied().unwrap_or(0);
                    let color = match game.color {
                        Color::White => "w",
                        Color::Black => "b",
                    };
                    format!(
                        "{}{} {}",
                        opponent,
                        color,
                        player_result_marker(
                            game,
                            crate::tiebreak::result_fraction(tp, game, players)
                        )
                    )
                }
            };
            matrix.push_str(&format!("<td>{}</td>", escape_html(&cell)));
        }
        matrix.push_str("</tr>");
    }
    matrix.push_str("</tbody></table><p class=\"legend\">Result symbols: 1 win, ½ draw, 0 loss, + unplayed win, - unplayed loss, D double forfeit; bye U/H/Z = full/half/zero-point bye.</p>");
    report_document(meta, standings, Some(&matrix))
}

fn reciprocal_points(
    players: &[TournamentPlayer],
    owner: &TournamentPlayer,
    game: &crate::types::GameRecord,
) -> Option<f64> {
    players
        .iter()
        .find(|candidate| candidate.player.id == game.opponent_id)?
        .games
        .iter()
        .find(|reciprocal| {
            reciprocal.round == game.round && reciprocal.opponent_id == owner.player.id
        })
        .map(|reciprocal| reciprocal.points)
}

fn white_pair_score_text(
    white: &TournamentPlayer,
    game: &crate::types::GameRecord,
    players: &[TournamentPlayer],
) -> String {
    if game.opponent_id == -1 {
        return "bye".to_string();
    }
    if game.kind == GameResultKind::Pending {
        return String::new();
    }
    if game.kind != GameResultKind::Played {
        return match (game.kind, game.color) {
            (GameResultKind::WhiteForfeitWin, Color::White)
            | (GameResultKind::BlackForfeitWin, Color::Black) => "+:-".to_string(),
            (GameResultKind::WhiteForfeitWin, Color::Black)
            | (GameResultKind::BlackForfeitWin, Color::White) => "-:+".to_string(),
            (GameResultKind::DoubleForfeit, _) => "-:-".to_string(),
            _ => String::new(),
        };
    }
    if let Some(black_points) = reciprocal_points(players, white, game) {
        return format!(
            "{} - {}",
            one_decimal(game.points),
            one_decimal(black_points)
        );
    }
    match crate::tiebreak::result_fraction(white, game, players) {
        1.0 => "1 - 0".to_string(),
        0.5 => "½ - ½".to_string(),
        _ => "0 - 1".to_string(),
    }
}

fn white_game_entries(
    players: &[TournamentPlayer],
    round: u32,
) -> Vec<(&TournamentPlayer, &crate::types::GameRecord)> {
    players
        .iter()
        .flat_map(|p| {
            p.games
                .iter()
                .filter(move |g| g.round == round && g.color == Color::White)
                .map(move |game| (p, game))
        })
        .collect()
}

fn print_layout_document(title: &str, body: &str, landscape: bool) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>:root{{color-scheme:light}}body{{font-family:Arial,Helvetica,sans-serif;margin:18px;color:#111;font-size:12px}}h1{{font-size:20px;margin:0 0 3px}}h2{{font-size:14px;margin:0 0 12px;color:#555}}table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #777;padding:6px;text-align:left}}th{{background:#eee}}.num{{text-align:right;font-variant-numeric:tabular-nums}}.resultbox{{width:70px;height:28px}}.signature{{margin-top:28px;display:flex;justify-content:space-between;gap:60px}}.signature span{{border-top:1px solid #555;padding-top:4px;min-width:220px}}.slips{{display:grid;grid-template-columns:1fr 1fr;gap:8mm}}.slip{{border:1px solid #555;padding:8px;min-height:48mm;break-inside:avoid}}.slip h3{{font-size:13px;margin:0 0 8px}}.choices{{display:grid;grid-template-columns:repeat(3,1fr);gap:6px;margin-top:12px}}.choice{{border:1px solid #777;text-align:center;padding:8px 4px}}.print-toolbar{{text-align:right;margin-bottom:10px}}@page{{size:A4 {};margin:10mm}}@media print{{.print-toolbar{{display:none}}body{{margin:0}}tr,.slip{{break-inside:avoid}}}}</style></head><body><div class=\"print-toolbar\"><button onclick=\"window.print()\">Print</button></div><h1>{}</h1>{}</body></html>",
        xml_text_escape(title),
        if landscape { "landscape" } else { "portrait" },
        xml_text_escape(title),
        body
    )
}

/// Print-ready pairing sheet for one round, with empty result boxes for use
/// at the arbiter table. Completed results are shown when already entered.
pub fn html_pairing_sheet(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    round: u32,
) -> String {
    let entries = white_game_entries(players, round);
    let mut rows = String::new();
    for (board, (white, game)) in entries.iter().enumerate() {
        let black = players.iter().find(|p| p.player.id == game.opponent_id);
        let result = white_pair_score_text(white, game, players);
        rows.push_str(&format!(
            "<tr><td class=\"num\">{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"resultbox\">{}</td><td>{}</td><td class=\"num\">{}</td></tr>",
            board + 1,
            escape_html(&white.player.name),
            white.player.rating.unwrap_or(0),
            escape_html(&result),
            escape_html(black.map(|p| p.player.name.as_str()).unwrap_or("—")),
            black.and_then(|p| p.player.rating).unwrap_or(0)
        ));
    }
    let body = format!(
        "<h2>{} — Round {}</h2><table><thead><tr><th>Board</th><th>White</th><th>Rating</th><th>Result</th><th>Black</th><th>Rating</th></tr></thead><tbody>{}</tbody></table><div class=\"signature\"><span>Chief arbiter</span><span>Date / signature</span></div>",
        escape_html(&meta.name),
        round,
        rows
    );
    print_layout_document(
        &format!("{} — Round {} pairings", meta.name, round),
        &body,
        true,
    )
}

/// Print-ready result slips, two per column grid, for manual score collection.
pub fn html_result_slips(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    round: u32,
) -> String {
    let entries: Vec<_> = white_game_entries(players, round)
        .into_iter()
        .filter(|(_, game)| game.opponent_id != -1)
        .collect();
    let mut slips = String::new();
    for (board, (white, game)) in entries.iter().enumerate() {
        let black = players.iter().find(|p| p.player.id == game.opponent_id);
        slips.push_str(&format!(
            "<section class=\"slip\"><h3>{} — Round {} — Board {}</h3><table><tbody><tr><th>White</th><td>{}</td></tr><tr><th>Black</th><td>{}</td></tr></tbody></table><div class=\"choices\"><div class=\"choice\">1 - 0</div><div class=\"choice\">½ - ½</div><div class=\"choice\">0 - 1</div></div><p>Forfeit: ☐ white wins &nbsp; ☐ black wins &nbsp; ☐ double forfeit</p><p>Signatures: ______________________________</p></section>",
            escape_html(&meta.name),
            round,
            board + 1,
            escape_html(&white.player.name),
            escape_html(black.map(|p| p.player.name.as_str()).unwrap_or("—"))
        ));
    }
    let body = format!(
        "<h2>{} — Round {} result slips</h2><div class=\"slips\">{}</div>",
        escape_html(&meta.name),
        round,
        slips
    );
    print_layout_document(
        &format!("{} — Round {} result slips", meta.name, round),
        &body,
        false,
    )
}

fn xml_attr_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn chess_results_result_code(points: f64, kind: GameResultKind) -> &'static str {
    kind.chess_results_code(points)
}

/// Build the public chess-results.com result-upload XML document for one round.
///
/// The server identifies a pairing by the White player's chess-results `Uid`,
/// which is deliberately not the starting rank. Players without a stored
/// `chess_results_uid` are skipped; import the server's alphabetic XML first
/// to populate those IDs. The POST transport requires angle brackets to be
/// replaced by braces server-side/by the caller, as documented by
/// chess-results.com.
pub fn chess_results_xml(
    players: &[TournamentPlayer],
    tournament_number: &str,
    security_id: &str,
    round: u32,
) -> String {
    let mut rows = Vec::new();
    for player in players {
        let Some(uid) = player.player.chess_results_uid else {
            continue;
        };
        for game in player
            .games
            .iter()
            .filter(|g| g.round == round && g.color == Color::White && g.opponent_id != -1)
        {
            rows.push(format!(
                "  <data sid=\"{}\" Tournament=\"{}\" Round=\"{}\" Uid=\"{}\" Result=\"{}\" />",
                xml_attr_escape(security_id),
                xml_attr_escape(tournament_number),
                round,
                uid,
                chess_results_result_code(
                    crate::tiebreak::result_fraction(player, game, players),
                    game.kind
                )
            ));
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Pairing>\n{}\n</Pairing>\n",
        rows.join("\n")
    )
}

fn fnv1a64(bytes: &[u8], seed: u64) -> u64 {
    let mut hash = seed;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Deterministic RFC-4122-shaped UUID used when a tournament has no upstream
/// federation UUID. Version/variant bits are set; the payload is a stable hash
/// of tournament identity so repeated exports of the same event keep the same
/// tournament UUID as required for corrected submissions.
fn stable_uuid(seed: &str) -> String {
    let h1 = fnv1a64(seed.as_bytes(), 0xcbf29ce484222325);
    let h2 = fnv1a64(seed.as_bytes(), 0x84222325cbf29ce4);
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&h1.to_be_bytes());
    bytes[8..].copy_from_slice(&h2.to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn iso_date(input: &str) -> Option<String> {
    let normalized = input.trim().replace('/', "-");
    let bytes = normalized.as_bytes();
    if bytes.len() == 10
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2].is_ascii_digit()
        && bytes[3].is_ascii_digit()
        && bytes[4] == b'-'
        && bytes[5].is_ascii_digit()
        && bytes[6].is_ascii_digit()
        && bytes[7] == b'-'
        && bytes[8].is_ascii_digit()
        && bytes[9].is_ascii_digit()
    {
        Some(normalized)
    } else {
        None
    }
}

fn birth_parts(input: Option<&str>) -> Option<(String, Option<String>)> {
    let raw = input?.trim();
    if raw.len() < 4 || !raw[..4].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year = raw[..4].to_string();
    let date = iso_date(raw).filter(|d| d.starts_with(&year));
    Some((year, date))
}

fn split_person_name(name: &str) -> (String, String) {
    let trimmed = name.trim();
    if let Some((surname, forename)) = trimmed.split_once(',') {
        return (surname.trim().to_string(), forename.trim().to_string());
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() <= 1 {
        let single = parts.first().copied().unwrap_or("Unknown").to_string();
        return (single.clone(), single);
    }
    (
        parts[parts.len() - 1].to_string(),
        parts[..parts.len() - 1].join(" "),
    )
}

fn dwz_tournament_type(format: Option<Format>) -> &'static str {
    match format {
        Some(Format::Swiss) => "SW",
        Some(Format::RoundRobin) | Some(Format::DoubleRoundRobin) | Some(Format::GroupStage) => {
            "SR"
        }
        Some(Format::SingleElimination) | Some(Format::DoubleElimination) => "SC",
        Some(Format::TeamSwiss) => "TW",
        Some(Format::TeamRoundRobin) => "TR",
        None => "SW",
    }
}

fn dwz_score(points: f64) -> &'static str {
    if points == 1.0 {
        "1"
    } else if points == 0.5 {
        "0.5"
    } else {
        "0"
    }
}

fn xml_text_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Export a German DSB DWZ tournament report conforming to
/// `DSB_DWZ_TournamentReport` version 2.5 (schema 2.5.3).
///
/// The schema intentionally refuses incomplete personal data: every player
/// needs at least a birth year, and tournament start/end dates must be valid
/// ISO dates (the CLI accepts either `YYYY/MM/DD` or `YYYY-MM-DD`). Forfeit
/// games and byes are omitted because they are not DWZ-rated; played games are
/// emitted once from White's perspective.
pub fn dwz_xml(meta: &TournamentMeta, players: &[TournamentPlayer]) -> Result<String> {
    if meta.format.is_some_and(|format| format.is_team()) {
        let board_players = crate::team::board_level_players(players);
        if board_players.is_empty() || crate::team::board_level_game_count(players) == 0 {
            bail!("DWZ XML export for team tournaments requires structured rosters and board-level individual game results");
        }
        return dwz_xml_players(meta, &board_players);
    }
    dwz_xml_players(meta, players)
}

fn dwz_xml_players(meta: &TournamentMeta, players: &[TournamentPlayer]) -> Result<String> {
    if players.len() < 2 {
        bail!("DWZ XML export requires at least two players");
    }
    let start = meta
        .start_date
        .as_deref()
        .and_then(iso_date)
        .ok_or_else(|| anyhow::anyhow!("DWZ XML export requires a valid tournament start date"))?;
    let end =
        meta.end_date.as_deref().and_then(iso_date).ok_or_else(|| {
            anyhow::anyhow!("DWZ XML export requires a valid tournament end date")
        })?;

    let mut ordered: Vec<&TournamentPlayer> = players.iter().collect();
    ordered.sort_by(|a, b| {
        a.player
            .seed
            .unwrap_or(i64::MAX)
            .cmp(&b.player.seed.unwrap_or(i64::MAX))
            .then(
                b.player
                    .rating
                    .unwrap_or(0)
                    .cmp(&a.player.rating.unwrap_or(0)),
            )
            .then(a.player.id.cmp(&b.player.id))
    });
    let numbers: HashMap<i64, usize> = ordered
        .iter()
        .enumerate()
        .map(|(i, p)| (p.player.id, i + 1))
        .collect();

    let mut missing_births = Vec::new();
    for p in &ordered {
        if birth_parts(p.player.birth_date.as_deref()).is_none() {
            missing_births.push(p.player.name.clone());
        }
    }
    if !missing_births.is_empty() {
        bail!(
            "DWZ XML export requires birth years for all players; missing: {}",
            missing_births.join(", ")
        );
    }

    let uuid_seed = format!("{}|{}|{}|{}", meta.name, start, end, players.len());
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    out.push_str("<DSB_DWZ_TournamentReport xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns=\"http://www.schachbund.de/XMLSchema\" xsi:schemaLocation=\"http://www.schachbund.de/XMLSchema https://www.schachbund.de/files/wertungsportal/XMLSchema/2026/DSB_DWZ_Tounament_2_5.xsd\" version=\"2.5\">\n");
    out.push_str("  <tournament>\n");
    out.push_str(&format!(
        "    <tournamentUUID>{}</tournamentUUID>\n",
        stable_uuid(&uuid_seed)
    ));
    out.push_str(&format!(
        "    <label>{}</label>\n",
        xml_text_escape(&meta.name)
    ));
    out.push_str(&format!(
        "    <tournamentType>{}</tournamentType>\n",
        dwz_tournament_type(meta.format)
    ));
    out.push_str(&format!(
        "    <timecontrol>{}</timecontrol>\n",
        xml_text_escape(meta.time_control.as_deref().unwrap_or(""))
    ));
    out.push_str(&format!("    <rounds>{}</rounds>\n", meta.rounds.max(1)));
    out.push_str(&format!("    <startDate>{start}</startDate>\n"));
    out.push_str(&format!("    <endDate>{end}</endDate>\n"));
    out.push_str(&format!(
        "    <location>{}</location>\n",
        xml_text_escape(meta.city.as_deref().unwrap_or(""))
    ));
    out.push_str("  </tournament>\n  <players>\n");

    for p in &ordered {
        let player = &p.player;
        let number = numbers.get(&player.id).copied().unwrap_or(0);
        let (surname, forename) = split_person_name(&player.name);
        let Some((birth_year, birth_date)) = birth_parts(player.birth_date.as_deref()) else {
            continue;
        };
        out.push_str("    <player>\n");
        out.push_str(&format!(
            "      <tournamentPlayerNumber>{number}</tournamentPlayerNumber>\n"
        ));
        let national_id = player.national_id.as_deref().map(str::trim);
        if let Some(id) = national_id.filter(|id| !id.is_empty()) {
            // Numeric German club-member numbers belong in numberClubMember;
            // alphanumeric DSB person identifiers belong in dsbId.
            if !id.bytes().all(|byte| byte.is_ascii_digit()) {
                out.push_str(&format!("      <dsbId>{}</dsbId>\n", xml_text_escape(id)));
            }
        }
        out.push_str(&format!(
            "      <surname>{}</surname>\n",
            xml_text_escape(&surname)
        ));
        out.push_str(&format!(
            "      <forename>{}</forename>\n",
            xml_text_escape(&forename)
        ));
        out.push_str(&format!("      <dobYear>{birth_year}</dobYear>\n"));
        if let Some(date) = birth_date {
            out.push_str(&format!("      <dobDate>{date}</dobDate>\n"));
        }
        if let Some(vkz) = player.group.as_deref().map(str::trim).filter(|group| {
            group.len() == 5 && group.bytes().all(|byte| byte.is_ascii_alphanumeric())
        }) {
            out.push_str(&format!("      <vkz>{}</vkz>\n", xml_text_escape(vkz)));
        }
        if let Some(member_number) = national_id.and_then(|id| id.parse::<u32>().ok()) {
            if (1..=99999).contains(&member_number) {
                out.push_str(&format!(
                    "      <numberClubMember>{member_number}</numberClubMember>\n"
                ));
            }
        }
        if let Some(club) = player
            .club
            .as_deref()
            .filter(|club| !club.trim().is_empty())
        {
            out.push_str(&format!("      <club>{}</club>\n", xml_text_escape(club)));
        }
        if let Some(fide_id) = player.fide_id.filter(|id| *id > 0) {
            out.push_str(&format!("      <fideId>{fide_id}</fideId>\n"));
            if let Some(rating) = player.rating.filter(|rating| *rating > 0) {
                out.push_str(&format!("      <fideRating>{rating}</fideRating>\n"));
            }
        }
        if let Some(sex) = player.sex.as_deref().and_then(|sex| sex.chars().next()) {
            let sex = sex.to_ascii_lowercase();
            if sex == 'm' || sex == 'w' {
                out.push_str(&format!("      <sex>{sex}</sex>\n"));
            }
        }
        out.push_str("    </player>\n");
    }
    out.push_str("  </players>\n  <games>\n");

    let mut games: Vec<(i64, &crate::types::GameRecord)> = ordered
        .iter()
        .flat_map(|p| {
            let white_id = p.player.id;
            p.games
                .iter()
                .filter(move |g| {
                    g.color == Color::White
                        && g.opponent_id != -1
                        && g.kind == GameResultKind::Played
                })
                .map(move |game| (white_id, game))
        })
        .collect();
    games.sort_by_key(|(_, game)| game.round);
    if games.is_empty() {
        bail!("DWZ XML export requires at least one played game");
    }
    for (white_id, game) in games {
        let white_number = numbers.get(&white_id).copied().unwrap_or(0);
        let black_number = numbers.get(&game.opponent_id).copied().unwrap_or(0);
        if white_number == 0 || black_number == 0 {
            continue;
        }
        let black_points = if game.points == 0.5 {
            0.5
        } else {
            1.0 - game.points
        };
        out.push_str("    <game>\n");
        out.push_str(&format!("      <round>{}</round>\n", game.round));
        out.push_str(&format!(
            "      <tournamentPlayerNumberWhite>{white_number}</tournamentPlayerNumberWhite>\n"
        ));
        out.push_str(&format!(
            "      <tournamentPlayerNumberBlack>{black_number}</tournamentPlayerNumberBlack>\n"
        ));
        out.push_str(&format!(
            "      <pointWhite>{}</pointWhite>\n",
            dwz_score(game.points)
        ));
        out.push_str(&format!(
            "      <pointBlack>{}</pointBlack>\n",
            dwz_score(black_points)
        ));
        out.push_str("    </game>\n");
    }
    out.push_str("  </games>\n</DSB_DWZ_TournamentReport>\n");
    Ok(out)
}

fn xml_birthday_compact(input: Option<&str>) -> String {
    let Some(input) = input else {
        return String::new();
    };
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 {
        digits[..8].to_string()
    } else if digits.len() >= 4 {
        format!("{}0000", &digits[..4])
    } else {
        String::new()
    }
}

/// Submission details required by the English Chess Federation text results
/// format. These are deliberately explicit: unlike most tournament metadata,
/// officer/treasurer contact details are administrative submission data rather
/// than pairing data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EcfReportOptions {
    pub event_code: String,
    pub results_officer: String,
    pub results_officer_address: String,
    pub treasurer: String,
    pub treasurer_address: String,
    pub minutes_for_game: Option<u32>,
    pub seconds_per_move: Option<u32>,
}

fn ecf_value(input: &str) -> String {
    input
        .replace(['#', '\r', '\n'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn ecf_line(lines: &mut Vec<String>, name: &str, value: Option<&str>) {
    match value {
        Some(value) => lines.push(format!("#{}={}", name, ecf_value(value))),
        None => lines.push(format!("#{}", name)),
    }
}

fn uk_date(input: &str) -> Option<String> {
    let iso = iso_date(input)?;
    Some(format!("{}-{}-{}", &iso[8..10], &iso[5..7], &iso[0..4]).replace('-', "/"))
}

fn parse_time_control_minutes(time_control: Option<&str>) -> (Option<u32>, Option<u32>) {
    let Some(tc) = time_control else {
        return (None, None);
    };
    let normalized = tc.trim();
    let (minutes_part, increment_part) = normalized
        .split_once('+')
        .map(|(a, b)| (a, Some(b)))
        .unwrap_or((normalized, None));
    // Accept common single-session forms such as "90+30" and "90".
    // Multi-session notation such as "40/90+30" cannot honestly be flattened
    // into MINUTES FOR GAME, so explicit submission fields remain necessary.
    let minutes = if minutes_part.contains('/') {
        None
    } else {
        minutes_part.trim().parse::<u32>().ok()
    };
    let increment = increment_part.and_then(|v| v.trim().parse::<u32>().ok());
    (minutes, increment)
}

fn ecf_score(points: f64, kind: GameResultKind, bye: bool) -> Option<&'static str> {
    if bye {
        return if points == 1.0 {
            Some("1d")
        } else if points == 0.5 {
            Some("5d")
        } else {
            None
        };
    }
    match kind {
        GameResultKind::WhiteForfeitWin => Some("1d"),
        GameResultKind::BlackForfeitWin => Some("d1"),
        GameResultKind::DoubleForfeit => Some("dd"),
        GameResultKind::Pending => None,
        GameResultKind::Played => {
            if points == 1.0 {
                Some("10")
            } else if points == 0.5 {
                Some("55")
            } else if points == 0.0 {
                Some("01")
            } else {
                None
            }
        }
    }
}

/// Export an English Chess Federation text results file following the public
/// ECF field specification. The file uses the explicit field format rather
/// than the optional tabular form. National identifiers are read from
/// `Player::national_id`; players without an ECF code need a valid club code
/// in `group` before final submission, matching the Swiss-Manager/ECF guide's
/// manual-review workflow.
pub fn ecf_rating_file(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    options: &EcfReportOptions,
) -> Result<String> {
    // ECF results are individual rating data even when the tournament is
    // organized as a team competition. Use independent board-player histories
    // materialized from structured team sheets; aggregate team matches must
    // never be exported as if the teams themselves were chess players.
    let board_players;
    let players: &[TournamentPlayer] = if matches!(
        meta.format,
        Some(Format::TeamSwiss | Format::TeamRoundRobin)
    ) {
        board_players = crate::team::board_level_players(players);
        if board_players.is_empty() {
            bail!("ECF export for team tournaments requires structured team rosters");
        }
        &board_players
    } else {
        players
    };
    let event_code = ecf_value(&options.event_code).to_uppercase();
    if event_code.is_empty()
        || event_code.len() > 20
        || !event_code.chars().all(|c| c.is_ascii_alphanumeric())
    {
        bail!("ECF event code must be 1-20 alphanumeric characters");
    }
    for (name, value) in [
        ("results officer", &options.results_officer),
        ("results officer address", &options.results_officer_address),
        ("treasurer", &options.treasurer),
        ("treasurer address", &options.treasurer_address),
    ] {
        if value.trim().is_empty() {
            bail!("ECF export requires a non-empty {}", name);
        }
    }
    let start = meta
        .start_date
        .as_deref()
        .and_then(uk_date)
        .ok_or_else(|| anyhow::anyhow!("ECF export requires a valid tournament start date"))?;
    let end = meta
        .end_date
        .as_deref()
        .and_then(uk_date)
        .unwrap_or_else(|| start.clone());
    let (parsed_minutes, parsed_increment) =
        parse_time_control_minutes(meta.time_control.as_deref());
    let minutes = options.minutes_for_game.or(parsed_minutes).ok_or_else(|| {
        anyhow::anyhow!(
            "ECF export requires --minutes-for-game or single-session time control like 90+30"
        )
    })?;
    if minutes == 0 || minutes > 999 {
        bail!("ECF minutes-for-game must be in the range 1..=999");
    }

    let mut invalid_identification = Vec::new();
    for tp in players {
        let player = &tp.player;
        if let Some(code) = player.national_id.as_deref().map(str::trim) {
            let upper = code.to_ascii_uppercase();
            let valid = upper.len() == 7
                && upper[..6].bytes().all(|b| b.is_ascii_digit())
                && upper.as_bytes()[6].is_ascii_uppercase()
                && upper.as_bytes()[6] >= b'A'
                && upper.as_bytes()[6] <= b'L';
            if !valid {
                invalid_identification
                    .push(format!("{} has invalid ECF code '{}'", player.name, code));
            }
        } else {
            let valid_club = player.group.as_deref().map(str::trim).is_some_and(|group| {
                group.len() == 4 && group.bytes().all(|b| b.is_ascii_alphanumeric())
            });
            if !valid_club {
                invalid_identification.push(format!(
                    "{} needs an ECF code or four-character club code",
                    player.name
                ));
            }
        }
    }
    if !invalid_identification.is_empty() {
        bail!(
            "ECF export player identification is incomplete: {}",
            invalid_identification.join("; ")
        );
    }

    let mut lines = Vec::new();
    ecf_line(&mut lines, "EVENT DETAILS", None);
    ecf_line(&mut lines, "EVENT CODE", Some(&event_code));
    ecf_line(&mut lines, "SUBMISSION INDEX", Some("1"));
    ecf_line(&mut lines, "EVENT NAME", Some(&meta.name));
    ecf_line(&mut lines, "EVENT DATE", Some(&start));
    ecf_line(&mut lines, "FINAL RESULT DATE", Some(&end));
    ecf_line(
        &mut lines,
        "RESULTS OFFICER",
        Some(&options.results_officer),
    );
    ecf_line(
        &mut lines,
        "RESULTS OFFICER ADDRESS",
        Some(&options.results_officer_address),
    );
    ecf_line(&mut lines, "TREASURER", Some(&options.treasurer));
    ecf_line(
        &mut lines,
        "TREASURER ADDRESS",
        Some(&options.treasurer_address),
    );
    ecf_line(&mut lines, "ENVIRONMENT", Some("OTB"));
    ecf_line(&mut lines, "MINUTES FOR GAME", Some(&minutes.to_string()));
    if let Some(increment) = options.seconds_per_move.or(parsed_increment) {
        if increment > 999 {
            bail!("ECF seconds-per-move must be in the range 1..=999");
        }
        if increment > 0 {
            ecf_line(&mut lines, "SECONDS PER MOVE", Some(&increment.to_string()));
        }
    }

    let mut ordered: Vec<&TournamentPlayer> = players.iter().collect();
    ordered.sort_by_key(|tp| tp.player.seed.unwrap_or(tp.player.id));
    let ordered_seeds: Vec<Option<i64>> = ordered.iter().map(|tp| tp.player.seed).collect();
    let pin_sequence = start_number_sequence(&ordered_seeds);
    ecf_line(&mut lines, "PLAYER LIST", None);
    let mut pin_by_id = HashMap::new();
    for (tp, pin_sequence_number) in ordered.iter().zip(pin_sequence) {
        let player = &tp.player;
        let pin = pin_sequence_number as i64;
        pin_by_id.insert(player.id, pin);
        ecf_line(&mut lines, "PIN", Some(&pin.to_string()));
        if let Some(code) = &player.national_id {
            ecf_line(
                &mut lines,
                "ECF CODE",
                Some(&code.trim().to_ascii_uppercase()),
            );
        }
        let (surname, forename) = split_person_name(&player.name);
        let rating_list_name = if forename.is_empty() || forename == surname {
            surname
        } else {
            format!("{}, {}", surname, forename)
        };
        ecf_line(&mut lines, "NAME", Some(&rating_list_name));
        if let Some(sex) = &player.sex {
            let gender = match sex.chars().next().map(|c| c.to_ascii_lowercase()) {
                Some('w') | Some('f') => Some("Female"),
                Some('m') => Some("Male"),
                _ => None,
            };
            if let Some(gender) = gender {
                ecf_line(&mut lines, "GENDER", Some(gender));
            }
        }
        if let Some(birth) = player.birth_date.as_deref().and_then(uk_date) {
            ecf_line(&mut lines, "DATE OF BIRTH", Some(&birth));
        }
        // Swiss-Manager's ECF guide stores the four-character ECF club code in
        // the group column. Only copy group values which look like such a
        // code; OpenSwissManager also uses group for tournament sections.
        if player.national_id.is_none() {
            if let Some(group) = player
                .group
                .as_deref()
                .map(str::trim)
                .filter(|g| g.len() == 4 && g.chars().all(|c| c.is_ascii_alphanumeric()))
            {
                ecf_line(&mut lines, "CLUB CODE", Some(group));
                if let Some(club) = &player.club {
                    ecf_line(&mut lines, "CLUB NAME", Some(club));
                }
            } else {
                ecf_line(
                    &mut lines,
                    "COMMENT",
                    Some("missing ECF code or valid four-character club code"),
                );
            }
        }
        if let Some(fide_id) = player.fide_id {
            ecf_line(&mut lines, "FIDE NO", Some(&fide_id.to_string()));
        }
    }

    ecf_line(&mut lines, "SECTION RESULTS", Some(&meta.name));
    ecf_line(&mut lines, "RESULTS DATE", Some(&start));
    // PIN1 is always the white player in this exporter, including forfeits;
    // byes have PIN2=0 and therefore no meaningful colour.
    ecf_line(&mut lines, "WHITE ON", Some("All"));
    let mut result_rows = Vec::new();
    for white in players {
        let Some(pin1) = pin_by_id.get(&white.player.id).copied() else {
            continue;
        };
        for game in &white.games {
            if game.color != Color::White {
                continue;
            }
            let bye = game.opponent_id == -1;
            let pin2 = if bye {
                0
            } else {
                match pin_by_id.get(&game.opponent_id).copied() {
                    Some(pin) => pin,
                    None => continue,
                }
            };
            let Some(score) = ecf_score(game.points, game.kind, bye) else {
                continue;
            };
            result_rows.push((game.round, pin1, pin2, score));
        }
    }
    result_rows.sort();
    for (round, pin1, pin2, score) in result_rows {
        ecf_line(&mut lines, "PIN1", Some(&pin1.to_string()));
        ecf_line(&mut lines, "PIN2", Some(&pin2.to_string()));
        ecf_line(&mut lines, "SCORE", Some(score));
        ecf_line(&mut lines, "ROUND", Some(&round.to_string()));
    }
    ecf_line(&mut lines, "FINISH", None);
    Ok(lines.join("\n") + "\n")
}

/// Export players in the UTF-8 XML interchange format documented for
/// Swiss-Manager's File/Import Players (XML) command. `PlayerUniqueId` is a
/// locally stable positive identifier; the server-side chess-results `Uid` is
/// deliberately not reused because it belongs to an already published event.
pub fn swiss_manager_players_xml(players: &[TournamentPlayer]) -> String {
    let mut ordered: Vec<&TournamentPlayer> = players.iter().collect();
    ordered.sort_by_key(|p| p.player.seed.unwrap_or(p.player.id));
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Players>\n");
    for tp in ordered {
        let player = &tp.player;
        let (surname, forename) = split_person_name(&player.name);
        let gender = match player
            .sex
            .as_deref()
            .and_then(|sex| sex.chars().next())
            .map(|sex| sex.to_ascii_lowercase())
        {
            Some('w') | Some('f') => "f",
            Some('m') => "m",
            _ => "",
        };
        let mut attrs = vec![
            ("PlayerUniqueId", player.id.to_string()),
            ("Lastname", surname),
            ("Firstname", forename),
            ("Federation", player.federation.clone().unwrap_or_default()),
            ("Rating", player.rating.unwrap_or(0).to_string()),
            (
                "Birthday",
                xml_birthday_compact(player.birth_date.as_deref()),
            ),
            (
                "Title",
                player.title.clone().unwrap_or_default().to_uppercase(),
            ),
            ("FIDEId", player.fide_id.unwrap_or(0).to_string()),
            ("Boardnumber", player.seed.unwrap_or(0).to_string()),
            ("Gender", gender.to_string()),
            ("Group", player.group.clone().unwrap_or_default()),
            ("Club", player.club.clone().unwrap_or_default()),
        ];
        attrs.retain(|(_, value)| !value.is_empty());
        out.push_str("  <Player");
        for (key, value) in attrs {
            out.push_str(&format!(" {}=\"{}\"", key, xml_attr_escape(&value)));
        }
        out.push_str("/>\n");
    }
    out.push_str("</Players>\n");
    out
}

fn swiss_manager_result_code(fraction: f64, kind: GameResultKind) -> &'static str {
    match kind {
        GameResultKind::WhiteForfeitWin => "1-0F",
        GameResultKind::BlackForfeitWin => "0-1F",
        GameResultKind::DoubleForfeit => "0-0F",
        GameResultKind::Pending => "",
        GameResultKind::Played => {
            if fraction == 1.0 {
                "1-0"
            } else if fraction == 0.5 {
                "1/2"
            } else {
                "0-1"
            }
        }
    }
}

/// Export played game results in the XML interchange format documented for
/// Swiss-Manager's File/Import Player-Results (XML) command. Starting numbers
/// (`PlayerWhiteSNo`/`PlayerBlackSNo`) are used because they are the public,
/// stable identifiers also displayed by chess-results.com.
pub fn swiss_manager_results_xml(players: &[TournamentPlayer]) -> String {
    let mut rows = Vec::new();
    for white in players {
        let Some(white_seed) = white.player.seed else {
            continue;
        };
        for game in &white.games {
            if game.color != Color::White
                || game.opponent_id == -1
                || game.kind == GameResultKind::DoubleForfeit
            {
                continue;
            }
            let Some(black) = players.iter().find(|p| p.player.id == game.opponent_id) else {
                continue;
            };
            let Some(black_seed) = black.player.seed else {
                continue;
            };
            let result = swiss_manager_result_code(
                crate::tiebreak::result_fraction(white, game, players),
                game.kind,
            );
            if result.is_empty() {
                continue;
            }
            rows.push((game.round, white_seed, black_seed, result));
        }
    }
    rows.sort();
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Results>\n");
    for (round, white_seed, black_seed, result) in rows {
        out.push_str(&format!(
            "  <Result Round=\"{}\" PlayerWhiteSNo=\"{}\" PlayerBlackSNo=\"{}\" Res=\"{}\"/>\n",
            round, white_seed, black_seed, result
        ));
    }
    out.push_str("</Results>\n");
    out
}

fn pgn_tag_escape(input: &str) -> String {
    crate::pgn::escape_tag_value(input)
}

fn pgn_tag(name: &str, value: &str) -> String {
    format!("[{} \"{}\"]", name, pgn_tag_escape(value))
}

fn pgn_result(fraction: f64) -> &'static str {
    if fraction == 1.0 {
        "1-0"
    } else if fraction == 0.5 {
        "1/2-1/2"
    } else {
        "0-1"
    }
}

fn pgn_date(date: Option<&str>) -> String {
    date.map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| d.replace('/', "."))
        .unwrap_or_else(|| "????.??.??".to_string())
}

fn normalized_movetext(moves: Option<&str>, result: &str) -> String {
    let movetext = crate::pgn::canonicalize_movetext(moves.unwrap_or(""));
    if movetext.is_empty() {
        result.to_string()
    } else if movetext.ends_with(char::is_whitespace) {
        format!("{}{}", movetext, result)
    } else {
        format!("{} {}", movetext, result)
    }
}

fn push_pgn_movetext(out: &mut String, movetext: &str) {
    out.push_str(&crate::pgn::wrap_pgn_movetext(movetext));
    out.push_str("\n\n");
}

fn team_roster_entry<'a>(
    team: Option<&'a TournamentPlayer>,
    player_id: &str,
) -> Option<&'a crate::types::TeamPlayer> {
    team.and_then(|team| {
        team.player
            .admin
            .roster
            .iter()
            .find(|entry| entry.id == player_id)
    })
}

fn push_team_board_pgn(
    out: &mut String,
    meta: &TournamentMeta,
    game: &crate::types::GameRecord,
    board: &crate::types::TeamBoardGame,
    first_team: &TournamentPlayer,
    second_team: &TournamentPlayer,
) {
    let odd = board.board % 2 == 1;
    let (white_team, black_team) = if odd {
        (first_team, second_team)
    } else {
        (second_team, first_team)
    };
    let white_entry = team_roster_entry(Some(white_team), &board.white_player_id);
    let black_entry = team_roster_entry(Some(black_team), &board.black_player_id);
    let white_name = white_entry
        .map(|entry| entry.name.as_str())
        .unwrap_or(board.white_player_name.as_str());
    let black_name = black_entry
        .map(|entry| entry.name.as_str())
        .unwrap_or(board.black_player_name.as_str());
    let result = if board.white_points == 1.0 {
        "1-0"
    } else if board.black_points == 1.0 {
        "0-1"
    } else {
        "1/2-1/2"
    };
    let mut tags = vec![
        pgn_tag("Event", &meta.name),
        pgn_tag("Site", meta.city.as_deref().unwrap_or("?")),
        pgn_tag("Date", &pgn_date(meta.start_date.as_deref())),
        pgn_tag("Round", &game.round.to_string()),
        pgn_tag("Board", &board.board.to_string()),
        pgn_tag("WhiteTeam", &white_team.player.name),
        pgn_tag("BlackTeam", &black_team.player.name),
        pgn_tag("White", white_name),
        pgn_tag("Black", black_name),
        pgn_tag("Result", result),
    ];
    for (prefix, entry) in [("White", white_entry), ("Black", black_entry)] {
        if let Some(entry) = entry {
            if let Some(rating) = entry.rating {
                tags.push(pgn_tag(&format!("{prefix}Elo"), &rating.to_string()));
            }
            if let Some(fide_id) = entry.fide_id {
                tags.push(pgn_tag(&format!("{prefix}FideId"), &fide_id.to_string()));
            }
            if let Some(title) = &entry.title {
                tags.push(pgn_tag(&format!("{prefix}Title"), title));
            }
        }
    }
    out.push_str(&tags.join("\n"));
    out.push_str("\n\n");
    let movetext = normalized_movetext(board.moves.as_deref(), result);
    push_pgn_movetext(out, &movetext);
}

fn team_pgn_export(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let by_id: HashMap<i64, &TournamentPlayer> = players.iter().map(|p| (p.player.id, p)).collect();
    let mut matches = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for first in players {
        for game in &first.games {
            if game.color != Color::White || game.opponent_id == -1 || game.board_games.is_empty() {
                continue;
            }
            let key = (game.round, first.player.id, game.opponent_id);
            if !seen.insert(key) {
                continue;
            }
            if let Some(second) = by_id.get(&game.opponent_id).copied() {
                matches.push((game, first, second));
            }
        }
    }
    matches
        .sort_by_key(|(game, first, _)| (game.round, first.player.seed.unwrap_or(first.player.id)));
    let mut out = String::new();
    for (game, first, second) in matches {
        for board in &game.board_games {
            // Unplayed board forfeits are administrative outcomes, not chess
            // games. They remain in tournament data/reports but are omitted
            // from PGN just as individual rating exports omit them.
            if board.kind == GameResultKind::Played {
                push_team_board_pgn(&mut out, meta, game, board, first, second);
            }
        }
    }
    out
}

/// Export completed games in Portable Game Notation. Recorded movetext is
/// canonicalized without stripping annotations and included before the
/// authoritative result token; games without moves remain valid result-only
/// skeleton PGNs. Structured team tournaments export color-accurate
/// independent board games with team/board tags rather than meaningless
/// team-versus-team pseudo-games.
pub fn pgn_export(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    if meta.format.is_some_and(|format| format.is_team()) && crate::team::has_board_games(players) {
        return team_pgn_export(meta, players);
    }
    let by_id: HashMap<i64, &TournamentPlayer> = players.iter().map(|p| (p.player.id, p)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut games = Vec::new();
    for white_tp in players {
        for game in &white_tp.games {
            if game.color != Color::White
                || game.opponent_id == -1
                || game.kind == GameResultKind::DoubleForfeit
            {
                continue;
            }
            let key = (game.round, white_tp.player.id, game.opponent_id);
            if !seen.insert(key) {
                continue;
            }
            let Some(black_tp) = by_id.get(&game.opponent_id).copied() else {
                continue;
            };
            games.push((game, white_tp, black_tp));
        }
    }
    games.sort_by_key(|(game, white, _black)| {
        (game.round, white.player.seed.unwrap_or(white.player.id))
    });

    let mut out = String::new();
    for (game, white_tp, black_tp) in games {
        let white = &white_tp.player;
        let black = &black_tp.player;
        let result = pgn_result(crate::tiebreak::result_fraction(white_tp, game, players));
        let mut tags = vec![
            pgn_tag("Event", &meta.name),
            pgn_tag("Site", meta.city.as_deref().unwrap_or("?")),
            pgn_tag("Date", &pgn_date(meta.start_date.as_deref())),
            pgn_tag("Round", &game.round.to_string()),
            pgn_tag("White", &white.name),
            pgn_tag("Black", &black.name),
            pgn_tag("Result", result),
        ];
        if let Some(rating) = white.rating {
            tags.push(pgn_tag("WhiteElo", &rating.to_string()));
        }
        if let Some(rating) = black.rating {
            tags.push(pgn_tag("BlackElo", &rating.to_string()));
        }
        if let Some(fide_id) = white.fide_id {
            tags.push(pgn_tag("WhiteFideId", &fide_id.to_string()));
        }
        if let Some(fide_id) = black.fide_id {
            tags.push(pgn_tag("BlackFideId", &fide_id.to_string()));
        }
        if let Some(title) = &white.title {
            tags.push(pgn_tag("WhiteTitle", title));
        }
        if let Some(title) = &black.title {
            tags.push(pgn_tag("BlackTitle", title));
        }
        out.push_str(&tags.join(
            "
",
        ));
        out.push_str(
            "

",
        );
        let movetext = normalized_movetext(game.moves.as_deref(), result);
        push_pgn_movetext(&mut out, &movetext);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Player;

    fn tp(id: i64) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: format!("Player {id}"),
                title: Some("GM".into()),
                rating: Some(2500),
                fide_id: Some(1000 + id),
                seed: Some(id),
                group: None,
                active: true,
                withdrawn_round: None,
                federation: Some("AUT".into()),
                sex: Some("m".into()),
                birth_date: Some("1990/01/01".into()),
                club: None,
                national_id: None,
                chess_results_uid: Some(100 + id),
                ..Default::default()
            },
            points: 0.0,
            games: vec![],
        }
    }

    #[test]
    fn trf_player_lines_are_fixed_width() {
        let players = vec![tp(1)];
        let standings = vec![];
        let trf = trf16(
            &TournamentMeta::new("Test", Format::Swiss, 1),
            &players,
            &standings,
        );
        let player_line = trf.lines().find(|l| l.starts_with("001")).unwrap();
        assert!(player_line.len() >= 89);
        assert_eq!(&player_line[0..3], "001");
        assert!(trf.contains("XXR 1"));
    }
    #[test]
    fn pgn_export_writes_tags_and_results() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: Some("1. e4 e5 2. Nf3 Nc6 1-0".into()),
            board_games: Vec::new(),
        });
        let pgn = pgn_export(
            &TournamentMeta {
                start_date: Some("2025/06/01".into()),
                city: Some("Vienna".into()),
                ..TournamentMeta::new("Test", Format::Swiss, 1)
            },
            &[white, black],
        );
        assert!(pgn.contains(r#"[Event "Test"]"#));
        assert!(pgn.contains(r#"[Date "2025.06.01"]"#));
        assert!(pgn.contains(r#"[Result "1-0"]"#));
        assert!(pgn.contains("1. e4 e5 2. Nf3 Nc6 1-0"));
        assert_eq!(pgn.matches("1-0").count(), 2); // Result tag + movetext
    }

    #[test]
    fn pgn_export_still_supports_result_only_games() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 0.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let pgn = pgn_export(
            &TournamentMeta::new("Test", Format::Swiss, 1),
            &[white, black],
        );
        assert!(pgn.ends_with("1/2-1/2\n\n"));
    }

    #[test]
    fn chess_results_xml_uses_white_uid_and_result_code() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 3,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 0.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let xml = chess_results_xml(&[white, black], "27289", "SEC&ID", 3);
        assert!(xml.contains(r#"Tournament="27289""#));
        assert!(xml.contains(r#"Round="3""#));
        assert!(xml.contains(r#"Uid="101""#));
        assert!(xml.contains(r#"Result="x""#));
        assert!(xml.contains("SEC&amp;ID"));
    }

    #[test]
    fn detailed_html_report_contains_round_matrix_and_forfeit_legend() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let players = vec![white.clone(), black];
        let standings = vec![Standing {
            player: white.player.clone(),
            points: 1.0,
            buchholz: 0.0,
            sonneborn_berger: 0.0,
            average: 0.0,
            progress: 1.0,
            played: 1,
            won: 1,
            drawn: 0,
            lost: 0,
            rank: 1,
            ranking_disposition: None,
            tiebreak_values: Vec::new(),
        }];
        let html = html_report_detailed(
            &TournamentMeta::new("Test", Format::Swiss, 1),
            &standings,
            &players,
        );
        assert!(html.contains("Round-by-round results"));
        assert!(html.contains("2w +"));
        assert!(html.contains("double forfeit"));
        assert!(html.contains("@page{size:A4 landscape"));
    }

    #[test]
    fn detailed_html_report_interprets_team_match_points() {
        let mut white = tp(1);
        let mut black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 2.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        black.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: white.player.name.clone(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let players = vec![white.clone(), black];
        let standings = vec![Standing {
            player: white.player.clone(),
            points: 2.0,
            buchholz: 0.0,
            sonneborn_berger: 0.0,
            average: 0.0,
            progress: 2.0,
            played: 1,
            won: 1,
            drawn: 0,
            lost: 0,
            rank: 1,
            ranking_disposition: None,
            tiebreak_values: Vec::new(),
        }];
        let html = html_report_detailed(
            &TournamentMeta::new("Teams", Format::TeamSwiss, 1),
            &standings,
            &players,
        );
        assert!(html.contains("2w 1"));
        assert!(!html.contains("2w 0"));
    }

    #[test]
    fn print_layouts_preserve_custom_team_gamepoint_scores() {
        let mut white = tp(1);
        let mut black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 4.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        black.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: white.player.name.clone(),
            color: Color::Black,
            points: 3.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let players = vec![white, black];
        let html = html_pairing_sheet(
            &TournamentMeta::new("Teams", Format::TeamSwiss, 1),
            &players,
            1,
        );
        assert!(html.contains("4.5 - 3.5"));
    }

    #[test]
    fn chess_results_xml_preserves_forfeit_result_codes() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 3,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let xml = chess_results_xml(&[white, black], "27289", "SEC", 3);
        assert!(xml.contains(r#"Result="+""#));
    }

    #[test]
    fn pairing_sheet_includes_pending_games_with_blank_results() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 2,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 0.0,
            kind: GameResultKind::Pending,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let html = html_pairing_sheet(
            &TournamentMeta::new("Print", Format::Swiss, 3),
            &[white, black],
            2,
        );
        assert!(html.contains("Player 1"));
        assert!(html.contains("Player 2"));
        assert!(html.contains("<td class=\"resultbox\"></td>"));
    }

    #[test]
    fn result_slips_include_pending_pairings() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 0.0,
            kind: GameResultKind::Pending,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let html = html_result_slips(
            &TournamentMeta::new("Print", Format::Swiss, 3),
            &[white, black],
            1,
        );
        assert_eq!(html.matches("<section class=\"slip\">").count(), 1);
        assert!(html.contains("1 - 0"));
        assert!(html.contains("double forfeit"));
    }

    #[test]
    fn dwz_xml_contains_schema_players_and_game() {
        let mut white = tp(1);
        let mut black = tp(2);
        white.player.national_id = Some("NU123456".into());
        white.player.group = Some("A1234".into());
        black.player.national_id = Some("1001".into());
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let xml = dwz_xml(
            &TournamentMeta {
                start_date: Some("2026/01/02".into()),
                end_date: Some("2026/01/03".into()),
                city: Some("Berlin".into()),
                time_control: Some("90+30".into()),
                ..TournamentMeta::new("DWZ", Format::Swiss, 1)
            },
            &[white, black],
        )
        .unwrap();
        assert!(xml.contains("DSB_DWZ_TournamentReport"));
        assert!(xml.contains("<tournamentType>SW</tournamentType>"));
        assert!(xml.contains("<dobYear>1990</dobYear>"));
        assert!(xml.contains("<dsbId>NU123456</dsbId>"));
        assert!(xml.contains("<vkz>A1234</vkz>"));
        assert!(xml.contains("<numberClubMember>1001</numberClubMember>"));
        assert!(xml.contains("<pointWhite>1</pointWhite>"));
    }

    #[test]
    fn ecf_rating_file_contains_required_player_and_result_fields() {
        let mut white = tp(1);
        let mut black = tp(2);
        white.player.national_id = Some("123456A".into());
        black.player.national_id = Some("234567B".into());
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Player 2".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let mut meta = TournamentMeta::new("ECF Open", Format::Swiss, 1);
        meta.start_date = Some("2026/05/01".into());
        meta.end_date = Some("2026/05/02".into());
        meta.time_control = Some("90+30".into());
        let options = EcfReportOptions {
            event_code: "ABTEST26".into(),
            results_officer: "Chief Arbiter".into(),
            results_officer_address: "chief@example.org".into(),
            treasurer: "Treasurer".into(),
            treasurer_address: "treasurer@example.org".into(),
            minutes_for_game: None,
            seconds_per_move: None,
        };
        let output = ecf_rating_file(&meta, &[white, black], &options).unwrap();
        assert!(output.contains("#EVENT DETAILS\n#EVENT CODE=ABTEST26"));
        assert!(output.contains("#MINUTES FOR GAME=90"));
        assert!(output.contains("#SECONDS PER MOVE=30"));
        assert!(output.contains("#PIN=1\n#ECF CODE=123456A"));
        assert!(output.contains("#NAME=1, Player"));
        assert!(output.contains("#WHITE ON=All"));
        assert!(output.contains("#PIN1=1\n#PIN2=2\n#SCORE=10\n#ROUND=1"));
        assert!(output.ends_with("#FINISH\n"));
    }

    #[test]
    fn ecf_rating_file_rejects_missing_or_invalid_player_identification() {
        let meta = TournamentMeta {
            start_date: Some("2026/05/01".into()),
            end_date: Some("2026/05/01".into()),
            time_control: Some("90+30".into()),
            ..TournamentMeta::new("ECF Open", Format::Swiss, 1)
        };
        let options = EcfReportOptions {
            event_code: "ABTEST26".into(),
            results_officer: "Chief Arbiter".into(),
            results_officer_address: "chief@example.org".into(),
            treasurer: "Treasurer".into(),
            treasurer_address: "treasurer@example.org".into(),
            minutes_for_game: None,
            seconds_per_move: None,
        };
        let error = ecf_rating_file(&meta, &[tp(1), tp(2)], &options).unwrap_err();
        assert!(error
            .to_string()
            .contains("ECF code or four-character club code"));

        let mut invalid = tp(1);
        invalid.player.national_id = Some("not-an-ecf-code".into());
        let error = ecf_rating_file(&meta, &[invalid], &options).unwrap_err();
        assert!(error.to_string().contains("invalid ECF code"));
    }

    #[test]
    fn swiss_manager_xml_exports_documented_players_and_results() {
        let mut white = tp(1);
        let black = tp(2);
        white.games.push(crate::types::GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let players_xml = swiss_manager_players_xml(&[white.clone(), black.clone()]);
        assert!(players_xml.contains("<Players>"));
        assert!(players_xml.contains("PlayerUniqueId=\"1\""));
        assert!(players_xml.contains("Birthday=\"19900101\""));
        let results_xml = swiss_manager_results_xml(&[white, black]);
        assert!(results_xml.contains("PlayerWhiteSNo=\"1\""));
        assert!(results_xml.contains("Res=\"1-0F\""));
    }
}
