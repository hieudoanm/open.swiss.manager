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
        "openswissmanager-federation-test-{}-{nonce}",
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

#[test]
fn cli_exports_knsb_icu_and_uscf_rating_files() {
    let dir = temp_case_dir();
    let db = dir.join("tournament.db");
    assert_success(&run(
        &db,
        &[
            "new",
            "Federation Test Open",
            "--format",
            "swiss",
            "--rounds",
            "1",
            "--city",
            "Austin",
            "--federation",
            "USA",
            "--start-date",
            "2026/01/03",
            "--end-date",
            "2026/01/03",
            "--time-control",
            "Game/90",
        ],
    ));
    for (name, seed, id, rating) in [
        ("Smith, John", "1", "12345678", "1800"),
        ("Jones, Jane", "2", "23456789", "1900"),
    ] {
        assert_success(&run(
            &db,
            &[
                "add",
                "1",
                name,
                "--seed",
                seed,
                "--federation",
                "IRL",
                "--rating",
                rating,
                "--fide-id",
                id,
                "--birth-date",
                "1990/01/01",
                "--national-rating",
                rating,
                "--national-id",
                id,
                "--region",
                "TX",
            ],
        ));
    }
    assert_success(&run(
        &db,
        &["set-pairing", "1", "1", "Smith, John", "Jones, Jane"],
    ));
    // A normal result without optional board JSON must remain accepted.
    assert_success(&run(
        &db,
        &["result", "1", "1", "Smith, John", "Jones, Jane", "1"],
    ));

    let knsb_path = dir.join("knsb.txt");
    assert_success(&run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "knsb",
            "--output",
            knsb_path.to_str().unwrap(),
            "--federation-options-json",
            r#"{"contact":"Arbiter <arbiter@example.org>"}"#,
        ],
    ));
    let knsb = std::fs::read_to_string(&knsb_path).unwrap();
    assert!(knsb.contains("012 Federation Test Open"));
    assert!(knsb.contains("132"));
    assert!(knsb.contains("Smith, John"));
    assert!(knsb.contains("0002 w 1"));

    let icu_path = dir.join("icu.csv");
    assert_success(&run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "icu",
            "--output",
            icu_path.to_str().unwrap(),
            "--federation-options-json",
            r#"{"website":"https://example.org/event"}"#,
        ],
    ));
    let icu = std::fs::read_to_string(&icu_path).unwrap();
    assert!(icu.contains("Player,12345678,Smith,John"));
    assert!(icu.contains("1,1,W,Jones,Jane,1900,,IRL"));

    let zip_path = dir.join("uscf.zip");
    assert_success(&run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "uscf",
            "--output",
            zip_path.to_str().unwrap(),
            "--federation-options-json",
            r#"{"eventId":"202601030001","affiliateId":"12345678","state":"TX","zipCode":"78701","country":"USA","chiefTdId":"12345678","ratingSystem":"R","sectionType":"N"}"#,
        ],
    ));
    let zip = std::fs::read(&zip_path).unwrap();
    assert_eq!(&zip[..4], b"PK\x03\x04");
    assert!(zip.windows(12).any(|window| window == b"THEXPORT.DBF"));
    assert!(zip.windows(12).any(|window| window == b"TSEXPORT.DBF"));
    assert!(zip.windows(12).any(|window| window == b"TDEXPORT.DBF"));
    assert!(zip.windows(3).any(|window| window == b"W2W"));
    assert!(zip.windows(3).any(|window| window == b"L1B"));

    let invalid = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "knsb",
            "--federation-options-json",
            r#"{"contact":"No email"}"#,
        ],
    );
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("KNSB export validation failed"));
}
