use crate::pairing::baku_group_a_size;
use crate::types::{Acceleration, Color, Format, GameResultKind, Standing, TournamentPlayer};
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
}

impl TournamentMeta {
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

fn start_numbers(players: &[TournamentPlayer]) -> HashMap<i64, usize> {
    players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                p.player.id,
                p.player.seed.map(|s| s as usize).unwrap_or(i + 1),
            )
        })
        .collect()
}

fn result_code(points: f64, kind: GameResultKind) -> char {
    match kind {
        GameResultKind::WhiteForfeitWin | GameResultKind::BlackForfeitWin => {
            if points == 1.0 {
                '+'
            } else {
                '-'
            }
        }
        // TRF16 has no distinct double-forfeit character; both sides receive
        // a forfeit loss marker rather than a played zero.
        GameResultKind::DoubleForfeit => '-',
        GameResultKind::Played => {
            if points == 1.0 {
                '1'
            } else if points == 0.5 {
                '='
            } else {
                '0'
            }
        }
    }
}

fn bye_code(points: f64) -> char {
    if points == 1.0 {
        'U'
    } else if points == 0.5 {
        'H'
    } else {
        'Z'
    }
}

fn round_block(game: Option<&crate::types::GameRecord>, starts: &HashMap<i64, usize>) -> String {
    let Some(g) = game else {
        return "          ".to_string();
    };
    if g.opponent_id == -1 {
        return format!("  0000 - {}", bye_code(g.points));
    }
    let opponent = starts.get(&g.opponent_id).copied().unwrap_or(0);
    let color = match g.color {
        Color::White => 'w',
        Color::Black => 'b',
    };
    format!(
        "  {:04} {} {}",
        opponent,
        color,
        result_code(g.points, g.kind)
    )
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
            line.push_str(&round_block(game, &starts));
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
            s.rank,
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

/// Self-contained print-friendly HTML ranking report. The same markup opens
/// in spreadsheet applications when saved with an `.xls` extension.
pub fn html_report(meta: &TournamentMeta, standings: &[Standing]) -> String {
    let mut rows = String::new();
    for s in standings {
        let inactive = if s.player.active {
            ""
        } else {
            " <em>(withdrawn)</em>"
        };
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            s.rank,
            escape_html(&s.player.name),
            inactive,
            s.player.title.as_deref().unwrap_or(""),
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
    let meta_rows = [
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
    .collect::<String>();

    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font-family:system-ui,sans-serif;margin:2rem}}table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #999;padding:.35rem .5rem;text-align:left}}th{{background:#eee}}@media print{{button{{display:none}}body{{margin:0}}}}</style></head><body><button onclick=\"window.print()\">Print</button><h1>{}</h1><table>{}</table><h2>Final / current ranking</h2><table><thead><tr><th>Rank</th><th>Player</th><th>Title</th><th>Rating</th><th>Points</th><th>P</th><th>W</th><th>D</th><th>L</th><th>Buchholz</th><th>Sonneborn-Berger</th><th>Progress</th></tr></thead><tbody>{}</tbody></table></body></html>",
        escape_html(&meta.name),
        escape_html(&meta.name),
        meta_rows,
        rows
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
                chess_results_result_code(game.points, game.kind)
            ));
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Pairing>\n{}\n</Pairing>\n",
        rows.join("\n")
    )
}

fn pgn_tag_escape(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

fn pgn_tag(name: &str, value: &str) -> String {
    format!("[{} \"{}\"]", name, pgn_tag_escape(value))
}

fn pgn_result(points: f64) -> &'static str {
    if points == 1.0 {
        "1-0"
    } else if points == 0.5 {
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

/// Export completed games in Portable Game Notation. Move text is not recorded
/// by OpenSwissManager, so each game contains the result token only; this is a
/// valid skeleton PGN suitable for archival and for adding moves later.
pub fn pgn_export(meta: &TournamentMeta, players: &[TournamentPlayer]) -> String {
    let by_id: HashMap<i64, &TournamentPlayer> = players.iter().map(|p| (p.player.id, p)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut games = Vec::new();
    for white_tp in players {
        for game in &white_tp.games {
            if game.color != Color::White || game.opponent_id == -1 {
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
        let result = pgn_result(game.points);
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
        out.push_str(result);
        out.push_str(
            "

",
        );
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
                chess_results_uid: Some(100 + id),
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
        assert!(pgn.ends_with("1-0\n\n"));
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
        });
        let xml = chess_results_xml(&[white, black], "27289", "SEC&ID", 3);
        assert!(xml.contains(r#"Tournament="27289""#));
        assert!(xml.contains(r#"Round="3""#));
        assert!(xml.contains(r#"Uid="101""#));
        assert!(xml.contains(r#"Result="x""#));
        assert!(xml.contains("SEC&amp;ID"));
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
        });
        let xml = chess_results_xml(&[white, black], "27289", "SEC", 3);
        assert!(xml.contains(r#"Result="+""#));
    }
}
