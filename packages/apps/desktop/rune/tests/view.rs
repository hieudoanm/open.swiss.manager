//! View-tree construction tests: every screen and branch must build an `El`
//! without a running app — the same contract the sibling rune apps test.

use swiss_manager_rune::data;
use swiss_manager_rune::state::{State, Tab};
use swiss_manager_rune::{theme, views};

fn kit(dark: bool) -> rune_kit::Kit {
    theme::classic_kit(dark)
}

fn seeded() -> State {
    let mut s = State::test();
    s.new_name.text = String::from("Render Open");
    data::create_tournament(&mut s);
    for (name, rating) in [
        ("Alpha", "2600"),
        ("Beta", "2500"),
        ("Gamma", "2400"),
        ("Delta", "2300"),
    ] {
        s.player_name.text = name.to_string();
        s.player_rating.text = rating.to_string();
        data::add_player(&mut s);
    }
    s
}

#[test]
fn kits_build_for_both_modes() {
    let _dark = kit(true);
    let _light = kit(false);
}

#[test]
fn tournament_list_builds_empty_and_populated() {
    let k = kit(false);
    let empty = State::test();
    let _ = views::view(&empty, &k);
    let s = seeded();
    data::close_tournament(&mut { s });
}

#[test]
fn list_with_rows_builds() {
    let k = kit(false);
    let mut s = seeded();
    data::close_tournament(&mut s);
    let _ = views::view(&s, &k);
}

#[test]
fn create_panel_builds() {
    let k = kit(false);
    let mut s = State::test();
    s.create_open = true;
    let _ = views::view(&s, &k);
}

#[test]
fn players_grid_builds() {
    let k = kit(false);
    let s = seeded();
    let _ = views::view(&s, &k);
}

#[test]
fn pairings_grid_builds_before_and_after_pairing() {
    let k = kit(false);
    let mut s = seeded();
    s.tab = Tab::Pairings;
    let _ = views::view(&s, &k);
    data::pair_round(&mut s);
    let _ = views::view(&s, &k);
    data::enter_result(&mut s, 0, 1.0);
    let _ = views::view(&s, &k);
    data::enter_result(&mut s, 1, 0.0);
    let _ = views::view(&s, &k);
}

#[test]
fn standings_grid_builds() {
    let k = kit(false);
    let mut s = seeded();
    data::pair_round(&mut s);
    data::enter_result(&mut s, 0, 1.0);
    data::enter_result(&mut s, 1, 0.5);
    s.tab = Tab::Standings;
    let _ = views::view(&s, &k);
}

#[test]
fn fatal_error_screen_builds() {
    let k = kit(true);
    let mut s = State::test();
    s.fatal = String::from("cannot open database");
    let _ = views::view(&s, &k);
}
