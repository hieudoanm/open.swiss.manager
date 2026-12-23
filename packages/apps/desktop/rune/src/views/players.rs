//! The players grid — Nr / Name / Title / Rtg / Fed and the entry row,
//! mirroring the original Swiss-Manager player list.

use rune::{col, row, Align, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

use super::{
    body_row, cell_el, cell_num, cell_text, empty_hint, head_row, notice_line, page, sheet, W,
};
use crate::data;
use crate::state::State;

fn entry_row(s: &State, k: &Kit) -> El {
    let name = TextInput::new(&s.player_name)
        .label("Player name")
        .placeholder("Name")
        .width(None)
        .on_edit(|s: &mut State| &mut s.player_name)
        .on_submit(|s: &mut State, _| data::submit_player_row(s))
        .build(k);
    let title = TextInput::new(&s.player_title)
        .label("Title")
        .placeholder("GM")
        .width(None)
        .on_edit(|s: &mut State| &mut s.player_title)
        .on_submit(|s: &mut State, _| data::submit_player_row(s))
        .build(k);
    let rating = TextInput::new(&s.player_rating)
        .label("Rating")
        .placeholder("2500")
        .width(None)
        .on_edit(|s: &mut State| &mut s.player_rating)
        .on_submit(|s: &mut State, _| data::submit_player_row(s))
        .build(k);
    let fed = TextInput::new(&s.player_fed)
        .label("Federation")
        .placeholder("NED")
        .width(None)
        .on_edit(|s: &mut State| &mut s.player_fed)
        .on_submit(|s: &mut State, _| data::submit_player_row(s))
        .build(k);

    let editing = s.editing_player.is_some();
    let mut actions = row().gap(6.0).child(
        Button::new(if editing { "Save player" } else { "Add player" })
            .variant(ButtonVariant::Submit)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut State, _: &mut rune::Tx| data::submit_player_row(s))
            .build(k),
    );
    if editing {
        actions = actions.child(
            Button::new("Cancel")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State, _: &mut rune::Tx| data::cancel_edit_player(s))
                .build(k),
        );
    }

    row()
        .w_full()
        .gap(6.0)
        .items_end()
        .child(row().grow(1.0).flex_basis(0.0).gap(6.0).children([
            col().grow(3.0).flex_basis(0.0).min_w(0.0).child(name),
            col().w(56.0).child(title),
            col().w(72.0).child(rating),
            col().w(64.0).child(fed),
        ]))
        .child(actions)
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();
    children.push(entry_row(s, k));
    children.push(notice_line(&s.notice, k));

    let head = head_row(
        &[
            (W::Fixed(40.0), "No.", Align::End),
            (W::Flex(3.0), "Participant name", Align::Start),
            (W::Fixed(52.0), "Title", Align::Center),
            (W::Fixed(64.0), "Rating", Align::End),
            (W::Fixed(56.0), "Fed.", Align::Center),
            (W::Fixed(232.0), "", Align::End),
        ],
        k,
    );

    let mut rows = Vec::new();
    for (index, player) in s.players.iter().enumerate() {
        let name = player.name.clone();
        let active = player.active;
        let player_id = player.id;
        let edit = Button::new("Edit")
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::begin_edit_player(s, player_id);
            })
            .build(k);
        let has_bye = s.next_byes.iter().any(|n| n == &player.name);
        let bye_name = player.name.clone();
        let bye = Button::new(if has_bye { "Bye ✓" } else { "Bye" })
            .variant(if has_bye {
                ButtonVariant::Submit
            } else {
                ButtonVariant::Outline
            })
            .control_size(ControlSize::Small)
            .disabled(!active || s.current_round >= s.total_rounds)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::toggle_bye(s, &bye_name.clone());
            })
            .build(k);
        let withdraw = if active {
            Button::new("Withdraw")
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::withdraw_player(s, &name.clone());
                })
                .build(k)
        } else {
            Button::new("Re-enter")
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::reenter_player(s, &name.clone());
                })
                .build(k)
        };
        let name_color = if active {
            k.c.text_base
        } else {
            k.c.text_faint
        };
        let seed = player.seed.unwrap_or(index as i64 + 1);
        rows.push(body_row(
            vec![
                cell_num(seed.to_string(), W::Fixed(40.0), k),
                super::cell_text_color(
                    if active {
                        player.name.clone()
                    } else {
                        format!("{} (withdrawn)", player.name)
                    },
                    W::Flex(3.0),
                    Align::Start,
                    name_color,
                    k,
                ),
                cell_text(
                    player.title.clone().unwrap_or_default(),
                    W::Fixed(52.0),
                    Align::Center,
                    k,
                ),
                cell_num(
                    player.rating.map(|r| r.to_string()).unwrap_or_default(),
                    W::Fixed(64.0),
                    k,
                ),
                cell_text(
                    player.federation.clone().unwrap_or_default(),
                    W::Fixed(56.0),
                    Align::Center,
                    k,
                ),
                cell_el(
                    W::Fixed(232.0),
                    row()
                        .gap(4.0)
                        .justify_end()
                        .child(edit)
                        .child(bye)
                        .child(withdraw),
                ),
            ],
            index,
            false,
            k,
        ));
    }
    if rows.is_empty() {
        rows.push(empty_hint(
            "No players yet — add the first player above.",
            k,
        ));
    }

    children.push(sheet(head, rows, k));
    page(k, children)
}
