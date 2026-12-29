//! The standings grid — rank, name, score and the tiebreak columns, the same
//! dense cross-table the original Swiss-Manager shows. The tiebreak columns
//! follow the tournament's configured chain (`State::tiebreaks`), aligned
//! with `Standing::tiebreak_values`.

use rune::{text, Align, El};
use rune_kit::Kit;
use swiss_core::types::TiebreakKey;

use super::{body_row, cell_num, cell_text, empty_hint, head_row, page, sheet, W};
use crate::state::State;

pub(crate) fn fmt_points(points: f64) -> String {
    if (points.fract()).abs() < f64::EPSILON {
        format!("{}", points as i64)
    } else {
        format!("{points:.1}")
    }
}

/// Short column labels in the style Swiss-Manager prints on cross-tables.
pub(crate) fn label(key: TiebreakKey) -> &'static str {
    match key {
        TiebreakKey::Points => "Pts.",
        TiebreakKey::Buchholz => "Buchh.",
        TiebreakKey::BuchholzCut1 => "Buchh.-1",
        TiebreakKey::BuchholzCut2 => "Buchh.-2",
        TiebreakKey::MedianBuchholz => "Med.Buchh.",
        TiebreakKey::SonnebornBerger => "S.-B.",
        TiebreakKey::AverageOpponentBuchholz => "AOB",
        TiebreakKey::Progress => "Progr.",
        TiebreakKey::ProgressiveScore => "Progr.Scr.",
        TiebreakKey::DirectEncounter => "DE",
        TiebreakKey::Wins => "Wins",
        TiebreakKey::GamesWon => "GamesW",
        TiebreakKey::WinsWithBlack => "WinsB",
        TiebreakKey::GamesWithBlack => "GamesB",
        TiebreakKey::Rating => "Rtg.",
        TiebreakKey::NationalRating => "Nat.Rtg.",
        TiebreakKey::AverageOpponentRating => "AOR",
        TiebreakKey::PerformanceRating => "Perf.",
        TiebreakKey::GamesPlayed => "Games",
        TiebreakKey::AdditionalPoints => "Add.Pts.",
        TiebreakKey::RankCorrection => "RankCorr.",
        TiebreakKey::ForeBuchholz => "FBuchh.",
        TiebreakKey::Koya => "Koya",
        TiebreakKey::PerfectPerformance => "PTP",
        TiebreakKey::AverageOpponentPerformance => "APRO",
        TiebreakKey::AveragePerfectOpponentPerformance => "APPO",
        TiebreakKey::MatchPoints => "MP",
    }
}

/// Format a tiebreak value: performance/rating tiebreaks are integral,
/// score-like values keep one decimal.
pub(crate) fn fmt_value(key: TiebreakKey, value: f64) -> String {
    match key {
        TiebreakKey::Rating
        | TiebreakKey::NationalRating
        | TiebreakKey::AverageOpponentRating
        | TiebreakKey::PerformanceRating
        | TiebreakKey::PerfectPerformance
        | TiebreakKey::AverageOpponentPerformance
        | TiebreakKey::AveragePerfectOpponentPerformance => format!("{}", value.round() as i64),
        _ => fmt_points(value),
    }
}

pub fn view(s: &State, k: &Kit) -> El {
    let mut children = Vec::new();

    // The chain drives the trailing columns; Points is already the Pts.
    // column, so it is not repeated.
    let chain: Vec<(usize, TiebreakKey)> = s
        .tiebreaks
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, key)| *key != TiebreakKey::Points)
        .collect();

    let mut head_cells = vec![
        (W::Fixed(40.0), "Rk.", Align::End),
        (W::Flex(3.0), "Participant name", Align::Start),
        (W::Fixed(52.0), "Title", Align::Center),
        (W::Fixed(56.0), "Rating", Align::End),
        (W::Fixed(44.0), "P", Align::End),
        (W::Fixed(44.0), "W", Align::End),
        (W::Fixed(44.0), "D", Align::End),
        (W::Fixed(44.0), "L", Align::End),
        (W::Fixed(56.0), "Pts.", Align::End),
    ];
    for (_, key) in &chain {
        head_cells.push((W::Fixed(76.0), label(*key), Align::End));
    }
    let head = head_row(&head_cells, k);

    let mut rows = Vec::new();
    for (index, standing) in s.standings.iter().enumerate() {
        let player = &standing.player;
        let mut cells = vec![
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
        ];
        for (chain_index, key) in &chain {
            let value = standing
                .tiebreak_values
                .get(*chain_index)
                .copied()
                .unwrap_or(0.0);
            cells.push(cell_num(fmt_value(*key, value), W::Fixed(76.0), k));
        }
        rows.push(body_row(cells, index, false, k));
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
