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
