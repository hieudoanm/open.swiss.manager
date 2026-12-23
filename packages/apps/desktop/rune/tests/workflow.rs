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
