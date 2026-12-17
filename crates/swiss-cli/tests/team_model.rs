use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_swiss-manager")
}

fn temp_case_dir(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "openswissmanager-team-model-test-{}-{}-{nonce}",
        std::process::id(),
        name
    ));
    std::fs::create_dir(&dir).unwrap();
    dir
}

fn run(db: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(binary());
    command.arg("--db").arg(db).args(args);
    command.output().unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn roster(prefix: &str, team: &str, high: i64, low: i64) -> String {
    format!(
        r#"[
          {{"id":"{prefix}1","name":"{team} One","rating":{high},"birth_date":"1990-01-01","board_number":1}},
          {{"id":"{prefix}2","name":"{team} Two","rating":{low},"birth_date":"1990-01-01","board_number":2}}
        ]"#
    )
}

#[test]
fn cli_manages_rosters_and_records_validated_board_results() {
    let dir = temp_case_dir("boards");
    let db = dir.join("tournament.db");
    assert_success(&run(
        &db,
        &[
            "new",
            "Team Cup",
            "--format",
            "team-swiss",
            "--rounds",
            "1",
            "--board-count",
            "2",
        ],
    ));
    assert_success(&run(&db, &["add", "1", "Alpha", "--seed", "1"]));
    assert_success(&run(&db, &["add", "1", "Beta", "--seed", "2"]));

    let alpha_roster = dir.join("alpha-roster.json");
    let beta_roster = dir.join("beta-roster.json");
    std::fs::write(&alpha_roster, roster("a", "Alpha", 2400, 2300)).unwrap();
    std::fs::write(&beta_roster, roster("b", "Beta", 2350, 2250)).unwrap();
    assert_success(&run(
        &db,
        &[
            "set-roster",
            "1",
            "Alpha",
            "--file",
            alpha_roster.to_str().unwrap(),
        ],
    ));
    assert_success(&run(
        &db,
        &[
            "set-roster",
            "1",
            "Beta",
            "--file",
            beta_roster.to_str().unwrap(),
        ],
    ));
    let shown = run(&db, &["show-roster", "1", "Alpha"]);
    assert_success(&shown);
    assert!(String::from_utf8(shown.stdout)
        .unwrap()
        .contains("Alpha One"));
    let validated = run(&db, &["validate-teams", "1"]);
    assert_success(&validated);
    assert!(String::from_utf8(validated.stdout)
        .unwrap()
        .contains("passed"));

    assert_success(&run(&db, &["set-pairing", "1", "1", "Alpha", "Beta"]));
    let boards_path = dir.join("boards.json");
    std::fs::write(
        &boards_path,
        r#"[
          {"board":1,"white_player_id":"a1","black_player_id":"b1","white_player_name":"Alpha One","black_player_name":"Beta One","white_points":1,"black_points":0,"kind":"played","moves":"1. e4 e5 2. Nf3 Nc6"},
          {"board":2,"white_player_id":"b2","black_player_id":"a2","white_player_name":"Beta Two","black_player_name":"Alpha Two","white_points":0.5,"black_points":0.5,"kind":"played"}
        ]"#,
    )
    .unwrap();
    assert_success(&run(
        &db,
        &[
            "result",
            "1",
            "1",
            "Alpha",
            "Beta",
            "1",
            "--white-points",
            "1.5",
            "--black-points",
            "0.5",
            "--boards-file",
            boards_path.to_str().unwrap(),
        ],
    ));
    let export = run(&db, &["export-pgn", "1"]);
    assert_success(&export);
    let pgn = String::from_utf8(export.stdout).unwrap();
    assert!(pgn.contains(r#"[White "Alpha One"]"#));
    assert!(pgn.contains(r#"[BlackTeam "Beta"]"#));
    let state = run(&db, &["export-state", "1"]);
    assert_success(&state);
    let state = String::from_utf8(state.stdout).unwrap();
    assert!(
        state.contains(r#""points": 2.0"#),
        "match-point team scoring must remain 2/1/0 rather than board aggregate: {state}"
    );
    assert!(state.contains(r#""white_player_id": "a1""#));

    let bad_boards_path = dir.join("bad-boards.json");
    std::fs::write(
        &bad_boards_path,
        r#"[
          {"board":1,"white_player_id":"a1","black_player_id":"b1","white_points":1,"black_points":0,"kind":"played"},
          {"board":2,"white_player_id":"b2","black_player_id":"a2","white_points":1,"black_points":0,"kind":"played"}
        ]"#,
    )
    .unwrap();
    let bad = run(
        &db,
        &[
            "result",
            "1",
            "1",
            "Alpha",
            "Beta",
            "1",
            "--white-points",
            "1.5",
            "--black-points",
            "0.5",
            "--boards-file",
            bad_boards_path.to_str().unwrap(),
        ],
    );
    assert!(!bad.status.success());
    assert!(String::from_utf8(bad.stderr)
        .unwrap()
        .contains("does not match entered team score"));

    std::fs::remove_dir_all(&dir).unwrap();
}
