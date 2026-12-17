//! Integration with external FIDE Dutch pairing engines.
//!
//! OpenSwissManager's built-in pairer is deterministic and useful offline, but
//! exact Dutch pairing is deliberately delegated to a specialist engine when
//! one is installed. Both supported engines consume a JaVaFo-style TRF(x) file
//! and emit the simple `white black` pairing-list format. bbpPairings is the
//! preferred modern engine; JaVaFo remains useful for Swiss-Manager-lineage
//! comparisons.

use crate::pairing::baku_group_a_size;
use crate::report::TournamentMeta;
use crate::types::{Acceleration, Color, GameResultKind, Pairing, TournamentPlayer};
use anyhow::{bail, Context, Result};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Supported external pairing engine. The engine is executed as a separate
/// process, so neither engine becomes a linked dependency of swiss-core.
#[derive(Debug, Clone)]
pub enum ExternalPairingEngine {
    /// bbpPairings v5/v6 executable. Version 6 implements the FIDE Dutch rules
    /// effective in 2026; earlier versions implement earlier rule sets.
    BbpPairings { executable: PathBuf },
    /// JaVaFo executable jar, invoked through a Java runtime.
    JavaFo { java: PathBuf, jar: PathBuf },
}

impl ExternalPairingEngine {
    pub fn name(&self) -> &'static str {
        match self {
            Self::BbpPairings { .. } => "bbpPairings",
            Self::JavaFo { .. } => "JaVaFo",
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

fn initial_order(players: &[TournamentPlayer]) -> Vec<&TournamentPlayer> {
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
    ordered
}

/// Canonical pairing numbers used only inside the generated TRF(x). They are
/// contiguous even when local seed data is sparse, and the output parser maps
/// them back to stable database player ids.
pub fn pairing_numbers(players: &[TournamentPlayer]) -> HashMap<i64, usize> {
    initial_order(players)
        .into_iter()
        .enumerate()
        .map(|(i, p)| (p.player.id, i + 1))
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
        GameResultKind::DoubleForfeit | GameResultKind::Pending => '-',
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

fn bye_code(points: f64, javafo_compatible: bool) -> char {
    if javafo_compatible {
        if points == 1.0 {
            '+'
        } else if points == 0.5 {
            '='
        } else {
            '-'
        }
    } else if points == 1.0 {
        'U'
    } else if points == 0.5 {
        'H'
    } else {
        'Z'
    }
}

fn round_block(
    game: Option<&crate::types::GameRecord>,
    starts: &HashMap<i64, usize>,
    javafo_compatible: bool,
) -> String {
    let Some(g) = game else {
        return "  0000 - -".to_string();
    };
    if g.opponent_id == -1 {
        return format!("  0000 - {}", bye_code(g.points, javafo_compatible));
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

fn baku_lines(
    meta: &TournamentMeta,
    ordered: &[&TournamentPlayer],
    starts: &HashMap<i64, usize>,
) -> Vec<String> {
    if meta.acceleration != Acceleration::Baku || meta.rounds == 0 {
        return Vec::new();
    }
    let ga_size = baku_group_a_size(ordered.len());
    let group_a: HashSet<i64> = ordered.iter().take(ga_size).map(|p| p.player.id).collect();
    let accelerated_rounds = meta.rounds.div_ceil(2);
    let full_point_rounds = accelerated_rounds.div_ceil(2);
    let mut lines = Vec::new();
    for player in ordered {
        if !group_a.contains(&player.player.id) {
            continue;
        }
        let start = starts.get(&player.player.id).copied().unwrap_or(0);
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

/// Build the partial TRF(x)/TRF(bx) consumed by external pairing engines.
///
/// `target_round` is the round to be paired. Completed rounds are encoded in
/// columns before it. Players absent, withdrawn, or already manually paired in
/// `target_round` receive `0000 - -` in the target-round column; players still
/// available for automatic pairing have a blank target-round cell. Scores in
/// the points column intentionally include only rounds before `target_round`.
pub fn pairing_trfx(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    target_round: u32,
    unavailable: &HashSet<i64>,
    javafo_compatible: bool,
) -> String {
    let ordered = initial_order(players);
    let starts = pairing_numbers(players);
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
    lines.push("092 Swiss Dutch".to_string());
    push_header(&mut lines, "102", meta.chief_arbiter.as_deref());
    push_header(&mut lines, "112", meta.deputy_arbiter.as_deref());
    push_header(&mut lines, "122", meta.time_control.as_deref());
    if meta.rounds > 0 {
        lines.push(format!("XXR {}", meta.rounds));
    }
    // bbpPairings requires the initial colour explicitly. White is also the
    // built-in pairer's deterministic default; arbiters can edit colours after
    // generation when the draw of lots requires Black on board one.
    lines.push("XXC white1".to_string());
    lines.extend(baku_lines(meta, &ordered, &starts));

    for (index, p) in ordered.iter().enumerate() {
        let player = &p.player;
        let start = starts.get(&player.id).copied().unwrap_or(index + 1);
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
        let raw_points: f64 = p
            .games
            .iter()
            .filter(|g| g.round < target_round)
            .map(|g| g.points)
            .sum();
        // An empty f64 sum can be formatted as -0.0 on some platforms, which
        // is outside the TRF numeric grammar.
        let points = if raw_points.abs() < 0.05 {
            0.0
        } else {
            raw_points
        };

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
        line.push_str(&fit_right(&format!("{points:.1}"), 4));
        line.push(' ');
        line.push_str(&fit_right("", 4));

        for round in 1..target_round {
            let game = p.games.iter().find(|g| g.round == round);
            line.push_str(&round_block(game, &starts, javafo_compatible));
        }
        if unavailable.contains(&player.id) {
            line.push_str("  0000 - -");
        } else {
            line.push_str("          ");
        }
        lines.push(line);
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

/// Parse the simple pairing-list output shared by JaVaFo and bbpPairings and
/// translate external pairing numbers back into database player ids.
pub fn parse_pairing_output(
    output: &str,
    starts: &HashMap<i64, usize>,
    round: u32,
) -> Result<Vec<Pairing>> {
    let reverse: HashMap<usize, i64> = starts.iter().map(|(id, start)| (*start, *id)).collect();
    let mut lines = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let count: usize = lines
        .next()
        .ok_or_else(|| anyhow::anyhow!("pairing engine produced an empty output file"))?
        .parse()
        .context("pairing engine output count is not numeric")?;
    let mut pairs = Vec::new();
    for line in lines.take(count) {
        let mut columns = line.split_whitespace();
        let white_start: usize = columns
            .next()
            .ok_or_else(|| anyhow::anyhow!("malformed pairing line '{line}'"))?
            .parse()
            .with_context(|| format!("invalid white pairing number in '{line}'"))?;
        let black_start: usize = columns
            .next()
            .ok_or_else(|| anyhow::anyhow!("malformed pairing line '{line}'"))?
            .parse()
            .with_context(|| format!("invalid black pairing number in '{line}'"))?;
        let white_id = reverse
            .get(&white_start)
            .copied()
            .with_context(|| format!("engine returned unknown player number {white_start}"))?;
        let black_id =
            if black_start == 0 {
                None
            } else {
                Some(reverse.get(&black_start).copied().with_context(|| {
                    format!("engine returned unknown player number {black_start}")
                })?)
            };
        pairs.push(Pairing {
            round,
            white_id: Some(white_id),
            black_id,
            bye: black_id.is_none(),
            bracket: None,
            group: None,
        });
    }
    if pairs.len() != count {
        bail!(
            "pairing engine promised {} pairs but produced {}",
            count,
            pairs.len()
        );
    }
    Ok(pairs)
}

fn temp_path(stem: &str, extension: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "openswissmanager-{stem}-{}-{nanos}.{extension}",
        std::process::id()
    ))
}

/// Invoke the configured engine and return pairings in database player ids.
/// The caller remains responsible for validating round state and persisting
/// the returned pairings.
pub fn pair_with_external_engine(
    engine: &ExternalPairingEngine,
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    target_round: u32,
    unavailable: &HashSet<i64>,
) -> Result<Vec<Pairing>> {
    let input = temp_path("pairing-input", "trfx");
    let output = temp_path("pairing-output", "txt");
    let javafo_compatible = matches!(engine, ExternalPairingEngine::JavaFo { .. });
    std::fs::write(
        &input,
        pairing_trfx(meta, players, target_round, unavailable, javafo_compatible),
    )
    .with_context(|| format!("write pairing input {}", input.display()))?;

    let mut command = match engine {
        ExternalPairingEngine::BbpPairings { executable } => {
            let mut command = Command::new(executable);
            command.arg("--dutch");
            command
        }
        ExternalPairingEngine::JavaFo { java, jar } => {
            let mut command = Command::new(java);
            command.arg("-ea").arg("-jar").arg(jar);
            command
        }
    };
    let status = command
        .arg(&input)
        .arg("-p")
        .arg(&output)
        .output()
        .with_context(|| format!("failed to start {}", engine.name()))?;

    let stderr = String::from_utf8_lossy(&status.stderr).trim().to_string();
    if !status.status.success() {
        let _ = std::fs::remove_file(&input);
        let _ = std::fs::remove_file(&output);
        let detail = if stderr.is_empty() {
            format!("exit status {}", status.status)
        } else {
            stderr
        };
        bail!("{} pairing failed: {}", engine.name(), detail);
    }

    let text = std::fs::read_to_string(&output).with_context(|| {
        format!(
            "{} did not create expected pairing output {}",
            engine.name(),
            output.display()
        )
    })?;
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&output);
    let starts = pairing_numbers(players);
    parse_pairing_output(&text, &starts, target_round).with_context(|| {
        format!(
            "could not parse {} output{}",
            engine.name(),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(" (engine stderr: {stderr})")
            }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Format, GameRecord, Player};

    fn player(id: i64, seed: i64, rating: i64, points: f64) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: format!("Player {id}"),
                title: None,
                rating: Some(rating),
                fide_id: None,
                seed: Some(seed),
                group: None,
                active: true,
                withdrawn_round: None,
                federation: None,
                sex: None,
                birth_date: None,
                club: None,
                national_id: None,
                chess_results_uid: None,
                ..Default::default()
            },
            points,
            games: Vec::new(),
        }
    }

    #[test]
    fn output_maps_external_numbers_to_database_ids() {
        let players = vec![player(20, 2, 2500, 0.0), player(10, 1, 2600, 0.0)];
        let starts = pairing_numbers(&players);
        let parsed = parse_pairing_output("1\n1 0\n", &starts, 1).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].white_id, Some(10));
        assert_eq!(parsed[0].black_id, None);
        assert!(parsed[0].bye);
    }

    #[test]
    fn pairing_trfx_uses_target_round_and_excludes_unavailable_players() {
        let mut a = player(10, 1, 2600, 1.0);
        let mut b = player(20, 2, 2500, 0.0);
        a.games.push(GameRecord {
            round: 1,
            opponent_id: 20,
            opponent_name: "Player 20".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        b.games.push(GameRecord {
            round: 1,
            opponent_id: 10,
            opponent_name: "Player 10".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let players = vec![a, b];
        let unavailable = HashSet::from([20]);
        let trf = pairing_trfx(
            &TournamentMeta::new("Test", Format::Swiss, 3),
            &players,
            2,
            &unavailable,
            false,
        );
        assert!(trf.contains("XXR 3"));
        assert!(trf.contains("XXC white1"));
        assert!(trf.contains("  0002 w 1"));
        assert!(trf.contains("  0001 b 0"));
        let b_line = trf.lines().find(|line| line.contains("Player 20")).unwrap();
        assert!(b_line.ends_with("  0000 - -"));
    }

    #[cfg(unix)]
    #[test]
    fn invokes_engine_with_trfx_and_parses_output_file() {
        use std::os::unix::fs::PermissionsExt;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let script = std::env::temp_dir().join(format!(
            "openswissmanager-fake-engine-{}-{nanos}.sh",
            std::process::id()
        ));
        std::fs::write(
            &script,
            "#!/bin/sh\nout=''\nwhile [ $# -gt 0 ]; do if [ \"$1\" = '-p' ]; then shift; out=$1; fi; shift; done\nprintf '1\\n1 2\\n' > \"$out\"\n",
        )
        .unwrap();
        let mut permissions = std::fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&script, permissions).unwrap();
        let players = vec![player(10, 1, 2600, 0.0), player(20, 2, 2500, 0.0)];
        let pairs = pair_with_external_engine(
            &ExternalPairingEngine::BbpPairings {
                executable: script.clone(),
            },
            &TournamentMeta::new("Test", Format::Swiss, 3),
            &players,
            1,
            &HashSet::new(),
        )
        .unwrap();
        let _ = std::fs::remove_file(script);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].white_id, Some(10));
        assert_eq!(pairs[0].black_id, Some(20));
    }
}
