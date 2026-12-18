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
        "openswissmanager-external-pairing-test-{}-{nonce}",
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

#[allow(clippy::too_many_arguments)]
fn add_player(
    db: &Path,
    seed: i64,
    name: &str,
    title: Option<&str>,
    rating: i64,
    federation: &str,
    sex: &str,
    birth: &str,
    extra: &[&str],
) {
    let seed_text = seed.to_string();
    let rating_text = rating.to_string();
    let fide_text = (100000 + seed).to_string();
    let mut args = vec![
        "add",
        "1",
        name,
        "--seed",
        seed_text.as_str(),
        "--rating",
        rating_text.as_str(),
        "--fide-id",
        fide_text.as_str(),
        "--federation",
        federation,
        "--sex",
        sex,
        "--birth-date",
        birth,
    ];
    if let Some(title) = title {
        args.extend(["--title", title]);
    }
    args.extend_from_slice(extra);
    assert_success(&run(db, &args));
}

#[test]
fn cli_pairing_input_matches_byte_exact_desktop_core_golden() {
    let dir = temp_case_dir();
    let db = dir.join("tournament.db");
    assert_success(&run(
        &db,
        &[
            "new",
            "Exact Open",
            "--format",
            "swiss",
            "--rounds",
            "5",
            "--acceleration",
            "baku",
            "--city",
            "Vienna",
            "--federation",
            "AUT",
            "--start-date",
            "2026/01/02",
            "--end-date",
            "2026/01/06",
            "--chief-arbiter",
            "IA Example",
            "--deputy-arbiter",
            "FA Example",
            "--time-control",
            "90+30",
            "--admin-json",
            r#"{"bye_points":0.5}"#,
        ],
    ));

    add_player(
        &db,
        1,
        "Alpha, Alice",
        Some("GM"),
        2600,
        "AUT",
        "w",
        "1990/01/01",
        &[],
    );
    add_player(
        &db,
        2,
        "Beta, Bob",
        Some("IM"),
        2500,
        "GER",
        "m",
        "1991/02/02",
        &[],
    );
    add_player(
        &db,
        3,
        "Gamma, Gail",
        None,
        2400,
        "NED",
        "w",
        "1992/03/03",
        &[],
    );
    add_player(
        &db,
        4,
        "Delta, Dana",
        None,
        2300,
        "FRA",
        "w",
        "1993/04/04",
        &[],
    );
    add_player(
        &db,
        5,
        "Echo, Eve",
        None,
        2200,
        "ITA",
        "w",
        "1994/05/05",
        &[],
    );
    add_player(
        &db,
        6,
        "Zeta, Zach",
        None,
        2100,
        "ESP",
        "m",
        "1995/06/06",
        &[],
    );
    add_player(
        &db,
        7,
        "Hotel, Hank",
        None,
        2000,
        "POL",
        "m",
        "1996/07/07",
        &[],
    );
    add_player(
        &db,
        8,
        "Indigo, Ivy",
        None,
        1900,
        "SWE",
        "w",
        "1997/08/08",
        &["--rank-correction", "1"],
    );

    for (round, white, black, score) in [
        (1, "Alpha, Alice", "Echo, Eve", "1"),
        (1, "Beta, Bob", "Zeta, Zach", "0.5"),
        (1, "Gamma, Gail", "Hotel, Hank", "+"),
        (1, "Delta, Dana", "Indigo, Ivy", "-"),
        (2, "Beta, Bob", "Alpha, Alice", "1"),
        (2, "Delta, Dana", "Echo, Eve", "1"),
        (3, "Alpha, Alice", "Gamma, Gail", "0.5"),
        (3, "Delta, Dana", "Beta, Bob", "1"),
        (3, "Zeta, Zach", "Indigo, Ivy", "1"),
    ] {
        let round_text = round.to_string();
        assert_success(&run(
            &db,
            &["set-pairing", "1", round_text.as_str(), white, black],
        ));
        assert_success(&run(
            &db,
            &["result", "1", round_text.as_str(), white, black, score],
        ));
    }

    assert_success(&run(
        &db,
        &[
            "assign-bye",
            "1",
            "2",
            "Gamma, Gail",
            "0.5",
            "--pairing-allocated",
        ],
    ));
    assert_success(&run(&db, &["assign-bye", "1", "2", "Zeta, Zach", "1"]));
    assert_success(&run(&db, &["assign-bye", "1", "2", "Indigo, Ivy", "0"]));
    assert_success(&run(&db, &["assign-bye", "1", "3", "Echo, Eve", "0.5"]));
    assert_success(&run(&db, &["exclude", "1", "Indigo, Ivy", "--round", "4"]));

    let output = run(
        &db,
        &["pairing-input", "1", "--round", "4", "--engine", "bbp"],
    );
    assert_success(&output);
    assert_eq!(
        output.stdout,
        include_bytes!("../../swiss-core/tests/fixtures/pairing-trfx-case.expected.trfx"),
        "CLI/database interchange must be byte-identical to the desktop/core golden file"
    );
}

#[test]
fn cli_pairing_input_rejects_manual_additional_points_before_exact_pairing() {
    let dir = temp_case_dir();
    let db = dir.join("tournament.db");
    assert_success(&run(&db, &["new", "Adjustment Cup", "--format", "swiss"]));
    add_player(
        &db,
        1,
        "Adjusted, Alice",
        None,
        2400,
        "AUT",
        "w",
        "1990/01/01",
        &["--additional-points", "0.5"],
    );
    add_player(
        &db,
        2,
        "Plain, Bob",
        None,
        2300,
        "GER",
        "m",
        "1991/02/02",
        &[],
    );

    let output = run(&db, &["pairing-input", "1"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("additional/free points"));
    assert!(stderr.contains("wrong score groups"));
}
