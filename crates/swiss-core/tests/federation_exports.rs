use swiss_core::federation::{
    icu_rating_file, knsb_rating_file, uscf_dbf_files, validate_icu_report, validate_knsb_report,
    validate_uscf_report, zip_binary_files, IcuReportOptions, KnsbReportOptions, UscfReportOptions,
};
use swiss_core::report::TournamentMeta;
use swiss_core::types::{
    Color, Format, GameRecord, GameResultKind, Player, TeamBoardGame, TeamPlayer, TournamentPlayer,
};

fn player(
    id: i64,
    name: &str,
    federation: &str,
    national_id: Option<&str>,
    rating: i64,
    national_rating: i64,
    birth: Option<&str>,
) -> TournamentPlayer {
    let mut player = Player {
        id,
        name: name.into(),
        seed: Some(id),
        federation: Some(federation.into()),
        rating: Some(rating),
        birth_date: birth.map(str::to_string),
        national_id: national_id.map(str::to_string),
        ..Default::default()
    };
    player.admin.national_rating = Some(national_rating);
    if let Some((family, given)) = name.split_once(',') {
        player.admin.family_name = Some(family.trim().into());
        player.admin.given_name = Some(given.trim().into());
    }
    TournamentPlayer {
        player,
        points: 0.0,
        games: vec![],
    }
}

fn record(
    owner: &mut TournamentPlayer,
    opponent: &TournamentPlayer,
    round: u32,
    color: Color,
    points: f64,
    kind: GameResultKind,
) {
    owner.games.push(GameRecord {
        round,
        opponent_id: opponent.player.id,
        opponent_name: opponent.player.name.clone(),
        color,
        points,
        kind,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
}

fn played_game(
    a: &mut TournamentPlayer,
    b: &mut TournamentPlayer,
    round: u32,
    a_white: bool,
    a_points: f64,
) {
    let (a_color, b_color) = if a_white {
        (Color::White, Color::Black)
    } else {
        (Color::Black, Color::White)
    };
    record(a, b, round, a_color, a_points, GameResultKind::Played);
    record(b, a, round, b_color, 1.0 - a_points, GameResultKind::Played);
}

fn knsb_sample() -> (TournamentMeta, Vec<TournamentPlayer>) {
    let mut meta = TournamentMeta::new("KNSB Testopen", Format::Swiss, 3);
    meta.city = Some("Groningen".into());
    meta.federation = Some("NED".into());
    meta.start_date = Some("2026-05-01".into());
    meta.end_date = Some("2026-05-03".into());
    meta.time_control = Some("90+30".into());
    meta.admin.round_dates = vec![
        "2026-05-01".into(),
        "2026-05-02".into(),
        "2026-05-03".into(),
    ];
    let mut a = player(
        1,
        "Van Delft, Merijn",
        "NED",
        Some("1234567"),
        2451,
        2440,
        Some("1986-03-15"),
    );
    let mut b = player(
        2,
        "Bok, Benjamin",
        "NED",
        Some("2345678"),
        2600,
        2605,
        Some("1984-01-25"),
    );
    let mut c = player(
        3,
        "Willemze, Thomas",
        "NED",
        Some("3456789"),
        2400,
        2390,
        Some("1979-06-01"),
    );
    let mut d = player(
        4,
        "Klein, David",
        "GER",
        None,
        2450,
        2450,
        Some("1992-11-20"),
    );
    d.player.fide_id = Some(12345678);
    played_game(&mut a, &mut b, 1, true, 1.0);
    played_game(&mut c, &mut d, 1, true, 0.5);
    played_game(&mut b, &mut c, 2, true, 0.5);
    played_game(&mut d, &mut a, 2, true, 0.0);
    record(
        &mut a,
        &b,
        3,
        Color::White,
        1.0,
        GameResultKind::BlackForfeitWin,
    );
    record(
        &mut b,
        &a,
        3,
        Color::Black,
        0.0,
        GameResultKind::BlackForfeitWin,
    );
    (meta, vec![a, b, c, d])
}

fn knsb_options() -> KnsbReportOptions {
    KnsbReportOptions {
        contact: "Arbiter Name <arbiter@example.org>".into(),
    }
}

#[test]
fn knsb_export_matches_golden_fixed_width_file() {
    let (meta, players) = knsb_sample();
    let output = knsb_rating_file(&meta, &players, &[], &knsb_options()).unwrap();
    assert_eq!(output, include_str!("fixtures/knsb-sample.expected.txt"));
    let mut reversed = players.clone();
    reversed.reverse();
    assert_eq!(
        knsb_rating_file(&meta, &reversed, &[], &knsb_options()).unwrap(),
        output
    );
    let first = output
        .lines()
        .find(|line| line.starts_with("001"))
        .expect("player row");
    assert_eq!(&first[4..8], "   1");
    assert_eq!(&first[48..52], "2440");
    assert_eq!(&first[57..68], "1234567    ");
    assert_eq!(&first[69..79], "1986/03/15");
    assert_eq!(&first[80..84], " 2.0");
    assert_eq!(&first[91..95], "0002");
    assert_eq!(&first[96..97], "w");
    assert_eq!(&first[98..99], "1");
    assert!(output.lines().any(|line| line.starts_with("082 0")));
    // Round three was a forfeit: KNSB regulatory results are omitted entirely.
    assert_eq!(&first[109..119], "          ");
    let dates = output
        .lines()
        .find(|line| line.starts_with("132"))
        .expect("round dates");
    assert_eq!(&dates[91..99], "26/05/01");
    assert_eq!(&dates[101..109], "26/05/02");
    assert_eq!(&dates[111..119], "26/05/03");
}

#[test]
fn knsb_export_maps_common_female_sex_codes_to_knsb_w() {
    let (meta, mut players) = knsb_sample();
    players[0].player.sex = Some("F".into());
    players[1].player.sex = Some("female".into());
    let output = knsb_rating_file(&meta, &players, &[], &knsb_options()).unwrap();
    let rows: Vec<&str> = output
        .lines()
        .filter(|line| line.starts_with("001"))
        .collect();
    assert_eq!(rows[0].chars().nth(9), Some('w'));
    assert_eq!(rows[1].chars().nth(9), Some('w'));
}

#[test]
fn knsb_export_does_not_confuse_foreign_national_ids_with_knsb_relation_numbers() {
    let (meta, mut players) = knsb_sample();
    let german = players
        .iter_mut()
        .find(|player| player.player.federation.as_deref() == Some("GER"))
        .expect("German player");
    german.player.fide_id = None;
    german.player.birth_date = None;
    german.player.national_id = Some("5290123".into());
    let errors = validate_knsb_report(&meta, &players, &knsb_options());
    let joined = errors.join("\n");
    assert!(joined.contains("relation number or FIDE id"), "{joined}");
    assert!(joined.contains("full birth date"), "{joined}");
}

#[test]
fn knsb_validator_rejects_missing_identifiers_dates_and_reciprocal_games() {
    let (mut meta, mut players) = knsb_sample();
    meta.admin.round_dates.clear();
    players[0].player.national_id = None;
    players[0].player.fide_id = None;
    players[0].player.birth_date = None;
    players[1].games.remove(0);
    let errors = validate_knsb_report(
        &meta,
        &players,
        &KnsbReportOptions {
            contact: "No Email".into(),
        },
    );
    let joined = errors.join("\n");
    assert!(joined.contains("round 1 date is missing"), "{joined}");
    assert!(joined.contains("relation number or FIDE id"), "{joined}");
    assert!(joined.contains("full birth date"), "{joined}");
    assert!(joined.contains("e-mail"), "{joined}");
    assert!(joined.contains("no reciprocal result"), "{joined}");

    let email_only = validate_knsb_report(
        &meta,
        &players,
        &KnsbReportOptions {
            contact: "arbiter@example.org".into(),
        },
    );
    assert!(
        email_only
            .iter()
            .any(|error| error.contains("name and e-mail")),
        "{}",
        email_only.join("\n")
    );
}

#[test]
fn knsb_team_export_uses_independent_board_players() {
    let mut meta = TournamentMeta::new("Team Test", Format::TeamSwiss, 1);
    meta.city = Some("Utrecht".into());
    meta.federation = Some("NED".into());
    meta.start_date = Some("2026-05-01".into());
    meta.end_date = Some("2026-05-01".into());
    meta.time_control = Some("90+30".into());
    let roster = |id: &str, name: &str, national_id: &str| TeamPlayer {
        id: id.into(),
        name: name.into(),
        rating: Some(2200),
        national_rating: Some(2200),
        federation: Some("NED".into()),
        birth_date: Some("1990-01-01".into()),
        national_id: Some(national_id.into()),
        board_number: Some(1),
        ..Default::default()
    };
    let mut team_a = player(1, "Team A", "NED", None, 0, 0, None);
    let mut team_b = player(2, "Team B", "NED", None, 0, 0, None);
    team_a.player.admin.roster = vec![roster("a1", "Alpha, Anne", "1111111")];
    team_b.player.admin.roster = vec![roster("b1", "Beta, Bob", "2222222")];
    let board = TeamBoardGame {
        board: 1,
        white_player_id: "a1".into(),
        black_player_id: "b1".into(),
        white_player_name: "Alpha, Anne".into(),
        black_player_name: "Beta, Bob".into(),
        white_points: 1.0,
        black_points: 0.0,
        kind: GameResultKind::Played,
        moves: None,
    };
    record(
        &mut team_a,
        &team_b,
        1,
        Color::White,
        2.0,
        GameResultKind::Played,
    );
    record(
        &mut team_b,
        &team_a,
        1,
        Color::Black,
        0.0,
        GameResultKind::Played,
    );
    team_a.games[0].board_games = vec![board.clone()];
    team_b.games[0].board_games = vec![board];
    let output = knsb_rating_file(&meta, &[team_a, team_b], &[], &knsb_options()).unwrap();
    assert!(output.contains("Alpha, Anne"));
    assert!(output.contains("Beta, Bob"));
    assert!(!output.contains("Team A                 "));
}

fn icu_sample() -> (TournamentMeta, Vec<TournamentPlayer>) {
    let mut meta = TournamentMeta::new("Isle of Man Masters, 2007", Format::Swiss, 2);
    meta.start_date = Some("2007-09-22".into());
    meta.end_date = Some("2007-09-30".into());
    let mut fox = player(1, "Fox, Anthony", "IRL", Some("456"), 2100, 2100, None);
    let mut cafolla = player(2, "Cafolla, Peter", "IRL", Some("159"), 2048, 2048, None);
    let mut taylor = player(3, "Taylor, Peter P.", "ENG", None, 2209, 2209, None);
    let mut grant = player(4, "Grant, Alan", "SCO", None, 2223, 2223, None);
    played_game(&mut taylor, &mut fox, 1, true, 1.0);
    played_game(&mut cafolla, &mut grant, 1, true, 0.5);
    played_game(&mut fox, &mut cafolla, 2, true, 0.5);
    played_game(&mut taylor, &mut grant, 2, true, 1.0);
    (meta, vec![fox, cafolla, taylor, grant])
}

#[test]
fn icu_export_matches_golden_csv() {
    let (meta, players) = icu_sample();
    let output = icu_rating_file(
        &meta,
        &players,
        &IcuReportOptions {
            website: "http://www.bcmchess.co.uk/monarch2007/".into(),
        },
    )
    .unwrap();
    assert_eq!(output, include_str!("fixtures/icu-sample.expected.csv"));
    assert_eq!(output.matches("\nPlayer,").count(), 2);
    assert!(!output.contains("Player,,Taylor"));
}

#[test]
fn icu_export_marks_games_against_unrated_opponents_unrateable() {
    let (meta, mut players) = icu_sample();
    let taylor = players
        .iter_mut()
        .find(|player| player.player.name == "Taylor, Peter P.")
        .expect("Taylor");
    taylor.player.rating = None;
    let output = icu_rating_file(
        &meta,
        &players,
        &IcuReportOptions {
            website: "https://example.org/event".into(),
        },
    )
    .unwrap();
    assert!(output.contains("1,0,-"), "{output}");
    assert!(!output.contains("1,0,B,Taylor"), "{output}");
    assert!(output.contains("Total,0.5"), "{output}");
}

#[test]
fn federation_validators_reject_end_dates_before_start_dates() {
    let (mut meta, players) = icu_sample();
    meta.end_date = Some("2007-09-21".into());
    let icu_errors = validate_icu_report(
        &meta,
        &players,
        &IcuReportOptions {
            website: "https://example.org".into(),
        },
    );
    assert!(
        icu_errors
            .iter()
            .any(|error| error.contains("must not precede")),
        "{}",
        icu_errors.join("\n")
    );

    let (mut meta, players, options) = uscf_sample();
    meta.end_date = Some("2026-01-02".into());
    let uscf_errors = validate_uscf_report(&meta, &players, &options);
    assert!(
        uscf_errors
            .iter()
            .any(|error| error.contains("must not precede")),
        "{}",
        uscf_errors.join("\n")
    );
}

#[test]
fn icu_validator_rejects_missing_website_and_irish_ids() {
    let (meta, mut players) = icu_sample();
    players[0].player.national_id = Some("ABC".into());
    let errors = validate_icu_report(&meta, &players, &IcuReportOptions::default());
    let joined = errors.join("\n");
    assert!(joined.contains("website is required"), "{joined}");
    assert!(joined.contains("numeric ICU number"), "{joined}");
}

fn uscf_sample() -> (TournamentMeta, Vec<TournamentPlayer>, UscfReportOptions) {
    let mut meta = TournamentMeta::new("US Test Swiss", Format::Swiss, 1);
    meta.city = Some("Austin".into());
    meta.start_date = Some("2026-01-03".into());
    meta.end_date = Some("2026-01-03".into());
    meta.time_control = Some("Game/90".into());
    let mut white = player(1, "Smith, John", "USA", Some("12345678"), 1800, 1800, None);
    white.player.admin.region = Some("TX".into());
    let mut black = player(2, "Jones, Jane", "USA", Some("23456789"), 1900, 1900, None);
    black.player.admin.region = Some("TX".into());
    played_game(&mut white, &mut black, 1, true, 1.0);
    let options = UscfReportOptions {
        event_id: "202601030001".into(),
        affiliate_id: "12345678".into(),
        state: "TX".into(),
        zipcode: "78701".into(),
        country: "USA".into(),
        chief_td_id: "12345678".into(),
        rating_system: "R".into(),
        section_type: "N".into(),
        ..Default::default()
    };
    (meta, vec![white, black], options)
}

fn dbf_schema(data: &[u8]) -> (u16, u16, u32, Vec<(String, u8, u8)>) {
    let header_len = u16::from_le_bytes([data[8], data[9]]);
    let record_len = u16::from_le_bytes([data[10], data[11]]);
    let records = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let mut fields = Vec::new();
    let mut offset = 32;
    while data[offset] != 0x0d {
        let name = data[offset..offset + 11]
            .iter()
            .take_while(|byte| **byte != 0)
            .map(|byte| *byte as char)
            .collect();
        fields.push((name, data[offset + 11], data[offset + 16]));
        offset += 32;
    }
    (header_len, record_len, records, fields)
}

#[test]
fn uscf_export_produces_three_structurally_valid_dbf_files() {
    let (meta, players, options) = uscf_sample();
    let files = uscf_dbf_files(&meta, &players, &options).unwrap();
    assert_eq!(
        files
            .iter()
            .map(|file| file.filename.as_str())
            .collect::<Vec<_>>(),
        vec!["THEXPORT.DBF", "TSEXPORT.DBF", "TDEXPORT.DBF"]
    );
    let (_, _, header_records, header_fields) = dbf_schema(&files[0].data);
    assert_eq!(header_records, 1);
    assert!(header_fields.contains(&("H_FORMAT".into(), b'C', 5)));
    assert!(header_fields.contains(&("H_EVENT_ID".into(), b'C', 12)));
    assert!(header_fields.contains(&("H_BEG_DATE".into(), b'D', 8)));
    let (_, _, section_records, section_fields) = dbf_schema(&files[1].data);
    assert_eq!(section_records, 1);
    assert!(section_fields.contains(&("S_TRN_TYPE".into(), b'C', 1)));
    assert!(section_fields.contains(&("S_TOT_RNDS".into(), b'C', 2)));
    let (header_len, record_len, detail_records, detail_fields) = dbf_schema(&files[2].data);
    assert_eq!(detail_records, 2);
    assert!(detail_fields.contains(&("D_MEM_ID".into(), b'C', 8)));
    assert!(detail_fields.contains(&("D_RND01".into(), b'C', 7)));
    let first_record =
        &files[2].data[header_len as usize + 1..header_len as usize + record_len as usize];
    let text = String::from_utf8_lossy(first_record);
    assert!(text.contains("12345678"));
    assert!(text.contains("Smith, John"));
    assert!(text.contains("W2W"));
    assert!(files.iter().all(|file| file.data.last() == Some(&0x1a)));
}

#[test]
fn uscf_half_point_bye_classification_is_absolute_not_configuration_dependent() {
    let (mut meta, mut players, options) = uscf_sample();
    meta.admin.bye_points = 0.5;
    players[0].games.clear();
    players[1].games.clear();
    players[0].games.push(GameRecord {
        round: 1,
        opponent_id: -1,
        opponent_name: String::new(),
        color: Color::White,
        points: 0.5,
        kind: GameResultKind::Played,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    let files = uscf_dbf_files(&meta, &players, &options).unwrap();
    let (header_len, record_len, _, _) = dbf_schema(&files[2].data);
    let first_record =
        &files[2].data[header_len as usize + 1..header_len as usize + record_len as usize];
    let text = String::from_utf8_lossy(first_record);
    assert!(text.contains("H0"), "{text}");
    assert!(!text.contains("B0"), "{text}");

    meta.admin.bye_points = 0.25;
    let errors = validate_uscf_report(&meta, &players, &options);
    assert!(
        errors.iter().any(|error| error.contains("half-point")),
        "{}",
        errors.join("\n")
    );
}

#[test]
fn uscf_zip_has_local_central_and_end_records() {
    let zip = zip_binary_files(&[swiss_core::federation::BinaryFile {
        filename: "A.TXT".into(),
        data: b"abc".to_vec(),
    }])
    .unwrap();
    assert_eq!(&zip[..4], b"PK\x03\x04");
    assert!(zip.windows(4).any(|window| window == b"PK\x01\x02"));
    assert!(zip.windows(4).any(|window| window == b"PK\x05\x06"));
    assert!(zip.windows(3).any(|window| window == b"abc"));
}

#[test]
fn uscf_fide_section_uses_exact_round_field_names_and_uscf_ratings() {
    let (mut meta, mut players, mut options) = uscf_sample();
    meta.end_date = Some("2026-01-04".into());
    meta.admin.round_dates = vec!["2026-01-03".into()];
    options.event_id = "202601040001".into();
    options.fide_rated = true;
    options.fide_chief_arbiter_id = "12345678".into();
    players[0].player.admin.national_rating = None;
    players[0].player.rating = Some(2700);
    let files = uscf_dbf_files(&meta, &players, &options).unwrap();
    let (_, _, _, section_fields) = dbf_schema(&files[1].data);
    assert!(section_fields.contains(&("S_F_RND1".into(), b'D', 8)));
    assert!(!section_fields
        .iter()
        .any(|(name, _, _)| name == "S_F_RND01"));
    let (header_len, record_len, _, _) = dbf_schema(&files[2].data);
    let first_record =
        &files[2].data[header_len as usize + 1..header_len as usize + record_len as usize];
    let text = String::from_utf8_lossy(first_record);
    assert!(text.contains("0   "));
    assert!(!text.contains("2700"));
}

#[test]
fn uscf_validator_checks_event_date_prefix_and_grand_prix_points() {
    let (meta, players, mut options) = uscf_sample();
    options.event_id = "202601040001".into();
    options.grand_prix_status = "G".into();
    let errors = validate_uscf_report(&meta, &players, &options);
    let joined = errors.join("\n");
    assert!(joined.contains("ending date"), "{joined}");
    assert!(joined.contains("positive Grand Prix"), "{joined}");
}

#[test]
fn uscf_validator_rejects_incomplete_identification_and_unsupported_format() {
    let (mut meta, mut players, mut options) = uscf_sample();
    meta.format = Some(Format::RoundRobin);
    players[0].player.national_id = None;
    players[0].player.admin.region = Some("Texas".into());
    options.event_id = "internal".into();
    options.chief_td_id.clear();
    let errors = validate_uscf_report(&meta, &players, &options);
    let joined = errors.join("\n");
    assert!(joined.contains("individual Swiss"), "{joined}");
    assert!(joined.contains("12-digit"), "{joined}");
    assert!(joined.contains("chief TD"), "{joined}");
    assert!(joined.contains("member id"), "{joined}");
    assert!(joined.contains("state/region"), "{joined}");
}
