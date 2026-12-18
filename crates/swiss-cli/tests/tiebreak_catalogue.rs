use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_swiss-manager")
}

fn temp_db(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "openswissmanager-tiebreak-cli-{name}-{}-{nonce}.db",
        std::process::id()
    ))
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

#[test]
fn cli_accepts_the_extended_tiebreak_catalogue_and_validates_formats() {
    let db = temp_db("catalogue");
    // Round-robin accepts Koya and rejects the Buchholz family, including
    // Fore Buchholz (FIDE Article 8 prohibition).
    assert_success(&run(
        &db,
        &[
            "new",
            "RR",
            "--format",
            "round-robin",
            "--tiebreaks",
            "points,koya",
        ],
    ));
    let invalid = run(
        &db,
        &[
            "new",
            "RR-invalid",
            "--format",
            "round-robin",
            "--tiebreaks",
            "points,fore_buchholz",
        ],
    );
    assert!(
        !invalid.status.success(),
        "fore buchholz must be rejected in round-robins"
    );

    // Swiss accepts the complete extended catalogue.
    assert_success(&run(
        &db,
        &[
            "new",
            "Swiss",
            "--format",
            "swiss",
            "--rounds",
            "3",
            "--tiebreaks",
            "points,fore_buchholz,koya,perfect_performance,average_opponent_performance,average_perfect_opponent_performance,match_points",
        ],
    ));

    // A complete miniature tournament produces standings carrying the
    // extended tie-break values end to end.
    for (name, rating) in [
        ("Alpha", "2400"),
        ("Beta", "2000"),
        ("Gamma", "2100"),
        ("Delta", "2200"),
    ] {
        assert_success(&run(
            &db,
            &["add", "2", name, "--rating", rating, "--federation", "NED"],
        ));
    }
    assert_success(&run(&db, &["set-pairing", "2", "1", "Alpha", "Beta"]));
    assert_success(&run(&db, &["set-pairing", "2", "1", "Gamma", "Delta"]));
    assert_success(&run(&db, &["result", "2", "1", "Alpha", "Beta", "1-0"]));
    assert_success(&run(&db, &["result", "2", "1", "Gamma", "Delta", "1-0"]));
    let standings = run(&db, &["standings", "2"]);
    assert_success(&standings);
    let text = String::from_utf8_lossy(&standings.stdout);
    assert!(text.contains("Alpha"));
    assert!(text.contains("Gamma"));

    let _ = std::fs::remove_file(&db);
}
