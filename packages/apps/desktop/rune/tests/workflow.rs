//! Integration tests: the full arbiter workflow through the data layer —
//! create a tournament, enter players, pair rounds, record results, check
//! standings — plus view-tree construction for every screen.

use swiss_manager_rune::data;
use swiss_manager_rune::state::{Screen, State, Tab};
use swiss_manager_rune::views::pairings::result_label;

#[test]
fn create_tournament_opens_workspace_on_players_tab() {
    let mut s = State::test();
    s.new_name.text = String::from("Club Championship");
    s.new_rounds.text = String::from("5");
    data::create_tournament(&mut s);
    assert_eq!(s.screen, Screen::Workspace);
    assert_eq!(s.tab, Tab::Players);
    assert_eq!(s.tname, "Club Championship");
    assert_eq!(s.total_rounds, 5);
    assert!(s.new_name.text.is_empty());
}

#[test]
fn create_tournament_requires_a_name() {
    let mut s = State::test();
    data::create_tournament(&mut s);
    assert_eq!(s.screen, Screen::List);
    assert!(!s.notice.is_empty());
}

#[test]
fn add_players_and_pair_first_round() {
    let mut s = State::test();
    s.new_name.text = String::from("Open");
    data::create_tournament(&mut s);
    for (name, rating) in [
        ("Alpha", "2600"),
        ("Beta", "2500"),
        ("Gamma", "2400"),
        ("Delta", "2300"),
    ] {
        s.player_name.text = name.to_string();
        s.player_rating.text = rating.to_string();
        s.player_title.text = String::from("GM");
        s.player_fed.text = String::from("NED");
        data::add_player(&mut s);
    }
    assert_eq!(s.players.len(), 4);
    assert_eq!(s.players[0].name, "Alpha");
    assert_eq!(s.players[0].rating, Some(2600));
    assert_eq!(s.players[0].title.as_deref(), Some("GM"));
    assert_eq!(s.players[0].federation.as_deref(), Some("NED"));
    // Inputs clear after each entry.
    assert!(s.player_name.text.is_empty());

    data::pair_round(&mut s);
    assert_eq!(s.current_round, 1);
    assert_eq!(s.active_round, 1);
    assert_eq!(s.boards.len(), 2);
    assert!(s.boards.iter().all(|b| b.black.is_some()));
    // The keyboard cursor starts on the first unfinished board.
    assert_eq!(s.keyboard_board, Some(0));
}

#[test]
fn keyboard_result_entry_flows_through_rounds() {
    let mut s = State::test();
    s.new_name.text = String::from("Keyboard");
    data::create_tournament(&mut s);
    for name in ["A", "B", "C", "D"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);

    // Enter a white win on board one: the cursor auto-advances to board two.
    data::enter_result(&mut s, 0, 1.0);
    assert!(s.boards[0].finished());
    assert_eq!(s.keyboard_board, Some(1));
    // Draw on board two: the round is complete, cursor clears.
    data::enter_result(&mut s, 1, 0.5);
    assert!(s.boards.iter().all(|b| b.finished()));
    assert_eq!(s.keyboard_board, None);

    // Standings reflect the results.
    let leader = s
        .standings
        .iter()
        .max_by(|a, b| a.points.partial_cmp(&b.points).unwrap())
        .unwrap();
    assert!(leader.points >= 1.0);

    // Round two pairs only after completion.
    data::pair_round(&mut s);
    assert_eq!(s.current_round, 2);
    assert_eq!(s.boards.len(), 2);
    assert_eq!(s.keyboard_board, Some(0));
}

#[test]
fn keyboard_navigation_wraps() {
    let mut s = State::test();
    s.new_name.text = String::from("Nav");
    data::create_tournament(&mut s);
    for name in ["A", "B", "C", "D"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    assert_eq!(s.keyboard_board, Some(0));
    data::move_keyboard(&mut s, 1);
    assert_eq!(s.keyboard_board, Some(1));
    data::move_keyboard(&mut s, 1);
    assert_eq!(s.keyboard_board, Some(0));
    data::move_keyboard(&mut s, -1);
    assert_eq!(s.keyboard_board, Some(1));
}

#[test]
fn withdraw_and_reenter_player() {
    let mut s = State::test();
    s.new_name.text = String::from("Withdraw");
    data::create_tournament(&mut s);
    for name in ["A", "B"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::withdraw_player(&mut s, "A");
    assert!(!s.players.iter().find(|p| p.name == "A").unwrap().active);
    data::reenter_player(&mut s, "A");
    assert!(s.players.iter().find(|p| p.name == "A").unwrap().active);
}

#[test]
fn close_returns_to_list_with_new_counts() {
    let mut s = State::test();
    s.new_name.text = String::from("Listed");
    data::create_tournament(&mut s);
    s.player_name.text = String::from("Player");
    data::add_player(&mut s);
    data::close_tournament(&mut s);
    assert_eq!(s.screen, Screen::List);
    let row = s.tournaments.iter().find(|t| t.name == "Listed").unwrap();
    assert_eq!(row.players, 1);
}

#[test]
fn result_labels_use_classic_notation() {
    assert_eq!(result_label("1-0"), "1:0");
    assert_eq!(result_label("0-1"), "0:1");
    assert_eq!(result_label("1/2-1/2"), "½:½");
    assert_eq!(result_label("½-½"), "½:½");
}

#[test]
fn tiebreak_chain_loads_with_the_workspace() {
    let mut s = State::test();
    s.new_name.text = String::from("Tiebreak Open");
    data::create_tournament(&mut s);
    // The default Swiss chain loads and aligns with standings values.
    assert!(!s.tiebreaks.is_empty());
    assert_eq!(s.tiebreaks[0], swiss_core::types::TiebreakKey::Points);

    for name in ["One", "Two", "Three", "Four"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);
    data::enter_result(&mut s, 1, 0.5);
    data::reload_standings(&mut s);
    assert!(!s.standings.is_empty());
    for standing in &s.standings {
        assert_eq!(standing.tiebreak_values.len(), s.tiebreaks.len());
    }
}

#[test]
fn first_table_offset_persists_per_tournament() {
    let mut s = State::test();
    s.new_name.text = String::from("Venue Open");
    data::create_tournament(&mut s);
    assert_eq!(s.first_table, 1);
    let tid = s.tid;

    s.first_table_edit.text = String::from("21");
    data::set_first_table(&mut s);
    assert_eq!(s.first_table, 21);
    assert_eq!(s.first_table_edit.text, "21");

    // Reopening the tournament restores the offset from the sidecar.
    data::open_tournament(&mut s, tid);
    assert_eq!(s.first_table, 21);

    // Input that cannot parse falls back to table 1 without panicking.
    s.first_table_edit.text = String::from("not-a-number");
    data::set_first_table(&mut s);
    assert_eq!(s.first_table, 1);
}

#[test]
fn venue_sidecar_stays_per_database() {
    // Two tournaments in one database keep independent offsets.
    let mut s = State::test();
    s.new_name.text = String::from("Section A");
    data::create_tournament(&mut s);
    let first = s.tid;
    s.first_table_edit.text = String::from("1");
    data::set_first_table(&mut s);

    s.screen = swiss_manager_rune::state::Screen::List;
    s.new_name.text = String::from("Section B");
    data::create_tournament(&mut s);
    let second = s.tid;
    s.first_table_edit.text = String::from("40");
    data::set_first_table(&mut s);

    data::open_tournament(&mut s, first);
    assert_eq!(s.first_table, 1);
    data::open_tournament(&mut s, second);
    assert_eq!(s.first_table, 40);
}

#[test]
fn trf_export_writes_a_file() {
    let mut s = State::test();
    s.new_name.text = String::from("Export Open");
    data::create_tournament(&mut s);
    for name in [
        "Exporter One",
        "Exporter Two",
        "Exporter Three",
        "Exporter Four",
    ] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);
    data::export_report(&mut s, "trf");
    assert!(s.notice.starts_with("Exported "), "notice: {}", s.notice);
    let path = s.notice.trim_start_matches("Exported ").trim().to_string();
    let contents = std::fs::read_to_string(&path).expect("trf file exists");
    assert!(contents.contains("Export Open"));
    assert!(contents.contains("Exporter One"));
    let _ = std::fs::remove_file(path);

    data::export_report(&mut s, "pgn");
    assert!(s.notice.starts_with("Exported "));
}

#[test]
fn edit_player_corrects_rating_and_name() {
    let mut s = State::test();
    s.new_name.text = String::from("Edit Open");
    data::create_tournament(&mut s);
    s.player_name.text = String::from("Typo Nmae");
    s.player_rating.text = String::from("2400");
    s.player_title.text = String::from("GM");
    data::add_player(&mut s);
    let id = s.players[0].id;

    data::begin_edit_player(&mut s, id);
    assert_eq!(s.editing_player, Some(id));
    assert_eq!(s.player_name.text, "Typo Nmae");
    assert_eq!(s.player_rating.text, "2400");

    s.player_name.text = String::from("Correct Name");
    s.player_rating.text = String::from("2412");
    data::save_edit_player(&mut s);
    assert!(s.editing_player.is_none());
    assert_eq!(s.players[0].name, "Correct Name");
    assert_eq!(s.players[0].rating, Some(2412));
    assert_eq!(s.players[0].title.as_deref(), Some("GM"));
    // Inputs are cleared for the next add.
    assert!(s.player_name.text.is_empty());
}

#[test]
fn edit_player_cancel_leaves_record_untouched() {
    let mut s = State::test();
    s.new_name.text = String::from("Cancel Open");
    data::create_tournament(&mut s);
    s.player_name.text = String::from("Original");
    data::add_player(&mut s);
    let id = s.players[0].id;

    data::begin_edit_player(&mut s, id);
    s.player_name.text = String::from("Changed");
    data::cancel_edit_player(&mut s);
    data::reload_players(&mut s);
    assert_eq!(s.players[0].name, "Original");
    assert!(s.editing_player.is_none());
}

#[test]
fn delete_tournament_requires_confirmation() {
    let mut s = State::test();
    s.new_name.text = String::from("Doomed Open");
    data::create_tournament(&mut s);
    let id = s.tid;
    data::close_tournament(&mut s);
    let count_before = s.tournaments.len();

    // First click only arms.
    data::delete_tournament(&mut s, id);
    assert_eq!(s.tournaments.len(), count_before);
    assert_eq!(s.confirm_delete, Some(id));

    // Second click deletes.
    data::delete_tournament(&mut s, id);
    assert_eq!(s.tournaments.len(), count_before - 1);
    assert!(s.tournaments.iter().all(|t| t.id != id));
    assert!(s.confirm_delete.is_none());
}

#[test]
fn tournament_info_saves_and_appears_in_trf() {
    let mut s = State::test();
    s.new_name.text = String::from("Info Open");
    data::create_tournament(&mut s);
    s.info_city.text = String::from("Wijk aan Zee");
    s.info_federation.text = String::from("NED");
    s.info_start.text = String::from("2026-01-17");
    s.info_end.text = String::from("2026-02-01");
    s.info_arbiter.text = String::from("IA Tester");
    data::save_tournament_info(&mut s);
    assert_eq!(s.notice, "Tournament information saved.");

    // Reloading the tournament restores the fields.
    let id = s.tid;
    s.info_city.text.clear();
    data::open_tournament(&mut s, id);
    assert_eq!(s.info_city.text, "Wijk aan Zee");
    assert_eq!(s.info_arbiter.text, "IA Tester");

    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);
    data::export_report(&mut s, "trf");
    let path = s.notice.trim_start_matches("Exported ").trim().to_string();
    let trf = std::fs::read_to_string(&path).expect("trf exists");
    assert!(trf.contains("Wijk aan Zee"), "city missing: {trf}");
    assert!(trf.contains("NED"), "federation missing: {trf}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn results_are_correctable_and_forfeits_record() {
    use swiss_core::types::GameResultKind;
    let mut s = State::test();
    s.new_name.text = String::from("Correction Open");
    data::create_tournament(&mut s);
    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);
    assert!(s.boards[0].finished());

    // A finished board ignores plain entry until armed for correction.
    data::enter_result(&mut s, 0, 0.0);
    assert_eq!(s.boards[0].result.as_deref(), Some("1-0"));

    data::correct_result(&mut s, 0);
    assert_eq!(s.correcting_board, Some(0));
    data::enter_result(&mut s, 0, 0.0);
    assert_eq!(s.boards[0].result.as_deref(), Some("0-1"));
    assert!(s.correcting_board.is_none());

    // Forfeit outcomes overwrite through the same path.
    data::correct_result(&mut s, 0);
    data::enter_result_kind(&mut s, 0, 1.0, GameResultKind::WhiteForfeitWin);
    assert!(s.boards[0].finished());
    data::reload_standings(&mut s);
    let winner = s.standings.iter().find(|st| st.points == 1.0);
    assert!(winner.is_some());
}

#[test]
fn unpair_round_rolls_back_until_results_exist() {
    let mut s = State::test();
    s.new_name.text = String::from("Unpair Open");
    data::create_tournament(&mut s);
    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    assert_eq!(s.current_round, 1);
    assert_eq!(s.boards.len(), 2);

    // First click arms, second removes the pairings and rolls back.
    data::unpair_round(&mut s);
    assert_eq!(s.current_round, 1);
    data::unpair_round(&mut s);
    assert_eq!(s.current_round, 0);
    assert!(s.boards.is_empty());

    // Once results exist the core refuses, and the notice explains why.
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);
    data::unpair_round(&mut s);
    data::unpair_round(&mut s);
    assert!(s.notice.contains("correct results"), "notice: {}", s.notice);
    assert_eq!(s.current_round, 1);
}

#[test]
fn requested_bye_excludes_player_and_scores_bye_points() {
    let mut s = State::test();
    s.new_name.text = String::from("Bye Open");
    data::create_tournament(&mut s);
    for name in ["Alpha", "Beta", "Gamma", "Delta", "Epsilon"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }

    // Grant Delta a requested bye for round 1 before pairing; the score is
    // the tournament-configured bye points. Toggling is idempotent
    // in both directions.
    data::toggle_bye(&mut s, "Delta");
    assert_eq!(s.next_byes, vec![String::from("Delta")]);
    data::toggle_bye(&mut s, "Delta");
    assert!(s.next_byes.is_empty());
    data::toggle_bye(&mut s, "Delta");
    assert_eq!(s.next_byes.len(), 1);

    // Pairing round 1 excludes Delta and keeps the half-point bye:
    // four remaining players make two pairings plus Delta's bye row.
    data::pair_round(&mut s);
    assert_eq!(s.boards.len(), 3);
    let bye_board = s
        .boards
        .iter()
        .find(|b| b.black.is_none())
        .expect("bye row");
    assert_eq!(bye_board.white, "Delta");
    let paired: Vec<&str> = s
        .boards
        .iter()
        .filter(|b| b.black.is_some())
        .flat_map(|b| [b.white.as_str(), b.black.as_deref().unwrap()])
        .collect();
    assert!(!paired.contains(&"Delta"));

    // The tournament-configured bye points (default 1.0) show in standings.
    let delta = s.standings.iter().find(|st| st.player.name == "Delta");
    assert_eq!(delta.map(|st| st.points), Some(1.0));
}

#[test]
fn colors_swap_before_result_and_lock_after() {
    let mut s = State::test();
    s.new_name.text = String::from("Colors Open");
    data::create_tournament(&mut s);
    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    let white_before = s.boards[0].white.clone();
    let black_before = s.boards[0].black.clone().unwrap();

    data::swap_colors(&mut s, 0);
    assert_eq!(s.boards[0].white, black_before);
    assert_eq!(s.boards[0].black.as_deref(), Some(white_before.as_str()));

    // Once a result exists the swap is refused and the board is unchanged.
    data::enter_result(&mut s, 0, 1.0);
    let white_played = s.boards[0].white.clone();
    data::swap_colors(&mut s, 0);
    assert!(
        s.notice.contains("colors are bound"),
        "notice: {}",
        s.notice
    );
    assert_eq!(s.boards[0].white, white_played);
}

fn team_tournament() -> State {
    let mut s = State::test();
    s.new_name.text = String::from("League");
    s.new_format = 4; // Team Swiss
    s.new_boards.text = String::from("2");
    data::create_tournament(&mut s);
    for team in ["Alpha", "Beta", "Gamma", "Delta"] {
        s.player_name.text = team.to_string();
        data::add_player(&mut s);
    }
    // Two-member lineups for every team.
    for team_index in 0..4 {
        let team_id = s.players[team_index].id;
        data::open_roster(&mut s, team_id);
        for (member, rating) in [("first", "2500"), ("second", "2400")] {
            s.roster_name.text = format!("{} {}", s.players[team_index].name, member);
            s.roster_rating.text = rating.to_string();
            data::add_roster_member(&mut s);
        }
    }
    s
}

#[test]
fn team_roster_management_and_validation() {
    let mut s = team_tournament();
    let team_id = s.players[0].id;
    data::open_roster(&mut s, team_id);
    let roster = &s.players[0].admin.roster;
    assert_eq!(roster.len(), 2);
    assert_eq!(roster[0].board_number, Some(1));
    assert_eq!(roster[1].board_number, Some(2));
    assert!(data::roster_problems(&s, team_id).is_empty());

    // Reordering swaps board numbers.
    let second_id = roster[1].id.clone();
    data::move_roster_member(&mut s, &second_id, -1);
    let roster = &s.players[0].admin.roster;
    assert_eq!(
        roster
            .iter()
            .find(|m| m.board_number == Some(1))
            .unwrap()
            .id,
        second_id
    );

    // Removal closes the board-number gap.
    let first_id = roster[0].id.clone();
    data::remove_roster_member(&mut s, &first_id);
    let roster = &s.players[0].admin.roster;
    assert_eq!(roster.len(), 1);
    assert_eq!(roster[0].board_number, Some(1));
}

#[test]
fn team_match_records_board_level_results() {
    let mut s = team_tournament();
    data::pair_round(&mut s);
    assert_eq!(s.boards.len(), 2, "two matches on two boards");

    data::open_team_entry(&mut s, 0);
    assert_eq!(s.team_entry, Some(0));
    let (_, first_roster, second_roster) = data::team_entry_lineup(&s).expect("lineup");
    assert_eq!(first_roster.len(), 2);
    assert_eq!(second_roster.len(), 2);

    // Board 1: white side wins; board 2: draw.
    data::enter_team_board(&mut s, 1, 1.0);
    data::enter_team_board(&mut s, 2, 0.5);
    data::record_team_match(&mut s);
    assert!(s.notice.is_empty(), "notice: {}", s.notice);
    assert!(s.boards[0].result.is_some(), "match recorded");
    assert_eq!(s.team_entry, None, "panel closes after recording");

    // The persisted sheet is color-accurate with alternating colors:
    // odd boards put the first team on White, even boards on Black.
    let players = s
        .store
        .as_ref()
        .unwrap()
        .tournament_players(s.tid)
        .expect("players");
    let first_name = s.boards[0].white.clone();
    let first = players
        .iter()
        .find(|p| p.player.name == first_name)
        .expect("first team");
    let sheet = &first.games[0].board_games;
    assert_eq!(sheet.len(), 2);
    let first_ids: Vec<String> = first_roster_ids(&s, &first_name);
    assert!(first_ids.contains(&sheet[0].white_player_id));
    assert!(first_ids.contains(&sheet[1].black_player_id));
    // First team won board 1 and drew board 2 — a 1.5-0.5 aggregate win,
    // stored as 2.0 in the tournament's match-points scoring scale.
    assert_eq!(first.games[0].points, 2.0);
    let totals = swiss_core::team::team_board_totals(sheet);
    assert_eq!(totals, (1.5, 0.5));
}

fn first_roster_ids(s: &State, team_name: &str) -> Vec<String> {
    s.players
        .iter()
        .find(|p| p.name == team_name)
        .map(|p| p.admin.roster.iter().map(|m| m.id.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn team_match_requires_a_complete_sheet() {
    let mut s = team_tournament();
    data::pair_round(&mut s);
    data::open_team_entry(&mut s, 0);
    data::enter_team_board(&mut s, 1, 1.0);
    data::record_team_match(&mut s);
    assert!(s.notice.contains("Board 2"), "notice: {}", s.notice);
    assert!(s.boards[0].result.is_none());
}

#[test]
fn pdf_export_writes_pairing_and_standings_sheets() {
    let mut s = State::test();
    s.new_name.text = String::from("Print Open");
    data::create_tournament(&mut s);
    for name in ["Alpha", "Beta", "Gamma", "Delta"] {
        s.player_name.text = name.to_string();
        data::add_player(&mut s);
    }
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);

    data::export_pdf(&mut s, "pairings");
    assert!(s.notice.contains("Exported"), "notice: {}", s.notice);
    let pairings_path = s
        .notice
        .strip_prefix("Exported ")
        .expect("export path")
        .to_string();
    let bytes = std::fs::read(&pairings_path).expect("pairings pdf");
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(bytes.windows(5).any(|w| w == b"%%EOF"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Alpha"), "sheet contains the player names");

    data::export_pdf(&mut s, "standings");
    assert!(s.notice.contains("Exported"), "notice: {}", s.notice);
    let standings_path = s
        .notice
        .strip_prefix("Exported ")
        .expect("export path")
        .to_string();
    let bytes = std::fs::read(&standings_path).expect("standings pdf");
    assert!(bytes.starts_with(b"%PDF-1.4"));
}

#[test]
fn chess_results_config_roundtrips_and_upload_validates() {
    let mut s = State::test();
    s.new_name.text = String::from("Online Open");
    data::create_tournament(&mut s);
    s.player_name.text = String::from("Alpha");
    data::add_player(&mut s);
    s.player_name.text = String::from("Beta");
    data::add_player(&mut s);

    // Persist credentials, then reopen the tournament to prove round-trip.
    s.cr_number.text = String::from("1234567");
    s.cr_security.text = String::from("0123456789abcdef0123456789abcdef");
    data::save_cr_config(&mut s);
    assert!(s.notice.contains("saved"), "notice: {}", s.notice);
    let tid = s.tid;
    s.cr_number.text.clear();
    s.cr_security.text.clear();
    data::open_tournament(&mut s, tid);
    assert_eq!(s.cr_number.text, "1234567");
    assert_eq!(s.cr_security.text, "0123456789abcdef0123456789abcdef");

    // Upload refuses while players lack chess-results Uids — before any
    // network traffic happens.
    data::pair_round(&mut s);
    data::upload_round_to_chess_results(&mut s);
    assert!(s.notice.contains("Uid"), "notice: {}", s.notice);

    // A malformed security id is rejected even earlier.
    s.cr_security.text = String::from("short");
    data::upload_round_to_chess_results(&mut s);
    assert!(s.notice.contains("security id"), "notice: {}", s.notice);
}
