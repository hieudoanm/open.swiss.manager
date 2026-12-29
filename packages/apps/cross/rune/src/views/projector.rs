//! The projector display — the pairings of the active round (or the current
//! standings once the round is finished) in large type for the hall screen.
//! Display-only: results are entered in the normal workspace. Exit with the
//! button or the Escape key.

use rune::{col, el, row, text, Align, El, ScrollSpec};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::{body_row, cell_num, cell_text, head_row, sheet, W};
use crate::state::State;

pub fn view(s: &State, k: &Kit) -> El {
    let title = row()
        .w_full()
        .items_center()
        .child(text(&*s.tname).font(k.ty.ui_medium).color(k.c.text_base))
        .child(el().grow(1.0))
        .child(
            text(format!("Round {}", s.active_round.max(1)))
                .font(k.ty.body_medium)
                .color(k.c.text_muted),
        )
        .child(el().w(14.0))
        .child(
            Button::new("Exit projector")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State, _: &mut rune::Tx| {
                    s.projector = false;
                })
                .build(k),
        );

    let head = head_row(
        &[
            (W::Fixed(64.0), "Tbl.", Align::End),
            (W::Flex(3.0), "White", Align::Start),
            (W::Fixed(120.0), "Result", Align::Center),
            (W::Flex(3.0), "Black", Align::Start),
        ],
        k,
    );

    let mut rows = Vec::new();
    for (index, board) in s.boards.iter().enumerate() {
        let result = board
            .result
            .as_deref()
            .map(super::pairings::result_label)
            .unwrap_or_else(|| String::from("·"));
        let black = board.black.clone().unwrap_or_else(|| String::from("bye"));
        rows.push(body_row(
            vec![
                cell_num(
                    (s.first_table as usize + index).to_string(),
                    W::Fixed(64.0),
                    k,
                ),
                cell_text(&*board.white, W::Flex(3.0), Align::Start, k),
                cell_text(result, W::Fixed(120.0), Align::Center, k),
                cell_text(black, W::Flex(3.0), Align::Start, k),
            ],
            index,
            false,
            k,
        ));
    }
    if rows.is_empty() {
        rows.push(body_row(
            vec![cell_text(
                "No pairings for this round yet.",
                W::Flex(1.0),
                Align::Start,
                k,
            )],
            0,
            false,
            k,
        ));
    }

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(k.c.page)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .px(28.0)
                .py(20.0)
                .gap(14.0)
                .child(title)
                .child(sheet(head, rows, k)),
        )
}
