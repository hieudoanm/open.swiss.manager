//! The reports tab — file exports an arbiter sends out after the tournament:
//! FIDE TRF16, PGN of the games, and the Swiss-Manager interchange XML files.

use rune::{row, text, Align, El};
use rune_kit::{Button, ControlSize, Kit};

use super::{body_row, cell_text, head_row, notice_line, page, sheet, W};
use crate::data;
use crate::state::State;

fn export_row(label: &str, detail: &str, kind: &'static str, index: usize, k: &Kit) -> El {
    body_row(
        vec![
            cell_text(label, W::Flex(2.0), Align::Start, k),
            cell_text(detail, W::Flex(4.0), Align::Start, k),
            super::cell_el(
                W::Fixed(110.0),
                row().center().child(
                    Button::new("Export")
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut State, _: &mut rune::Tx| {
                            data::export_report(s, kind);
                        })
                        .build(k),
                ),
            ),
        ],
        index,
        false,
        k,
    )
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();
    children.push(notice_line(&s.notice, k));

    let head = head_row(
        &[
            (W::Flex(2.0), "Report", Align::Start),
            (W::Flex(4.0), "Contents", Align::Start),
            (W::Fixed(110.0), "", Align::Center),
        ],
        k,
    );
    let rows = vec![
        export_row(
            "FIDE TRF16",
            "Fixed-width rating report for the federation — names, ratings, round results, byes.",
            "trf",
            0,
            k,
        ),
        export_row(
            "PGN games",
            "Every recorded game with tournament headers, one PGN file.",
            "pgn",
            1,
            k,
        ),
        export_row(
            "Players XML",
            "Swiss-Manager interchange format — the player list with ratings and federations.",
            "players-xml",
            2,
            k,
        ),
        export_row(
            "Results XML",
            "Swiss-Manager interchange format — round-by-round results.",
            "results-xml",
            3,
            k,
        ),
    ];
    children.push(sheet(head, rows, k));
    children.push(
        text(
            "Exports are written to ~/Documents/OpenSwissManager/ and named after the tournament.",
        )
        .font(k.ty.caption())
        .color(k.c.text_faint),
    );
    page(k, children)
}
