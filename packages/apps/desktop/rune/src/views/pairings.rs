//! The pairings grid with keyboard-first result entry — the heart of the
//! original Swiss-Manager workflow. Focus sits on the next unfinished board;
//! 1 = white wins, 0 = black wins, 5 or D = draw; the arrow keys move
//! between boards and entry auto-advances.

use rune::{col, el, row, text, Align, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

use super::{
    body_row, cell_el, cell_num, cell_text, empty_hint, head_row, notice_line, page, sheet, W,
};
use crate::data;
use crate::state::State;

/// Normalize the stored result token into the classic `1:0` / `½:½` display.
pub fn result_label(result: &str) -> String {
    match result {
        "1-0" | "1:0" => String::from("1:0"),
        "0-1" | "0:1" => String::from("0:1"),
        "1/2-1/2" | "½-½" | "½:½" => String::from("½:½"),
        "+-" | "+:-" => String::from("+ −"),
        "-+" | "-:+" => String::from("− +"),
        "--" | "-:-" => String::from("− −"),
        other => other.to_string(),
    }
}

fn result_buttons(board: usize, swappable: bool, k: &Kit) -> El {
    use swiss_core::types::GameResultKind;
    let mut buttons = Vec::new();
    if swappable {
        buttons.push(
            Button::new("⇄")
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::swap_colors(s, board);
                })
                .build(k),
        );
    }
    buttons.extend([
        Button::new("1:0")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::enter_result(s, board, 1.0);
            })
            .build(k),
        Button::new("½:½")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::enter_result(s, board, 0.5);
            })
            .build(k),
        Button::new("0:1")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::enter_result(s, board, 0.0);
            })
            .build(k),
        Button::new("+−")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::enter_result_kind(s, board, 1.0, GameResultKind::WhiteForfeitWin);
            })
            .build(k),
        Button::new("−+")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State, _: &mut rune::Tx| {
                data::enter_result_kind(s, board, 0.0, GameResultKind::BlackForfeitWin);
            })
            .build(k),
    ]);
    row().gap(4.0).center().children(buttons)
}

fn round_strip(s: &State, k: &Kit) -> El {
    let mut strip = row()
        .items_center()
        .gap(4.0)
        .child(text("Round").font(k.ty.small).color(k.c.text_muted));
    let mut buttons = Vec::new();
    let last = s.current_round.max(1);
    for round in 1..=last {
        let selected = round == s.active_round;
        buttons.push(
            Button::new(round.to_string())
                .variant(if selected {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::set_active_round(s, round);
                })
                .build(k),
        );
    }
    strip = strip.children(buttons);

    let finished_round = !s.boards.is_empty()
        && s.boards
            .iter()
            .all(|board| board.finished() || board.black.is_none());
    let can_pair =
        s.active_round == s.current_round && s.current_round < s.total_rounds && finished_round;
    let label = format!("Pair round {}", s.current_round + 1);

    let first_table = TextInput::new(&s.first_table_edit)
        .label("First table number")
        .placeholder("1")
        .width(Some(56.0))
        .on_edit(|s: &mut State| &mut s.first_table_edit)
        .on_submit(|s: &mut State, _| data::set_first_table(s))
        .build(k);

    // Unpair is offered while the latest round is still untouched: once a
    // single result exists, correction is the supported path instead.
    let no_results = s.boards.iter().all(|board| board.result.is_none());
    let can_unpair = s.current_round > 0 && s.active_round == s.current_round && no_results;
    let armed = s.confirm_unpair == Some(s.active_round);
    let unpair = Button::new(if armed { "Confirm?" } else { "Unpair" })
        .variant(if armed {
            ButtonVariant::Danger
        } else {
            ButtonVariant::Outline
        })
        .control_size(ControlSize::Small)
        .disabled(!can_unpair)
        .on_press(|s: &mut State, _: &mut rune::Tx| data::unpair_round(s))
        .build(k);

    row()
        .w_full()
        .items_center()
        .child(strip)
        .child(el().w(8.0))
        .child(unpair)
        .child(el().grow(1.0))
        .child(text("First table").font(k.ty.small).color(k.c.text_muted))
        .child(first_table)
        .child(el().w(12.0))
        .child(
            Button::new(label)
                .variant(ButtonVariant::Submit)
                .control_size(ControlSize::Small)
                .disabled(!can_pair && s.current_round > 0)
                .on_press(|s: &mut State, _: &mut rune::Tx| data::pair_round(s))
                .build(k),
        )
}

/// The game-notation editor: SAN movetext for one finished board, validated
/// against its result before anything is stored.
fn moves_panel(s: &State, k: &Kit) -> Option<El> {
    let board_index = s.moves_board?;
    let board = s.boards.get(board_index)?;
    let input = TextInput::new(&s.moves_text)
        .label("Movetext (SAN)")
        .placeholder("1. e4 e5 2. Nf3 Nc6 …")
        .width(None)
        .on_edit(|s: &mut State| &mut s.moves_text)
        .on_submit(|s: &mut State, _| data::save_moves(s))
        .build(k);
    Some(
        col()
            .w_full()
            .gap(6.0)
            .child(
                text(format!(
                    "Game notation — {} vs {}",
                    board.white,
                    board.black.clone().unwrap_or_default()
                ))
                .font(k.ty.small_medium)
                .color(k.c.text_muted),
            )
            .child(
                row().w_full().gap(6.0).items_end().children([
                    col().grow(1.0).flex_basis(0.0).min_w(0.0).child(input),
                    Button::new("Save notation")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State, _: &mut rune::Tx| data::save_moves(s))
                        .build(k),
                    Button::new("Close")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State, _: &mut rune::Tx| data::close_moves_editor(s))
                        .build(k),
                ]),
            )
            .child(
                text("SAN without the final result token — validated against the board's result and exported into the PGN report.")
                    .font(k.ty.caption())
                    .color(k.c.text_faint),
            ),
    )
}

/// The substitution panel: the armed side plus the clickable pool of
/// players free in the round — one press performs the substitution.
fn substitution_panel(s: &State, k: &Kit) -> Option<El> {
    let (board_index, white_side) = s.sub_armed?;
    let board = s.boards.get(board_index)?;
    let paired = if white_side {
        board.white.clone()
    } else {
        board.black.clone().unwrap_or_default()
    };
    let pool = data::substitution_pool(s);
    let mut pool_row = row().gap(4.0);
    if pool.is_empty() {
        pool_row = pool_row.child(
            text("No free player in this round — everyone is paired or has a bye.")
                .font(k.ty.caption())
                .color(k.c.text_faint),
        );
    }
    for name in pool {
        pool_row = pool_row.child(
            Button::new(name.clone())
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::substitute_player(s, &name.clone());
                })
                .build(k),
        );
    }
    Some(
        col()
            .w_full()
            .gap(6.0)
            .child(
                row().w_full().items_center().gap(8.0).child(
                    text(format!(
                        "Substitute {paired} on board {} — pick the replacement:",
                        s.first_table as usize + board_index
                    ))
                    .font(k.ty.small_medium)
                    .color(k.c.text_muted),
                ),
            )
            .child(pool_row)
            .child(
                row().child(
                    Button::new("Cancel substitution")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State, _: &mut rune::Tx| {
                            data::cancel_substitution(s);
                        })
                        .build(k),
                ),
            ),
    )
}

/// The board-level match sheet: one row per board with the alternating
/// colors of team chess — the aggregate-white team has White on odd boards.
fn team_entry_panel(s: &State, k: &Kit) -> Option<El> {
    let (_index, first_roster, second_roster) = data::team_entry_lineup(s)?;
    let board_count = data::sheet_board_count(s, first_roster.len(), second_roster.len());
    if board_count == 0 {
        return None;
    }

    let head = head_row(
        &[
            (W::Fixed(40.0), "Bd.", Align::End),
            (W::Flex(3.0), "White", Align::Start),
            (W::Fixed(256.0), "Board result", Align::Center),
            (W::Flex(3.0), "Black", Align::Start),
        ],
        k,
    );
    let mut rows = Vec::new();
    for number in 1..=board_count {
        let odd = number % 2 == 1;
        let (first_member, second_member) =
            data::board_assignment(s, &first_roster, &second_roster, number);
        let (white_member, black_member) = if odd {
            (first_member.as_ref(), second_member.as_ref())
        } else {
            (second_member.as_ref(), first_member.as_ref())
        };
        let current = s.team_board_results.get(&number).copied();
        let button = |label: &str, points: f64, k: &Kit| {
            let selected = current.is_some_and(|(p, kind)| {
                (p - points).abs() < f64::EPSILON
                    && kind == swiss_core::types::GameResultKind::Played
            });
            Button::new(label)
                .variant(if selected {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                    data::enter_team_board(s, number, points);
                })
                .build(k)
        };
        rows.push(body_row(
            vec![
                cell_num(number.to_string(), W::Fixed(40.0), k),
                cell_el(
                    W::Flex(3.0),
                    row()
                        .gap(4.0)
                        .child(text(white_member.map(|m| m.name.as_str()).unwrap_or("—")))
                        .child(
                            Button::new("⇄")
                                .variant(ButtonVariant::Ghost)
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    // On odd boards the white side is the first team.
                                    data::cycle_substitute(s, number, odd);
                                })
                                .build(k),
                        ),
                ),
                cell_el(
                    W::Fixed(256.0),
                    row()
                        .gap(4.0)
                        .center()
                        .child(button("1:0", 1.0, k))
                        .child(button("½:½", 0.5, k))
                        .child(button("0:1", 0.0, k))
                        .child(
                            Button::new("+−")
                                .variant(
                                    if current.is_some_and(|(_, kind)| {
                                        kind == swiss_core::types::GameResultKind::WhiteForfeitWin
                                    }) {
                                        ButtonVariant::Submit
                                    } else {
                                        ButtonVariant::Outline
                                    },
                                )
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    data::enter_team_board_forfeit(s, number, true);
                                })
                                .build(k),
                        )
                        .child(
                            Button::new("−+")
                                .variant(
                                    if current.is_some_and(|(_, kind)| {
                                        kind == swiss_core::types::GameResultKind::BlackForfeitWin
                                    }) {
                                        ButtonVariant::Submit
                                    } else {
                                        ButtonVariant::Outline
                                    },
                                )
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    data::enter_team_board_forfeit(s, number, false);
                                })
                                .build(k),
                        ),
                ),
                cell_el(
                    W::Flex(3.0),
                    row()
                        .gap(4.0)
                        .child(text(black_member.map(|m| m.name.as_str()).unwrap_or("—")))
                        .child(
                            Button::new("⇄")
                                .variant(ButtonVariant::Ghost)
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State, _: &mut rune::Tx| {
                                    // On odd boards the black side is the second team.
                                    data::cycle_substitute(s, number, !odd);
                                })
                                .build(k),
                        ),
                ),
            ],
            number as usize,
            false,
            k,
        ));
    }

    let entered = s.team_board_results.len() as u32;
    Some(
        col()
            .w_full()
            .gap(6.0)
            .child(
                text(if s.team_subs.is_empty() {
                    String::from("Match sheet — enter every board, then record the match")
                } else {
                    String::from("Match sheet — lineup substituted this round (⇄ cycles reserves)")
                })
                .font(k.ty.small_medium)
                .color(k.c.text_muted),
            )
            .child(sheet(head, rows, k))
            .child(
                row().w_full().gap(8.0).items_center().child(
                    Button::new(format!(
                        "Record match result ({entered}/{board_count} boards)"
                    ))
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .disabled(entered < board_count)
                    .on_press(|s: &mut State, _: &mut rune::Tx| {
                        data::record_team_match(s);
                    })
                    .build(k),
                ),
            ),
    )
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();
    children.push(round_strip(s, k));
    children.push(notice_line(&s.notice, k));

    let head = head_row(
        &[
            (W::Fixed(36.0), "Tbl.", Align::End),
            (W::Flex(3.0), "White", Align::Start),
            (W::Fixed(226.0), "Result", Align::Center),
            (W::Flex(3.0), "Black", Align::Start),
        ],
        k,
    );

    let mut rows = Vec::new();
    for (index, board) in s.boards.iter().enumerate() {
        let active = s.keyboard_board == Some(index);
        let correcting = s.correcting_board == Some(index);
        let result_cell = if s.tformat.is_team() && board.black.is_some() && board.result.is_none()
        {
            cell_el(
                W::Fixed(226.0),
                row().center().child(
                    Button::new(if s.team_entry == Some(index) {
                        "Close sheet"
                    } else {
                        "Boards…"
                    })
                    .variant(ButtonVariant::Outline)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut State, _: &mut rune::Tx| {
                        data::open_team_entry(s, index);
                    })
                    .build(k),
                ),
            )
        } else if board.black.is_some() && (board.result.is_none() || correcting) {
            cell_el(
                W::Fixed(226.0),
                result_buttons(index, board.result.is_none(), k),
            )
        } else if let Some(result) = &board.result {
            // A finished result stays correctable until the reports go out:
            // pressing it re-opens the board's entry buttons.
            let label = result_label(result);
            let mut result_row = row().center().gap(4.0).child(
                Button::new(label)
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut State, _: &mut rune::Tx| {
                        data::correct_result(s, index);
                    })
                    .build(k),
            );
            if !s.tformat.is_team() {
                result_row = result_row.child(
                    Button::new("♪")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut State, _: &mut rune::Tx| {
                            data::open_moves_editor(s, index);
                        })
                        .build(k),
                );
            }
            cell_el(W::Fixed(226.0), result_row)
        } else {
            cell_el(
                W::Fixed(226.0),
                row()
                    .center()
                    .child(text("bye").font(k.ty.small).color(crate::theme::success())),
            )
        };
        let black_name = board.black.clone().unwrap_or_else(|| String::from("—"));
        // On unfinished boards the names are buttons: pressing one arms the
        // substitution panel with that side as the player being replaced.
        let substitutable = !s.tformat.is_team() && board.result.is_none() && board.black.is_some();
        let white_cell = if substitutable {
            cell_el(
                W::Flex(3.0),
                row().child(
                    Button::new(board.white.clone())
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut State, _: &mut rune::Tx| {
                            data::arm_substitution(s, index, true);
                        })
                        .build(k),
                ),
            )
        } else {
            cell_text(&*board.white, W::Flex(3.0), Align::Start, k)
        };
        let black_cell = if substitutable {
            cell_el(
                W::Flex(3.0),
                row().child(
                    Button::new(black_name.clone())
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut State, _: &mut rune::Tx| {
                            data::arm_substitution(s, index, false);
                        })
                        .build(k),
                ),
            )
        } else {
            cell_text(black_name, W::Flex(3.0), Align::Start, k)
        };
        rows.push(body_row(
            vec![
                cell_num(
                    (s.first_table as usize + index).to_string(),
                    W::Fixed(36.0),
                    k,
                ),
                white_cell,
                result_cell,
                black_cell,
            ],
            index,
            active,
            k,
        ));
    }
    if rows.is_empty() {
        rows.push(empty_hint(
            if s.players.len() < 2 {
                "Add at least two players, then pair round 1."
            } else {
                "No pairings yet — press the pair button for the next round."
            },
            k,
        ));
    }

    children.push(sheet(head, rows, k));
    if let Some(panel) = substitution_panel(s, k) {
        children.push(panel);
    }
    if let Some(panel) = moves_panel(s, k) {
        children.push(panel);
    }
    if s.tformat.is_team() {
        if let Some(panel) = team_entry_panel(s, k) {
            children.push(panel);
        }
    }
    children.push(
        row().w_full().child(
            text("Keyboard: ↑/↓ select board · 1 white wins · 0 black wins · 5/D draw · ⇧1/⇧0 forfeit · press a result to correct it")
                .font(k.ty.caption())
                .color(k.c.text_faint),
        ),
    );
    page(k, children)
}
