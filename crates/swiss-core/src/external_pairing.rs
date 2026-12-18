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
#[cfg(not(target_arch = "wasm32"))]
use std::process::Command;
#[cfg(not(target_arch = "wasm32"))]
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

fn same_points(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

fn scoring_scale(meta: &TournamentMeta) -> (f64, f64) {
    let rules = &meta.admin.tiebreak_rules;
    let win = rules
        .win_points
        .filter(|points| points.is_finite() && *points > 0.0)
        .unwrap_or(1.0);
    let draw = rules
        .draw_points
        .filter(|points| points.is_finite() && *points >= 0.0 && *points <= win)
        .unwrap_or(0.5);
    (win, draw)
}

fn format_points(points: f64) -> String {
    // TRF scores use the pp.p fixed-point representation.
    format!("{points:.1}")
}

fn result_code(points: f64, kind: GameResultKind, win_points: f64, draw_points: f64) -> char {
    match kind {
        GameResultKind::WhiteForfeitWin | GameResultKind::BlackForfeitWin => {
            if same_points(points, win_points) {
                '+'
            } else {
                '-'
            }
        }
        GameResultKind::DoubleForfeit | GameResultKind::Pending => '-',
        GameResultKind::Played => {
            if same_points(points, win_points) {
                '1'
            } else if same_points(points, draw_points) {
                '='
            } else {
                '0'
            }
        }
    }
}

fn bye_code(
    points: f64,
    bye_type: Option<crate::types::ByeType>,
    win_points: f64,
    draw_points: f64,
) -> char {
    match bye_type {
        Some(crate::types::ByeType::PairingAllocated) => 'U',
        Some(crate::types::ByeType::Requested) => {
            if same_points(points, draw_points) {
                'H'
            } else if same_points(points, win_points) {
                'F'
            } else {
                'Z'
            }
        }
        // Legacy records did not retain the administrative bye origin.
        // Automatic pairing-allocated byes were the common case for a
        // full-point score, while half/zero scores normally came from
        // requested byes or announced absences.
        None => {
            if same_points(points, win_points) {
                'U'
            } else if same_points(points, draw_points) {
                'H'
            } else {
                'Z'
            }
        }
    }
}

fn round_block(
    game: Option<&crate::types::GameRecord>,
    starts: &HashMap<i64, usize>,
    win_points: f64,
    draw_points: f64,
) -> String {
    let Some(g) = game else {
        return "  0000 - Z".to_string();
    };
    if g.opponent_id == -1 {
        return format!(
            "  0000 - {}",
            bye_code(g.points, g.bye_type, win_points, draw_points)
        );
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
        result_code(g.points, g.kind, win_points, draw_points)
    )
}

fn push_header(lines: &mut Vec<String>, code: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
        lines.push(format!("{code} {}", value.trim()));
    }
}

fn baku_lines(
    meta: &TournamentMeta,
    win_points: f64,
    draw_points: f64,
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
        let mut line = format!("XXA {:>4} ", start);
        for round in 1..=accelerated_rounds {
            let points = if round <= full_point_rounds {
                win_points
            } else {
                draw_points
            };
            // Each pp.p value occupies four columns and is followed by one
            // separator column (column 10+5*(r-1) in the JaVaFo specification).
            line.push_str(&format!("{:>4} ", format_points(points)));
        }
        lines.push(line);
    }
    lines
}

fn validate_no_free_points(players: &[TournamentPlayer]) -> Result<()> {
    let adjusted: Vec<String> = players
        .iter()
        .filter(|player| {
            player
                .player
                .admin
                .additional_points
                .is_some_and(|points| points != 0.0)
        })
        .map(|player| format!("{} ({})", player.player.name, player.player.id))
        .collect();
    if adjusted.is_empty() {
        return Ok(());
    }
    bail!(
        "exact external pairing cannot represent manual additional/free points for {}; bbpPairings v6 and JaVaFo 2.x do not support TRF abnormal-assignment/free-point records, so continuing would pair the wrong score groups. Remove or manually convert those adjustments before exact pairing",
        adjusted.join(", ")
    );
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
) -> Result<String> {
    validate_no_free_points(players)?;
    let ordered = initial_order(players);
    let starts = pairing_numbers(players);
    let (win_points, draw_points) = scoring_scale(meta);
    if meta.acceleration == Acceleration::Baku && !same_points(win_points, draw_points * 2.0) {
        bail!(
            "Baku acceleration requires a scoring system in which a win equals two draws and a loss is zero; the configured scale is win={win_points}, draw={draw_points}"
        );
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
    if javafo_compatible {
        // JaVaFo 2.x explicitly documents XXS scoring records. The W/D
        // shortcuts cover color-specific played results, forfeit wins, and
        // requested full/half-point byes; PAB is separate because arbiters
        // may configure the pairing-allocated bye independently.
        lines.push(format!("XXS  W={}", format_points(win_points)));
        lines.push(format!("XXS  D={}", format_points(draw_points)));
        lines.push(format!("XXS  PAB={}", format_points(meta.admin.bye_points)));
    } else {
        // bbpPairings cannot reliably infer non-standard scales and needs an
        // explicit pairing-allocated-bye value when it differs from a win.
        lines.push(format!("BBW  {}", format_points(win_points)));
        lines.push(format!("BBD  {}", format_points(draw_points)));
        lines.push(format!("BBU  {}", format_points(meta.admin.bye_points)));
    }
    lines.extend(baku_lines(meta, win_points, draw_points, &ordered, &starts));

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
            line.push_str(&round_block(game, &starts, win_points, draw_points));
        }
        if unavailable.contains(&player.id) {
            line.push_str("  0000 - Z");
        } else {
            line.push_str("          ");
        }
        lines.push(line);
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    Ok(out)
}

/// Parse the simple pairing-list output shared by JaVaFo and bbpPairings and
/// translate external pairing numbers back into database player ids.
pub fn parse_pairing_output(
    output: &str,
    starts: &HashMap<i64, usize>,
    round: u32,
) -> Result<Vec<Pairing>> {
    let reverse: HashMap<usize, i64> = starts.iter().map(|(id, start)| (*start, *id)).collect();
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let count: usize = lines
        .first()
        .ok_or_else(|| anyhow::anyhow!("pairing engine produced an empty output file"))?
        .parse()
        .context("pairing engine output count is not numeric")?;
    let pairing_lines = &lines[1..];
    if pairing_lines.len() != count {
        bail!(
            "pairing engine promised {} pairs but produced {}",
            count,
            pairing_lines.len()
        );
    }

    let mut pairs = Vec::new();
    let mut used = HashSet::new();
    let mut byes = 0_usize;
    for line in pairing_lines {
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
        if columns.next().is_some() {
            bail!("malformed pairing line '{line}': unexpected extra columns");
        }
        if white_start == 0 {
            bail!("engine returned zero as the white player number");
        }
        if white_start == black_start {
            bail!("engine returned self-pairing for player number {white_start}");
        }
        if !used.insert(white_start) {
            bail!("engine paired player number {white_start} more than once");
        }
        if black_start != 0 && !used.insert(black_start) {
            bail!("engine paired player number {black_start} more than once");
        }

        let white_id = reverse
            .get(&white_start)
            .copied()
            .with_context(|| format!("engine returned unknown player number {white_start}"))?;
        let black_id =
            if black_start == 0 {
                byes += 1;
                if byes > 1 {
                    bail!("engine returned more than one pairing-allocated bye");
                }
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
    Ok(pairs)
}

#[cfg(not(target_arch = "wasm32"))]
struct PairingWorkDir(PathBuf);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for PairingWorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn pairing_work_dir() -> Result<PairingWorkDir> {
    for _ in 0..100 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "openswissmanager-pairing-{}-{nanos}",
            std::process::id()
        ));
        match std::fs::create_dir(&path) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut permissions = std::fs::metadata(&path)
                        .with_context(|| {
                            format!("read pairing workspace permissions {}", path.display())
                        })?
                        .permissions();
                    permissions.set_mode(0o700);
                    std::fs::set_permissions(&path, permissions)
                        .with_context(|| format!("secure pairing workspace {}", path.display()))?;
                }
                return Ok(PairingWorkDir(path));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("create pairing workspace {}", path.display()));
            }
        }
    }
    bail!("could not allocate a unique temporary pairing workspace");
}

/// Validate that an external pairing list covers exactly the players who were
/// available to the engine. Structural parsing already rejects duplicates and
/// unknown numbers; this additional check catches incomplete output that still
/// has internally consistent white/black rows.
#[cfg(not(target_arch = "wasm32"))]
fn validate_pairing_coverage(
    pairings: &[Pairing],
    players: &[TournamentPlayer],
    unavailable: &HashSet<i64>,
) -> Result<()> {
    let expected: HashSet<i64> = players
        .iter()
        .filter(|player| player.player.active && !unavailable.contains(&player.player.id))
        .map(|player| player.player.id)
        .collect();
    let mut seen = HashSet::new();
    for pairing in pairings {
        for id in [pairing.white_id, pairing.black_id].into_iter().flatten() {
            if !expected.contains(&id) {
                bail!("pairing engine included inactive, unknown, or already assigned player {id}");
            }
            if !seen.insert(id) {
                bail!("pairing engine paired player {id} more than once");
            }
        }
    }
    let mut missing: Vec<i64> = expected.difference(&seen).copied().collect();
    missing.sort_unstable();
    if !missing.is_empty() {
        bail!(
            "pairing engine omitted available player{} {}",
            if missing.len() == 1 { "" } else { "s" },
            missing
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(())
}

/// Invoke the configured engine and return pairings in database player ids.
/// The caller remains responsible for validating round state and persisting
/// the returned pairings.
#[cfg(not(target_arch = "wasm32"))]
pub fn pair_with_external_engine(
    engine: &ExternalPairingEngine,
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    target_round: u32,
    unavailable: &HashSet<i64>,
) -> Result<Vec<Pairing>> {
    let work_dir = pairing_work_dir()?;
    let input = work_dir.0.join("input.trfx");
    let output = work_dir.0.join("output.txt");
    let javafo_compatible = matches!(engine, ExternalPairingEngine::JavaFo { .. });
    std::fs::write(
        &input,
        pairing_trfx(meta, players, target_round, unavailable, javafo_compatible)?,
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
    let starts = pairing_numbers(players);
    let pairings = parse_pairing_output(&text, &starts, target_round).with_context(|| {
        format!(
            "could not parse {} output{}",
            engine.name(),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(" (engine stderr: {stderr})")
            }
        )
    })?;
    validate_pairing_coverage(&pairings, players, unavailable)
        .with_context(|| format!("{} produced inconsistent pairings", engine.name()))?;
    Ok(pairings)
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
    fn output_rejects_inconsistent_pairing_lists() {
        let players = vec![
            player(10, 1, 2600, 0.0),
            player(20, 2, 2500, 0.0),
            player(30, 3, 2400, 0.0),
        ];
        let starts = pairing_numbers(&players);
        for (output, expected) in [
            ("1\n1 2\n2 3\n", "promised 1 pairs but produced 2"),
            ("2\n1 2\n1 3\n", "more than once"),
            ("1\n1 1\n", "self-pairing"),
            ("2\n1 0\n2 0\n", "more than one pairing-allocated bye"),
            ("1\n1 2 extra\n", "unexpected extra columns"),
        ] {
            let error = parse_pairing_output(output, &starts, 1).unwrap_err();
            assert!(
                error.to_string().contains(expected),
                "expected '{expected}' in {error}"
            );
        }
    }

    #[test]
    fn pairing_trfx_preserves_acceleration_bye_and_forfeit_history() {
        let mut players: Vec<_> = (1..=6)
            .map(|id| player(id, id, 2700 - id * 100, 0.0))
            .collect();
        players[0].games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Player 2".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        players[1].games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "Player 1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        players[5].games.push(GameRecord {
            round: 1,
            opponent_id: -1,
            opponent_name: "BYE".into(),
            color: Color::White,
            points: 0.5,
            kind: GameResultKind::Played,
            bye_type: Some(crate::types::ByeType::PairingAllocated),
            moves: None,
            board_games: Vec::new(),
        });
        let mut meta = TournamentMeta::new("Baku Cup", Format::Swiss, 5);
        meta.acceleration = Acceleration::Baku;
        meta.admin.bye_points = 0.5;
        let first = pairing_trfx(&meta, &players, 2, &HashSet::new(), false).unwrap();
        let second = pairing_trfx(&meta, &players, 2, &HashSet::new(), false).unwrap();
        assert_eq!(first, second, "TRF(x) interchange must be deterministic");
        assert!(first.contains("XXA    1"));
        assert!(first.contains("  0002 w +"));
        assert!(first.contains("  0001 b -"));
        assert!(first.contains("BBU  0.5"));
        assert!(first.contains("  0000 - U"));
        let xxa = first.lines().find(|line| line.starts_with("XXA")).unwrap();
        assert_eq!(&xxa[9..13], " 1.0");
    }

    fn bye_game(round: u32, points: f64, bye_type: crate::types::ByeType) -> GameRecord {
        GameRecord {
            round,
            opponent_id: -1,
            opponent_name: "BYE".into(),
            color: Color::White,
            points,
            kind: GameResultKind::Played,
            bye_type: Some(bye_type),
            moves: None,
            board_games: Vec::new(),
        }
    }

    #[test]
    fn pairing_trfx_serializes_nonstandard_scoring_and_acceleration_scale() {
        let mut players: Vec<_> = (1..=2)
            .map(|id| player(id, id, 2600 - id * 100, 0.0))
            .collect();
        players[0].games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Player 2".into(),
            color: Color::White,
            points: 3.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        players[1].games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "Player 1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let mut meta = TournamentMeta::new("Three Point Cup", Format::Swiss, 5);
        meta.acceleration = Acceleration::Baku;
        meta.admin.tiebreak_rules.win_points = Some(3.0);
        meta.admin.tiebreak_rules.draw_points = Some(1.5);
        let trf = pairing_trfx(&meta, &players, 2, &HashSet::new(), false).unwrap();
        assert!(trf.contains("BBW  3.0\r\n"));
        assert!(trf.contains("BBD  1.5\r\n"));
        assert!(trf.contains("  0002 w 1"));
        assert!(trf.contains("  0001 b 0"));
        let xxa = trf.lines().find(|line| line.starts_with("XXA")).unwrap();
        assert!(xxa.contains(" 3.0"), "acceleration uses win scale: {xxa}");
        assert!(xxa.contains(" 1.5"), "acceleration uses draw scale: {xxa}");
    }

    #[test]
    fn pairing_trfx_javafo_dialect_uses_xxs_and_exact_bye_codes() {
        let mut players: Vec<_> = (1..=5)
            .map(|id| player(id, id, 2600 - id * 100, 0.0))
            .collect();
        players[0]
            .games
            .push(bye_game(1, 0.5, crate::types::ByeType::PairingAllocated));
        players[1]
            .games
            .push(bye_game(1, 1.0, crate::types::ByeType::Requested));
        players[2]
            .games
            .push(bye_game(1, 0.5, crate::types::ByeType::Requested));
        players[3]
            .games
            .push(bye_game(1, 0.0, crate::types::ByeType::Requested));
        players[4].player.active = false;
        let meta = TournamentMeta::new("Dialect Cup", Format::Swiss, 3);
        let unavailable = HashSet::from([5]);
        let bbp = pairing_trfx(&meta, &players, 2, &unavailable, false).unwrap();
        let javafo = pairing_trfx(&meta, &players, 2, &unavailable, true).unwrap();

        assert!(bbp.contains("BBW  1.0\r\n"));
        assert!(!javafo.contains("BBW"));
        assert!(!javafo.contains("BBD"));
        assert!(!javafo.contains("BBU"));
        assert!(javafo.contains("XXS  W=1.0\r\n"));
        assert!(javafo.contains("XXS  D=0.5\r\n"));
        assert!(javafo.contains("XXS  PAB=1.0\r\n"));
        for (index, code) in [(1, 'U'), (2, 'F'), (3, 'H'), (4, 'Z')] {
            let name = format!("Player {index}");
            let bbp_line = bbp.lines().find(|line| line.contains(&name)).unwrap();
            let javafo_line = javafo.lines().find(|line| line.contains(&name)).unwrap();
            assert!(
                bbp_line.contains(&format!("  0000 - {code}")),
                "{name} bbp bye code: {bbp_line}"
            );
            assert!(
                javafo_line.contains(&format!("  0000 - {code}")),
                "{name} javafo bye code: {javafo_line}"
            );
        }
        let inactive = javafo
            .lines()
            .find(|line| line.contains("Player 5"))
            .unwrap();
        assert!(inactive.ends_with("  0000 - Z"), "{inactive}");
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
        )
        .unwrap();
        assert!(trf.contains("XXR 3"));
        assert!(trf.contains("XXC white1"));
        assert!(trf.contains("  0002 w 1"));
        assert!(trf.contains("  0001 b 0"));
        let b_line = trf.lines().find(|line| line.contains("Player 20")).unwrap();
        assert!(b_line.ends_with("  0000 - Z"));
    }

    #[test]
    fn coverage_validation_rejects_incomplete_or_unavailable_output() {
        let players = vec![
            player(10, 1, 2600, 0.0),
            player(20, 2, 2500, 0.0),
            player(30, 3, 2400, 0.0),
        ];
        let incomplete = vec![Pairing {
            round: 1,
            white_id: Some(10),
            black_id: Some(20),
            bye: false,
            bracket: None,
            group: None,
        }];
        let error = validate_pairing_coverage(&incomplete, &players, &HashSet::new())
            .unwrap_err()
            .to_string();
        assert!(error.contains("omitted available player 30"));

        let unavailable = HashSet::from([30]);
        validate_pairing_coverage(&incomplete, &players, &unavailable).unwrap();
        let wrong = vec![Pairing {
            round: 1,
            white_id: Some(10),
            black_id: Some(30),
            bye: false,
            bracket: None,
            group: None,
        }];
        let error = validate_pairing_coverage(&wrong, &players, &unavailable)
            .unwrap_err()
            .to_string();
        assert!(error.contains("already assigned player 30"));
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
