//! The reports tab — file exports an arbiter sends out after the tournament:
//! FIDE TRF16, PGN of the games, and the Swiss-Manager interchange XML files.

use rune::{col, row, text, Align, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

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

fn info_panel(s: &State, k: &Kit) -> El {
    let field = |edit: &rune::TextEdit,
                 label: &'static str,
                 placeholder: &'static str,
                 pick: fn(&mut State) -> &mut rune::TextEdit,
                 k: &Kit| {
        TextInput::new(edit)
            .label(label)
            .placeholder(placeholder)
            .width(None)
            .on_edit(pick)
            .on_submit(|s: &mut State, _| data::save_tournament_info(s))
            .build(k)
    };
    let city = field(&s.info_city, "City", "City", |s| &mut s.info_city, k);
    let federation = field(
        &s.info_federation,
        "Federation",
        "NED",
        |s| &mut s.info_federation,
        k,
    );
    let start = field(
        &s.info_start,
        "Start date",
        "2026-01-17",
        |s| &mut s.info_start,
        k,
    );
    let end = field(
        &s.info_end,
        "End date",
        "2026-01-25",
        |s| &mut s.info_end,
        k,
    );
    let arbiter = field(
        &s.info_arbiter,
        "Chief arbiter",
        "IA Name",
        |s| &mut s.info_arbiter,
        k,
    );
    let deputy = field(
        &s.info_deputy,
        "Deputy arbiter",
        "FA Name",
        |s| &mut s.info_deputy,
        k,
    );
    let time_control = field(
        &s.info_time_control,
        "Time control",
        "90 min + 30 sec",
        |s| &mut s.info_time_control,
        k,
    );

    col()
        .w_full()
        .gap(6.0)
        .child(
            text("Tournament information — printed on every report header")
                .font(k.ty.small_medium)
                .color(k.c.text_muted),
        )
        .child(row().w_full().gap(6.0).items_end().children([
            col().grow(2.0).flex_basis(0.0).min_w(0.0).child(city),
            col().w(90.0).child(federation),
            col().w(110.0).child(start),
            col().w(110.0).child(end),
        ]))
        .child(
            row().w_full().gap(6.0).items_end().children([
                col().grow(1.0).flex_basis(0.0).min_w(0.0).child(arbiter),
                col().grow(1.0).flex_basis(0.0).min_w(0.0).child(deputy),
                col()
                    .grow(1.0)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .child(time_control),
                col().child(
                    Button::new("Save information")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State, _: &mut rune::Tx| data::save_tournament_info(s))
                        .build(k),
                ),
            ]),
        )
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();
    children.push(info_panel(s, k));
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
