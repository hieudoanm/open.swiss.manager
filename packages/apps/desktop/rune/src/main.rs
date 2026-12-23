use rune::{App, AppSpec, Cx, El, Key, KeyEvent};
use swiss_manager_rune::state::{Screen, State, Tab};
use swiss_manager_rune::{data, theme, views};

/// Keyboard-first result entry, active only on the pairings grid (which has
/// no text inputs, so no focus conflicts): 1 white wins, 0 black wins,
/// 5/D draw, arrows move between boards.
fn on_key(s: &mut State, ev: &KeyEvent, _: &mut rune::Tx) -> bool {
    if s.screen != Screen::Workspace || s.tab != Tab::Pairings {
        return false;
    }
    if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt {
        return false;
    }
    let score = match &ev.key {
        Key::Text(text) if text == "1" => Some(1.0),
        Key::Text(text) if text == "0" => Some(0.0),
        Key::Text(text) if text == "5" || text.eq_ignore_ascii_case("d") => Some(0.5),
        Key::Down => {
            data::move_keyboard(s, 1);
            return true;
        }
        Key::Up => {
            data::move_keyboard(s, -1);
            return true;
        }
        _ => None,
    };
    if let (Some(score), Some(board)) = (score, s.keyboard_board) {
        data::enter_result(s, board, score);
        return true;
    }
    false
}

fn view_fn(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let kit = theme::classic_kit(dark);
    views::view(s, &kit)
}

fn main() {
    let spec = AppSpec {
        on_key: Some(on_key),
        min_size: Some((860.0, 540.0)),
        ..AppSpec::without_init("OpenSwissManager", (1180.0, 760.0), view_fn)
    };
    App::new(spec).init(State::new).run();
}
