use std::collections::HashSet;
use swiss_core::admin;
use swiss_core::offline;
use swiss_core::pairing::{pair_round, round_robin};
use swiss_core::report::TournamentMeta;
use swiss_core::tiebreak::ordered_standings;
use swiss_core::types::{
    ByeType, Color, Format, GameRecord, GameResultKind, Player, TiebreakKey, TournamentPlayer,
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
    }
}

fn apply_pairing_results(players: &mut [TournamentPlayer], round: u32) {
    let pairs = pair_round(players, round);
    let mut seen_in_round = HashSet::new();
    for pair in &pairs {
        if pair.bye {
            let recipient = pair.white_id.expect("bye recipient");
            assert!(seen_in_round.insert(recipient), "duplicate bye/player use");
            let recipient_ix = players
                .iter()
                .position(|p| p.player.id == recipient)
                .expect("bye player");
            players[recipient_ix].games.push(GameRecord {
                round,
                opponent_id: -1,
                opponent_name: "BYE".to_string(),
                color: Color::White,
                points: 1.0,
                kind: GameResultKind::Played,
                bye_type: Some(ByeType::PairingAllocated),
                moves: None,
            });
            players[recipient_ix].points += 1.0;
            continue;
        }
        let white_id = pair.white_id.expect("white");
        let black_id = pair.black_id.expect("black");
        assert!(seen_in_round.insert(white_id), "white used twice");
        assert!(seen_in_round.insert(black_id), "black used twice");
        let white_ix = players
            .iter()
            .position(|p| p.player.id == white_id)
            .expect("white player");
        let black_ix = players
            .iter()
            .position(|p| p.player.id == black_id)
            .expect("black player");
        // Deterministic but varied results avoid pathological all-draw input.
        let white_points = match (white_id + black_id + i64::from(round)) % 4 {
            0 => 0.0,
            1 => 0.5,
            _ => 1.0,
        };
        let black_points = 1.0 - white_points;
        let white_record = record(round, &players[black_ix], Color::White, white_points);
        let black_record = record(round, &players[white_ix], Color::Black, black_points);
        players[white_ix].points += white_points;
        players[black_ix].points += black_points;
        players[white_ix].games.push(white_record);
        players[black_ix].games.push(black_record);
    }
}

#[test]
fn swiss_stress_256_players_7_rounds_has_valid_unique_pairings() {
    let mut players: Vec<_> = (1..=256).map(player).collect();
    let mut fixtures = HashSet::new();
    for round in 1..=7 {
        let pairs = pair_round(&players, round);
        assert_eq!(pairs.len(), 128, "round {round} pair count");
        for pair in &pairs {
            if pair.bye {
                continue;
            }
            let a = pair.white_id.expect("white");
            let b = pair.black_id.expect("black");
            let key = if a < b { (a, b) } else { (b, a) };
            assert!(
                fixtures.insert(key),
                "repeat fixture {key:?} generated in round {round}"
            );
        }
        apply_pairing_results(&mut players, round);
    }
    assert!(players.iter().all(|p| p.games.len() == 7));
}

#[test]
fn round_robin_stress_supports_150_round_calendar() {
    let players: Vec<_> = (1..=152).map(player).collect();
    let pairings = round_robin(&players, 150);
    assert_eq!(pairings.len(), 150 * 76);
    let mut fixtures = HashSet::new();
    let mut rounds = HashSet::new();
    for pair in pairings {
        rounds.insert(pair.round);
        let a = pair.white_id.expect("white");
        let b = pair.black_id.expect("black");
        let key = if a < b { (a, b) } else { (b, a) };
        assert!(fixtures.insert(key), "duplicate round-robin fixture");
    }
    assert_eq!(rounds.len(), 150);
}

fn completed_round_robin_players(count: i64, rounds: u32) -> Vec<TournamentPlayer> {
    let mut players: Vec<_> = (1..=count).map(player).collect();
    for pair in round_robin(&players, rounds) {
        if pair.bye {
            continue;
        }
        let white_id = pair.white_id.expect("white");
        let black_id = pair.black_id.expect("black");
        let white_ix = players
            .iter()
            .position(|p| p.player.id == white_id)
            .expect("white player");
        let black_ix = players
            .iter()
            .position(|p| p.player.id == black_id)
            .expect("black player");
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
    let players = completed_round_robin_players(64, 7);
    let meta = TournamentMeta::new("Stress", Format::RoundRobin, 7);
    let package = offline::encode_package(&meta, &players).expect("encode package");
    let decoded = offline::decode_package(&package).expect("decode package");
    assert_eq!(decoded.players.len(), 64);
    assert!(decoded.players.iter().all(|p| !p.games.is_empty()));

    for html in [
        admin::cross_table(&meta, &players),
        admin::round_robin_cross_table(&meta, &players),
        admin::category_prize_list(&meta, &players),
        admin::title_norm_report(&meta, &players),
    ] {
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("</html>"));
    }
}
