use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_swiss-manager")
}

fn temp_case_dir() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "openswissmanager-rating-cli-test-{}-{nonce}",
        std::process::id()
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

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout json")
}

#[test]
fn cli_exposes_source_registry_and_reviewed_rating_refresh_workflow() {
    let dir = temp_case_dir();
    let db = dir.join("tournament.db");

    let sources = run(&db, &["rating-sources"]);
    assert_success(&sources);
    let sources_json = stdout_json(&sources);
    let source_array = sources_json.as_array().expect("source array");
    for id in ["fide-standard", "ecf-standard", "dsb-dwz", "knsb-classical"] {
        assert!(source_array.iter().any(|source| source["id"] == id));
    }
    assert!(source_array.iter().all(|source| source["url"]
        .as_str()
        .is_some_and(|url| url.starts_with("https://"))));

    let unknown = run(&db, &["rating-source-probe", "not-a-source"]);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown rating-list source"));

    assert_success(&run(
        &db,
        &["new", "Rating Test", "--format", "swiss", "--rounds", "3"],
    ));
    assert_success(&run(
        &db,
        &[
            "add",
            "1",
            "Alice Example",
            "--seed",
            "1",
            "--rating",
            "2000",
            "--fide-id",
            "111",
            "--national-id",
            "LOCAL-1",
            "--chess-results-uid",
            "76",
        ],
    ));

    let csv = dir.join("ratings.csv");
    std::fs::write(
        &csv,
        "name,rating,fide_id,national_id,chess_results_uid\nAlice Example,2200,111,FED-1,77\n",
    )
    .unwrap();
    let import = run(
        &db,
        &[
            "rating-list-import",
            "February",
            csv.to_str().unwrap(),
            "--source",
            "fixture",
        ],
    );
    assert_success(&import);

    let lists = run(&db, &["rating-lists"]);
    assert_success(&lists);
    let lists_json = stdout_json(&lists);
    let list_id = lists_json[0]["id"].as_i64().expect("list id").to_string();

    let preview = run(&db, &["rating-list-update", "1", &list_id, "--preview"]);
    assert_success(&preview);
    let preview_json = stdout_json(&preview);
    assert_eq!(preview_json["summary"]["updated"], 1);
    assert_eq!(
        preview_json["rows"][0]["conflicts"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // Preview alone must not mutate the tournament player.
    let before = run(&db, &["export", "1"]);
    assert_success(&before);
    let before_json = stdout_json(&before);
    assert_eq!(before_json["players"][0]["rating"], 2000);
    assert_eq!(before_json["players"][0]["national_id"], "LOCAL-1");

    let apply = run(&db, &["rating-list-update", "1", &list_id]);
    assert_success(&apply);
    let apply_json = stdout_json(&apply);
    assert_eq!(apply_json["applied"], 1);
    assert_eq!(apply_json["conflicts"], 2);
    let after = run(&db, &["export", "1"]);
    let after_json = stdout_json(&after);
    assert_eq!(after_json["players"][0]["rating"], 2200);
    assert_eq!(after_json["players"][0]["national_id"], "LOCAL-1");
    assert_eq!(after_json["players"][0]["chess_results_uid"], 76);

    let overwrite = run(
        &db,
        &[
            "rating-list-update",
            "1",
            &list_id,
            "--overwrite-identifiers",
        ],
    );
    assert_success(&overwrite);
    let final_export = run(&db, &["export", "1"]);
    let final_json = stdout_json(&final_export);
    assert_eq!(final_json["players"][0]["national_id"], "FED-1");
    assert_eq!(final_json["players"][0]["chess_results_uid"], 77);

    std::fs::remove_dir_all(dir).ok();
}
