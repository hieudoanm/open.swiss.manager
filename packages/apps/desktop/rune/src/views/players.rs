//! The players grid — Nr / Name / Title / Rtg / Fed and the entry row,
//! mirroring the original Swiss-Manager player list.

use rune::{col, el, row, text, Align, El};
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

    let uid = TextInput::new(&s.player_uid)
        .label("CR-Uid")
        .placeholder("123456")
        .width(None)
        .on_edit(|s: &mut State| &mut s.player_uid)
        .on_submit(|s: &mut State, _| data::submit_player_row(s))
        .build(k);

    let group = TextInput::new(&s.player_group)
        .label("Grp")
        .placeholder("A")
        .width(None)
        .on_edit(|s: &mut State| &mut s.player_group)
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
    } else {
        actions = actions.child(
            Button::new(if s.import_open {
                "Close import"
            } else {
                "Import…"
            })
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut State, _: &mut rune::Tx| s.import_open = !s.import_open)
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
            col().w(76.0).child(uid),
            col().w(52.0).child(group),
        ]))
        .child(actions)
}

/// The import panel: player files found in the import folder, one click
/// each — TRF, CSV, Swiss-Manager XML and chess-results XML auto-detect.
fn import_panel(_s: &State, k: &Kit) -> El {
    let files = data::importable_files();
    let mut list = row().gap(4.0);
    if files.is_empty() {
        list = list.child(
            text("No files yet — drop TRF, CSV or XML player files into ~/Documents/OpenSwissManager/import/")
                .font(k.ty.caption())
                .color(k.c.text_faint),
        );
    }
    for path in files {
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        list = list.child(
            Button::new(label)
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::import_players_file(s, &path.clone());
                })
                .build(k),
        );
    }
    col().w_full().gap(4.0).child(list)
}

fn roster_panel(s: &State, team_id: i64, k: &Kit) -> El {
    let Some(team) = s.players.iter().find(|p| p.id == team_id) else {
        return el();
    };
    let mut members: Vec<_> = team.admin.roster.clone();
    members.sort_by_key(|m| m.board_number.unwrap_or(u32::MAX));

    let head = head_row(
        &[
            (W::Fixed(48.0), "Bd.", Align::End),
            (W::Flex(3.0), "Lineup member", Align::Start),
            (W::Fixed(72.0), "Rating", Align::End),
            (W::Fixed(196.0), "", Align::End),
        ],
        k,
    );
    let mut rows = Vec::new();
    let member_count = members.len();
    for (index, member) in members.iter().enumerate() {
        let id = member.id.clone();
        let id_up = member.id.clone();
        let id_down = member.id.clone();
        rows.push(body_row(
            vec![
                cell_num(
                    member
                        .board_number
                        .map(|b| b.to_string())
                        .unwrap_or_default(),
                    W::Fixed(48.0),
                    k,
                ),
                cell_text(member.name.clone(), W::Flex(3.0), Align::Start, k),
                cell_num(
                    member.rating.map(|r| r.to_string()).unwrap_or_default(),
                    W::Fixed(72.0),
                    k,
                ),
                cell_el(
                    W::Fixed(196.0),
                    row()
                        .gap(4.0)
                        .justify_end()
                        .child(
                            Button::new("↑")
                                .variant(ButtonVariant::Outline)
                                .control_size(ControlSize::Small)
                                .disabled(index == 0)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    data::move_roster_member(s, &id_up.clone(), -1);
                                })
                                .build(k),
                        )
                        .child(
                            Button::new("↓")
                                .variant(ButtonVariant::Outline)
                                .control_size(ControlSize::Small)
                                .disabled(index + 1 >= member_count)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    data::move_roster_member(s, &id_down.clone(), 1);
                                })
                                .build(k),
                        )
                        .child(
                            Button::new("Remove")
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    data::remove_roster_member(s, &id.clone());
                                })
                                .build(k),
                        ),
                ),
            ],
            index,
            false,
            k,
        ));
    }
    if rows.is_empty() {
        rows.push(empty_hint(
            "No lineup members yet — add the first below.",
            k,
        ));
    }

    let name = TextInput::new(&s.roster_name)
        .label("Member name")
        .placeholder("Name")
        .width(None)
        .on_edit(|s: &mut State| &mut s.roster_name)
        .on_submit(|s: &mut State, _| data::add_roster_member(s))
        .build(k);
    let rating = TextInput::new(&s.roster_rating)
        .label("Rating")
        .placeholder("2400")
        .width(None)
        .on_edit(|s: &mut State| &mut s.roster_rating)
        .on_submit(|s: &mut State, _| data::add_roster_member(s))
        .build(k);

    let mut panel = col()
        .w_full()
        .gap(6.0)
        .child(
            row().w_full().items_center().child(
                text(format!("Lineup — {}", team.name))
                    .font(k.ty.small_medium)
                    .color(k.c.text_muted),
            ),
        )
        .child(sheet(head, rows, k))
        .child(
            row().w_full().gap(6.0).items_end().children([
                col().grow(3.0).flex_basis(0.0).min_w(0.0).child(name),
                col().w(80.0).child(rating),
                Button::new("Add to lineup")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State, _: &mut rune::Tx| data::add_roster_member(s))
                    .build(k),
                Button::new("Close")
                    .variant(ButtonVariant::Outline)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State, _: &mut rune::Tx| data::close_roster(s))
                    .build(k),
            ]),
        );

    for problem in data::roster_problems(s, team_id) {
        panel = panel.child(text(problem).font(k.ty.caption()).color(k.c.text_faint));
    }
    panel
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();
    children.push(entry_row(s, k));
    if s.import_open {
        children.push(import_panel(s, k));
    }
    children.push(notice_line(&s.notice, k));

    let head = head_row(
        &[
            (W::Fixed(40.0), "No.", Align::End),
            (W::Flex(3.0), "Participant name", Align::Start),
            (W::Fixed(52.0), "Title", Align::Center),
            (W::Fixed(64.0), "Rating", Align::End),
            (W::Fixed(56.0), "Fed.", Align::Center),
            (
                W::Fixed(if s.tformat.is_team() { 304.0 } else { 232.0 }),
                "",
                Align::End,
            ),
        ],
        k,
    );

    let mut rows = Vec::new();
    for (index, player) in s.players.iter().enumerate() {
        let name = player.name.clone();
        let active = player.active;
        let player_id = player.id;
        let roster_button = if s.tformat.is_team() {
            Some(
                Button::new("Roster")
                    .variant(ButtonVariant::Outline)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut State, _: &mut rune::Tx| {
                        data::open_roster(s, player_id);
                    })
                    .build(k),
            )
        } else {
            None
        };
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
                cell_el(W::Fixed(if s.tformat.is_team() { 304.0 } else { 232.0 }), {
                    let mut actions = row()
                        .gap(4.0)
                        .justify_end()
                        .child(edit)
                        .child(bye)
                        .child(withdraw);
                    if let Some(roster_button) = roster_button {
                        actions = actions.child(roster_button);
                    }
                    actions
                }),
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
    if let Some(team_id) = s.roster_team {
        children.push(roster_panel(s, team_id, k));
    }
    page(k, children)
}
