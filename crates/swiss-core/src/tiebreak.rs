use crate::types::{Color, GameRecord, GameResultKind, Standing, TiebreakKey, TournamentPlayer};
use std::cmp::Ordering;
use std::collections::HashMap;

fn effective_points(player: &TournamentPlayer) -> f64 {
    player.points + player.player.admin.additional_points.unwrap_or(0.0)
}

/// Buchholz: sum of opponents' final points (games not yet played count 0).
/// Manual/additional score adjustments are part of a player's final score and
/// therefore also part of opponent-score tie-breaks.
pub fn buchholz(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let points_of = |id: i64| -> f64 {
        all.iter()
            .find(|p| p.player.id == id)
            .map(effective_points)
            .unwrap_or(0.0)
    };
    player.games.iter().map(|g| points_of(g.opponent_id)).sum()
}

fn opponent_scores(player: &TournamentPlayer, all: &[TournamentPlayer]) -> Vec<f64> {
    let mut scores: Vec<f64> = player
        .games
        .iter()
        .map(|g| {
            all.iter()
                .find(|p| p.player.id == g.opponent_id)
                .map(effective_points)
                .unwrap_or(0.0)
        })
        .collect();
    scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    scores
}

/// Buchholz with the lowest opponent score removed.
pub fn buchholz_cut(player: &TournamentPlayer, all: &[TournamentPlayer], cut: usize) -> f64 {
    opponent_scores(player, all).into_iter().skip(cut).sum()
}

/// Median Buchholz: remove the lowest and highest opponent scores.
pub fn median_buchholz(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let scores = opponent_scores(player, all);
    if scores.len() <= 2 {
        return scores.iter().sum();
    }
    scores[1..scores.len() - 1].iter().sum()
}

/// Sonneborn-Berger: points of beaten opponents + half points of drawn ones.
pub fn sonneborn_berger(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let points_of = |id: i64| -> f64 {
        all.iter()
            .find(|p| p.player.id == id)
            .map(effective_points)
            .unwrap_or(0.0)
    };
    player
        .games
        .iter()
        .map(|g| result_fraction(player, g, all) * points_of(g.opponent_id))
        .sum()
}

/// Average of opponents' Buchholz scores.
pub fn average(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    if player.games.is_empty() {
        return 0.0;
    }
    let sum: f64 = player
        .games
        .iter()
        .map(|g| {
            all.iter()
                .find(|p| p.player.id == g.opponent_id)
                .map(|p| buchholz(p, all))
                .unwrap_or(0.0)
        })
        .sum();
    sum / player.games.len() as f64
}

/// FIDE progress/cumulative tie-break: score after round 1 + score after
/// round 2 + … The separate `progressive_score` key is retained as an
/// explicit alias for configuration/interchange compatibility.
pub fn progress(player: &TournamentPlayer) -> f64 {
    progressive_score(player)
}

/// Progressive/cumulative score: score after round 1 + score after round 2 + …
pub fn progressive_score(player: &TournamentPlayer) -> f64 {
    let max_round = player.games.iter().map(|g| g.round).max().unwrap_or(0);
    (1..=max_round)
        .map(|round| {
            player
                .games
                .iter()
                .filter(|g| g.round <= round)
                .map(|g| g.points)
                .sum::<f64>()
        })
        .sum()
}

/// Points scored against players tied on the same tournament score. This is a
/// scalar approximation useful inside a configurable tie-break sequence; the
/// exact FIDE direct-encounter rule is a recursive group comparison.
pub fn direct_encounter(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    player
        .games
        .iter()
        .filter(|g| {
            all.iter()
                .find(|p| p.player.id == g.opponent_id)
                .is_some_and(|p| (effective_points(p) - effective_points(player)).abs() < 0.001)
        })
        .map(|g| g.points)
        .sum()
}

pub fn average_opponent_rating(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let ratings: Vec<i64> = player
        .games
        .iter()
        .filter_map(|g| {
            all.iter()
                .find(|p| p.player.id == g.opponent_id)
                .and_then(|p| p.player.rating.or(p.player.admin.national_rating))
        })
        .collect();
    if ratings.is_empty() {
        0.0
    } else {
        ratings.iter().sum::<i64>() as f64 / ratings.len() as f64
    }
}

/// Lightweight performance-rating estimate. It deliberately excludes unplayed
/// byes/forfeits and uses the common linear ±400 approximation rather than a
/// federation-specific lookup table.
pub fn performance_rating(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let mut ratings = 0.0;
    let mut games = 0usize;
    let mut score = 0.0;
    for game in &player.games {
        if game.opponent_id < 0 || game.kind != GameResultKind::Played {
            continue;
        }
        if let Some(opponent) = all.iter().find(|p| p.player.id == game.opponent_id) {
            if let Some(rating) = opponent
                .player
                .rating
                .or(opponent.player.admin.national_rating)
            {
                ratings += rating as f64;
                games += 1;
                score += result_fraction(player, game, all);
            }
        }
    }
    if games == 0 {
        return 0.0;
    }
    let percentage = score / games as f64;
    ratings / games as f64 + (percentage - 0.5) * 800.0
}

/// Result fraction of one game from the owner's perspective. Team matches may
/// be serialized as 2/1/0 match points or as aggregate board points, so the
/// reciprocal game record is the only reliable scale-independent way to tell
/// a win from a draw. Legacy asymmetric records fall back to the individual
/// 1/0.5/0 scale.
pub fn result_fraction(
    player: &TournamentPlayer,
    game: &GameRecord,
    all: &[TournamentPlayer],
) -> f64 {
    if game.opponent_id >= 0 {
        if let Some(opponent_points) = all
            .iter()
            .find(|candidate| candidate.player.id == game.opponent_id)
            .and_then(|opponent| {
                opponent
                    .games
                    .iter()
                    .find(|reciprocal| {
                        reciprocal.round == game.round && reciprocal.opponent_id == player.player.id
                    })
                    .map(|reciprocal| reciprocal.points)
            })
        {
            if game.points > opponent_points {
                return 1.0;
            }
            if (game.points - opponent_points).abs() < 0.001 {
                return 0.5;
            }
            return 0.0;
        }
    }
    match game.points {
        1.0 => 1.0,
        0.5 => 0.5,
        _ => 0.0,
    }
}

fn result_fraction_by_id(
    player_index: i64,
    game: &GameRecord,
    games_by_player: &HashMap<i64, &[GameRecord]>,
) -> f64 {
    if game.opponent_id >= 0 {
        if let Some(opponent_points) = games_by_player
            .get(&game.opponent_id)
            .and_then(|games| {
                games.iter().find(|reciprocal| {
                    reciprocal.round == game.round && reciprocal.opponent_id == player_index
                })
            })
            .map(|reciprocal| reciprocal.points)
        {
            if game.points > opponent_points {
                return 1.0;
            }
            if (game.points - opponent_points).abs() < 0.001 {
                return 0.5;
            }
            return 0.0;
        }
    }
    match game.points {
        1.0 => 1.0,
        0.5 => 0.5,
        _ => 0.0,
    }
}

fn scalar_wins(player: &TournamentPlayer, all: &[TournamentPlayer]) -> usize {
    player
        .games
        .iter()
        .filter(|game| result_fraction(player, game, all) == 1.0)
        .count()
}

/// Scalar value for a configurable tie-break key. Higher is better for every
/// key except RankCorrection, which is handled specially by the comparator.
pub fn value(key: TiebreakKey, player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    match key {
        TiebreakKey::Points => effective_points(player),
        TiebreakKey::Buchholz => buchholz(player, all),
        TiebreakKey::BuchholzCut1 => buchholz_cut(player, all, 1),
        TiebreakKey::BuchholzCut2 => buchholz_cut(player, all, 2),
        TiebreakKey::MedianBuchholz => median_buchholz(player, all),
        TiebreakKey::SonnebornBerger => sonneborn_berger(player, all),
        TiebreakKey::AverageOpponentBuchholz => average(player, all),
        TiebreakKey::Progress => progress(player),
        TiebreakKey::ProgressiveScore => progressive_score(player),
        TiebreakKey::DirectEncounter => direct_encounter(player, all),
        TiebreakKey::Wins => scalar_wins(player, all) as f64,
        TiebreakKey::WinsWithBlack => player
            .games
            .iter()
            .filter(|g| g.color == Color::Black && result_fraction(player, g, all) == 1.0)
            .count() as f64,
        TiebreakKey::GamesWithBlack => player
            .games
            .iter()
            .filter(|g| g.color == Color::Black)
            .count() as f64,
        TiebreakKey::Rating => player.player.rating.unwrap_or(0) as f64,
        TiebreakKey::NationalRating => player.player.admin.national_rating.unwrap_or(0) as f64,
        TiebreakKey::AverageOpponentRating => average_opponent_rating(player, all),
        TiebreakKey::PerformanceRating => performance_rating(player, all),
        TiebreakKey::GamesPlayed => player.games.len() as f64,
        TiebreakKey::AdditionalPoints => player.player.admin.additional_points.unwrap_or(0.0),
        TiebreakKey::RankCorrection => player.player.admin.rank_correction.unwrap_or(0) as f64,
    }
}

/// Compute standings using a configurable tie-break sequence. Unknown/empty
/// sequences fall back to the historical OpenSwissManager order.
pub fn ordered_standings(players: &[TournamentPlayer], order: &[TiebreakKey]) -> Vec<Standing> {
    let order = if order.is_empty() {
        crate::types::default_tiebreaks()
    } else {
        order.to_vec()
    };

    // Large events make naive repeated linear opponent lookups quadratic or
    // worse. Cache identity data and every requested scalar once per player;
    // ordering then costs O(n log n × tiebreak-count) rather than recomputing
    // Buchholz trees inside the comparator.
    let points_by_id: HashMap<i64, f64> = players
        .iter()
        .map(|p| (p.player.id, effective_points(p)))
        .collect();
    let rating_by_id: HashMap<i64, Option<i64>> = players
        .iter()
        .map(|p| {
            (
                p.player.id,
                p.player.rating.or(p.player.admin.national_rating),
            )
        })
        .collect();
    let opponent_scores = |p: &TournamentPlayer| -> Vec<f64> {
        let mut scores: Vec<f64> = p
            .games
            .iter()
            .map(|g| points_by_id.get(&g.opponent_id).copied().unwrap_or(0.0))
            .collect();
        scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        scores
    };
    let buchholz_by_id: HashMap<i64, f64> = players
        .iter()
        .map(|p| {
            (
                p.player.id,
                p.games
                    .iter()
                    .map(|g| points_by_id.get(&g.opponent_id).copied().unwrap_or(0.0))
                    .sum(),
            )
        })
        .collect();

    let games_by_player: HashMap<i64, &[GameRecord]> = players
        .iter()
        .map(|p| (p.player.id, p.games.as_slice()))
        .collect();
    let cached_result_fraction = |p: &TournamentPlayer, game: &GameRecord| {
        result_fraction_by_id(p.player.id, game, &games_by_player)
    };

    let cached_value = |key: TiebreakKey, p: &TournamentPlayer| -> f64 {
        let scores = || opponent_scores(p);
        match key {
            TiebreakKey::Points => effective_points(p),
            TiebreakKey::Buchholz => buchholz_by_id.get(&p.player.id).copied().unwrap_or(0.0),
            TiebreakKey::BuchholzCut1 => scores().into_iter().skip(1).sum(),
            TiebreakKey::BuchholzCut2 => scores().into_iter().skip(2).sum(),
            TiebreakKey::MedianBuchholz => {
                let scores = scores();
                if scores.len() <= 2 {
                    scores.iter().sum()
                } else {
                    scores[1..scores.len() - 1].iter().sum()
                }
            }
            TiebreakKey::SonnebornBerger => p
                .games
                .iter()
                .map(|g| {
                    cached_result_fraction(p, g)
                        * points_by_id.get(&g.opponent_id).copied().unwrap_or(0.0)
                })
                .sum(),
            TiebreakKey::AverageOpponentBuchholz => {
                if p.games.is_empty() {
                    0.0
                } else {
                    p.games
                        .iter()
                        .map(|g| buchholz_by_id.get(&g.opponent_id).copied().unwrap_or(0.0))
                        .sum::<f64>()
                        / p.games.len() as f64
                }
            }
            TiebreakKey::Progress => progress(p),
            TiebreakKey::ProgressiveScore => progressive_score(p),
            TiebreakKey::DirectEncounter => p
                .games
                .iter()
                .filter(|g| {
                    let effective = effective_points(p);
                    points_by_id
                        .get(&g.opponent_id)
                        .is_some_and(|points| (points - effective).abs() < 0.001)
                })
                .map(|g| g.points)
                .sum(),
            TiebreakKey::Wins => p
                .games
                .iter()
                .filter(|g| cached_result_fraction(p, g) == 1.0)
                .count() as f64,
            TiebreakKey::WinsWithBlack => p
                .games
                .iter()
                .filter(|g| g.color == Color::Black && cached_result_fraction(p, g) == 1.0)
                .count() as f64,
            TiebreakKey::GamesWithBlack => {
                p.games.iter().filter(|g| g.color == Color::Black).count() as f64
            }
            TiebreakKey::Rating => p.player.rating.unwrap_or(0) as f64,
            TiebreakKey::NationalRating => p.player.admin.national_rating.unwrap_or(0) as f64,
            TiebreakKey::AverageOpponentRating => {
                let ratings: Vec<i64> = p
                    .games
                    .iter()
                    .filter_map(|g| rating_by_id.get(&g.opponent_id).copied().flatten())
                    .collect();
                if ratings.is_empty() {
                    0.0
                } else {
                    ratings.iter().sum::<i64>() as f64 / ratings.len() as f64
                }
            }
            TiebreakKey::PerformanceRating => {
                let mut ratings = 0.0;
                let mut games = 0usize;
                let mut score = 0.0;
                for game in &p.games {
                    if game.opponent_id < 0 || game.kind != GameResultKind::Played {
                        continue;
                    }
                    if let Some(Some(rating)) = rating_by_id.get(&game.opponent_id) {
                        ratings += *rating as f64;
                        games += 1;
                        score += cached_result_fraction(p, game);
                    }
                }
                if games == 0 {
                    0.0
                } else {
                    ratings / games as f64 + (score / games as f64 - 0.5) * 800.0
                }
            }
            TiebreakKey::GamesPlayed => p.games.len() as f64,
            TiebreakKey::AdditionalPoints => p.player.admin.additional_points.unwrap_or(0.0),
            TiebreakKey::RankCorrection => p.player.admin.rank_correction.unwrap_or(0) as f64,
        }
    };

    let mut rows: Vec<(usize, Vec<f64>)> = players
        .iter()
        .enumerate()
        .map(|(index, player)| {
            (
                index,
                order.iter().map(|key| cached_value(*key, player)).collect(),
            )
        })
        .collect();

    rows.sort_by(|(ai, av), (bi, bv)| {
        for (position, key) in order.iter().enumerate() {
            let cmp = if *key == TiebreakKey::RankCorrection {
                let a = players[*ai].player.admin.rank_correction;
                let b = players[*bi].player.admin.rank_correction;
                match (a, b) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                }
            } else {
                av[position]
                    .partial_cmp(&bv[position])
                    .unwrap_or(Ordering::Equal)
                    .reverse()
            };
            if cmp != Ordering::Equal {
                return cmp;
            }
        }
        players[*ai]
            .player
            .seed
            .unwrap_or(i64::MAX)
            .cmp(&players[*bi].player.seed.unwrap_or(i64::MAX))
            .then_with(|| players[*ai].player.name.cmp(&players[*bi].player.name))
            .then_with(|| players[*ai].player.id.cmp(&players[*bi].player.id))
    });

    let cached_sonneborn = |p: &TournamentPlayer| -> f64 {
        p.games
            .iter()
            .map(|g| {
                cached_result_fraction(p, g)
                    * points_by_id.get(&g.opponent_id).copied().unwrap_or(0.0)
            })
            .sum()
    };
    let cached_average = |p: &TournamentPlayer| -> f64 {
        if p.games.is_empty() {
            0.0
        } else {
            p.games
                .iter()
                .map(|g| buchholz_by_id.get(&g.opponent_id).copied().unwrap_or(0.0))
                .sum::<f64>()
                / p.games.len() as f64
        }
    };

    rows.iter()
        .enumerate()
        .map(|(rank, (index, tiebreak_values))| {
            let p = &players[*index];
            Standing {
                player: p.player.clone(),
                points: points_by_id.get(&p.player.id).copied().unwrap_or(p.points),
                buchholz: buchholz_by_id.get(&p.player.id).copied().unwrap_or(0.0),
                sonneborn_berger: cached_sonneborn(p),
                average: cached_average(p),
                progress: progress(p),
                played: p.games.len(),
                won: p
                    .games
                    .iter()
                    .filter(|g| cached_result_fraction(p, g) == 1.0)
                    .count(),
                drawn: p
                    .games
                    .iter()
                    .filter(|g| cached_result_fraction(p, g) == 0.5)
                    .count(),
                lost: p
                    .games
                    .iter()
                    .filter(|g| g.opponent_id >= 0 && cached_result_fraction(p, g) == 0.0)
                    .count(),
                rank: rank + 1,
                tiebreak_values: tiebreak_values.clone(),
            }
        })
        .collect()
}

/// Whether two players have already met.
pub fn have_met(a: &TournamentPlayer, b_id: i64) -> bool {
    a.games.iter().any(|g| g.opponent_id == b_id)
}

/// Colors played so far.
pub fn color_counts(games: &[GameRecord]) -> (usize, usize) {
    games.iter().fold((0, 0), |(w, b), g| match g.color {
        crate::types::Color::White => (w + 1, b),
        crate::types::Color::Black => (w, b + 1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Color, GameRecord, Player};

    fn tp(id: i64, points: f64, rating: i64) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: format!("P{id}"),
                rating: Some(rating),
                ..Default::default()
            },
            points,
            games: vec![],
        }
    }

    #[test]
    fn configurable_rating_tiebreak_wins() {
        let mut a = tp(1, 2.0, 1800);
        let mut b = tp(2, 2.0, 2200);
        a.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "P2".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        b.games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "P1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        let players = vec![a, b];
        let standings = ordered_standings(&players, &[TiebreakKey::Points, TiebreakKey::Rating]);
        assert_eq!(standings[0].player.id, 2);
        assert_eq!(standings[0].tiebreak_values.len(), 2);
    }

    #[test]
    fn team_match_and_game_point_results_are_classified_scale_independently() {
        let mut a = tp(1, 2.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        a.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "P2".into(),
            color: Color::White,
            points: 2.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        b.games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "P1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        let standings = ordered_standings(
            &[a.clone(), b.clone()],
            &[TiebreakKey::Points, TiebreakKey::Wins],
        );
        assert_eq!(standings[0].won, 1);
        assert_eq!(standings[0].drawn, 0);
        assert_eq!(standings[1].lost, 1);

        let mut c = tp(3, 1.0, 1800);
        let mut d = tp(4, 1.0, 1800);
        c.games.push(GameRecord {
            round: 1,
            opponent_id: 4,
            opponent_name: "P4".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        d.games.push(GameRecord {
            round: 1,
            opponent_id: 3,
            opponent_name: "P3".into(),
            color: Color::Black,
            points: 1.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        let drawn = ordered_standings(&[c, d], &[TiebreakKey::Points]);
        assert_eq!(drawn[0].drawn, 1);
        assert_eq!(drawn[0].won, 0);

        let mut e = tp(5, 2.5, 1800);
        let mut f = tp(6, 1.5, 1800);
        e.games.push(GameRecord {
            round: 1,
            opponent_id: 6,
            opponent_name: "P6".into(),
            color: Color::White,
            points: 2.5,
            kind: GameResultKind::Played,
            moves: None,
        });
        f.games.push(GameRecord {
            round: 1,
            opponent_id: 5,
            opponent_name: "P5".into(),
            color: Color::Black,
            points: 1.5,
            kind: GameResultKind::Played,
            moves: None,
        });
        let game_points = ordered_standings(&[e, f], &[TiebreakKey::Points, TiebreakKey::Wins]);
        assert_eq!(game_points[0].won, 1);
        assert_eq!(game_points[1].lost, 1);
    }

    #[test]
    fn progress_is_cumulative_score() {
        let mut player = tp(1, 0.0, 1800);
        for (round, points) in [(1, 1.0), (2, 0.5), (3, 0.0), (4, 1.0)] {
            player.games.push(GameRecord {
                round,
                opponent_id: 2,
                opponent_name: "P2".into(),
                color: Color::White,
                points,
                kind: GameResultKind::Played,
                moves: None,
            });
        }
        // Scores after the rounds are 1, 1.5, 1.5, 2.5; progress is their
        // sum: 1 + 1.5 + 1.5 + 2.5 = 6.5.
        assert_eq!(progress(&player), 6.5);
        assert_eq!(progressive_score(&player), 6.5);
    }

    #[test]
    fn additional_points_count_in_ranking_points_and_corrections_order_manually() {
        let mut a = tp(1, 2.0, 1800);
        let mut b = tp(2, 2.0, 2200);
        a.player.admin.additional_points = Some(0.5);
        b.player.admin.additional_points = Some(0.0);
        let standings = ordered_standings(&[a.clone(), b.clone()], &[TiebreakKey::Points]);
        assert_eq!(standings[0].player.id, 1);
        assert_eq!(standings[0].points, 2.5);

        a.player.admin.rank_correction = Some(2);
        b.player.admin.rank_correction = Some(1);
        let corrected = ordered_standings(&[a, b], &[TiebreakKey::RankCorrection]);
        assert_eq!(corrected[0].player.id, 2);
    }

    #[test]
    fn additional_points_count_toward_opponent_score_tiebreaks() {
        let mut player = tp(1, 1.0, 1800);
        let mut opponent = tp(2, 1.0, 1800);
        opponent.player.admin.additional_points = Some(0.5);
        player.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "P2".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            moves: None,
        });
        assert_eq!(buchholz(&player, &[player.clone(), opponent.clone()]), 1.5);
        assert_eq!(
            sonneborn_berger(&player, &[player.clone(), opponent.clone()]),
            1.5,
            "Sonneborn-Berger uses the same effective final opponent score"
        );
    }
}
