use swiss_core::pgn::{
    adjust_pgn, parse_and_plan_pgn_import, parse_pgn, serialize_pgn, validate_movetext_for_result,
    PgnImportMode, PgnImportStatus, PgnSeverity,
};
use swiss_core::report::{pgn_export, TournamentMeta};
use swiss_core::types::{Color, Format, GameRecord, GameResultKind, Player, TournamentPlayer};

fn player(id: i64, name: &str) -> TournamentPlayer {
    TournamentPlayer {
        player: Player {
            id,
            name: name.into(),
            active: true,
            ..Default::default()
        },
        points: 0.0,
        games: vec![],
    }
}

fn reciprocal_records(
    white: &mut TournamentPlayer,
    black: &mut TournamentPlayer,
    round: u32,
    kind: GameResultKind,
    white_points: f64,
) {
    white.games.push(GameRecord {
        round,
        opponent_id: black.player.id,
        opponent_name: black.player.name.clone(),
        color: Color::White,
        points: white_points,
        kind,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    black.games.push(GameRecord {
        round,
        opponent_id: white.player.id,
        opponent_name: white.player.name.clone(),
        color: Color::Black,
        points: 1.0 - white_points,
        kind,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
}

fn pending_players() -> Vec<TournamentPlayer> {
    let mut white = player(1, "Alice");
    let mut black = player(2, "Bob");
    reciprocal_records(&mut white, &mut black, 1, GameResultKind::Pending, 0.0);
    vec![white, black]
}

#[test]
fn complex_annotated_multigame_pgn_matches_golden_roundtrip() {
    let input = include_str!("fixtures/annotated-multigame.pgn");
    let expected = include_str!("fixtures/annotated-multigame.expected.pgn");
    let games = parse_pgn(input);
    assert_eq!(games.len(), 2);
    assert!(
        games.iter().all(|game| game.valid),
        "unexpected diagnostics: {:?}",
        games.iter().map(|g| &g.diagnostics).collect::<Vec<_>>()
    );
    assert!(games[0].movetext.contains("e4!"));
    assert!(games[0].movetext.contains("{best by tradition}"));
    assert!(games[0].movetext.contains("c5?!"));
    assert!(games[0].movetext.contains("$1"));
    assert!(games[0].movetext.contains("( 2. Nc3 d6 )"));
    assert_eq!(serialize_pgn(&games), expected);

    let reparsed = parse_pgn(expected);
    assert_eq!(
        reparsed.iter().map(|g| &g.movetext).collect::<Vec<_>>(),
        games.iter().map(|g| &g.movetext).collect::<Vec<_>>()
    );
    assert!(reparsed.iter().all(|game| game.valid));
}

#[test]
fn rest_of_line_comment_does_not_swallow_terminal_result() {
    let games = parse_pgn("[Result \"0-1\"]\n\n1. f3 e5 2. g4 Qh4# ;mate\n0-1\n");
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    let serialized = serialize_pgn(&games);
    assert!(
        serialized.contains(";mate\n0-1"),
        "terminal result must start after the comment newline: {serialized}"
    );
    let reparsed = parse_pgn(&serialized);
    assert!(reparsed[0].valid, "{:?}", reparsed[0].diagnostics);
    assert_eq!(reparsed[0].result, "0-1");
}

#[test]
fn malformed_and_impossible_input_has_precise_diagnostics() {
    let illegal = parse_pgn("[Result \"*\"]\n\n1. e4 e5 2. Ke3 *\n");
    let diagnostic = illegal[0]
        .diagnostics
        .iter()
        .find(|d| d.severity == PgnSeverity::Error)
        .expect("illegal move diagnostic");
    assert!(diagnostic.message.contains("illegal SAN move 'Ke3'"));
    assert_eq!((diagnostic.line, diagnostic.column), (3, 13));

    let malformed = parse_pgn("[Result \"*\"]\n\n1. e4 xd5 *\n");
    assert!(malformed[0].diagnostics.iter().any(|d| d
        .message
        .contains("pawn capture SAN must identify the source file")));

    let fen = parse_pgn(
        "[SetUp \"1\"]\n[FEN \"8/8/8/8/8/8/8/Kk6 w - - 0 1\"]\n[Result \"*\"]\n\n1. Ka2 *\n",
    );
    let diagnostic = fen[0]
        .diagnostics
        .iter()
        .find(|d| d.message.contains("impossible or malformed FEN"))
        .expect("FEN diagnostic");
    assert_eq!((diagnostic.line, diagnostic.column), (2, 1));
}

#[test]
fn standalone_movetext_rejects_multiple_games_instead_of_discarding_tail() {
    let input = "1. e4 e5\n\n[Event \"Second\"]\n[Result \"*\"]\n\n1. d4 d5 *\n";
    let game = validate_movetext_for_result(input, None).expect("first game parses");
    assert!(!game.valid);
    assert!(game.diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("more than one PGN game")
    }));
}

#[test]
fn standalone_movetext_can_be_checked_against_an_external_tournament_result() {
    let moves = "1. f3 e5 2. g4 Qh4#";
    let without_result = validate_movetext_for_result(moves, None).expect("movetext parses");
    assert!(without_result.valid, "{:?}", without_result.diagnostics);

    let correct = validate_movetext_for_result(moves, Some("0-1")).expect("movetext parses");
    assert!(correct.valid, "{:?}", correct.diagnostics);

    let wrong = validate_movetext_for_result(moves, Some("1-0")).expect("movetext parses");
    assert!(wrong.diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("final position is checkmate")
    }));

    let explicit = validate_movetext_for_result("1. f3 e5 2. g4 Qh4# 0-1", Some("1-0"))
        .expect("movetext parses");
    assert!(explicit.diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("differs from the tournament result")
    }));
}

#[test]
fn san_disambiguation_is_checked_for_necessity_and_order() {
    let unnecessary = parse_pgn("[Result \"*\"]\n\n1. Ngf3 *\n");
    assert!(unnecessary[0].valid, "{:?}", unnecessary[0].diagnostics);
    assert!(unnecessary[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning
            && d.message.contains("unnecessary SAN file disambiguation")
    }));

    let required = parse_pgn(concat!(
        "[SetUp \"1\"]\n",
        "[FEN \"7k/8/8/8/8/8/7K/R1R5 w - - 0 1\"]\n",
        "[Result \"*\"]\n\n1. Rab1 *\n"
    ));
    assert!(
        !required[0].diagnostics.iter().any(|d| {
            d.message.contains("unnecessary SAN") || d.message.contains("ambiguous SAN")
        }),
        "{:?}",
        required[0].diagnostics
    );

    let wrong_order = parse_pgn("[Result \"*\"]\n\n1. N1gf3 *\n");
    assert!(wrong_order[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error
            && d.message
                .contains("SAN disambiguation must use file before rank")
    }));
}

#[test]
fn nonstandard_tag_escapes_are_preserved_with_warnings() {
    let games = parse_pgn("[Event \"C:\\tmp\"]\n[Result \"*\"]\n\n*\n");
    assert_eq!(
        games[0].tags.get("Event").map(String::as_str),
        Some("C:\\tmp")
    );
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].result, "*");
    assert!(games[0]
        .diagnostics
        .iter()
        .any(|d| d.severity == PgnSeverity::Warning && d.message.contains("nonstandard escape")));
    let serialized = serialize_pgn(&games);
    assert!(serialized.contains(r#"[Event "C:\\tmp"]"#), "{serialized}");
}

#[test]
fn malformed_multiline_and_trailing_tags_are_structural_errors() {
    let multiline = parse_pgn("[Event \"broken\ntag\"]\n[Result \"*\"]\n\n*\n");
    assert!(multiline[0]
        .diagnostics
        .iter()
        .any(|d| { d.severity == PgnSeverity::Error && d.message.contains("before end of line") }));

    let trailing = parse_pgn("[Event \"ok\" trailing]\n[Result \"*\"]\n\n*\n");
    assert!(trailing[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("unexpected text after quoted value")
    }));
}

#[test]
fn export_wrapping_respects_line_width_and_comment_boundaries() {
    let input = include_str!("fixtures/annotated-multigame.pgn");
    let serialized = serialize_pgn(&parse_pgn(input));
    assert!(serialized.contains(
        ";main line note
2. Nf3"
    ));
    assert!(serialized.contains(
        ";mate note
0-1"
    ));
    for line in serialized.lines() {
        assert!(
            line.chars().count() < 80,
            "export line exceeds 79 printing characters: {:?} ({})",
            line,
            line.chars().count()
        );
    }
}

#[test]
fn export_tag_values_cannot_emit_control_characters() {
    let mut games = parse_pgn("[Result \"*\"]\n\n*\n");
    games[0]
        .tags
        .insert("Event".into(), "line\nbreak\ttab".into());
    let serialized = serialize_pgn(&games);
    assert!(serialized.contains("[Event \"line break tab\"]"));
    assert!(!serialized.lines().any(|line| line.contains('\t')));
}

#[test]
fn overlong_import_lines_are_diagnosed_without_being_discarded() {
    let long_comment = "x".repeat(300);
    let input = format!("[Result \"*\"]\n\n1. e4 {{{}}} e5 *\n", long_comment);
    let games = parse_pgn(&input);
    assert_eq!(games.len(), 1);
    assert!(games[0].movetext.contains(&long_comment));
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning && d.message.contains("255-character import limit")
    }));
}

#[test]
fn bom_and_percent_escape_lines_are_accepted_as_pgn_container_data() {
    let input = "\u{feff}[Result \"1-0\"]\n%embed arbitrary export data\n\n1. e4 e5 1-0\n";
    let games = parse_pgn(input);
    assert_eq!(games.len(), 1);
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert_eq!(games[0].result, "1-0");
}

#[test]
fn common_annotation_symbols_round_trip_without_chess_move_errors() {
    let input = "[Result \"1-0\"]\n\n1. e4! e5?! 2. Nf3 += Nc6 +- 1-0\n";
    let games = parse_pgn(input);
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert!(games[0].movetext.contains("+="));
    assert!(games[0].movetext.contains("+-"));
    let reparsed = parse_pgn(&serialize_pgn(&games));
    assert!(reparsed[0].valid, "{:?}", reparsed[0].diagnostics);
    assert_eq!(reparsed[0].movetext, games[0].movetext);
}

#[test]
fn result_tokens_cannot_be_followed_by_more_moves() {
    let games = parse_pgn("[Result \"1-0\"]\n\n1. e4 1-0 e5\n");
    assert!(!games[0].valid);
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("followed by additional movetext")
    }));
}

#[test]
fn redundant_top_level_results_are_not_imported_as_movetext() {
    let games = parse_pgn("[Result \"1-0\"]\n\n1. e4 e5 1-0 1-0\n");
    assert!(games[0]
        .diagnostics
        .iter()
        .any(|d| d.message.contains("multiple top-level PGN result tokens")));
    assert_eq!(games[0].result, "1-0");
    assert!(!games[0].movetext.contains("1-0"));
}

#[test]
fn terminal_checkmate_or_stalemate_cannot_have_an_unknown_result() {
    let mate = parse_pgn("[Result \"*\"]\n\n1. f3 e5 2. g4 Qh4# *\n");
    assert!(mate[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error
            && d.message.contains("final position is checkmate")
            && d.message.contains("rather than '0-1'")
    }));

    let stalemate = parse_pgn(concat!(
        "[SetUp \"1\"]\n",
        "[FEN \"7k/5Q2/6K1/8/8/8/8/8 b - - 0 1\"]\n",
        "[Result \"*\"]\n\n*\n"
    ));
    assert!(stalemate[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error
            && d.message.contains("final position is stalemate")
            && d.message.contains("rather than '1/2-1/2'")
    }));
}

#[test]
fn fen_material_bounds_are_validated() {
    let games = parse_pgn(
        "[SetUp \"1\"]\n[FEN \"Q3k3/Q7/Q7/Q7/Q7/Q7/Q7/QQQK4 w - - 0 1\"]\n[Result \"*\"]\n\n*\n",
    );
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("impossible number of queens")
    }));
}

#[test]
fn fen_promotion_material_conservation_is_validated() {
    let games = parse_pgn(
        "[SetUp \"1\"]\n[FEN \"7k/8/8/8/8/8/PPPPPPPP/K3Q2Q w - - 0 1\"]\n[Result \"*\"]\n\n*\n",
    );
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("impossible pawn/promotion material")
    }));
}

#[test]
fn out_of_range_nags_are_errors_and_zero_is_a_warning() {
    let invalid = parse_pgn("[Result \"*\"]\n\n1. e4 $256 e5 *\n");
    assert!(invalid[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("outside the valid 0-255 range")
    }));
    let zero = parse_pgn("[Result \"*\"]\n\n1. e4 $0 e5 *\n");
    assert!(zero[0]
        .diagnostics
        .iter()
        .any(|d| { d.severity == PgnSeverity::Warning && d.message.contains("placeholder") }));
}

#[test]
fn overflowing_move_numbers_are_structural_errors() {
    let games = parse_pgn("[Result \"*\"]\n\n999999999999999999999999 e4 *\n");
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("too large or malformed")
    }));
}

#[test]
fn import_format_move_numbers_may_omit_or_separate_periods() {
    let games = parse_pgn("[Result \"1-0\"]\n\n1 e4 1 . . . c5 2 . Nf3 Nc6 1-0\n");
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert!(games[0].movetext.contains("1 e4"));
    assert!(games[0].movetext.contains("1... c5"));
    assert!(games[0].movetext.contains("2. Nf3"));
    assert!(!games[0]
        .diagnostics
        .iter()
        .any(|d| { d.severity == PgnSeverity::Error || d.message.contains("move number") }));
}

#[test]
fn self_delimiting_unknown_result_marker_does_not_require_whitespace() {
    let games = parse_pgn("[Result \"*\"]\n\n1. e4 e5*\n");
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert_eq!(games[0].result, "*");
    assert!(games[0].movetext.contains("e5"));
}

#[test]
fn bare_continuation_ellipsis_is_preserved_with_a_warning() {
    let games = parse_pgn("[Result \"*\"]\n\n1. e4 {comment} ... c5 *\n");
    assert!(games[0].movetext.contains("... c5"));
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning
            && d.message.contains("continuation marker has no integer")
    }));
}

#[test]
fn unicode_ellipsis_move_numbers_and_explicit_continuation_variations_validate() {
    let games = parse_pgn("[Result \"*\"]\n\n1. e4 1…c5 (2. Nf3 Nc6) 2. Nf3 *\n");
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert!(games[0].movetext.contains("1…"));
    assert!(games[0].movetext.contains("( 2. Nf3 Nc6 )"));
}

#[test]
fn setup_zero_overrides_an_inconsistent_fen_tag() {
    let games = parse_pgn(concat!(
        "[SetUp \"0\"]\n",
        "[FEN \"7k/8/8/8/8/8/8/K7 w - - 0 1\"]\n",
        "[Result \"*\"]\n\n1. e4 *\n"
    ));
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning && d.message.contains("FEN tag is ignored")
    }));
}

#[test]
fn strict_and_lenient_import_modes_distinguish_invalid_chess_moves() {
    let players = pending_players();
    let input =
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 2. Ke3 *\n";
    let strict = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(strict.rejected_invalid, 1);
    assert_eq!(strict.ready, 0);
    assert_eq!(strict.items[0].status, PgnImportStatus::RejectedInvalid);

    let lenient = parse_and_plan_pgn_import(&players, input, PgnImportMode::Lenient);
    assert_eq!(lenient.ready, 1);
    assert_eq!(lenient.items[0].target_round, Some(1));
    assert!(lenient.items[0].error_count > 0);
}

#[test]
fn import_plan_detects_result_round_color_ambiguity_and_duplicate_mismatches() {
    let mut white = player(1, "Alice");
    let mut black = player(2, "Bob");
    reciprocal_records(&mut white, &mut black, 1, GameResultKind::Played, 1.0);
    reciprocal_records(&mut white, &mut black, 2, GameResultKind::Pending, 0.0);
    let players = vec![white, black];

    let result_mismatch =
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"0-1\"]\n\n1. e4 e5 0-1\n";
    let strict = parse_and_plan_pgn_import(&players, result_mismatch, PgnImportMode::Strict);
    assert_eq!(strict.rejected_mismatch, 1);
    assert!(strict.items[0].diagnostics.iter().any(|d| d
        .message
        .contains("differs from the recorded tournament result")));
    let lenient = parse_and_plan_pgn_import(&players, result_mismatch, PgnImportMode::Lenient);
    assert_eq!(lenient.ready, 1);

    let wrong_round =
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"9\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, wrong_round, PgnImportMode::Strict);
    assert_eq!(plan.rejected_mismatch, 1);
    assert!(plan.items[0]
        .reason
        .as_deref()
        .is_some_and(|reason| reason.contains("Round tag")));

    let ambiguous = "[White \"Alice\"]\n[Black \"Bob\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, ambiguous, PgnImportMode::Strict);
    assert_eq!(plan.ambiguous_pairings, 1);

    let duplicate = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n\n[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"1-0\"]\n\n1. d4 d5 1-0\n";
    let plan = parse_and_plan_pgn_import(&players, duplicate, PgnImportMode::Lenient);
    assert_eq!(plan.ready, 1);
    assert_eq!(plan.duplicates, 1);
}

#[test]
fn import_plan_does_not_overwrite_existing_moves_with_result_only_pgn() {
    let mut players = pending_players();
    players[0].games[0].moves = Some("1. e4 e5".into());
    players[1].games[0].moves = Some("1. e4 e5".into());
    let input = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n*\n";
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(plan.ready, 0);
    assert_eq!(plan.no_movetext, 1);
    assert_eq!(plan.items[0].status, PgnImportStatus::NoMovetext);
    assert!(plan.items[0].overwrite_existing);
}

#[test]
fn import_plan_marks_movetext_that_would_overwrite_existing_moves() {
    let mut players = pending_players();
    players[0].games[0].moves = Some("1. d4 d5".into());
    players[1].games[0].moves = Some("1. d4 d5".into());
    let input = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(plan.ready, 1);
    assert_eq!(plan.items[0].status, PgnImportStatus::Ready);
    assert!(plan.items[0].overwrite_existing);
    assert!(plan.items[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning && d.message.contains("overwrite existing movetext")
    }));
}

#[test]
fn import_plan_detects_duplicate_pairings_even_when_one_round_tag_is_missing() {
    let players = pending_players();
    let input = concat!(
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n\n",
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Result \"*\"]\n\n1. d4 d5 *\n"
    );
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Lenient);
    assert_eq!(plan.ready, 1);
    assert_eq!(plan.duplicates, 1);
    assert_eq!(plan.items[1].status, PgnImportStatus::Duplicate);
}

#[test]
fn strict_rejected_duplicate_first_copy_does_not_block_a_later_valid_copy() {
    let players = pending_players();
    let input = concat!(
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 2. Ke3 *\n\n",
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n"
    );
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(plan.rejected_invalid, 1);
    assert_eq!(plan.ready, 1);
    assert_eq!(plan.duplicates, 0);
    assert_eq!(plan.items[0].status, PgnImportStatus::RejectedInvalid);
    assert_eq!(plan.items[1].status, PgnImportStatus::Ready);
}

#[test]
fn import_plan_rejects_ambiguous_roster_names_instead_of_guessing() {
    let mut players = pending_players();
    let mut duplicate = player(3, "Alice");
    duplicate.games.push(GameRecord {
        round: 2,
        opponent_id: 2,
        opponent_name: "Bob".into(),
        color: Color::White,
        points: 0.0,
        kind: GameResultKind::Pending,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    players.push(duplicate);
    let input = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(plan.unmatched_players, 1);
    assert_eq!(plan.items[0].status, PgnImportStatus::UnmatchedPlayers);
    assert!(plan.items[0]
        .reason
        .as_deref()
        .is_some_and(|reason| reason.contains("ambiguous")));
}

#[test]
fn import_plan_detects_reversed_colors_and_unknown_players() {
    let mut alice = player(1, "Alice");
    let mut bob = player(2, "Bob");
    // In the tournament Alice actually had black against Bob.
    alice.games.push(GameRecord {
        round: 1,
        opponent_id: 2,
        opponent_name: "Bob".into(),
        color: Color::Black,
        points: 0.0,
        kind: GameResultKind::Pending,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    bob.games.push(GameRecord {
        round: 1,
        opponent_id: 1,
        opponent_name: "Alice".into(),
        color: Color::White,
        points: 0.0,
        kind: GameResultKind::Pending,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    let players = vec![alice, bob];
    let reversed =
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, reversed, PgnImportMode::Strict);
    assert_eq!(plan.rejected_mismatch, 1);
    assert!(plan.items[0]
        .reason
        .as_deref()
        .is_some_and(|reason| reason.contains("colors are reversed")));

    let unknown =
        "[White \"Alice\"]\n[Black \"Missing\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, unknown, PgnImportMode::Strict);
    assert_eq!(plan.unmatched_players, 1);
}

#[test]
fn metadata_correction_preserves_annotations_and_corrects_authoritative_fields() {
    let mut white = player(1, "Alice");
    let mut black = player(2, "Bob");
    white.player.rating = Some(2401);
    black.player.rating = Some(2320);
    reciprocal_records(&mut white, &mut black, 1, GameResultKind::Played, 1.0);
    let players = vec![white, black];
    let input = r#"[Event "Wrong Event"]
[Site "Wrong City"]
[Date "1900.01.01"]
[White "alice"]
[Black "bob"]
[Round "1"]
[Result "0-1"]

1. e4! {annotated} e5 $2 0-1
"#;
    let adjusted = adjust_pgn(
        &TournamentMeta {
            city: Some("Vienna".into()),
            start_date: Some("2025/01/02".into()),
            ..TournamentMeta::new("Championship", Format::Swiss, 1)
        },
        &players,
        input,
        false,
    );
    assert!(adjusted.contains(r#"[Event "Championship"]"#));
    assert!(adjusted.contains(r#"[Site "Vienna"]"#));
    assert!(adjusted.contains(r#"[Date "2025.01.02"]"#));
    assert!(adjusted.contains(r#"[White "Alice"]"#));
    assert!(adjusted.contains(r#"[Black "Bob"]"#));
    assert!(adjusted.contains(r#"[WhiteElo "2401"]"#));
    assert!(adjusted.contains(r#"[BlackElo "2320"]"#));
    assert!(adjusted.contains(r#"[Result "1-0"]"#));
    assert!(adjusted.contains("e4! {annotated} e5 $2 1-0"));
    let reparsed = parse_pgn(&adjusted);
    assert!(reparsed[0].valid, "{:?}", reparsed[0].diagnostics);
}

#[test]
fn metadata_correction_adds_a_missing_structural_result_tag() {
    let players = pending_players();
    let input = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n\n1. e4 e5\n";
    let adjusted = adjust_pgn(
        &TournamentMeta::new("Championship", Format::Swiss, 1),
        &players,
        input,
        false,
    );
    assert!(adjusted.contains("[Result \"*\"]"));
    assert!(adjusted.contains("1. e4 e5 *"));
}

#[test]
fn tournament_pgn_export_preserves_annotations_and_reparses_as_valid_pgn() {
    let mut white = player(1, "Alice");
    let black = player(2, "Bob");
    white.games.push(GameRecord {
        round: 1,
        opponent_id: 2,
        opponent_name: "Bob".into(),
        color: Color::White,
        points: 0.0,
        kind: GameResultKind::Played,
        bye_type: None,
        moves: Some("1. f3! {prepared} e5 (1... c5 $1) 2. g4 Qh4# ;mate note\n".to_string()),
        board_games: Vec::new(),
    });
    let mut white_two = player(3, "Carol");
    let black_two = player(4, "Dan");
    white_two.games.push(GameRecord {
        round: 1,
        opponent_id: 4,
        opponent_name: "Dan".into(),
        color: Color::White,
        points: 1.0,
        kind: GameResultKind::Played,
        bye_type: None,
        moves: Some("1. e4!? e5 $1 2. Nf3 Nc6 1-0".to_string()),
        board_games: Vec::new(),
    });
    let pgn = pgn_export(
        &TournamentMeta::new("Test", Format::Swiss, 1),
        &[white, black, white_two, black_two],
    );
    assert!(pgn.contains("f3!"));
    assert!(pgn.contains("{prepared}"));
    assert!(pgn.contains("( 1... c5 $1 )"));
    assert!(pgn.contains(";mate note\n0-1"), "{pgn}");
    assert!(pgn.contains("e4!?"));
    assert!(pgn.contains("$1"));

    let reparsed = parse_pgn(&pgn);
    assert_eq!(reparsed.len(), 2);
    assert!(
        reparsed.iter().all(|game| game.valid),
        "unexpected diagnostics: {:?}",
        reparsed
            .iter()
            .map(|game| &game.diagnostics)
            .collect::<Vec<_>>()
    );
    assert_eq!(reparsed[0].result, "0-1");
    assert_eq!(reparsed[1].result, "1-0");
}

#[test]
fn import_plan_reports_reversed_colors_even_across_a_return_pairing() {
    let mut alice = player(1, "Alice");
    let bob = player(2, "Bob");
    // Round 1: Alice is black. Round 2 is the return fixture with Alice white.
    alice.games.push(GameRecord {
        round: 1,
        opponent_id: 2,
        opponent_name: "Bob".into(),
        color: Color::Black,
        points: 0.0,
        kind: GameResultKind::Pending,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    alice.games.push(GameRecord {
        round: 2,
        opponent_id: 2,
        opponent_name: "Bob".into(),
        color: Color::White,
        points: 0.0,
        kind: GameResultKind::Pending,
        bye_type: None,
        moves: None,
        board_games: Vec::new(),
    });
    let players = vec![alice, bob];
    let input = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(plan.rejected_mismatch, 1);
    assert!(plan.items[0]
        .reason
        .as_deref()
        .is_some_and(|reason| reason.contains("colors are reversed")));
}

#[test]
fn malformed_event_date_and_elo_tags_are_validation_errors() {
    let games = parse_pgn(concat!(
        "[EventDate \"2024.02.30\"]\n",
        "[WhiteElo \"unknown\"]\n",
        "[BlackElo \"-\"]\n",
        "[Result \"*\"]\n\n*\n"
    ));
    assert!(games[0]
        .diagnostics
        .iter()
        .any(|d| { d.severity == PgnSeverity::Error && d.message.contains("EventDate tag") }));
    assert!(games[0]
        .diagnostics
        .iter()
        .any(|d| { d.severity == PgnSeverity::Error && d.message.contains("WhiteElo tag") }));
    assert!(!games[0]
        .diagnostics
        .iter()
        .any(|d| d.message.contains("BlackElo tag")));
}

#[test]
fn malformed_standard_result_and_date_tags_are_validation_errors() {
    let games = parse_pgn("[Date \"2025-01-01\"]\n[Round \"0\"]\n[Result \"win\"]\n\n1. e4 e5 *\n");
    assert!(!games[0].valid);
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("Date tag '2025-01-01' is malformed")
    }));
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("Round tag '0' is malformed")
    }));
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("Result tag 'win' is not a valid")
    }));
}

#[test]
fn unicode_move_suffix_annotations_are_preserved_as_nonstandard_annotations() {
    let games = parse_pgn("[Result \"*\"]\n\n1. e4‼ e5⁈ *\n");
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert!(games[0].movetext.contains("e4‼"));
    assert!(games[0].movetext.contains("e5⁈"));
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning && d.message.contains("nonstandard move annotation")
    }));
}

#[test]
fn standalone_movetext_warns_that_tag_pairs_are_not_stored_as_moves() {
    let game = validate_movetext_for_result("[Event \"Copied\"]\n\n1. e4 e5", Some("1-0"))
        .expect("movetext parses");
    assert!(game.valid, "{:?}", game.diagnostics);
    assert!(game.diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Warning && d.message.contains("tag pairs are not part")
    }));
}

#[test]
fn zero_move_numbers_are_structural_movetext_errors() {
    let games = parse_pgn("[Result \"*\"]\n\n0. e4 *\n");
    assert!(!games[0].valid);
    assert!(games[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("move number '0.' is zero")
    }));
}

#[test]
fn multipart_hyphen_and_unknown_round_tags_are_valid_pgn() {
    for round in ["3.1", "4.1.2", "-", "?"] {
        let input = format!("[Round \"{round}\"]\n[Result \"*\"]\n\n*\n");
        let games = parse_pgn(&input);
        assert!(
            !games[0]
                .diagnostics
                .iter()
                .any(|d| { d.severity == PgnSeverity::Error && d.message.contains("Round tag") }),
            "round {round}: {:?}",
            games[0].diagnostics
        );
    }
}

#[test]
fn positional_annotation_symbols_round_trip_as_annotations() {
    let input = "[Result \"*\"]\n\n1. e4 e5 ↑ 2. Nf3 Nc6 ⊕ *\n";
    let games = parse_pgn(input);
    assert!(games[0].valid, "{:?}", games[0].diagnostics);
    assert!(games[0].movetext.contains('↑'));
    assert!(games[0].movetext.contains('⊕'));
}

#[test]
fn multipart_round_tags_match_their_primary_tournament_round() {
    let players = pending_players();
    let input =
        "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1.2\"]\n[Result \"*\"]\n\n1. e4 e5 *\n";
    let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
    assert_eq!(plan.ready, 1);
    assert_eq!(plan.items[0].target_round, Some(1));
}

#[test]
fn calendar_impossible_dates_are_rejected_but_leap_days_are_accepted() {
    let invalid = parse_pgn("[Date \"2023.02.29\"]\n[Result \"*\"]\n\n*\n");
    assert!(invalid[0].diagnostics.iter().any(|d| {
        d.severity == PgnSeverity::Error && d.message.contains("Date tag '2023.02.29' is malformed")
    }));
    let leap = parse_pgn("[Date \"2024.02.29\"]\n[Result \"*\"]\n\n*\n");
    assert!(!leap[0]
        .diagnostics
        .iter()
        .any(|d| { d.severity == PgnSeverity::Error && d.message.contains("Date tag") }));
}
