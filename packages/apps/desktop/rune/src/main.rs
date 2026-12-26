use rune::{App, AppSpec, Cx, El, Key, KeyEvent};
use swiss_manager_rune::state::{Screen, State, Tab};
use swiss_manager_rune::{data, theme, views};

/// Keyboard-first result entry on the pairings grid: 1 white wins,
/// 0 black wins, 5/D draw, arrows move between boards. `AppSpec::on_key` is
/// the bubble-phase hook — keys a focused text input consumes (the first
/// table field on the grid) never reach it, so entry stays conflict-free.
fn on_key(s: &mut State, ev: &KeyEvent, _: &mut rune::Tx) -> bool {
    if s.projector {
        // Display-only mode: Escape leaves it, and the result-entry keys
        // must not reach the underlying pairings grid.
        if matches!(ev.key, Key::Escape) {
            s.projector = false;
        }
        return true;
    }
    if s.screen != Screen::Workspace || s.tab != Tab::Pairings {
        return false;
    }
    if s.tformat.is_team() {
        // Team matches are recorded through the board-level sheet — a bare
        // aggregate keypress would bypass its validation.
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
        use swiss_core::types::GameResultKind;
        if ev.mods.shift {
            let kind = if score == 1.0 {
                GameResultKind::WhiteForfeitWin
            } else if score == 0.0 {
                GameResultKind::BlackForfeitWin
            } else {
                GameResultKind::Played
            };
            data::enter_result_kind(s, board, score, kind);
        } else {
            data::enter_result(s, board, score);
        }
        return true;
    }
    false
}

fn view_fn(s: &State, cx: &mut Cx<State>) -> El {
    cx.no_focus_rescue();
    let kit = theme::classic_kit(s.theme.effective(cx.system_dark()));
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
