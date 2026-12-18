use swiss_core::report::TournamentMeta;
use swiss_core::types::TournamentPlayer;

#[derive(serde::Deserialize)]
struct PairingTrfxCase {
    meta: TournamentMeta,
    target_round: u32,
    unavailable_ids: std::collections::HashSet<i64>,
    players: Vec<TournamentPlayer>,
}

fn fixture_case() -> PairingTrfxCase {
    serde_json::from_str(include_str!("fixtures/pairing-trfx-case.json"))
        .expect("pairing TRF(x) fixture JSON must deserialize")
}

#[test]
fn pairing_input_matches_deterministic_golden() {
    let case = fixture_case();
    let first = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        false,
    )
    .unwrap();
    let second = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        false,
    )
    .unwrap();
    assert_eq!(first, second, "TRF(x) generation must be deterministic");
    assert_eq!(
        first,
        include_str!("fixtures/pairing-trfx-case.expected.trfx"),
        "regenerated TRF(x) differs from the byte-exact golden file"
    );
}

#[test]
fn pairing_input_is_accepted_as_coverage_complete_output_shape() {
    let case = fixture_case();
    let input = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        false,
    )
    .unwrap();
    assert!(input.contains("BBU  0.5\r\n"));
    assert!(input.contains("XXA    1  1.0  1.0  0.5 \r\n"));
    assert!(input.contains("  0000 - U"));
    assert!(input.contains("  0000 - F"));
    assert!(input.contains("  0000 - H"));
    assert!(input.contains("  0000 - Z"));
    assert!(input.ends_with("  0000 - Z\r\n"));

    // The same fixture was smoke-validated against bbpPairings v6 during
    // development. It produces four rows for seven available players:
    // 3 6 / 1 4 / 5 2 / 7 0. Keep that output shape as a parser regression.
    let starts = swiss_core::external_pairing::pairing_numbers(&case.players);
    let parsed = swiss_core::external_pairing::parse_pairing_output(
        "4\n3 6\n1 4\n5 2\n7 0\n",
        &starts,
        case.target_round,
    )
    .unwrap();
    assert_eq!(parsed.len(), 4);
    assert_eq!(parsed[0].white_id, Some(3));
    assert_eq!(parsed[0].black_id, Some(6));
    assert_eq!(parsed[3].white_id, Some(7));
    assert_eq!(parsed[3].black_id, None);
}

#[test]
fn manual_additional_points_are_rejected_before_exact_pairing() {
    let mut case = fixture_case();
    case.players[7].player.admin.additional_points = Some(0.5);
    let error = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        false,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("additional/free points"));
    assert!(error.contains("Indigo, Ivy"));
    assert!(error.contains("wrong score groups"));
}

#[test]
fn javafo_input_uses_documented_scoring_records_and_exact_bye_codes() {
    let case = fixture_case();
    let input = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        true,
    )
    .unwrap();
    assert!(!input.contains("BBW"));
    assert!(input.contains("XXS  W=1.0\r\n"));
    assert!(input.contains("XXS  D=0.5\r\n"));
    assert!(input.contains("XXS  PAB=0.5\r\n"));
    assert!(input.contains("  0000 - U"));
    assert!(input.contains("  0000 - F"));
    assert!(input.contains("  0000 - H"));
    assert!(input.contains("  0000 - Z"));
}

#[test]
fn baku_acceleration_rejects_scoring_scales_outside_the_fide_precondition() {
    let mut case = fixture_case();
    case.meta.admin.tiebreak_rules.win_points = Some(3.0);
    case.meta.admin.tiebreak_rules.draw_points = Some(1.0);
    let error = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        false,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("Baku acceleration requires"));
    assert!(error.contains("win=3"));
}

#[test]
fn rank_corrections_do_not_rewrite_fixed_initial_pairing_numbers() {
    let case = fixture_case();
    assert_eq!(case.players[7].player.admin.rank_correction, Some(1));
    let input = swiss_core::external_pairing::pairing_trfx(
        &case.meta,
        &case.players,
        case.target_round,
        &case.unavailable_ids,
        false,
    )
    .unwrap();
    let rows: Vec<&str> = input
        .lines()
        .filter(|line| line.starts_with("001 "))
        .collect();
    assert!(rows[7].starts_with("001    8"));
    assert!(rows[7].contains("Indigo, Ivy"));
}

#[test]
fn large_tournament_interchange_generation_is_complete_and_fast() {
    use std::time::Instant;
    use swiss_core::types::{Color, Format, GameRecord, GameResultKind, Player};

    let mut players: Vec<TournamentPlayer> = (1..=512)
        .map(|id| TournamentPlayer {
            player: Player {
                id,
                seed: Some(id),
                rating: Some(2700 - id),
                name: format!("Large {:04}", id),
                ..Default::default()
            },
            points: 0.0,
            games: Vec::new(),
        })
        .collect();
    for round in 1..=8 {
        for index in 0..256 {
            let white = index * 2;
            let black = white + 1;
            let white_points = match (index + round as usize) % 4 {
                0 => 0.0,
                1 => 0.5,
                _ => 1.0,
            };
            let black_points = 1.0 - white_points;
            for (side, opponent, color, points) in [
                (white, black, Color::White, white_points),
                (black, white, Color::Black, black_points),
            ] {
                let opponent_id = players[opponent].player.id;
                let opponent_name = players[opponent].player.name.clone();
                players[side].games.push(GameRecord {
                    round,
                    opponent_id,
                    opponent_name,
                    color,
                    points,
                    kind: GameResultKind::Played,
                    bye_type: None,
                    moves: None,
                    board_games: Vec::new(),
                });
            }
        }
    }
    let meta = TournamentMeta::new("Large Exact Open", Format::Swiss, 9);

    let started = Instant::now();
    let input = swiss_core::external_pairing::pairing_trfx(
        &meta,
        &players,
        9,
        &std::collections::HashSet::new(),
        false,
    )
    .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(
        input.matches("\n001 ").count() + usize::from(input.starts_with("001 ")),
        512
    );
    assert!(input.contains("XXR 9\r\n"));
    assert!(
        elapsed.as_secs() < 3,
        "512-player TRF(x) generation regressed badly: {elapsed:?}"
    );
}
