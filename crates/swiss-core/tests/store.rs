use std::time::{SystemTime, UNIX_EPOCH};
use swiss_core::db::Store;
use swiss_core::report::TournamentMeta;
use swiss_core::types::{
    Color, Format, GameRecord, GameResultKind, Player, RatingListEntry, TournamentPlayer,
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
                moves: None,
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
                moves: None,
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
