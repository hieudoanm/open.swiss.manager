//! The tournament workspace: a header with the tournament name and a
//! menu-strip of the working areas — Players, Pairings, Standings — like the
//! original Swiss-Manager tournament window.

use rune::{col, el, row, text, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, SegmentedControl};

use super::{pairings, players, reports, standings};
use crate::data;
use crate::state::{State, Tab};

pub fn view(s: &State, k: &Kit) -> El {
    let tabs = ["Players", "Pairings", "Standings", "Reports"];
    let strip = SegmentedControl::new(&tabs, Some(s.tab.index()))
        .label("Tournament sections")
        .fit()
        .on_pick(|s: &mut State, index, _tx| {
            s.tab = Tab::from_index(index);
        })
        .build(k);

    let header = row()
        .w_full()
        .h(46.0)
        .px(14.0)
        .items_center()
        .gap(10.0)
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(
            Button::new("‹ Tournaments")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State, _: &mut rune::Tx| data::close_tournament(s))
                .build(k),
        )
        .child(
            col()
                .gap(1.0)
                .child(
                    text(&*s.tname)
                        .font(k.ty.body_medium)
                        .color(k.c.text_base)
                        .truncate(),
                )
                .child(
                    text(if s.current_round > 0 {
                        format!(
                            "Round {} of {}",
                            s.current_round.min(s.total_rounds),
                            s.total_rounds
                        )
                    } else {
                        String::from("Not started")
                    })
                    .font(k.ty.caption())
                    .color(k.c.text_faint),
                ),
        )
        .child(el().grow(1.0))
        .child(
            Button::new(s.theme.label())
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State| s.theme = s.theme.cycle())
                .build(k),
        )
        .child(
            Button::new("Projector")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State, _: &mut rune::Tx| {
                    s.projector = true;
                })
                .build(k),
        )
        .child(strip);

    let content = match s.tab {
        Tab::Players => players::view(s, k),
        Tab::Pairings => pairings::view(s, k),
        Tab::Standings => standings::view(s, k),
        Tab::Reports => reports::view(s, k),
    };

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(k.c.page)
        .child(header)
        .child(content)
}
