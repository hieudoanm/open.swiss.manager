use swiss_core::report::{self, TournamentMeta};
use swiss_core::team;
use swiss_core::types::{
    Color, Format, GameRecord, GameResultKind, Player, TeamBoardGame, TeamPlayer, TournamentPlayer,
};

fn roster_player(id: &str, name: &str, board: u32, rating: i64) -> TeamPlayer {
    TeamPlayer {
        id: id.to_string(),
        name: name.to_string(),
        rating: Some(rating),
        birth_date: Some("1990-01-01".to_string()),
        federation: Some("GER".to_string()),
        board_number: Some(board),
        ..Default::default()
    }
}

fn team(id: i64, name: &str, prefix: &str, ratings: [i64; 2]) -> TournamentPlayer {
    TournamentPlayer {
        player: Player {
            id,
            name: name.to_string(),
            seed: Some(id),
            admin: swiss_core::types::PlayerAdmin {
                roster: vec![
                    roster_player(&format!("{prefix}1"), &format!("{name} One"), 1, ratings[0]),
                    roster_player(&format!("{prefix}2"), &format!("{name} Two"), 2, ratings[1]),
                ],
                ..Default::default()
            },
            ..Default::default()
        },
        points: 0.0,
        games: Vec::new(),
    }
}

fn board(
    board: u32,
    white: &str,
    black: &str,
    white_points: f64,
    black_points: f64,
) -> TeamBoardGame {
    TeamBoardGame {
        board,
        white_player_id: white.to_string(),
        black_player_id: black.to_string(),
        white_player_name: String::new(),
        black_player_name: String::new(),
        white_points,
        black_points,
        kind: GameResultKind::Played,
        moves: None,
    }
}

fn attach_match(
    first: &mut TournamentPlayer,
    second: &mut TournamentPlayer,
    boards: Vec<TeamBoardGame>,
) {
    let (first_points, second_points) = team::team_board_totals(&boards);
    first.points += first_points;
    second.points += second_points;
    first.games.push(GameRecord {
        round: 1,
        opponent_id: second.player.id,
        opponent_name: second.player.name.clone(),
        color: Color::White,
        points: first_points,
        kind: GameResultKind::Played,
        bye_type: None,
        moves: None,
        board_games: boards.clone(),
    });
    second.games.push(GameRecord {
        round: 1,
        opponent_id: first.player.id,
        opponent_name: first.player.name.clone(),
        color: Color::Black,
        points: second_points,
        kind: GameResultKind::Played,
        bye_type: None,
        moves: None,
        board_games: boards,
    });
}

#[test]
fn structured_roster_validation_catches_identity_board_and_order_problems() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    a.player.admin.roster[1].id = a.player.admin.roster[0].id.clone();
    let problems = team::validate_roster("Alpha", &a.player.admin.roster, Some(2), false);
    assert!(problems
        .iter()
        .any(|p| p.contains("duplicate roster player id")));

    let mut ordered = team(1, "Alpha", "a", [2200, 2400]);
    let problems = team::validate_roster("Alpha", &ordered.player.admin.roster, Some(2), true);
    assert!(problems.iter().any(|p| p.contains("board-order violation")));
    ordered.player.admin.roster[0].rating = Some(2500);
    assert!(
        team::validate_roster("Alpha", &ordered.player.admin.roster, Some(2), true,).is_empty()
    );
}

#[test]
fn inactive_substitutes_may_share_a_board_with_active_replacements() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    a.player.admin.roster[0].active = false;
    a.player.admin.roster.push(TeamPlayer {
        id: "a1-sub".to_string(),
        name: "Alpha Substitute".to_string(),
        rating: Some(2380),
        board_number: Some(1),
        active: true,
        ..Default::default()
    });
    assert!(team::validate_roster("Alpha", &a.player.admin.roster, Some(2), true).is_empty());

    let b = team(2, "Beta", "b", [2350, 2250]);
    let replacement_sheet = vec![
        board(1, "a1-sub", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 0.5, 0.5),
    ];
    assert!(team::validate_board_match(
        &a.player,
        &b.player,
        &replacement_sheet,
        Some(2),
        true,
        Some((1.5, 0.5)),
    )
    .is_empty());
    let inactive_sheet = vec![
        board(1, "a1", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 0.5, 0.5),
    ];
    assert!(team::validate_board_match(
        &a.player,
        &b.player,
        &inactive_sheet,
        Some(2),
        false,
        None,
    )
    .iter()
    .any(|problem| problem.contains("inactive")));

    a.player.admin.roster[2].active = false;
    let problems = team::validate_roster("Alpha", &a.player.admin.roster, Some(2), false);
    assert!(problems
        .iter()
        .any(|problem| problem.contains("active roster has 1 players")));
}

#[test]
fn board_match_validation_uses_alternating_colors_and_independent_identities() {
    let a = team(1, "Alpha", "a", [2400, 2300]);
    let b = team(2, "Beta", "b", [2350, 2250]);
    let boards = vec![
        board(1, "a1", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 0.5, 0.5),
    ];
    assert!(team::validate_board_match(
        &a.player,
        &b.player,
        &boards,
        Some(2),
        true,
        Some((1.5, 0.5)),
    )
    .is_empty());
    assert_eq!(team::team_board_totals(&boards), (1.5, 0.5));

    let wrong_orientation = vec![
        board(1, "b1", "a1", 1.0, 0.0),
        board(2, "b2", "a2", 0.5, 0.5),
    ];
    let problems = team::validate_board_match(
        &a.player,
        &b.player,
        &wrong_orientation,
        Some(2),
        false,
        None,
    );
    assert!(problems.iter().any(|p| p.contains("does not belong")));

    let mut impossible_forfeit = board(1, "a1", "b1", 0.0, 1.0);
    impossible_forfeit.kind = GameResultKind::WhiteForfeitWin;
    let problems = team::validate_board_match(
        &a.player,
        &b.player,
        &[impossible_forfeit],
        Some(1),
        false,
        None,
    );
    assert!(problems
        .iter()
        .any(|p| p.contains("invalid reciprocal individual points")));

    let mismatched = vec![
        board(1, "a1", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 1.0, 0.0),
    ];
    let problems = team::validate_board_match(
        &a.player,
        &b.player,
        &mismatched,
        Some(2),
        false,
        Some((1.5, 0.5)),
    );
    assert!(problems
        .iter()
        .any(|p| p.contains("does not match entered team score")));
}

#[test]
fn board_level_materialization_produces_independent_player_histories() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    attach_match(
        &mut a,
        &mut b,
        vec![
            board(1, "a1", "b1", 1.0, 0.0),
            board(2, "b2", "a2", 0.0, 1.0),
        ],
    );
    let individuals = team::board_level_players(&[a, b]);
    assert_eq!(individuals.len(), 4);
    let a1 = individuals
        .iter()
        .find(|p| p.player.name == "Alpha One")
        .unwrap();
    let a2 = individuals
        .iter()
        .find(|p| p.player.name == "Alpha Two")
        .unwrap();
    assert_eq!(a1.points, 1.0);
    assert_eq!(a2.points, 1.0);
    assert_eq!(a1.games[0].color, Color::White);
    assert_eq!(a2.games[0].color, Color::Black);
    assert_eq!(a1.games[0].opponent_name, "Beta One");
    assert_eq!(a2.games[0].opponent_name, "Beta Two");
}

#[test]
fn roster_removal_does_not_erase_historical_board_results() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    let mut boards = vec![
        board(1, "a1", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 0.0, 1.0),
    ];
    boards[0].white_player_name = "Alpha One".to_string();
    boards[0].black_player_name = "Beta One".to_string();
    attach_match(&mut a, &mut b, boards);

    // Substituted/removed roster members are inactive historical identities,
    // not a reason to lose already recorded rating-relevant games.
    a.player.admin.roster.retain(|entry| entry.id != "a1");
    let individuals = team::board_level_players(&[a.clone(), b.clone()]);
    let historical = individuals
        .iter()
        .find(|player| player.player.name == "Alpha One")
        .expect("historical board player");
    assert!(!historical.player.active);
    assert_eq!(historical.points, 1.0);
    assert_eq!(historical.games.len(), 1);

    let rows = team::board_performance_rows(&[a, b]);
    assert!(rows
        .iter()
        .any(|row| row.player_name == "Alpha One" && row.score == 1.0));
}

#[test]
fn structured_team_reports_and_exports_use_board_players() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    let mut boards = vec![
        board(1, "a1", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 0.5, 0.5),
    ];
    boards[0].white_player_name = "Alpha One".to_string();
    boards[0].black_player_name = "Beta One".to_string();
    boards[0].moves = Some("1. e4 e5 2. Nf3 Nc6".to_string());
    attach_match(&mut a, &mut b, boards);
    let players = vec![a, b];
    let mut meta = TournamentMeta::new("Team Cup", Format::TeamSwiss, 1);
    meta.start_date = Some("2026-01-01".to_string());
    meta.end_date = Some("2026-01-01".to_string());
    meta.admin.board_count = Some(2);

    let composition = swiss_core::admin::team_composition(&meta, &players);
    assert!(composition.contains("Alpha One"));
    assert!(composition.contains("Beta Two"));
    assert!(!composition.contains("Team Alpha</a>"));

    let performance = swiss_core::admin::board_performance_list(&meta, &players);
    assert!(performance.contains("Alpha One"));
    assert!(performance.contains("Beta Two"));

    let norms = swiss_core::admin::title_norm_rows(&meta, &players);
    assert!(norms
        .iter()
        .any(|row| row.player == "Alpha One" && row.games == 1));
    assert!(!norms.iter().any(|row| row.player == "Alpha"));

    let pgn = report::pgn_export(&meta, &players);
    assert!(pgn.contains(r#"[White "Alpha One"]"#));
    assert!(pgn.contains(r#"[BlackTeam "Beta"]"#));
    assert!(pgn.contains("1. e4 e5 2. Nf3 Nc6 1-0"));

    let trf = report::trf16(&meta, &players, &[]);
    assert!(trf.contains("Alpha One"));
    assert!(trf.contains("Beta Two"));
    assert!(!trf
        .lines()
        .any(|line| line.starts_with("001 ") && line.contains("Alpha  ")));
    let start_numbers: Vec<String> = trf
        .lines()
        .filter(|line| line.starts_with("001 "))
        .map(|line| line[4..8].trim().to_string())
        .collect();
    assert_eq!(start_numbers.len(), 4);
    assert_eq!(
        start_numbers
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        4
    );

    let dwz = report::dwz_xml(&meta, &players).expect("DWZ team export");
    assert!(dwz.contains("<surname>One</surname>"));
    assert!(dwz.contains("<tournamentType>TW</tournamentType>"));
    assert!(!dwz.contains("<surname>Alpha</surname>"));
}

#[test]
fn team_composition_stats_follow_identity_when_substitutes_share_a_board() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    a.player.admin.roster[0].active = false;
    a.player.admin.roster.push(TeamPlayer {
        id: "a1-sub".to_string(),
        name: "Alpha Substitute".to_string(),
        rating: Some(2380),
        board_number: Some(1),
        active: true,
        ..Default::default()
    });
    attach_match(
        &mut a,
        &mut b,
        vec![
            board(1, "a1-sub", "b1", 1.0, 0.0),
            board(2, "b2", "a2", 0.5, 0.5),
        ],
    );
    let mut meta = TournamentMeta::new("Team Cup", Format::TeamSwiss, 1);
    meta.admin.board_count = Some(2);
    let composition = swiss_core::admin::team_composition(&meta, &[a, b]);
    let substitute_row = composition
        .lines()
        .flat_map(|line| line.split("</tr>"))
        .find(|row| row.contains("Alpha Substitute"))
        .expect("substitute row");
    assert!(substitute_row.contains("<td>1</td><td>1</td>"));
}

#[test]
fn equally_named_roster_players_keep_independent_statistics() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    a.player.admin.roster[1].name = "Alpha One".to_string();
    attach_match(
        &mut a,
        &mut b,
        vec![
            board(1, "a1", "b1", 1.0, 0.0),
            board(2, "b2", "a2", 0.5, 0.5),
        ],
    );
    assert!(team::validate_roster("Alpha", &a.player.admin.roster, Some(2), false).is_empty());
    let individuals = team::board_level_players(&[a.clone(), b.clone()]);
    let alpha_rows: Vec<_> = individuals
        .iter()
        .filter(|player| player.player.group.as_deref() == Some("Alpha"))
        .collect();
    assert_eq!(alpha_rows[0].points, 1.0);
    assert_eq!(alpha_rows[1].points, 0.5);

    let mut meta = TournamentMeta::new("Team Cup", Format::TeamSwiss, 1);
    meta.admin.board_count = Some(2);
    let composition = swiss_core::admin::team_composition(&meta, &[a, b]);
    let alpha_section = composition
        .split("<h2>Alpha</h2>")
        .nth(1)
        .and_then(|rest| rest.split("<h2>Beta</h2>").next())
        .expect("Alpha section");
    let rows: Vec<&str> = alpha_section.split("</tr>").skip(1).collect();
    assert!(rows[0].contains("<td>1</td><td>1</td>"));
    assert!(rows[1].contains("<td>0.5</td><td>1</td>"));
}

#[test]
fn board_performance_excludes_forfeits_but_histories_retain_them() {
    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    let mut forfeited = board(2, "b2", "a2", 0.0, 0.0);
    forfeited.kind = GameResultKind::DoubleForfeit;
    attach_match(
        &mut a,
        &mut b,
        vec![board(1, "a1", "b1", 1.0, 0.0), forfeited],
    );
    let individuals = team::board_level_players(&[a.clone(), b.clone()]);
    let a2 = individuals
        .iter()
        .find(|player| player.player.name == "Alpha Two")
        .expect("Alpha Two");
    assert_eq!(a2.games.len(), 1);
    assert_eq!(a2.games[0].kind, GameResultKind::DoubleForfeit);

    let rows = team::board_performance_rows(&[a, b]);
    let a1_row = rows
        .iter()
        .find(|row| row.player_name == "Alpha One")
        .expect("Alpha One performance row");
    let a2_row = rows
        .iter()
        .find(|row| row.player_name == "Alpha Two")
        .expect("Alpha Two performance row");
    assert_eq!(a1_row.played, 1);
    assert_eq!(a1_row.score, 1.0);
    assert_eq!(a2_row.played, 0);
    assert_eq!(a2_row.score, 0.0);
}

#[test]
fn ecf_team_export_uses_unique_pins_for_independent_board_players() {
    use swiss_core::report::EcfReportOptions;

    let mut a = team(1, "Alpha", "a", [2400, 2300]);
    let mut b = team(2, "Beta", "b", [2350, 2250]);
    for (team, codes) in [
        (&mut a, ["123456A", "123457B"]),
        (&mut b, ["123458C", "123459D"]),
    ] {
        for (entry, code) in team.player.admin.roster.iter_mut().zip(codes) {
            entry.national_id = Some(code.to_string());
        }
    }
    attach_match(
        &mut a,
        &mut b,
        vec![
            board(1, "a1", "b1", 1.0, 0.0),
            board(2, "b2", "a2", 0.5, 0.5),
        ],
    );
    let mut meta = TournamentMeta::new("Team Cup", Format::TeamSwiss, 1);
    meta.start_date = Some("2026-01-01".to_string());
    meta.end_date = Some("2026-01-01".to_string());
    meta.time_control = Some("90+30".to_string());
    let output = report::ecf_rating_file(
        &meta,
        &[a, b],
        &EcfReportOptions {
            event_code: "TEAM26".to_string(),
            results_officer: "Chief Arbiter".to_string(),
            results_officer_address: "chief@example.org".to_string(),
            treasurer: "Treasurer".to_string(),
            treasurer_address: "treasurer@example.org".to_string(),
            minutes_for_game: None,
            seconds_per_move: None,
        },
    )
    .expect("ECF team export");
    assert!(output.contains("#NAME=One, Alpha"));
    assert!(output.contains("#NAME=Two, Beta"));
    let pins: Vec<&str> = output
        .lines()
        .filter_map(|line| line.strip_prefix("#PIN="))
        .collect();
    assert_eq!(pins.len(), 4);
    assert_eq!(pins, vec!["1", "2", "3", "4"]);
    assert!(output.contains(
        "#PIN1=1
#PIN2=2"
    ));
    assert!(output.contains(
        "#PIN1=4
#PIN2=3"
    ));
}

#[test]
fn sqlite_persists_structured_rosters_and_board_results() {
    use std::time::{SystemTime, UNIX_EPOCH};
    use swiss_core::db::Store;

    let path = std::env::temp_dir().join(format!(
        "open-swiss-team-model-{}-{}.db",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let store = Store::open(path.to_str().expect("utf8 path")).expect("open store");
    let mut meta = TournamentMeta::new("SQLite Teams", Format::TeamSwiss, 1);
    meta.admin.board_count = Some(2);
    meta.admin.team_points = "gamepoints".to_string();
    let tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create tournament");

    for (name, prefix, ratings, seed) in [
        ("Alpha", "a", [2400, 2300], 1),
        ("Beta", "b", [2350, 2250], 2),
    ] {
        store
            .add_player_record(
                tid,
                &Player {
                    name: name.to_string(),
                    seed: Some(seed),
                    admin: swiss_core::types::PlayerAdmin {
                        roster: vec![
                            roster_player(
                                &format!("{prefix}1"),
                                &format!("{name} One"),
                                1,
                                ratings[0],
                            ),
                            roster_player(
                                &format!("{prefix}2"),
                                &format!("{name} Two"),
                                2,
                                ratings[1],
                            ),
                        ],
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
            .expect("add team");
    }
    store
        .set_pairing(tid, 1, "Alpha", "Beta")
        .expect("set pairing");
    let boards = vec![
        TeamBoardGame {
            moves: Some("1. e4 e5 2. Nf3 Nc6".to_string()),
            ..board(1, "a1", "b1", 1.0, 0.0)
        },
        board(2, "b2", "a2", 0.5, 0.5),
    ];
    store
        .record_result_with_kind_moves_points_and_boards(
            tid,
            1,
            "Alpha",
            "Beta",
            1.0,
            GameResultKind::Played,
            // The compact outcome is enough here: in a game-points team
            // tournament the validated sheet supplies the exact 1.5-0.5
            // aggregate that must be persisted.
            None,
            None,
            Some(&boards),
        )
        .expect("record board result");

    let players = store.tournament_players(tid).expect("players");
    let alpha = players.iter().find(|p| p.player.name == "Alpha").unwrap();
    assert_eq!(alpha.player.admin.roster.len(), 2);
    assert_eq!(alpha.player.admin.roster[0].id, "a1");
    assert_eq!(alpha.games[0].board_games.len(), 2);
    assert_eq!(alpha.games[0].points, 1.5);
    assert_eq!(
        alpha.games[0].board_games[0].moves.as_deref(),
        Some("1. e4 e5 2. Nf3 Nc6")
    );

    // A board sheet whose total contradicts the aggregate team score must not
    // replace the persisted good result.
    let bad = vec![
        board(1, "a1", "b1", 1.0, 0.0),
        board(2, "b2", "a2", 1.0, 0.0),
    ];
    assert!(store
        .record_result_with_kind_moves_points_and_boards(
            tid,
            1,
            "Alpha",
            "Beta",
            1.0,
            GameResultKind::Played,
            None,
            Some((1.5, 0.5)),
            Some(&bad),
        )
        .is_err());
    let players = store
        .tournament_players(tid)
        .expect("players after rejection");
    let alpha = players.iter().find(|p| p.player.name == "Alpha").unwrap();
    assert_eq!(alpha.games[0].points, 1.5);

    // Keeping the existing sheet is valid only while the aggregate correction
    // remains consistent with it; otherwise the caller must supply corrected
    // board results instead of silently creating contradictory history.
    assert!(store
        .record_result_with_kind_moves_points_and_boards(
            tid,
            1,
            "Alpha",
            "Beta",
            1.0,
            GameResultKind::Played,
            None,
            None,
            None,
        )
        .is_ok());
    let players = store
        .tournament_players(tid)
        .expect("players after aggregate-only correction");
    let alpha = players.iter().find(|p| p.player.name == "Alpha").unwrap();
    assert_eq!(alpha.games[0].points, 1.5);
    assert!(store
        .record_result_with_kind_moves_points_and_boards(
            tid,
            1,
            "Alpha",
            "Beta",
            1.0,
            GameResultKind::Played,
            None,
            Some((2.0, 0.0)),
            None,
        )
        .is_err());

    drop(store);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
}
