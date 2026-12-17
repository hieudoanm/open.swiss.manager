use std::time::{SystemTime, UNIX_EPOCH};
use swiss_core::db::Store;
use swiss_core::report::TournamentMeta;
use swiss_core::types::{
    Color, Format, GameRecord, GameResultKind, Player, RatingListEntry, TeamBoardGame,
    TiebreakRules, TournamentPlayer,
};

fn temp_store(name: &str) -> (Store, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "open-swiss-store-{name}-{}-{}.db",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    (
        Store::open(path.to_str().expect("utf8 path")).expect("open store"),
        path,
    )
}

fn add_player(store: &Store, tournament: i64, name: &str, seed: i64) {
    store
        .add_player_record(
            tournament,
            &Player {
                name: name.to_string(),
                seed: Some(seed),
                rating: Some(2000 - seed),
                ..Default::default()
            },
        )
        .expect("add player");
}

fn cleanup(store: Store, path: std::path::PathBuf) {
    drop(store);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
}

#[test]
fn team_matchpoints_scale_played_results_to_two_one_zero() {
    let (store, path) = temp_store("team-matchpoints");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 1);
    meta.admin.team_points = "matchpoints".to_string();
    let tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Team A", 1);
    add_player(&store, tid, "Team B", 2);
    store
        .set_pairing(tid, 1, "Team A", "Team B")
        .expect("set pairing");
    store
        .record_result(tid, 1, "Team A", "Team B", 1.0)
        .expect("record result");

    let players = store.tournament_players(tid).expect("players");
    let a = players.iter().find(|p| p.player.name == "Team A").unwrap();
    let b = players.iter().find(|p| p.player.name == "Team B").unwrap();
    assert_eq!(a.points, 2.0);
    assert_eq!(b.points, 0.0);
    assert_eq!(a.games[0].points, 2.0);
    assert_eq!(b.games[0].points, 0.0);
    cleanup(store, path);
}

#[test]
fn configured_scoring_scale_applies_to_recorded_match_results() {
    let (store, path) = temp_store("custom-scoring-scale");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 1);
    meta.admin.team_points = "matchpoints".to_string();
    meta.admin.tiebreak_rules = TiebreakRules {
        win_points: Some(3.0),
        draw_points: Some(1.0),
        ..Default::default()
    };
    let tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Team A", 1);
    add_player(&store, tid, "Team B", 2);
    store
        .set_pairing(tid, 1, "Team A", "Team B")
        .expect("set pairing");
    store
        .record_result(tid, 1, "Team A", "Team B", 1.0)
        .expect("record result");

    let players = store.tournament_players(tid).expect("players");
    let a = players.iter().find(|p| p.player.name == "Team A").unwrap();
    let b = players.iter().find(|p| p.player.name == "Team B").unwrap();
    assert_eq!(a.points, 3.0);
    assert_eq!(a.games[0].points, 3.0);
    assert_eq!(b.points, 0.0);
    let standings = store.standings(tid).expect("standings");
    assert_eq!(standings[0].points, 3.0);

    let draw_tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create drawn-match tournament");
    add_player(&store, draw_tid, "Team A", 1);
    add_player(&store, draw_tid, "Team B", 2);
    store
        .set_pairing(draw_tid, 1, "Team A", "Team B")
        .expect("set pairing");
    store
        .record_result(draw_tid, 1, "Team A", "Team B", 0.5)
        .expect("record draw");
    let players = store.tournament_players(draw_tid).expect("players");
    assert_eq!(
        players
            .iter()
            .map(|player| player.points)
            .collect::<Vec<_>>(),
        vec![1.0, 1.0],
        "asymmetric 3/1/0 scoring awards the configured draw to both sides"
    );
    cleanup(store, path);
}

#[test]
fn team_gamepoints_context_uses_board_count_for_unplayed_round_scale() {
    let (store, path) = temp_store("team-gamepoints-board-scale");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 2);
    meta.admin.team_points = "gamepoints".to_string();
    meta.admin.board_count = Some(4);
    let context = meta.tiebreak_context(2);
    assert_eq!(context.win_points, 4.0);
    assert_eq!(context.draw_points, 2.0);
    let tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 2, 4, false, 2)
        .expect("create tournament");
    assert_eq!(
        store
            .tournament_meta(tid)
            .expect("meta")
            .tiebreak_context(2)
            .win_points,
        4.0
    );
    cleanup(store, path);
}

#[test]
fn team_gamepoints_preserve_entered_result_scale() {
    let (store, path) = temp_store("team-gamepoints");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 1);
    meta.admin.team_points = "gamepoints".to_string();
    let tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Team A", 1);
    add_player(&store, tid, "Team B", 2);
    store
        .set_pairing(tid, 1, "Team A", "Team B")
        .expect("set pairing");
    store
        .record_result(tid, 1, "Team A", "Team B", 0.5)
        .expect("record result");

    let players = store.tournament_players(tid).expect("players");
    assert!(players
        .iter()
        .all(|p| (p.points - 0.5).abs() < f64::EPSILON));
    cleanup(store, path);
}

#[test]
fn explicit_team_gamepoints_are_preserved_for_both_sides() {
    let (store, path) = temp_store("explicit-team-gamepoints");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 1);
    meta.admin.team_points = "gamepoints".to_string();
    let tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Team A", 1);
    add_player(&store, tid, "Team B", 2);
    store
        .set_pairing(tid, 1, "Team A", "Team B")
        .expect("set pairing");
    store
        .record_result_with_kind_moves_and_points(
            tid,
            1,
            "Team A",
            "Team B",
            1.0,
            GameResultKind::Played,
            None,
            Some((4.5, 3.5)),
        )
        .expect("record aggregate result");

    let players = store.tournament_players(tid).expect("players");
    let a = players.iter().find(|p| p.player.name == "Team A").unwrap();
    let b = players.iter().find(|p| p.player.name == "Team B").unwrap();
    assert_eq!(a.points, 4.5);
    assert_eq!(b.points, 3.5);
    assert_eq!(a.games[0].points, 4.5);
    assert_eq!(b.games[0].points, 3.5);
    cleanup(store, path);
}

#[test]
fn configurable_team_and_individual_bye_points_are_preserved() {
    let (store, path) = temp_store("configured-byes");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 1);
    meta.admin.team_bye_points = 3.5;
    let team_tid = store
        .create_tournament_with_meta(&meta, Format::TeamSwiss, 1, 4, false, 2)
        .expect("create team tournament");
    add_player(&store, team_tid, "Team A", 1);
    store
        .assign_bye(team_tid, 1, "Team A", 3.5)
        .expect("assign team bye");
    let team_players = store.tournament_players(team_tid).expect("team players");
    assert_eq!(team_players[0].points, 3.5);
    assert_eq!(team_players[0].games[0].points, 3.5);

    let mut individual_meta = TournamentMeta::new("Individual", Format::Swiss, 1);
    individual_meta.admin.bye_points = 0.5;
    let individual_tid = store
        .create_tournament_with_meta(&individual_meta, Format::Swiss, 1, 4, false, 2)
        .expect("create individual tournament");
    add_player(&store, individual_tid, "Player", 1);
    store
        .assign_bye(individual_tid, 1, "Player", 0.5)
        .expect("assign individual bye");
    let individual_players = store
        .tournament_players(individual_tid)
        .expect("individual players");
    assert_eq!(individual_players[0].points, 0.5);
    assert_eq!(
        individual_players[0].games[0].kind,
        GameResultKind::Played,
        "half-point and zero-point byes must not look like forfeits"
    );
    cleanup(store, path);
}

#[test]
fn offline_import_preserves_team_game_point_scores_for_both_sides() {
    let (store, path) = temp_store("offline-team-gamepoints");
    let mut meta = TournamentMeta::new("Teams", Format::TeamSwiss, 1);
    meta.admin.team_points = "gamepoints".to_string();
    let boards = vec![TeamBoardGame {
        board: 1,
        white_player_id: "a1".to_string(),
        black_player_id: "b1".to_string(),
        white_player_name: "Alpha One".to_string(),
        black_player_name: "Beta One".to_string(),
        white_points: 1.0,
        black_points: 0.0,
        kind: GameResultKind::Played,
        moves: Some("1. e4 e5".to_string()),
    }];
    let players = vec![
        TournamentPlayer {
            player: Player {
                id: 1,
                name: "Team A".to_string(),
                ..Default::default()
            },
            points: 2.5,
            games: vec![GameRecord {
                round: 1,
                opponent_id: 2,
                opponent_name: "Team B".to_string(),
                color: Color::White,
                points: 2.5,
                kind: GameResultKind::Played,
                bye_type: None,
                moves: None,
                board_games: boards.clone(),
            }],
        },
        TournamentPlayer {
            player: Player {
                id: 2,
                name: "Team B".to_string(),
                ..Default::default()
            },
            points: 1.5,
            games: vec![GameRecord {
                round: 1,
                opponent_id: 1,
                opponent_name: "Team A".to_string(),
                color: Color::Black,
                points: 1.5,
                kind: GameResultKind::Played,
                bye_type: None,
                moves: None,
                board_games: boards,
            }],
        },
    ];
    let encoded = swiss_core::offline::encode_package(&meta, &players).expect("encode package");
    let package = swiss_core::offline::decode_package(&encoded).expect("decode package");
    let tid = store
        .import_offline_package(&package)
        .expect("import offline package");
    let imported = store.tournament_players(tid).expect("imported players");
    let a = imported.iter().find(|p| p.player.name == "Team A").unwrap();
    let b = imported.iter().find(|p| p.player.name == "Team B").unwrap();
    assert_eq!(a.games[0].points, 2.5);
    assert_eq!(b.games[0].points, 1.5);
    assert_eq!(a.points, 2.5);
    assert_eq!(b.points, 1.5);
    assert_eq!(a.games[0].board_games.len(), 1);
    assert_eq!(a.games[0].board_games[0].white_player_id, "a1");
    assert_eq!(a.games[0].board_games[0].moves.as_deref(), Some("1. e4 e5"));
    assert_eq!(b.games[0].board_games.len(), 1);
    let pairings = store.round_pairings(tid, 1).expect("round pairings");
    assert_eq!(pairings[0].2.as_deref(), Some("1-0"));
    cleanup(store, path);
}

#[test]
fn offline_import_preserves_schedule_creation_options() {
    let (store, path) = temp_store("offline-schedule-options");
    let meta = TournamentMeta::new("Groups", Format::GroupStage, 3);
    let players = vec![TournamentPlayer {
        player: Player {
            id: 1,
            name: "Player".to_string(),
            ..Default::default()
        },
        points: 0.0,
        games: vec![],
    }];
    let encoded = swiss_core::offline::encode_package_with_options(
        &meta,
        &players,
        Some(6),
        Some(true),
        Some(1),
    )
    .expect("encode package");
    let package = swiss_core::offline::decode_package(&encoded).expect("decode package");
    let tid = store
        .import_offline_package(&package)
        .expect("import offline package");
    assert_eq!(
        store.schedule_options(tid).expect("schedule options"),
        (6, true, 1)
    );
    cleanup(store, path);
}

#[test]
fn rating_list_versions_search_and_player_refresh_remain_isolated() {
    let (store, path) = temp_store("rating-list-versions");
    let tid = store
        .create_tournament("Rated", Format::Swiss, 1, 4, false, 2)
        .expect("create tournament");
    store
        .add_player_record(
            tid,
            &Player {
                name: "Alice".to_string(),
                seed: Some(1),
                rating: Some(2000),
                fide_id: Some(101),
                ..Default::default()
            },
        )
        .expect("add player");

    let entry = |rating| RatingListEntry {
        name: "Alice".to_string(),
        rating: Some(rating),
        fide_id: Some(101),
        federation: Some("ENG".to_string()),
        admin: swiss_core::types::PlayerAdmin {
            national_rating: Some(rating - 50),
            source: Some("TEST".to_string()),
            ..Default::default()
        },
        ..Default::default()
    };
    let january = store
        .create_rating_list("January", Some("test"), &[entry(2100)])
        .expect("create January list");
    let february = store
        .create_rating_list("February", Some("test"), &[entry(2200)])
        .expect("create February list");
    assert_ne!(january, february);
    assert_eq!(
        store
            .search_rating_entries("f101", None, 10)
            .expect("FIDE shorthand search")
            .len(),
        2,
        "the same person can coexist in immutable list versions"
    );
    assert_eq!(
        store
            .search_rating_entries_filtered("", None, Some(2150), None, 10)
            .expect("minimum rating search")
            .iter()
            .map(|entry| entry.rating)
            .collect::<Vec<_>>(),
        vec![Some(2200)]
    );
    assert_eq!(
        store
            .search_rating_entries_filtered("", None, None, Some(2150), 10)
            .expect("maximum rating search")
            .iter()
            .map(|entry| entry.rating)
            .collect::<Vec<_>>(),
        vec![Some(2100)]
    );

    assert_eq!(
        store
            .update_players_from_rating_list(tid, february)
            .expect("refresh from February"),
        1
    );
    let player = &store.players(tid).expect("players")[0];
    assert_eq!(player.rating, Some(2200));
    assert_eq!(player.admin.national_rating, Some(2150));

    assert_eq!(
        store
            .update_players_from_rating_list(tid, january)
            .expect("refresh from January"),
        1
    );
    let player = &store.players(tid).expect("players")[0];
    assert_eq!(player.rating, Some(2100));
    assert_eq!(player.admin.national_rating, Some(2050));
    cleanup(store, path);
}

#[test]
fn reincluding_player_preserves_first_withdrawal_round_as_tiebreak_history() {
    let (store, path) = temp_store("withdrawal-history");
    let meta = TournamentMeta::new("Withdrawals", Format::Swiss, 3);
    let tid = store
        .create_tournament_with_meta(&meta, Format::Swiss, 3, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Alice", 1);
    store
        .exclude_player(tid, "Alice", Some(2))
        .expect("withdraw Alice");
    store
        .continue_player(tid, "Alice")
        .expect("re-include Alice");
    let player = store
        .players(tid)
        .expect("players")
        .into_iter()
        .find(|player| player.name == "Alice")
        .unwrap();
    assert!(player.active);
    assert_eq!(player.withdrawn_round, Some(2));
    cleanup(store, path);
}

#[test]
fn standings_withdrawal_synthesis_stops_at_latest_entered_round_not_paired_round() {
    let (store, path) = temp_store("withdrawal-round-horizon");
    let meta = TournamentMeta::new("Withdrawals", Format::Swiss, 3);
    let tid = store
        .create_tournament_with_meta(&meta, Format::Swiss, 3, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Alice", 1);
    add_player(&store, tid, "Bob", 2);
    add_player(&store, tid, "Carol", 3);
    add_player(&store, tid, "Dave", 4);

    store.pair_round(tid, 1).expect("pair round one");
    store
        .record_result(tid, 1, "Alice", "Carol", 0.0)
        .expect("record Alice/Carol");
    store
        .record_result(tid, 1, "Dave", "Bob", 0.5)
        .expect("record Dave/Bob");
    store.pair_round(tid, 2).expect("pair round two");
    store
        .exclude_player(tid, "Carol", None)
        .expect("withdraw Carol");

    let standings = store.standings(tid).expect("standings");
    let alice = standings
        .iter()
        .find(|row| row.player.name == "Alice")
        .unwrap();
    // Round two has only been paired, not entered. Carol's post-withdrawal
    // zero-point bye must not yet be synthesized merely because the pairing
    // exists; her literal 1.0 is what Alice sees at the round-one horizon.
    assert_eq!(alice.buchholz, 1.0);
    cleanup(store, path);
}

#[test]
fn round_robin_default_tiebreaks_exclude_buchholz_family() {
    let (store, path) = temp_store("round-robin-defaults");
    let meta = TournamentMeta::new("Round robin", Format::RoundRobin, 3);
    let tid = store
        .create_tournament_with_meta(&meta, Format::RoundRobin, 3, 4, false, 1)
        .expect("create tournament");
    let stored = store.tournament_meta(tid).expect("stored meta");
    assert!(stored
        .admin
        .tiebreaks
        .iter()
        .all(|key| !key.is_buchholz_family()));
    assert_eq!(
        stored.admin.tiebreaks,
        swiss_core::types::default_round_robin_tiebreaks()
    );
    cleanup(store, path);
}

#[test]
fn stored_bye_type_distinguishes_pairing_allocated_and_requested_byes() {
    let (store, path) = temp_store("bye-types");
    let mut meta = TournamentMeta::new("Byes", Format::Swiss, 2);
    meta.admin.bye_points = 0.0;
    let tid = store
        .create_tournament_with_meta(&meta, Format::Swiss, 2, 4, false, 2)
        .expect("create tournament");
    add_player(&store, tid, "Alice", 1);
    add_player(&store, tid, "Bob", 2);
    add_player(&store, tid, "Carol", 3);
    store.pair_round(tid, 1).expect("pair round");
    let players = store.tournament_players(tid).expect("players");
    let automatic = players
        .iter()
        .flat_map(|player| player.games.iter())
        .find(|game| game.opponent_id < 0)
        .expect("automatic bye");
    assert_eq!(
        automatic.bye_type,
        Some(swiss_core::types::ByeType::PairingAllocated)
    );

    store
        .assign_bye(tid, 2, "Alice", 0.5)
        .expect("manual requested bye");
    let players = store.tournament_players(tid).expect("players");
    let manual = players
        .iter()
        .find(|player| player.player.name == "Alice")
        .and_then(|player| player.games.iter().find(|game| game.round == 2))
        .expect("manual bye");
    assert_eq!(manual.bye_type, Some(swiss_core::types::ByeType::Requested));
    cleanup(store, path);
}

#[test]
fn invalid_configured_scoring_scale_is_rejected_before_persistence() {
    let (store, path) = temp_store("invalid-scale");
    let mut meta = TournamentMeta::new("Invalid scale", Format::Swiss, 3);
    meta.admin.tiebreak_rules.win_points = Some(0.25);
    let error = store
        .create_tournament_with_meta(&meta, Format::Swiss, 3, 4, false, 1)
        .expect_err("0.25 win points are incompatible with the implicit 0.5 draw");
    assert!(error.to_string().contains("draw points"));

    meta.admin.tiebreak_rules.draw_points = Some(0.1);
    store
        .create_tournament_with_meta(&meta, Format::Swiss, 3, 4, false, 1)
        .expect("an explicitly compatible small scale is valid");
    cleanup(store, path);
}

#[test]
fn structured_prize_configuration_is_validated_and_persisted() {
    let (store, path) = temp_store("structured-prizes");
    let mut meta = TournamentMeta::new("Prizes", Format::Swiss, 1);
    meta.admin = serde_json::from_str(
        r#"{
            "prize_rules":{"one_prize_per_player":true,"redistribution":"share_among_tied"},
            "money_prizes":[{
                "name":"Best junior","amount":150.0,"currency":"EUR","priority":2,
                "series":"junior","tie_policy":"share_adjacent_places",
                "eligibility":{"min_rating":1200,"max_rating":2000,"player_types":["U20"],"sexes":["F"]},
                "manual_allocations":[{"player":"1","amount":75.0}]
            }]
        }"#,
    )
    .expect("valid admin json");
    let tid = store
        .create_tournament_with_meta(&meta, Format::Swiss, 1, 4, false, 1)
        .expect("create prize tournament");
    let loaded = store.tournament_meta(tid).expect("load meta");
    assert!(loaded.admin.prize_rules.one_prize_per_player);
    assert_eq!(
        loaded.admin.prize_rules.redistribution,
        swiss_core::types::PrizeRedistribution::ShareAmongTied
    );
    let prize = &loaded.admin.money_prizes[0];
    assert_eq!(prize.currency.as_deref(), Some("EUR"));
    assert_eq!(prize.eligibility.player_types, vec!["U20".to_string()]);
    assert_eq!(prize.manual_allocations[0].amount, Some(75.0));

    meta.admin.money_prizes[0].amount = -1.0;
    assert!(store
        .create_tournament_with_meta(&meta, Format::Swiss, 1, 4, false, 1)
        .is_err());
    assert!(store
        .update_tournament_admin_json(
            tid,
            r#"{"money_prizes":[{"name":"Bad","amount":0.0,"kind":"non_money"}]}"#
        )
        .is_err());
    cleanup(store, path);
}

#[test]
fn pending_pairing_history_preserves_entered_movetext() {
    let (store, path) = temp_store("pending-movetext");
    let tid = store
        .create_tournament("PGN", Format::Swiss, 1, 4, false, 1)
        .expect("create tournament");
    add_player(&store, tid, "Alice", 1);
    add_player(&store, tid, "Bob", 2);
    store
        .set_pairing(tid, 1, "Alice", "Bob")
        .expect("set pairing");
    store
        .update_game_moves(tid, 1, 1, 2, "1. e4 e5")
        .expect("update pending game moves");

    let players = store
        .tournament_players_with_pending(tid)
        .expect("players with pending pairings");
    let alice = players.iter().find(|p| p.player.name == "Alice").unwrap();
    let bob = players.iter().find(|p| p.player.name == "Bob").unwrap();
    assert_eq!(alice.games[0].moves.as_deref(), Some("1. e4 e5"));
    assert_eq!(bob.games[0].moves.as_deref(), Some("1. e4 e5"));
    cleanup(store, path);
}

#[test]
fn recording_a_result_does_not_erase_imported_movetext() {
    let (store, path) = temp_store("preserve-movetext-on-result");
    let tid = store
        .create_tournament("PGN", Format::Swiss, 1, 4, false, 1)
        .expect("create tournament");
    add_player(&store, tid, "Alice", 1);
    add_player(&store, tid, "Bob", 2);
    store
        .set_pairing(tid, 1, "Alice", "Bob")
        .expect("set pairing");
    store
        .update_game_moves(tid, 1, 1, 2, "1. f3 e5 2. g4 Qh4# ;mate note\n")
        .expect("import movetext");
    store
        .record_result(tid, 1, "Alice", "Bob", 0.0)
        .expect("record result");

    let players = store.tournament_players(tid).expect("players");
    let alice = players.iter().find(|p| p.player.name == "Alice").unwrap();
    assert_eq!(
        alice.games[0].moves.as_deref(),
        Some("1. f3 e5 2. g4 Qh4# ;mate note\n")
    );
    cleanup(store, path);
}
