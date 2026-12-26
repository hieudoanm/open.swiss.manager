//! The tournament list — the application's main window in the original
//! Swiss-Manager: one dense table of tournaments, a New Tournament button,
//! and a create panel with the essential setup fields.

use rune::{col, el, row, text, Align, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Field, Kit, SegmentedControl, TextInput};

use super::{body_row, cell_num, cell_text, empty_hint, head_row, notice_line, page, sheet, W};
use crate::data;
use crate::state::State;

pub fn format_label(format: swiss_core::types::Format) -> &'static str {
    use swiss_core::types::Format::*;
    match format {
        Swiss => "Swiss system",
        RoundRobin => "Round robin",
        TeamSwiss => "Team Swiss",
        TeamRoundRobin => "Team round robin",
        SingleElimination => "Single elimination",
        DoubleElimination => "Double elimination",
        GroupStage => "Group stage + knockout",
        DoubleRoundRobin => "Double round robin",
    }
}

fn create_panel(s: &State, k: &Kit) -> El {
    let name = TextInput::new(&s.new_name)
        .label("Tournament name")
        .placeholder("Tournament name")
        .width(None)
        .on_edit(|s: &mut State| &mut s.new_name)
        .on_submit(|s: &mut State, _| data::create_tournament(s))
        .build(k);
    let rounds = TextInput::new(&s.new_rounds)
        .label("Rounds")
        .placeholder("7")
        .width(None)
        .on_edit(|s: &mut State| &mut s.new_rounds)
        .on_submit(|s: &mut State, _| data::create_tournament(s))
        .build(k);
    let formats = [
        "Swiss system",
        "Round robin",
        "Single elimination",
        "Double round robin",
        "Team Swiss",
        "Team round robin",
    ];
    let format = SegmentedControl::new(&formats, Some(s.new_format))
        .label("Tournament format")
        .fit()
        .on_pick(|s: &mut State, index, _tx| s.new_format = index)
        .build(k);

    col()
        .w_full()
        .px(10.0)
        .py(10.0)
        .gap(8.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .radius(6.0)
        .child(
            row().w_full().gap(8.0).children([
                Field::new()
                    .label("Name")
                    .control(name)
                    .build(k)
                    .grow(1.0)
                    .flex_basis(0.0),
                el().w(80.0)
                    .child(Field::new().label("Rounds").control(rounds).build(k)),
            ]),
        )
        .child(Field::new().label("Format").control(format).build(k))
        .child(if s.new_format == 4 || s.new_format == 5 {
            let boards = TextInput::new(&s.new_boards)
                .label("Boards per team")
                .placeholder("8")
                .width(None)
                .on_edit(|s: &mut State| &mut s.new_boards)
                .build(k);
            el().w(140.0)
                .child(Field::new().label("Lineup").control(boards).build(k))
        } else if s.new_format == 6 {
            let groups = TextInput::new(&s.new_groups)
                .label("Groups")
                .placeholder("2")
                .width(None)
                .on_edit(|s: &mut State| &mut s.new_groups)
                .build(k);
            el().w(140.0)
                .child(Field::new().label("Group stage").control(groups).build(k))
        } else {
            el()
        })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(el().grow(1.0))
                .child(
                    Button::new("Cancel")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State, _: &mut rune::Tx| {
                            s.create_open = false;
                        })
                        .build(k),
                )
                .child(
                    Button::new("Create")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State, _: &mut rune::Tx| {
                            data::create_tournament(s);
                        })
                        .build(k),
                ),
        )
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();

    children.push(
        row()
            .w_full()
            .items_center()
            .child(
                text("Tournaments")
                    .font(k.ty.body_medium)
                    .color(k.c.text_base),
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
                Button::new("New tournament")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State, _: &mut rune::Tx| {
                        s.create_open = !s.create_open;
                    })
                    .build(k),
            ),
    );

    children.push(notice_line(&s.notice, k));

    if s.create_open {
        children.push(create_panel(s, k));
    }

    let head = head_row(
        &[
            (W::Flex(3.0), "Name", Align::Start),
            (W::Fixed(150.0), "Format", Align::Start),
            (W::Fixed(70.0), "Rounds", Align::End),
            (W::Fixed(70.0), "Players", Align::End),
        ],
        k,
    );

    let mut rows = Vec::new();
    for (index, t) in s.tournaments.iter().enumerate() {
        let id = t.id;
        let armed = s.confirm_delete == Some(id);
        let open = Button::new("Open")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::open_tournament(s, id);
            })
            .build(k);
        let delete = Button::new(if armed { "Confirm?" } else { "Delete" })
            .variant(if armed {
                ButtonVariant::Danger
            } else {
                ButtonVariant::Outline
            })
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::delete_tournament(s, id);
            })
            .build(k);
        rows.push(body_row(
            vec![
                cell_text(&*t.name, W::Flex(3.0), Align::Start, k),
                cell_text(format_label(t.format), W::Fixed(150.0), Align::Start, k),
                cell_num(
                    if t.current_round > 0 {
                        format!("{}/{}", t.current_round, t.rounds)
                    } else {
                        format!("–/{}", t.rounds)
                    },
                    W::Fixed(70.0),
                    k,
                ),
                cell_num(t.players.to_string(), W::Fixed(70.0), k),
                super::cell_el(
                    W::Fixed(150.0),
                    row().gap(4.0).justify_end().child(open).child(delete),
                ),
            ],
            index,
            false,
            k,
        ));
    }
    if rows.is_empty() {
        rows.push(empty_hint(
            "No tournaments yet — create one with New tournament.",
            k,
        ));
    }

    children.push(sheet(head, rows, k));
    page(k, children)
}
