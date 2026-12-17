use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use swiss_core::admin;
use swiss_core::db::Store;
use swiss_core::offline;
use swiss_core::pairing::{pair_round, pair_round_with_options, round_robin, PairingOptions};
use swiss_core::report::TournamentMeta;
use swiss_core::tiebreak::{ordered_standings, ordered_standings_with_context};
use swiss_core::types::{
    ByeType, Color, Format, GameRecord, GameResultKind, Pairing, Player, TiebreakContext,
    TiebreakKey, TiebreakRules, TournamentPlayer,
};

fn player(id: i64) -> TournamentPlayer {
    TournamentPlayer {
        player: Player {
            id,
            seed: Some(id),
            rating: Some(2600 - id),
            name: format!("Player {id:04}"),
            ..Default::default()
        },
        points: 0.0,
        games: Vec::new(),
    }
}

fn team(id: i64) -> TournamentPlayer {
    let mut team = player(id);
    team.player.name = format!("Team {id:04}");
    team.player.club = Some(format!("Club {id:04}"));
    team.player.admin.team_number = Some(id as u32);
    team
}

fn record(round: u32, opponent: &TournamentPlayer, color: Color, points: f64) -> GameRecord {
    GameRecord {
        round,
        opponent_id: opponent.player.id,
        opponent_name: opponent.player.name.clone(),
        color,
        points,
        kind: GameResultKind::Played,
        bye_type: None,
        moves: Some("1. e4 e5 2. Nf3 Nc6".to_string()),
        board_games: Vec::new(),
    }
}

fn positions(players: &[TournamentPlayer]) -> HashMap<i64, usize> {
    players
        .iter()
        .enumerate()
        .map(|(index, player)| (player.player.id, index))
        .collect()
}

fn deterministic_white_points(white: i64, black: i64, round: u32, win_points: f64) -> f64 {
    // A splitmix-style finalizer gives varied deterministic results without
    // correlating results with seating order as a simple modular expression would.
    let mut hash = (white as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (black as u64).wrapping_mul(0xbf58476d1ce4e5b9)
        ^ u64::from(round).wrapping_mul(0x94d049bb133111eb);
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(0x2545f4914f6cdd1d);
    match hash % 8 {
        0 | 1 => 0.0,
        2 => win_points / 2.0,
        _ => win_points,
    }
}

fn apply_pairing_results_with_scale(
    players: &mut [TournamentPlayer],
    pairs: &[Pairing],
    round: u32,
    win_points: f64,
) {
    let position = positions(players);
    for pair in pairs {
        if pair.bye {
            let recipient = pair.white_id.expect("bye recipient");
            let recipient_ix = position[&recipient];
            players[recipient_ix].games.push(GameRecord {
                round,
                opponent_id: -1,
                opponent_name: "BYE".to_string(),
                color: Color::White,
                points: win_points,
                kind: GameResultKind::Played,
                bye_type: Some(ByeType::PairingAllocated),
                moves: None,
                board_games: Vec::new(),
            });
            players[recipient_ix].points += win_points;
            continue;
        }
        let white_id = pair.white_id.expect("white");
        let black_id = pair.black_id.expect("black");
        let white_ix = position[&white_id];
        let black_ix = position[&black_id];
        let white_points = deterministic_white_points(white_id, black_id, round, win_points);
        let black_points = win_points - white_points;
        let white_record = record(round, &players[black_ix], Color::White, white_points);
        let black_record = record(round, &players[white_ix], Color::Black, black_points);
        players[white_ix].points += white_points;
        players[black_ix].points += black_points;
        players[white_ix].games.push(white_record);
        players[black_ix].games.push(black_record);
    }
}

fn apply_pairing_results(players: &mut [TournamentPlayer], pairs: &[Pairing], round: u32) {
    apply_pairing_results_with_scale(players, pairs, round, 1.0);
}

fn real_games(player: &TournamentPlayer) -> impl Iterator<Item = &GameRecord> {
    player
        .games
        .iter()
        .filter(|game| game.opponent_id >= 0 && game.kind == GameResultKind::Played)
}

fn absolute_color_preference(player: &TournamentPlayer) -> Option<Color> {
    let mut diff = 0_i64;
    let mut last = None;
    let mut previous = None;
    for game in real_games(player) {
        diff += match game.color {
            Color::White => 1,
            Color::Black => -1,
        };
        previous = last;
        last = Some(game.color);
    }
    let last = last?;
    if diff.abs() > 1 || previous == Some(last) {
        Some(if previous == Some(last) {
            last.other()
        } else if diff > 0 {
            Color::Black
        } else {
            Color::White
        })
    } else {
        None
    }
}

#[derive(Default)]
struct PairingValidation {
    max_score_gap: f64,
    absolute_orientation_errors: usize,
}

fn validate_swiss_pairs(
    players: &[TournamentPlayer],
    pairs: &[Pairing],
    round: u32,
    fixtures: &mut HashSet<(i64, i64)>,
    bye_recipients: &mut HashSet<i64>,
) -> PairingValidation {
    let by_id: HashMap<i64, &TournamentPlayer> = players
        .iter()
        .map(|player| (player.player.id, player))
        .collect();
    let active: HashSet<i64> = players
        .iter()
        .filter(|player| player.player.active)
        .map(|player| player.player.id)
        .collect();
    let mut seen = HashSet::new();
    let mut bye_count = 0usize;
    let mut validation = PairingValidation::default();

    for pair in pairs {
        assert_eq!(pair.round, round, "pairing round mismatch");
        if pair.bye {
            assert_eq!(pair.black_id, None, "bye must not have a black player");
            let recipient = pair.white_id.expect("bye recipient");
            assert!(active.contains(&recipient), "inactive player received bye");
            assert!(seen.insert(recipient), "bye recipient paired twice");
            let fresh_bye_recipient_exists = players
                .iter()
                .any(|player| player.player.active && !bye_recipients.contains(&player.player.id));
            if fresh_bye_recipient_exists {
                assert!(
                    bye_recipients.insert(recipient),
                    "pairing-allocated bye repeated for player {recipient} while fresh recipients exist"
                );
            } else {
                bye_recipients.insert(recipient);
            }
            bye_count += 1;
            continue;
        }

        let white_id = pair.white_id.expect("white");
        let black_id = pair.black_id.expect("black");
        assert_ne!(white_id, black_id, "player paired with themselves");
        assert!(active.contains(&white_id), "inactive white player paired");
        assert!(active.contains(&black_id), "inactive black player paired");
        assert!(seen.insert(white_id), "white player paired twice");
        assert!(seen.insert(black_id), "black player paired twice");
        let key = if white_id < black_id {
            (white_id, black_id)
        } else {
            (black_id, white_id)
        };
        assert!(
            fixtures.insert(key),
            "repeat fixture {key:?} generated in round {round}"
        );

        let white = by_id[&white_id];
        let black = by_id[&black_id];
        validation.max_score_gap = validation
            .max_score_gap
            .max((white.points - black.points).abs());
        let white_absolute = absolute_color_preference(white);
        let black_absolute = absolute_color_preference(black);
        if !(white_absolute.is_some() && white_absolute == black_absolute) {
            // When only one side has an absolute colour requirement (or the
            // absolute requirements are complementary), orientation must not
            // be inverted. Shared same-colour absolute conflicts are exempted
            // here because no orientation can satisfy both players.
            if white_absolute == Some(Color::Black) {
                validation.absolute_orientation_errors += 1;
            }
            if black_absolute == Some(Color::White) {
                validation.absolute_orientation_errors += 1;
            }
        }
    }

    assert_eq!(
        seen, active,
        "round {round} did not pair every active player exactly once"
    );
    assert_eq!(
        bye_count,
        active.len() % 2,
        "round {round} assigned the wrong number of pairing byes"
    );
    validation
}

fn color_history_summary(players: &[TournamentPlayer]) -> (i64, f64, usize) {
    let mut max_difference = 0_i64;
    let mut difference_sum = 0_i64;
    let mut players_with_three_same = 0usize;
    for player in players {
        let mut difference = 0_i64;
        let mut run = 0usize;
        let mut last = None;
        let mut has_three_same = false;
        for game in real_games(player) {
            difference += match game.color {
                Color::White => 1,
                Color::Black => -1,
            };
            if Some(game.color) == last {
                run += 1;
            } else {
                run = 1;
                last = Some(game.color);
            }
            has_three_same |= run >= 3;
        }
        max_difference = max_difference.max(difference.abs());
        difference_sum += difference.abs();
        players_with_three_same += usize::from(has_three_same);
    }
    (
        max_difference,
        difference_sum as f64 / players.len().max(1) as f64,
        players_with_three_same,
    )
}

fn deactivate(players: &mut [TournamentPlayer], ids: &[i64], withdrawn_round: u32) {
    for player in players {
        if ids.contains(&player.player.id) {
            player.player.active = false;
            player.player.withdrawn_round = Some(withdrawn_round);
        }
    }
}

#[test]
fn swiss_scale_2000_players_23_rounds_validates_pairing_invariants() {
    let mut players: Vec<_> = (1..=2000).map(player).collect();
    let mut fixtures = HashSet::new();
    let mut bye_recipients = HashSet::new();
    let mut max_score_gap = 0.0_f64;
    let pairing_started = Instant::now();

    for round in 1..=23 {
        let pairs = pair_round(&players, round);
        let validation =
            validate_swiss_pairs(&players, &pairs, round, &mut fixtures, &mut bye_recipients);
        max_score_gap = max_score_gap.max(validation.max_score_gap);
        assert_eq!(
            validation.absolute_orientation_errors, 0,
            "round {round} inverted a non-conflicting absolute colour preference"
        );
        let active_count = players.iter().filter(|player| player.player.active).count();
        assert_eq!(pairs.len(), active_count.div_ceil(2));
        apply_pairing_results(&mut players, &pairs, round);
        if round == 5 {
            deactivate(&mut players, &[1501, 1502, 1503, 1504, 1505], 6);
        }
        if round == 11 {
            deactivate(&mut players, &[1601, 1602, 1603, 1604], 12);
        }
    }
    let pairing_elapsed = pairing_started.elapsed();

    assert!(
        max_score_gap <= 1.0,
        "score-group consistency regressed: maximum pairing score gap {max_score_gap}"
    );
    let (max_color_difference, mean_color_difference, players_with_three_same) =
        color_history_summary(&players);
    assert!(
        max_color_difference <= 6,
        "pathological colour imbalance: maximum difference {max_color_difference}"
    );
    assert!(
        mean_color_difference <= 2.0,
        "systematic colour imbalance: mean difference {mean_color_difference}"
    );
    assert!(
        players_with_three_same < players.len() / 5,
        "too many participants received the same colour three times consecutively: {players_with_three_same}"
    );
    assert!(
        players
            .iter()
            .filter(|player| player.player.active)
            .all(|player| real_games(player).count() + 1 >= 23),
        "active participants are missing game history rows"
    );
    assert!(
        pairing_elapsed < Duration::from_secs(12),
        "2,000-player/23-round pairing generation regression: {pairing_elapsed:?}"
    );

    let standings_started = Instant::now();
    let standings = ordered_standings_with_context(
        &players,
        &[
            TiebreakKey::Points,
            TiebreakKey::Buchholz,
            TiebreakKey::BuchholzCut1,
            TiebreakKey::SonnebornBerger,
            TiebreakKey::ProgressiveScore,
            TiebreakKey::Rating,
        ],
        TiebreakContext::individual(23, 23, TiebreakRules::default()),
    );
    let standings_elapsed = standings_started.elapsed();
    assert_eq!(standings.len(), 2000);
    assert!(standings.windows(2).all(|w| w[0].rank < w[1].rank));
    assert!(
        standings_elapsed < Duration::from_secs(4),
        "large standings/tie-break recalculation regression: {standings_elapsed:?}"
    );
    eprintln!(
        "scale-2000: pairing={pairing_elapsed:?} standings={standings_elapsed:?} max_score_gap={max_score_gap} max_color_diff={max_color_difference} mean_color_diff={mean_color_difference:.2}"
    );
}

#[test]
fn swiss_stress_256_players_7_rounds_has_valid_unique_pairings() {
    let mut players: Vec<_> = (1..=256).map(player).collect();
    let mut fixtures = HashSet::new();
    let mut bye_recipients = HashSet::new();
    for round in 1..=7 {
        let pairs = pair_round(&players, round);
        assert_eq!(pairs.len(), 128, "round {round} pair count");
        let validation =
            validate_swiss_pairs(&players, &pairs, round, &mut fixtures, &mut bye_recipients);
        assert_eq!(validation.absolute_orientation_errors, 0);
        apply_pairing_results(&mut players, &pairs, round);
    }
    assert!(players.iter().all(|p| p.games.len() == 7));
}

fn validate_roster_structures(team_count: i64, boards: u32) -> Vec<TournamentPlayer> {
    let mut roster = Vec::new();
    for team_id in 1..=team_count {
        for board in 1..=boards {
            let id = team_id * 1000 + i64::from(board);
            let mut member = player(id);
            member.player.name = format!("Team {team_id:04} Board {board}");
            member.player.admin.team_number = Some(team_id as u32);
            member.player.admin.board_number = Some(board);
            roster.push(member);
        }
    }
    roster
}

#[test]
fn large_team_swiss_event_validates_pairings_and_board_structures() {
    const TEAM_COUNT: i64 = 256;
    const BOARDS: u32 = 8;
    const ROUNDS: u32 = 12;
    let roster = validate_roster_structures(TEAM_COUNT, BOARDS);
    let roster_teams: HashSet<i64> = roster
        .iter()
        .filter_map(|member| member.player.admin.team_number.map(i64::from))
        .collect();
    assert_eq!(roster_teams.len(), TEAM_COUNT as usize);
    let validation_html = admin::team_validation_report(
        &TournamentMeta::new("Team stress", Format::TeamSwiss, ROUNDS),
        &roster,
    );
    assert!(validation_html.contains("Board test passed"));

    let mut teams: Vec<_> = (1..=TEAM_COUNT).map(team).collect();
    let mut fixtures = HashSet::new();
    let mut bye_recipients = HashSet::new();
    let options = PairingOptions {
        total_rounds: ROUNDS,
        win_points: 2.0,
        ..Default::default()
    };
    for round in 1..=ROUNDS {
        let pairs = pair_round_with_options(&teams, round, options);
        let validation =
            validate_swiss_pairs(&teams, &pairs, round, &mut fixtures, &mut bye_recipients);
        assert_eq!(validation.absolute_orientation_errors, 0);
        assert!(
            validation.max_score_gap <= 2.0,
            "team match score gap exceeds one match-point score step in round {round}: {}",
            validation.max_score_gap
        );
        for pair in &pairs {
            if pair.bye {
                continue;
            }
            let white = pair.white_id.expect("white");
            let black = pair.black_id.expect("black");
            assert!(roster_teams.contains(&white));
            assert!(roster_teams.contains(&black));
        }
        apply_pairing_results_with_scale(&mut teams, &pairs, round, 2.0);
    }

    let standings = ordered_standings_with_context(
        &teams,
        &[TiebreakKey::Points, TiebreakKey::SonnebornBerger],
        TiebreakContext::team_match_points(ROUNDS, ROUNDS, TiebreakRules::default()),
    );
    assert_eq!(standings.len(), TEAM_COUNT as usize);
    assert!(standings.windows(2).all(|w| w[0].rank < w[1].rank));
    assert!(teams.iter().all(|team| team.points <= 2.0 * ROUNDS as f64));
}

#[test]
fn round_robin_stress_supports_150_round_calendar() {
    let players: Vec<_> = (1..=152).map(player).collect();
    let pairings = round_robin(&players, 150);
    assert_eq!(pairings.len(), 150 * 76);
    let mut fixtures = HashSet::new();
    let mut rounds: HashMap<u32, HashSet<i64>> = HashMap::new();
    for pair in pairings {
        let round_players = rounds.entry(pair.round).or_default();
        let a = pair.white_id.expect("white");
        let b = pair.black_id.expect("black");
        assert_ne!(a, b, "round-robin player paired with themselves");
        assert!(
            round_players.insert(a),
            "white player appears twice in round"
        );
        assert!(
            round_players.insert(b),
            "black player appears twice in round"
        );
        let key = if a < b { (a, b) } else { (b, a) };
        assert!(fixtures.insert(key), "duplicate round-robin fixture");
    }
    assert_eq!(rounds.len(), 150);
    assert!(
        rounds
            .values()
            .all(|round_players| round_players.len() == 152),
        "every even round-robin round must cover every active player exactly once"
    );
}

fn completed_round_robin_players(count: i64, rounds: u32) -> Vec<TournamentPlayer> {
    let mut players: Vec<_> = (1..=count).map(player).collect();
    let position = positions(&players);
    for pair in round_robin(&players, rounds) {
        if pair.bye {
            continue;
        }
        let white_id = pair.white_id.expect("white");
        let black_id = pair.black_id.expect("black");
        let white_ix = position[&white_id];
        let black_ix = position[&black_id];
        let white_points = if (white_id + black_id) % 5 == 0 {
            0.5
        } else {
            1.0
        };
        let black_points = 1.0 - white_points;
        let white_record = record(pair.round, &players[black_ix], Color::White, white_points);
        let black_record = record(pair.round, &players[white_ix], Color::Black, black_points);
        players[white_ix].points += white_points;
        players[black_ix].points += black_points;
        players[white_ix].games.push(white_record);
        players[black_ix].games.push(black_record);
    }
    players
}

#[test]
fn configurable_tiebreaks_scale_to_large_completed_events() {
    // 152 players × 20 rounds exercises the cached implementation without
    // turning the debug test suite into a benchmark. The same code path is
    // deliberately linear in total games rather than cubic in player count.
    let players = completed_round_robin_players(152, 20);
    let standings = ordered_standings(
        &players,
        &[
            TiebreakKey::Points,
            TiebreakKey::Buchholz,
            TiebreakKey::BuchholzCut1,
            TiebreakKey::MedianBuchholz,
            TiebreakKey::SonnebornBerger,
            TiebreakKey::AverageOpponentBuchholz,
            TiebreakKey::ProgressiveScore,
            TiebreakKey::DirectEncounter,
            TiebreakKey::Wins,
            TiebreakKey::WinsWithBlack,
            TiebreakKey::GamesWithBlack,
            TiebreakKey::Rating,
            TiebreakKey::AverageOpponentRating,
            TiebreakKey::PerformanceRating,
        ],
    );
    assert_eq!(standings.len(), 152);
    assert!(standings.iter().all(|s| s.tiebreak_values.len() == 14));
    assert!(standings.windows(2).all(|w| w[0].rank < w[1].rank));
}

#[test]
fn large_offline_package_and_admin_reports_remain_well_formed() {
    let players = completed_round_robin_players(256, 7);
    let meta = TournamentMeta::new("Stress", Format::RoundRobin, 7);

    let offline_started = Instant::now();
    let package = offline::encode_package(&meta, &players).expect("encode package");
    let package_size = package.len();
    let decoded = offline::decode_package(&package).expect("decode package");
    let offline_elapsed = offline_started.elapsed();
    assert_eq!(decoded.players.len(), 256);
    assert!(decoded.players.iter().all(|p| !p.games.is_empty()));
    assert!(
        package_size > 100_000,
        "large package sanity check failed: {package_size} bytes"
    );
    assert!(
        package_size < 2_000_000,
        "offline package size regression: {package_size} bytes"
    );
    assert!(
        offline_elapsed < Duration::from_secs(2),
        "offline export/import regression: {offline_elapsed:?}"
    );

    let reports_started = Instant::now();
    let reports = [
        admin::cross_table(&meta, &players),
        admin::round_robin_cross_table(&meta, &players),
        admin::pairing_list(&meta, &players, 7),
        admin::result_list(&meta, &players, 7),
        admin::category_prize_list(&meta, &players),
        admin::title_norm_report(&meta, &players),
    ];
    let reports_elapsed = reports_started.elapsed();
    for html in reports {
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("</html>"));
    }
    assert!(
        reports_elapsed < Duration::from_secs(2),
        "administrative report generation regression: {reports_elapsed:?}"
    );
    eprintln!(
        "reports/offline: package_size={package_size} offline={offline_elapsed:?} reports={reports_elapsed:?}"
    );
}

fn temp_store_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "open-swiss-stress-{name}-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ))
}

#[test]
fn sqlite_result_entry_and_standings_recalculation_scale_predictably() {
    let path = temp_store_path("result-entry");
    let store = Store::open(path.to_str().expect("utf8 path")).expect("open store");
    let meta = TournamentMeta::new("Result entry stress", Format::Swiss, 7);
    let tournament = store
        .create_tournament_with_meta(&meta, Format::Swiss, 7, 4, false, 1)
        .expect("create tournament");
    for seed in 1..=256 {
        store
            .add_player_record(
                tournament,
                &Player {
                    name: format!("Result Player {seed:04}"),
                    seed: Some(seed),
                    rating: Some(2600 - seed),
                    ..Default::default()
                },
            )
            .expect("add player");
    }

    let mut pairing_elapsed = Duration::ZERO;
    let mut result_elapsed = Duration::ZERO;
    let mut standings_elapsed = Duration::ZERO;
    for round in 1..=7 {
        let started = Instant::now();
        let pairs = store.pair_round(tournament, round).expect("pair round");
        pairing_elapsed += started.elapsed();

        let names: HashMap<i64, String> = store
            .players(tournament)
            .expect("players")
            .into_iter()
            .map(|player| (player.id, player.name))
            .collect();
        let started = Instant::now();
        for pair in pairs.iter().filter(|pair| !pair.bye) {
            let white = pair.white_id.expect("white");
            let black = pair.black_id.expect("black");
            let score = deterministic_white_points(white, black, round, 1.0);
            store
                .record_result(tournament, round, &names[&white], &names[&black], score)
                .expect("record result");
        }
        result_elapsed += started.elapsed();

        let started = Instant::now();
        let standings = store.standings(tournament).expect("standings");
        standings_elapsed += started.elapsed();
        assert_eq!(standings.len(), 256);
    }

    assert!(
        pairing_elapsed < Duration::from_secs(2),
        "SQLite pairing generation regression: {pairing_elapsed:?}"
    );
    assert!(
        result_elapsed < Duration::from_secs(2),
        "SQLite result-entry regression: {result_elapsed:?}"
    );
    assert!(
        standings_elapsed < Duration::from_secs(2),
        "SQLite standings recalculation regression: {standings_elapsed:?}"
    );
    eprintln!(
        "sqlite-scale: pairing={pairing_elapsed:?} results={result_elapsed:?} standings={standings_elapsed:?}"
    );

    drop(store);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
}
