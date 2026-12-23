//! The standings grid — rank, name, score and the tiebreak columns, the same
//! dense cross-table the original Swiss-Manager shows.

use rune::{text, Align, El};
use rune_kit::Kit;

use super::{body_row, cell_num, cell_text, empty_hint, head_row, page, sheet, W};
use crate::state::State;

fn fmt_points(points: f64) -> String {
    if (points.fract()).abs() < f64::EPSILON {
        format!("{}", points as i64)
    } else {
        format!("{points:.1}")
    }
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();

    let head = head_row(
        &[
            (W::Fixed(40.0), "Rk.", Align::End),
            (W::Flex(3.0), "Participant name", Align::Start),
            (W::Fixed(52.0), "Title", Align::Center),
            (W::Fixed(56.0), "Rating", Align::End),
            (W::Fixed(44.0), "P", Align::End),
            (W::Fixed(44.0), "W", Align::End),
            (W::Fixed(44.0), "D", Align::End),
            (W::Fixed(44.0), "L", Align::End),
            (W::Fixed(56.0), "Pts.", Align::End),
            (W::Fixed(72.0), "Buchh.", Align::End),
            (W::Fixed(72.0), "S.-B.", Align::End),
            (W::Fixed(72.0), "Progr.", Align::End),
        ],
        k,
    );

    let mut rows = Vec::new();
    for (index, standing) in s.standings.iter().enumerate() {
        let player = &standing.player;
        rows.push(body_row(
            vec![
                cell_num(standing.rank.to_string(), W::Fixed(40.0), k),
                cell_text(&*player.name, W::Flex(3.0), Align::Start, k),
                cell_text(
                    player.title.clone().unwrap_or_default(),
                    W::Fixed(52.0),
                    Align::Center,
                    k,
                ),
                cell_num(
                    player.rating.map(|r| r.to_string()).unwrap_or_default(),
                    W::Fixed(56.0),
                    k,
                ),
                cell_num(standing.played.to_string(), W::Fixed(44.0), k),
                cell_num(standing.won.to_string(), W::Fixed(44.0), k),
                cell_num(standing.drawn.to_string(), W::Fixed(44.0), k),
                cell_num(standing.lost.to_string(), W::Fixed(44.0), k),
                cell_num(fmt_points(standing.points), W::Fixed(56.0), k),
                cell_num(fmt_points(standing.buchholz), W::Fixed(72.0), k),
                cell_num(fmt_points(standing.sonneborn_berger), W::Fixed(72.0), k),
                cell_num(fmt_points(standing.progress), W::Fixed(72.0), k),
            ],
            index,
            false,
            k,
        ));
    }
    if rows.is_empty() {
        rows.push(empty_hint(
            "Standings appear once the first results are recorded.",
            k,
        ));
    }

    children.push(sheet(head, rows, k));
    children.push(
        text("Tiebreak columns follow the tournament's configured tiebreak order.")
            .font(k.ty.caption())
            .color(k.c.text_faint),
    );
    page(k, children)
}
