use std::time::{SystemTime, UNIX_EPOCH};
use swiss_core::db::Store;
use swiss_core::rating_sources::{parse_rating_source, RatingSourceFormat};
use swiss_core::types::{Format, Player, RatingListEntry, RatingListProvenance};

fn temp_store(name: &str) -> (Store, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "open-swiss-rating-{name}-{}-{}.db",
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

fn cleanup(store: Store, path: std::path::PathBuf) {
    drop(store);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/rating-lists")
            .join(name),
    )
    .expect("read fixture")
}

fn provenance(key: &str) -> RatingListProvenance {
    RatingListProvenance {
        source_key: Some(key.to_string()),
        format: Some("fixture".to_string()),
        download_url: Some("https://ratings.example/list.csv".to_string()),
        homepage: Some("https://ratings.example/".to_string()),
        update_cadence: Some("monthly".to_string()),
        license: Some("fixture licence".to_string()),
        attribution: Some("Source: Fixture Federation".to_string()),
        source_date: Some("2026-01-01".to_string()),
        remote_last_modified: Some("Wed, 01 Jan 2026 00:00:00 GMT".to_string()),
        remote_etag: Some(format!("etag-{key}")),
        remote_size: Some(100),
        sha256: Some("abc123".to_string()),
    }
}

fn rating_entry(name: &str, fide: i64, rating: i64) -> RatingListEntry {
    RatingListEntry {
        name: name.to_string(),
        fide_id: Some(fide),
        rating: Some(rating),
        ..Default::default()
    }
}

#[test]
fn golden_fide_and_national_source_fixtures_parse_expected_metadata() {
    let fide = parse_rating_source(
        RatingSourceFormat::FideText,
        &fixture("fide-standard-sample.txt"),
    );
    assert_eq!(fide.len(), 1);
    assert_eq!(fide[0].name, "Carlsen, Magnus");
    assert_eq!(fide[0].fide_id, Some(1503014));
    assert_eq!(fide[0].rating, Some(2831));
    assert_eq!(fide[0].title.as_deref(), Some("GM"));
    assert_eq!(fide[0].birth_date.as_deref(), Some("1990"));

    let ecf = parse_rating_source(
        RatingSourceFormat::EcfStandardCsv,
        &fixture("ecf-sample.csv"),
    );
    assert_eq!(ecf.len(), 1);
    assert_eq!(ecf[0].name, "Charles W Kennaugh");
    assert_eq!(ecf[0].national_id.as_deref(), Some("100057D"));
    assert_eq!(ecf[0].fide_id, Some(400815));
    assert_eq!(ecf[0].admin.national_rating, Some(2129));
    assert_eq!(ecf[0].club.as_deref(), Some("Atticus"));

    let dsb = parse_rating_source(RatingSourceFormat::DsbCsv, &fixture("dsb-sample.csv"));
    assert_eq!(dsb.len(), 1);
    assert_eq!(dsb[0].name, "Magnus Carlsen");
    assert_eq!(dsb[0].national_id.as_deref(), Some("NU4073762"));
    assert_eq!(dsb[0].rating, Some(2804));
    assert_eq!(dsb[0].admin.national_rating, Some(2841));
    assert_eq!(dsb[0].admin.club_number.as_deref(), Some("10614"));

    let knsb = parse_rating_source(RatingSourceFormat::KnsbCsv, &fixture("knsb-sample.csv"));
    assert_eq!(knsb.len(), 1);
    assert_eq!(knsb[0].name, "Johan 't Hart");
    assert_eq!(knsb[0].national_id.as_deref(), Some("8112918"));
    assert_eq!(knsb[0].admin.national_rating, Some(1903));
    assert_eq!(knsb[0].birth_date.as_deref(), Some("1953"));
}

#[test]
fn fide_fixed_width_positions_match_real_list_rows() {
    // Exact untitled-player row captured from the official December 2026
    // standard_rating_list.zip (CRLF line ending, 136 fixed-width characters).
    let line = "1074563        't Hart, Johan                                               NED M                                1829  0   40 1953  i   \r";
    let player =
        swiss_core::rating_sources::parse_fide_rating_line(line).expect("real FIDE row parses");
    assert_eq!(player.fide_id, Some(1074563));
    assert_eq!(player.name, "'t Hart, Johan");
    assert_eq!(player.federation.as_deref(), Some("NED"));
    assert_eq!(player.sex.as_deref(), Some("M"));
    assert_eq!(player.title, None);
    assert_eq!(player.rating, Some(1829));
    assert_eq!(player.birth_date.as_deref(), Some("1953"));
    assert_eq!(player.admin.k_factor, Some(40));
}

#[test]
fn failed_import_rolls_back_the_complete_immutable_version() {
    let (store, path) = temp_store("atomic-import");
    let entries = vec![
        Ok(rating_entry("Alice", 1, 2000)),
        Err(anyhow::anyhow!("bad row")),
    ];
    assert!(store
        .create_rating_list_result_iter("Broken", None, None, entries)
        .is_err());
    assert!(store.rating_list_infos().expect("lists").is_empty());
    cleanup(store, path);
}

#[test]
fn managed_activation_is_nondestructive_and_rolls_back_versions() {
    let (store, path) = temp_store("activation");
    let first = store
        .create_rating_list_iter(
            "January",
            None,
            Some(&provenance("fixture-source")),
            vec![rating_entry("Alice", 1, 2000)],
        )
        .expect("first");
    let second = store
        .create_rating_list_iter(
            "February",
            None,
            Some(&provenance("fixture-source")),
            vec![rating_entry("Alice", 1, 2200)],
        )
        .expect("second");
    let manual = store
        .create_rating_list("Manual", None, &[rating_entry("Manual", 9, 1800)])
        .expect("manual");

    let infos = store.rating_list_infos().expect("infos");
    assert!(!infos.iter().find(|info| info.id == first).unwrap().active);
    assert!(infos.iter().find(|info| info.id == second).unwrap().active);
    assert!(infos.iter().find(|info| info.id == manual).unwrap().active);

    store.activate_rating_list(first).expect("activate first");
    let infos = store.rating_list_infos().expect("infos");
    assert!(infos.iter().find(|info| info.id == first).unwrap().active);
    assert!(!infos.iter().find(|info| info.id == second).unwrap().active);
    assert!(infos.iter().find(|info| info.id == manual).unwrap().active);
    assert_eq!(
        store
            .rating_list_entries(second)
            .expect("retained entries")
            .len(),
        1
    );
    cleanup(store, path);
}

#[test]
fn refresh_preview_preserves_conflicting_identifiers_until_explicitly_overwritten() {
    let (store, path) = temp_store("refresh-preview");
    let tournament = store
        .create_tournament("Preview", Format::Swiss, 3, 4, false, 2)
        .expect("tournament");
    store
        .add_player_record(
            tournament,
            &Player {
                name: "Alice Example".to_string(),
                seed: Some(1),
                rating: Some(2000),
                fide_id: Some(111),
                national_id: Some("LOCAL-1".to_string()),
                chess_results_uid: Some(76),
                ..Default::default()
            },
        )
        .expect("player");
    let list = store
        .create_rating_list(
            "February",
            None,
            &[RatingListEntry {
                name: "Alice Example".to_string(),
                rating: Some(2200),
                fide_id: Some(111),
                national_id: Some("FED-1".to_string()),
                chess_results_uid: Some(77),
                ..Default::default()
            }],
        )
        .expect("list");

    let conservative = store
        .plan_rating_list_update(tournament, list, false)
        .expect("plan");
    assert_eq!(conservative.summary.updated, 1);
    assert_eq!(conservative.rows[0].conflicts.len(), 2);
    assert_eq!(
        store
            .apply_rating_refresh_report(&conservative)
            .expect("apply"),
        1
    );
    let player = &store.players(tournament).expect("players")[0];
    assert_eq!(player.rating, Some(2200));
    assert_eq!(player.national_id.as_deref(), Some("LOCAL-1"));
    assert_eq!(player.chess_results_uid, Some(76));

    let overwrite = store
        .plan_rating_list_update(tournament, list, true)
        .expect("overwrite plan");
    assert!(overwrite.rows[0].conflicts.is_empty());
    assert_eq!(
        store
            .apply_rating_refresh_report(&overwrite)
            .expect("apply"),
        1
    );
    let player = &store.players(tournament).expect("players")[0];
    assert_eq!(player.national_id.as_deref(), Some("FED-1"));
    assert_eq!(player.chess_results_uid, Some(77));
    cleanup(store, path);
}

#[test]
fn exact_identity_ambiguity_is_reported_instead_of_guessed() {
    let (store, path) = temp_store("ambiguity");
    let tournament = store
        .create_tournament("Ambiguous", Format::Swiss, 3, 4, false, 2)
        .expect("tournament");
    store
        .add_player_record(
            tournament,
            &Player {
                name: "Same Name".to_string(),
                seed: Some(1),
                ..Default::default()
            },
        )
        .expect("player");
    let list = store
        .create_rating_list(
            "Ambiguous list",
            None,
            &[
                rating_entry("Same Name", 1, 2000),
                rating_entry("Same Name", 2, 2100),
            ],
        )
        .expect("list");

    let report = store
        .plan_rating_list_update(tournament, list, false)
        .expect("plan");
    assert_eq!(report.summary.ambiguous, 1);
    assert_eq!(report.rows[0].candidate_count, 2);
    assert_eq!(
        store.apply_rating_refresh_report(&report).expect("apply"),
        0
    );
    cleanup(store, path);
}

#[test]
fn indexed_large_list_refresh_planning_scales_predictably() {
    let size = 20_000;
    let entries = (1..=size)
        .map(|id| rating_entry(&format!("Scale Player {id}"), id, 1400 + (id % 1000)))
        .collect::<Vec<_>>();
    let players = (1..=200)
        .map(|id| {
            (
                id.to_string(),
                Player {
                    name: format!("Scale Player {id}"),
                    fide_id: Some(id),
                    rating: Some(1000),
                    ..Default::default()
                },
            )
        })
        .collect::<Vec<_>>();
    let started = std::time::Instant::now();
    let report = swiss_core::rating_refresh::plan_rating_refresh(&players, &entries, false);
    let elapsed = started.elapsed();
    assert_eq!(report.summary.updated, 200);
    assert!(
        elapsed.as_secs() < 5,
        "20k-entry indexed refresh planning took {elapsed:?}"
    );
}
