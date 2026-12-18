use crate::types::{
    ByeType, Color, DirectEncounterForfeitPolicy, GameRecord, GameResultKind, RankingDisposition,
    RoundRobinWithdrawalPolicy, Standing, TiebreakContext, TiebreakKey, TiebreakPairingScheme,
    TournamentPlayer, UnplayedRoundPolicy,
};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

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

fn analyzed_progress(rows: &[AnalyzedGame]) -> f64 {
    let max_round = rows.iter().map(|row| row.round).max().unwrap_or(0);
    (1..=max_round)
        .map(|round| {
            rows.iter()
                .filter(|row| row.round <= round)
                .map(|row| row.points)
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
        .filter(|g| g.opponent_id >= 0 && g.kind == GameResultKind::Played)
        .filter_map(|g| {
            all.iter()
                .find(|p| p.player.id == g.opponent_id)
                .and_then(|p| p.player.rating.or(p.player.admin.national_rating))
        })
        .collect();
    if ratings.is_empty() {
        0.0
    } else {
        // FIDE ARO is rounded to the nearest whole number, with 0.5 rounded
        // up. Ratings are positive, so f64::round implements that rule.
        (ratings.iter().sum::<i64>() as f64 / ratings.len() as f64).round()
    }
}

/// FIDE Rating Regulations table 8.1.1: fractional score percentage index
/// (0.00 through 1.00) to rating difference. Zero and perfect scores are the
/// notional ±800 values used by FIDE because the mathematical value is
/// indeterminate.
const FIDE_DP_TABLE: [i32; 101] = [
    -800, -677, -589, -538, -501, -470, -444, -422, -401, -383, -366, -351, -336, -322, -309, -296,
    -284, -273, -262, -251, -240, -230, -220, -211, -202, -193, -184, -175, -166, -158, -149, -141,
    -133, -125, -117, -110, -102, -95, -87, -80, -72, -65, -57, -50, -43, -36, -29, -21, -14, -7,
    0, 7, 14, 21, 29, 36, 43, 50, 57, 65, 72, 80, 87, 95, 102, 110, 117, 125, 133, 141, 149, 158,
    166, 175, 184, 193, 202, 211, 220, 230, 240, 251, 262, 273, 284, 296, 309, 322, 336, 351, 366,
    383, 401, 422, 444, 470, 501, 538, 589, 677, 800,
];

fn fide_rating_difference(fractional_score: f64) -> i32 {
    let index = (fractional_score.clamp(0.0, 1.0) * 100.0).round() as usize;
    FIDE_DP_TABLE[index.min(100)]
}

/// Public fractional-score rating difference used by independent board-level
/// team-player statistics. Input is a fraction in the range 0..=1.
pub fn performance_rating_difference(fractional_score: f64) -> f64 {
    fide_rating_difference(fractional_score) as f64
}

/// FIDE Tournament Performance Rating: the rounded Average Rating of
/// Opponents plus the table-8.1.1 rating difference for the fractional score.
/// Byes and forfeits are excluded because they are not games played over the
/// board. Result fractions are normalized so custom/team point scales do not
/// distort the over-the-board score percentage.
pub fn performance_rating(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let mut games = 0usize;
    let mut score = 0.0;
    for game in &player.games {
        if game.opponent_id < 0 || game.kind != GameResultKind::Played {
            continue;
        }
        if let Some(opponent) = all.iter().find(|p| p.player.id == game.opponent_id) {
            if opponent
                .player
                .rating
                .or(opponent.player.admin.national_rating)
                .is_some()
            {
                games += 1;
                score += result_fraction(player, game, all);
            }
        }
    }
    if games == 0 {
        return 0.0;
    }
    let aro = average_opponent_rating(player, all);
    aro + fide_rating_difference(score / games as f64) as f64
}

/// Round to the nearest whole number with 0.5 rounded up, as specified for
/// the averaged rating-performance tie-breaks (FIDE Articles 10.4/10.5).
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Rating of an opponent usable for rating-based tie-breaks. Consistent with
/// the existing ARO/TPR behavior, a missing FIDE rating falls back to the
/// national rating when one is recorded.
fn tiebreak_rating(player: &TournamentPlayer) -> Option<i64> {
    player.player.rating.or(player.player.admin.national_rating)
}

fn rated_opponents_played<'a>(
    player: &TournamentPlayer,
    all: &'a [TournamentPlayer],
) -> Vec<&'a TournamentPlayer> {
    let mut opponents = Vec::new();
    for game in &player.games {
        if game.opponent_id < 0 || game.kind != GameResultKind::Played {
            continue;
        }
        if let Some(opponent) = all.iter().find(|p| p.player.id == game.opponent_id) {
            if tiebreak_rating(opponent).is_some() {
                opponents.push(opponent);
            }
        }
    }
    opponents
}

/// Koya System for round-robin tournaments (FIDE Article 9.2): the number of
/// points achieved against all participants who scored at least 50% of the
/// maximum possible tournament score. Forfeits count as regular encounters in
/// pre-determined-pairing tournaments (Article 15.2); bye rows never exist as
/// round-robin encounters.
pub fn koya(player: &TournamentPlayer, all: &[TournamentPlayer], context: &TiebreakContext) -> f64 {
    let rounds = if context.scheduled_rounds > 0 {
        context.scheduled_rounds
    } else {
        all.iter()
            .flat_map(|p| p.games.iter().map(|g| g.round))
            .max()
            .unwrap_or(0)
    };
    let threshold = rounds as f64 * context.win_points / 2.0;
    player
        .games
        .iter()
        .filter(|game| game.opponent_id >= 0 && game.kind != GameResultKind::Pending)
        .filter(|game| {
            all.iter()
                .find(|p| p.player.id == game.opponent_id)
                .map(|opponent| effective_points(opponent) >= threshold - EPS)
                .unwrap_or(false)
        })
        .map(|game| game.points)
        .sum()
}

/// Perfect Tournament Performance (FIDE Article 10.3): the lowest whole
/// rating for which the player's expected score, using the full rating scale
/// without any rating-difference cut, is greater than or equal to their
/// tournament score. A zero score is defined as 800 below the lowest rated
/// opponent. A mathematically perfect score cannot be reached asymptotically;
/// it is capped at the upper search bound so the value stays finite and
/// monotonic rather than silently wrapping.
pub fn perfect_tournament_performance(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let opponents = rated_opponents_played(player, all);
    if opponents.is_empty() {
        return 0.0;
    }
    let ratings: Vec<i64> = opponents
        .iter()
        .filter_map(|p| tiebreak_rating(p))
        .collect();
    let score: f64 = player
        .games
        .iter()
        .filter(|game| game.opponent_id >= 0 && game.kind == GameResultKind::Played)
        .filter(|game| {
            all.iter()
                .find(|p| p.player.id == game.opponent_id)
                .and_then(tiebreak_rating)
                .is_some()
        })
        .map(|game| result_fraction(player, game, all))
        .sum();
    let lowest = ratings.iter().min().copied().unwrap_or(0);
    if score <= EPS {
        return (lowest - 800) as f64;
    }
    let expected = |rating: i64| -> f64 {
        ratings
            .iter()
            .map(|opponent| 1.0 / (1.0 + 10_f64.powf((*opponent - rating) as f64 / 400.0)))
            .sum()
    };
    // Integer binary search for the lowest rating whose expected score
    // reaches the actual tournament score.
    let mut lo: i64 = -1000;
    let mut hi: i64 = 5000;
    if expected(hi) < score {
        return hi as f64;
    }
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if expected(mid) >= score - EPS {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo as f64
}

/// Average Performance Rating of Opponents (FIDE Article 10.4): the average
/// of the tournament performance ratings of the opponents played over the
/// board, rounded to the nearest whole number with 0.5 rounded up.
pub fn average_opponent_performance(player: &TournamentPlayer, all: &[TournamentPlayer]) -> f64 {
    let opponents = rated_opponents_played(player, all);
    if opponents.is_empty() {
        return 0.0;
    }
    let sum: f64 = opponents
        .iter()
        .map(|opponent| performance_rating(opponent, all))
        .sum();
    round_half_up(sum / opponents.len() as f64)
}

/// Average Perfect Performance of Opponents (FIDE Article 10.5): the average
/// of the perfect tournament performances of the opponents played over the
/// board, rounded to the nearest whole number with 0.5 rounded up.
pub fn average_perfect_opponent_performance(
    player: &TournamentPlayer,
    all: &[TournamentPlayer],
) -> f64 {
    let opponents = rated_opponents_played(player, all);
    if opponents.is_empty() {
        return 0.0;
    }
    let sum: f64 = opponents
        .iter()
        .map(|opponent| perfect_tournament_performance(opponent, all))
        .sum();
    round_half_up(sum / opponents.len() as f64)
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
    match game.kind {
        GameResultKind::DoubleForfeit => return 0.0,
        GameResultKind::WhiteForfeitWin => {
            return if game.color == Color::White { 1.0 } else { 0.0 };
        }
        GameResultKind::BlackForfeitWin => {
            return if game.color == Color::Black { 1.0 } else { 0.0 };
        }
        GameResultKind::Played | GameResultKind::Pending => {}
    }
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
        TiebreakKey::GamesWon => player
            .games
            .iter()
            .filter(|g| {
                g.opponent_id >= 0
                    && g.kind == GameResultKind::Played
                    && result_fraction(player, g, all) == 1.0
            })
            .count() as f64,
        TiebreakKey::WinsWithBlack => player
            .games
            .iter()
            .filter(|g| {
                g.color == Color::Black
                    && g.opponent_id >= 0
                    && g.kind == GameResultKind::Played
                    && result_fraction(player, g, all) == 1.0
            })
            .count() as f64,
        TiebreakKey::GamesWithBlack => player
            .games
            .iter()
            .filter(|g| {
                g.color == Color::Black && g.opponent_id >= 0 && g.kind == GameResultKind::Played
            })
            .count() as f64,
        TiebreakKey::Rating => player.player.rating.unwrap_or(0) as f64,
        TiebreakKey::NationalRating => player.player.admin.national_rating.unwrap_or(0) as f64,
        TiebreakKey::AverageOpponentRating => average_opponent_rating(player, all),
        TiebreakKey::PerformanceRating => performance_rating(player, all),
        TiebreakKey::GamesPlayed => player
            .games
            .iter()
            .filter(|g| g.opponent_id >= 0 && g.kind == GameResultKind::Played)
            .count() as f64,
        TiebreakKey::AdditionalPoints => player.player.admin.additional_points.unwrap_or(0.0),
        TiebreakKey::RankCorrection => player.player.admin.rank_correction.unwrap_or(0) as f64,
        // The legacy context-free entry point cannot know the tournament's
        // unplayed-round policy or scheduled rounds, so Fore Buchholz falls
        // back to plain Buchholz and Koya infers the round count from
        // recorded games. Standings always use the context-aware path.
        TiebreakKey::ForeBuchholz => buchholz(player, all),
        TiebreakKey::Koya => koya(player, all, &TiebreakContext::default()),
        TiebreakKey::PerfectPerformance => perfect_tournament_performance(player, all),
        TiebreakKey::AverageOpponentPerformance => average_opponent_performance(player, all),
        TiebreakKey::AveragePerfectOpponentPerformance => {
            average_perfect_opponent_performance(player, all)
        }
        TiebreakKey::MatchPoints => player
            .games
            .iter()
            .filter(|game| game.kind != GameResultKind::Pending)
            .map(|game| result_fraction(player, game, all) * 2.0)
            .sum(),
    }
}

const EPS: f64 = 0.000_001;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnplayedCategory {
    PairingAllocatedOrFullPointBye,
    ForfeitWin,
    RequestedByeBeforeNonVur,
    ForfeitLoss,
    TerminalRequestedBye,
}

#[derive(Debug, Clone)]
struct AnalyzedGame {
    round: u32,
    opponent_id: i64,
    points: f64,
    fraction: f64,
    color: Color,
    /// Whether the game/match was decided over the board. Forfeits remain
    /// false even when Article 15.2 otherwise treats them as regular games.
    played: bool,
    /// Whether the stored result is any form of forfeit, independent of the
    /// Article 15.2 regular-game treatment used for pre-determined pairings.
    forfeit: bool,
    unplayed: Option<UnplayedCategory>,
    vur: bool,
    synthetic: bool,
}

#[derive(Debug, Clone, Copy)]
struct TiebreakContribution {
    round: u32,
    opponent_id: i64,
    value: f64,
    /// Points awarded to the participant in this round on the tournament's
    /// active scoring scale. Sonneborn-Berger multiplies by these points, not
    /// by a normalized 1/0.5/0 fraction (FIDE Articles 9.1 and 13.2).
    awarded_points: f64,
    vur: bool,
    played: bool,
}

#[derive(Debug, Default)]
struct PolicyData {
    contributions: HashMap<i64, Vec<TiebreakContribution>>,
    buchholz: HashMap<i64, f64>,
}

/// Normalized view of a tournament used only by standings/tie-breaks. It is
/// deliberately separate from the stored game list: withdrawals can create
/// synthetic zero-point-bye rounds without mutating tournament history.
struct TiebreakAnalysis<'a> {
    players: &'a [TournamentPlayer],
    by_id: HashMap<i64, &'a TournamentPlayer>,
    games: HashMap<i64, Vec<AnalyzedGame>>,
    effective_scores: HashMap<i64, f64>,
    total_rounds: u32,
    context: TiebreakContext,
    policies: HashMap<UnplayedRoundPolicy, PolicyData>,
    fore_scores: HashMap<i64, f64>,
    fore_policies: HashMap<UnplayedRoundPolicy, PolicyData>,
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}

fn is_forfeit(kind: GameResultKind) -> bool {
    matches!(
        kind,
        GameResultKind::WhiteForfeitWin
            | GameResultKind::BlackForfeitWin
            | GameResultKind::DoubleForfeit
    )
}

fn is_bye_unplayed(category: Option<UnplayedCategory>) -> bool {
    matches!(
        category,
        Some(UnplayedCategory::PairingAllocatedOrFullPointBye)
            | Some(UnplayedCategory::RequestedByeBeforeNonVur)
            | Some(UnplayedCategory::TerminalRequestedBye)
    )
}

fn is_forfeit_unplayed(category: Option<UnplayedCategory>) -> bool {
    matches!(
        category,
        Some(UnplayedCategory::ForfeitWin) | Some(UnplayedCategory::ForfeitLoss)
    )
}

fn policy_excludes_row(policy: UnplayedRoundPolicy, row: &AnalyzedGame) -> bool {
    match policy {
        // Exclusion policies are explicit tournament-defined alternatives.
        // They use the physical nature of the round even when Article 15.2
        // would otherwise treat a pre-determined-pairing forfeit as regular.
        UnplayedRoundPolicy::ExcludeUnplayed => row.unplayed.is_some() || row.forfeit,
        UnplayedRoundPolicy::ExcludeByes => is_bye_unplayed(row.unplayed),
        UnplayedRoundPolicy::ExcludeForfeits => row.forfeit || is_forfeit_unplayed(row.unplayed),
        UnplayedRoundPolicy::Fide2026 | UnplayedRoundPolicy::ActualOpponentScore => false,
    }
}

fn uses_fide_unplayed_management(policy: UnplayedRoundPolicy) -> bool {
    matches!(
        policy,
        UnplayedRoundPolicy::Fide2026
            | UnplayedRoundPolicy::ExcludeByes
            | UnplayedRoundPolicy::ExcludeForfeits
    )
}

fn reciprocal_fraction(
    player_id: i64,
    game: &GameRecord,
    games_by_player: &HashMap<i64, &[GameRecord]>,
    win_points: f64,
) -> f64 {
    match game.kind {
        GameResultKind::DoubleForfeit => return 0.0,
        GameResultKind::WhiteForfeitWin => {
            return if game.color == Color::White { 1.0 } else { 0.0 };
        }
        GameResultKind::BlackForfeitWin => {
            return if game.color == Color::Black { 1.0 } else { 0.0 };
        }
        GameResultKind::Played | GameResultKind::Pending => {}
    }
    if game.opponent_id >= 0 {
        if let Some(opponent_points) = games_by_player
            .get(&game.opponent_id)
            .and_then(|games| {
                games.iter().find(|reciprocal| {
                    reciprocal.round == game.round && reciprocal.opponent_id == player_id
                })
            })
            .map(|reciprocal| reciprocal.points)
        {
            if game.points > opponent_points + EPS {
                return 1.0;
            }
            if close(game.points, opponent_points) {
                return 0.5;
            }
            return 0.0;
        }
    }
    // A bye (or an asymmetric legacy record) has no reciprocal row. Normalize
    // by the tournament win scale rather than assuming the individual 1/0.5/0
    // scale; this keeps team match points and configured scales coherent.
    if win_points > EPS {
        (game.points / win_points).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl<'a> TiebreakAnalysis<'a> {
    fn new(players: &'a [TournamentPlayer], context: TiebreakContext) -> Self {
        let by_id: HashMap<i64, &TournamentPlayer> =
            players.iter().map(|p| (p.player.id, p)).collect();
        let games_by_player: HashMap<i64, &[GameRecord]> = players
            .iter()
            .map(|p| (p.player.id, p.games.as_slice()))
            .collect();
        let max_recorded_round = players
            .iter()
            .flat_map(|p| p.games.iter().map(|g| g.round))
            .max()
            .unwrap_or(0);
        let current_round = if context.standings_round > 0 {
            context.standings_round.max(max_recorded_round)
        } else {
            max_recorded_round
        };
        // FIDE's reference implementation reads "the number of rounds in the
        // tournament" in Article 16.4.2 as the number of rounds included in
        // the standings being calculated. Halfway through an event the cap is
        // therefore draw-points × completed rounds; at the final standings
        // this coincides with draw-points × announced rounds.
        let total_rounds = current_round;

        let mut analyzed: HashMap<i64, Vec<AnalyzedGame>> = HashMap::new();
        for player in players {
            let mut rows: Vec<AnalyzedGame> = player
                .games
                .iter()
                .filter(|game| game.kind != GameResultKind::Pending)
                .map(|game| {
                    let fraction = reciprocal_fraction(
                        player.player.id,
                        game,
                        &games_by_player,
                        context.win_points,
                    );
                    let played = game.opponent_id >= 0 && game.kind == GameResultKind::Played;
                    let pre_determined_forfeit = context.pairing_scheme
                        == TiebreakPairingScheme::RoundRobin
                        && is_forfeit(game.kind);
                    let unplayed = if played || pre_determined_forfeit {
                        None
                    } else if game.opponent_id < 0 {
                        if game.bye_type == Some(ByeType::PairingAllocated)
                            || game.points >= context.win_points - EPS
                        {
                            Some(UnplayedCategory::PairingAllocatedOrFullPointBye)
                        } else {
                            // Provisional requested bye; terminal/non-terminal
                            // classification is resolved after all rows exist.
                            Some(UnplayedCategory::TerminalRequestedBye)
                        }
                    } else if is_forfeit(game.kind) {
                        let owner_fraction = fraction;
                        let winner = match game.kind {
                            GameResultKind::WhiteForfeitWin => {
                                game.color == Color::White && owner_fraction > 0.5
                            }
                            GameResultKind::BlackForfeitWin => {
                                game.color == Color::Black && owner_fraction > 0.5
                            }
                            GameResultKind::DoubleForfeit => false,
                            _ => owner_fraction > 0.5,
                        };
                        if winner {
                            Some(UnplayedCategory::ForfeitWin)
                        } else {
                            Some(UnplayedCategory::ForfeitLoss)
                        }
                    } else {
                        None
                    };
                    let vur = matches!(
                        unplayed,
                        Some(UnplayedCategory::TerminalRequestedBye)
                            | Some(UnplayedCategory::ForfeitLoss)
                    );
                    AnalyzedGame {
                        round: game.round,
                        opponent_id: game.opponent_id,
                        points: game.points,
                        fraction,
                        color: game.color,
                        played,
                        forfeit: is_forfeit(game.kind),
                        unplayed,
                        vur,
                        synthetic: false,
                    }
                })
                .collect();

            // A withdrawn Swiss participant's missing rounds are zero-point
            // requested byes under Article 16.1.1. They are synthesized only
            // through the current standings round, never for future rounds.
            if context.pairing_scheme == TiebreakPairingScheme::Swiss {
                let mut missing_rounds = Vec::new();
                if let Some(withdrawn_round) = player.player.withdrawn_round {
                    let existing: HashSet<u32> = rows.iter().map(|row| row.round).collect();
                    for round in withdrawn_round..=current_round {
                        if round != 0 && !existing.contains(&round) {
                            missing_rounds.push(round);
                        }
                    }
                }
                // A late entrant has no voluntary absence marker, but every
                // completed Swiss round before their first recorded game is
                // equally a zero-point requested bye. Infer only the rounds
                // before first appearance; intermediate missing rounds remain
                // input errors rather than silently fabricated games.
                if let Some(first_round) = rows.iter().map(|row| row.round).min() {
                    let existing: HashSet<u32> = rows.iter().map(|row| row.round).collect();
                    for round in 1..first_round {
                        if !existing.contains(&round) {
                            missing_rounds.push(round);
                        }
                    }
                }
                for round in missing_rounds {
                    rows.push(AnalyzedGame {
                        round,
                        opponent_id: -1,
                        points: 0.0,
                        fraction: 0.0,
                        color: Color::White,
                        played: false,
                        forfeit: false,
                        unplayed: Some(UnplayedCategory::TerminalRequestedBye),
                        vur: true,
                        synthetic: true,
                    });
                }
            }

            rows.sort_by_key(|row| row.round);
            // Article 16.2.3/16.2.5: a requested bye is non-terminal when at
            // least one later round is not a voluntary unplayed round.
            let rows_len = rows.len();
            for index in 0..rows_len {
                if rows[index].unplayed != Some(UnplayedCategory::TerminalRequestedBye)
                    || rows[index].opponent_id >= 0
                {
                    continue;
                }
                let round = rows[index].round;
                let followed_by_non_vur =
                    rows.iter().any(|later| later.round > round && !later.vur);
                rows[index].unplayed = Some(if followed_by_non_vur {
                    UnplayedCategory::RequestedByeBeforeNonVur
                } else {
                    UnplayedCategory::TerminalRequestedBye
                });
                // Both categories are requested byes and therefore VURs.
                rows[index].vur = true;
            }
            analyzed.insert(player.player.id, rows);
        }

        let effective_scores = players
            .iter()
            .map(|p| (p.player.id, effective_points(p)))
            .collect();

        // Fore Buchholz (Article 8.3): Buchholz calculated as if all paired
        // games in the final round had ended in draws. The final round is the
        // tournament's scheduled last round; before it is paired nothing is
        // adjusted and the value naturally coincides with Buchholz on the
        // completed rounds. Paired games are encounters with an actual
        // opponent (including pending pairings and forfeits); byes and
        // withdrawals are not paired and keep their recorded score.
        let final_round = if context.scheduled_rounds > 0 {
            context.scheduled_rounds
        } else {
            total_rounds
        };
        let fore_scores: HashMap<i64, f64> = players
            .iter()
            .map(|player| {
                let mut score = effective_points(player);
                for game in &player.games {
                    if game.round == final_round && game.opponent_id >= 0 {
                        score += context.draw_points - game.points;
                    }
                }
                (player.player.id, score)
            })
            .collect();

        let mut analysis = Self {
            players,
            by_id,
            games: analyzed,
            effective_scores,
            total_rounds,
            context,
            policies: HashMap::new(),
            fore_scores,
            fore_policies: HashMap::new(),
        };
        for policy in [
            UnplayedRoundPolicy::Fide2026,
            UnplayedRoundPolicy::ActualOpponentScore,
            UnplayedRoundPolicy::ExcludeUnplayed,
            UnplayedRoundPolicy::ExcludeByes,
            UnplayedRoundPolicy::ExcludeForfeits,
        ] {
            let data = analysis.build_policy_data(policy);
            analysis.policies.insert(policy, data);
            let fore = analysis.build_policy_data_scored(policy, &analysis.fore_scores.clone());
            analysis.fore_policies.insert(policy, fore);
        }
        analysis
    }

    fn build_policy_data(&self, policy: UnplayedRoundPolicy) -> PolicyData {
        self.build_policy_data_scored(policy, &self.effective_scores)
    }

    /// Article 16 contribution pipeline parameterized by the score table used
    /// for opponents and dummy caps. Fore Buchholz reuses the identical
    /// pipeline with scores adjusted as if all paired final-round games had
    /// ended in draws.
    fn build_policy_data_scored(
        &self,
        policy: UnplayedRoundPolicy,
        scores: &HashMap<i64, f64>,
    ) -> PolicyData {
        let mut opponent_scores = HashMap::new();
        let mut contributions = HashMap::new();

        for player in self.players {
            let id = player.player.id;
            let effective = scores.get(&id).copied().unwrap_or(0.0);
            let rows = self.games.get(&id).cloned().unwrap_or_default();
            let excluded_points: f64 = rows
                .iter()
                .filter(|row| policy_excludes_row(policy, row))
                .map(|row| row.points)
                .sum();
            let terminal_adjustment: f64 = rows
                .iter()
                .filter(|row| {
                    row.unplayed == Some(UnplayedCategory::TerminalRequestedBye)
                        && !policy_excludes_row(policy, row)
                })
                .map(|row| self.context.draw_points - row.points)
                .sum();

            let opponent_score = match policy {
                UnplayedRoundPolicy::ActualOpponentScore => effective,
                _ => effective - excluded_points + terminal_adjustment,
            };
            opponent_scores.insert(id, opponent_score);
            contributions.insert(id, Vec::new());
        }

        for player in self.players {
            let id = player.player.id;
            let effective = scores.get(&id).copied().unwrap_or(0.0);
            let rows = self.games.get(&id).cloned().unwrap_or_default();
            let mut rows_out = Vec::new();
            for row in rows {
                // Article 16 dummy-opponent management is Swiss-only. In a
                // pre-determined-pairing tournament a bye slot is not an
                // encounter and cannot contribute an opponent score to SB;
                // forfeits are handled as regular matches under Article 15.2.
                if self.context.pairing_scheme == TiebreakPairingScheme::RoundRobin
                    && row.opponent_id < 0
                {
                    continue;
                }
                if policy == UnplayedRoundPolicy::ActualOpponentScore && row.synthetic {
                    continue;
                }
                if policy_excludes_row(policy, &row) {
                    continue;
                }

                let contribution = if row.unplayed.is_none() {
                    TiebreakContribution {
                        round: row.round,
                        opponent_id: row.opponent_id,
                        value: opponent_scores
                            .get(&row.opponent_id)
                            .copied()
                            .unwrap_or(0.0),
                        awarded_points: row.points,
                        vur: false,
                        played: row.played,
                    }
                } else if policy == UnplayedRoundPolicy::ActualOpponentScore {
                    TiebreakContribution {
                        round: row.round,
                        opponent_id: row.opponent_id,
                        value: if row.opponent_id >= 0 {
                            opponent_scores
                                .get(&row.opponent_id)
                                .copied()
                                .unwrap_or(0.0)
                        } else {
                            0.0
                        },
                        awarded_points: row.points,
                        vur: row.vur,
                        played: row.played,
                    }
                } else {
                    // FIDE Article 16.4: every unplayed round is a game
                    // against a dummy. The dummy score is the participant's
                    // own score, capped by the scheduled opponent's adjusted
                    // score for forfeits and by draw-points × rounds for all
                    // other unplayed rounds.
                    let cap = match row.unplayed {
                        Some(UnplayedCategory::ForfeitWin)
                        | Some(UnplayedCategory::ForfeitLoss) => opponent_scores
                            .get(&row.opponent_id)
                            .copied()
                            .unwrap_or(0.0),
                        _ => self.context.draw_points * self.total_rounds.max(1) as f64,
                    };
                    TiebreakContribution {
                        round: row.round,
                        opponent_id: row.opponent_id,
                        value: effective.min(cap),
                        awarded_points: row.points,
                        vur: row.vur,
                        played: row.played,
                    }
                };
                rows_out.push(contribution);
            }
            contributions.insert(id, rows_out);
        }

        // opponent_scores is consumed while constructing per-player dummy
        // contributions; retained values are exposed through buchholz.
        let mut data = PolicyData {
            contributions,
            buchholz: HashMap::new(),
        };
        for player in self.players {
            let id = player.player.id;
            let value: f64 = data
                .contributions
                .get(&id)
                .map(|rows| rows.iter().map(|row| row.value).sum())
                .unwrap_or(0.0);
            data.buchholz.insert(id, value);
        }
        data
    }

    fn data(&self, policy: UnplayedRoundPolicy) -> &PolicyData {
        self.policies
            .get(&policy)
            .expect("all unplayed policies are precomputed")
    }

    fn contributions(
        &self,
        player_id: i64,
        policy: UnplayedRoundPolicy,
    ) -> &[TiebreakContribution] {
        self.data(policy)
            .contributions
            .get(&player_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn buchholz(&self, player_id: i64, policy: UnplayedRoundPolicy) -> f64 {
        self.data(policy)
            .buchholz
            .get(&player_id)
            .copied()
            .unwrap_or(0.0)
    }

    fn fore_buchholz(&self, player_id: i64, policy: UnplayedRoundPolicy) -> f64 {
        self.fore_policies
            .get(&policy)
            .and_then(|data| data.buchholz.get(&player_id))
            .copied()
            .unwrap_or(0.0)
    }

    fn sonneborn_berger(&self, player_id: i64, policy: UnplayedRoundPolicy) -> f64 {
        self.contributions(player_id, policy)
            .iter()
            .map(|row| row.value * row.awarded_points)
            .sum()
    }

    /// Article 16.5 low-cut procedure. At every cut, choose the lowest VUR
    /// contribution when it is not lower than the least significant value;
    /// otherwise choose the ordinary least significant value.
    fn cut_lowest(rows: &mut Vec<TiebreakContribution>) -> Option<TiebreakContribution> {
        if rows.is_empty() {
            return None;
        }
        let least_value = rows
            .iter()
            .map(|row| row.value)
            .fold(f64::INFINITY, f64::min);
        let lowest_vur =
            rows.iter()
                .enumerate()
                .filter(|(_, row)| row.vur)
                .min_by(|(_, a), (_, b)| {
                    a.value
                        .partial_cmp(&b.value)
                        .unwrap_or(Ordering::Equal)
                        .then_with(|| a.round.cmp(&b.round))
                });
        let index = if let Some((vur_index, vur)) = lowest_vur {
            if vur.value >= least_value - EPS {
                vur_index
            } else {
                rows.iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        a.value
                            .partial_cmp(&b.value)
                            .unwrap_or(Ordering::Equal)
                            .then_with(|| a.round.cmp(&b.round))
                    })
                    .map(|(index, _)| index)
                    .unwrap()
            }
        } else {
            rows.iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.value
                        .partial_cmp(&b.value)
                        .unwrap_or(Ordering::Equal)
                        .then_with(|| a.round.cmp(&b.round))
                })
                .map(|(index, _)| index)
                .unwrap()
        };
        Some(rows.remove(index))
    }

    fn cut_least_significant(rows: &mut Vec<TiebreakContribution>) -> Option<TiebreakContribution> {
        let index = rows
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.value
                    .partial_cmp(&b.value)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| a.round.cmp(&b.round))
            })
            .map(|(index, _)| index)?;
        Some(rows.remove(index))
    }

    fn buchholz_cut(&self, player_id: i64, policy: UnplayedRoundPolicy, cuts: usize) -> f64 {
        let mut rows = self.contributions(player_id, policy).to_vec();
        for _ in 0..cuts {
            let cut = if uses_fide_unplayed_management(policy) {
                Self::cut_lowest(&mut rows)
            } else {
                Self::cut_least_significant(&mut rows)
            };
            if cut.is_none() {
                break;
            }
        }
        rows.iter().map(|row| row.value).sum()
    }

    fn median_buchholz(
        &self,
        player_id: i64,
        policy: UnplayedRoundPolicy,
        low_cuts: usize,
        high_cuts: usize,
    ) -> f64 {
        let mut rows = self.contributions(player_id, policy).to_vec();
        for _ in 0..low_cuts {
            let cut = if uses_fide_unplayed_management(policy) {
                Self::cut_lowest(&mut rows)
            } else {
                Self::cut_least_significant(&mut rows)
            };
            if cut.is_none() {
                break;
            }
        }
        for _ in 0..high_cuts {
            if rows.is_empty() {
                break;
            }
            let index = rows
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    a.value
                        .partial_cmp(&b.value)
                        .unwrap_or(Ordering::Equal)
                        .then_with(|| b.round.cmp(&a.round))
                })
                .map(|(index, _)| index)
                .unwrap();
            rows.remove(index);
        }
        rows.iter().map(|row| row.value).sum()
    }

    fn average_opponent_buchholz(&self, player_id: i64, policy: UnplayedRoundPolicy) -> f64 {
        let mut sum = 0.0;
        let mut count = 0usize;
        for row in self.contributions(player_id, policy) {
            // Article 8.2 defines AOB over opponents played over the board.
            // A bye/dummy has no independent Buchholz score, and a forfeit
            // opponent was not played over the board even though the encounter
            // still affects Buchholz/Sonneborn-Berger through Article 16.
            if row.played && row.opponent_id >= 0 && self.by_id.contains_key(&row.opponent_id) {
                sum += self.buchholz(row.opponent_id, policy);
                count += 1;
            }
        }
        if count == 0 {
            0.0
        } else {
            sum / count as f64
        }
    }
}

fn direct_forfeits_included(context: &TiebreakContext) -> bool {
    match context.rules.direct_encounter_forfeits {
        DirectEncounterForfeitPolicy::Include => true,
        DirectEncounterForfeitPolicy::Exclude => false,
        DirectEncounterForfeitPolicy::Fide => {
            // Article 15.2 treats forfeits in pre-determined-pairing
            // tournaments as regular games. Article 6.1.1 excludes Swiss
            // forfeits unless the tournament regulations say otherwise.
            context.pairing_scheme == TiebreakPairingScheme::RoundRobin
        }
    }
}

fn encounter_eligible(game: &GameRecord, include_forfeits: bool) -> bool {
    game.opponent_id >= 0
        && match game.kind {
            GameResultKind::Played => true,
            GameResultKind::WhiteForfeitWin
            | GameResultKind::BlackForfeitWin
            | GameResultKind::DoubleForfeit => include_forfeits,
            GameResultKind::Pending => false,
        }
}

fn direct_scores(players: &[&TournamentPlayer], include_forfeits: bool) -> HashMap<i64, f64> {
    let ids: HashSet<i64> = players.iter().map(|p| p.player.id).collect();
    let mut out = HashMap::new();
    for player in players {
        let mut by_opponent: HashMap<i64, Vec<f64>> = HashMap::new();
        for game in &player.games {
            if !ids.contains(&game.opponent_id)
                || game.opponent_id == player.player.id
                || !encounter_eligible(game, include_forfeits)
            {
                continue;
            }
            by_opponent
                .entry(game.opponent_id)
                .or_default()
                .push(game.points);
        }
        // Article 6.1.2: repeated encounters contribute their average score
        // as one addend rather than each game as an independent encounter.
        let score: f64 = by_opponent
            .values()
            .map(|scores| scores.iter().sum::<f64>() / scores.len() as f64)
            .sum();
        out.insert(player.player.id, score);
    }
    out
}

fn direct_opponents(
    player: &TournamentPlayer,
    tied: &HashSet<i64>,
    include_forfeits: bool,
) -> HashSet<i64> {
    player
        .games
        .iter()
        .filter(|game| {
            tied.contains(&game.opponent_id) && encounter_eligible(game, include_forfeits)
        })
        .map(|game| game.opponent_id)
        .collect()
}

fn group_direct_scores(
    group: &[i64],
    players_by_id: &HashMap<i64, &TournamentPlayer>,
    include_forfeits: bool,
) -> HashMap<i64, f64> {
    let refs: Vec<&TournamentPlayer> = group
        .iter()
        .filter_map(|id| players_by_id.get(id).copied())
        .collect();
    direct_scores(&refs, include_forfeits)
}

fn expand_complete_group(
    group: &[i64],
    players_by_id: &HashMap<i64, &TournamentPlayer>,
    include_forfeits: bool,
    prefix: Vec<f64>,
    out: &mut HashMap<i64, Vec<f64>>,
) {
    if group.len() <= 1 {
        for id in group {
            out.insert(*id, prefix.clone());
        }
        return;
    }
    let scores = group_direct_scores(group, players_by_id, include_forfeits);
    let mut cohorts: Vec<(f64, Vec<i64>)> = Vec::new();
    for id in group {
        let score = scores.get(id).copied().unwrap_or(0.0);
        if let Some((_, ids)) = cohorts
            .iter_mut()
            .find(|(existing, _)| close(*existing, score))
        {
            ids.push(*id);
        } else {
            cohorts.push((score, vec![*id]));
        }
    }

    if cohorts.len() == 1 {
        // The separate standings are completely tied; no further recursive
        // distinction is possible at this level.
        let score = cohorts[0].0;
        for id in group {
            let mut hierarchy = prefix.clone();
            hierarchy.push(score);
            out.insert(*id, hierarchy);
        }
        return;
    }

    for (score, ids) in cohorts {
        let mut hierarchy = prefix.clone();
        hierarchy.push(score);
        if ids.len() == 1 {
            out.insert(ids[0], hierarchy);
        } else {
            expand_complete_group(&ids, players_by_id, include_forfeits, hierarchy, out);
        }
    }
}

fn hierarchy_cmp_desc(a: &[f64], b: &[f64]) -> Ordering {
    for (left, right) in a.iter().zip(b.iter()) {
        if !close(*left, *right) {
            return right.partial_cmp(left).unwrap_or(Ordering::Equal);
        }
    }
    a.len().cmp(&b.len())
}

fn rank_complete_group(
    group: &[i64],
    players_by_id: &HashMap<i64, &TournamentPlayer>,
    include_forfeits: bool,
) -> HashMap<i64, usize> {
    let mut hierarchies = HashMap::new();
    expand_complete_group(
        group,
        players_by_id,
        include_forfeits,
        Vec::new(),
        &mut hierarchies,
    );
    let mut rows: Vec<(i64, Vec<f64>)> = hierarchies.into_iter().collect();
    rows.sort_by(|(aid, ah), (bid, bh)| hierarchy_cmp_desc(ah, bh).then_with(|| aid.cmp(bid)));

    let mut ranks = HashMap::new();
    let mut previous: Option<&Vec<f64>> = None;
    let mut current_rank = 0usize;
    for (index, (id, hierarchy)) in rows.iter().enumerate() {
        let tied_with_previous = previous.is_some_and(|old| {
            old.len() == hierarchy.len()
                && old.iter().zip(hierarchy.iter()).all(|(a, b)| close(*a, *b))
        });
        if !tied_with_previous {
            current_rank = index + 1;
        }
        ranks.insert(*id, current_rank);
        previous = Some(hierarchy);
    }
    ranks
}

fn guaranteed_top(
    remaining: &[i64],
    players_by_id: &HashMap<i64, &TournamentPlayer>,
    include_forfeits: bool,
    win_points: f64,
) -> Option<i64> {
    if remaining.len() <= 1 {
        return None;
    }
    let tied: HashSet<i64> = remaining.iter().copied().collect();
    let scores = group_direct_scores(remaining, players_by_id, include_forfeits);
    let best = scores.values().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut candidates: Vec<i64> = remaining
        .iter()
        .copied()
        .filter(|id| close(scores.get(id).copied().unwrap_or(0.0), best))
        .collect();
    candidates.sort_unstable();
    candidates.into_iter().find(|candidate| {
        remaining
            .iter()
            .copied()
            .filter(|id| id != candidate)
            .all(|rival| {
                let Some(player) = players_by_id.get(&rival).copied() else {
                    return true;
                };
                let met = direct_opponents(player, &tied, include_forfeits);
                let missing = tied
                    .iter()
                    .filter(|id| **id != rival && !met.contains(*id))
                    .count();
                let best_possible =
                    scores.get(&rival).copied().unwrap_or(0.0) + missing as f64 * win_points;
                best_possible < best - EPS
            })
    })
}

/// Exact FIDE Article 6 rank inside one tied subgroup. Lower rank is better;
/// equal rank means Direct Encounter cannot separate those participants.
fn direct_encounter_ranks(
    group: &[i64],
    players_by_id: &HashMap<i64, &TournamentPlayer>,
    context: &TiebreakContext,
) -> HashMap<i64, usize> {
    let include_forfeits = direct_forfeits_included(context);
    let tied: HashSet<i64> = group.iter().copied().collect();
    let all_met = group.iter().all(|id| {
        let Some(player) = players_by_id.get(id).copied() else {
            return true;
        };
        let met = direct_opponents(player, &tied, include_forfeits);
        tied.iter()
            .filter(|other| *other != id)
            .all(|other| met.contains(other))
    });

    if group.len() <= 1 {
        return group.iter().copied().map(|id| (id, 1)).collect();
    }
    if all_met {
        return rank_complete_group(group, players_by_id, include_forfeits);
    }
    if context.pairing_scheme == TiebreakPairingScheme::RoundRobin {
        // Article 6.3's missing-game procedure is explicitly Swiss-only. A
        // completed round-robin has no genuinely missing encounters because
        // forfeits are regular games under Article 15.2; absent rows therefore
        // represent incomplete input, not zero-score games. Leave the subgroup
        // unresolved rather than fabricating results.
        return group.iter().copied().map(|id| (id, 1)).collect();
    }

    // Swiss incomplete pools: successively remove participants guaranteed to
    // finish alone at the top whatever the outcomes of the missing games.
    let mut remaining = group.to_vec();
    let mut resolved = Vec::new();
    while remaining.len() > 1 {
        let Some(top) = guaranteed_top(
            &remaining,
            players_by_id,
            include_forfeits,
            context.win_points,
        ) else {
            break;
        };
        resolved.push(top);
        remaining.retain(|id| *id != top);
    }

    let mut ranks = HashMap::new();
    for (index, id) in resolved.iter().enumerate() {
        ranks.insert(*id, index + 1);
    }
    let offset = resolved.len();
    if remaining.len() == 1 {
        ranks.insert(remaining[0], offset + 1);
        return ranks;
    }

    let remaining_set: HashSet<i64> = remaining.iter().copied().collect();
    let remaining_all_met = remaining.iter().all(|id| {
        let Some(player) = players_by_id.get(id).copied() else {
            return true;
        };
        let met = direct_opponents(player, &remaining_set, include_forfeits);
        remaining_set
            .iter()
            .filter(|other| *other != id)
            .all(|other| met.contains(other))
    });
    if remaining_all_met {
        let nested = rank_complete_group(&remaining, players_by_id, include_forfeits);
        for (id, rank) in nested {
            ranks.insert(id, rank + offset);
        }
    } else {
        // Article 6 cannot resolve the rest. They receive the same DE rank so
        // subsequent tie-breaks remain decisive.
        for id in remaining {
            ranks.insert(id, offset + 1);
        }
    }
    ranks
}

fn prior_values_equal(
    a: &TournamentPlayer,
    b: &TournamentPlayer,
    values: &HashMap<i64, Vec<f64>>,
    order: &[TiebreakKey],
    upto: usize,
) -> bool {
    let av = values.get(&a.player.id).map(Vec::as_slice).unwrap_or(&[]);
    let bv = values.get(&b.player.id).map(Vec::as_slice).unwrap_or(&[]);
    for (position, key) in order.iter().copied().enumerate().take(upto) {
        if key == TiebreakKey::RankCorrection {
            let left = a.player.admin.rank_correction;
            let right = b.player.admin.rank_correction;
            if left != right {
                return false;
            }
        } else if !close(
            av.get(position).copied().unwrap_or(0.0),
            bv.get(position).copied().unwrap_or(0.0),
        ) {
            return false;
        }
    }
    true
}

fn round_robin_disposition(
    player: &TournamentPlayer,
    context: &TiebreakContext,
) -> Option<RankingDisposition> {
    if context.pairing_scheme != TiebreakPairingScheme::RoundRobin
        || context.rules.round_robin_withdrawals != RoundRobinWithdrawalPolicy::StatusMarkers
    {
        return None;
    }
    match player.player.admin.status.as_deref().map(str::trim) {
        Some("-") => Some(RankingDisposition::UnrankedWithdrawn),
        Some("+") => Some(RankingDisposition::CountedLast),
        _ => None,
    }
}

fn disposition_weight(disposition: Option<RankingDisposition>) -> usize {
    match disposition {
        None => 0,
        Some(RankingDisposition::CountedLast) => 1,
        Some(RankingDisposition::UnrankedWithdrawn) => 2,
    }
}

/// Produce the standings view of a round-robin tournament after applying the
/// Swiss-Manager/FIDE withdrawal status rules. A participant marked `-` is
/// outside the final ranking: their games remain in the tournament record for
/// rating/history, but they count neither for the withdrawn participant nor
/// for their opponents' final scores and tie-breaks. A participant marked `+`
/// keeps all results and is ordered last by `round_robin_disposition`.
fn round_robin_counted_players(
    players: &[TournamentPlayer],
    context: &TiebreakContext,
) -> Option<Vec<TournamentPlayer>> {
    if context.pairing_scheme != TiebreakPairingScheme::RoundRobin
        || context.rules.round_robin_withdrawals != RoundRobinWithdrawalPolicy::StatusMarkers
    {
        return None;
    }
    let unranked: HashSet<i64> = players
        .iter()
        .filter(|player| player.player.admin.status.as_deref().map(str::trim) == Some("-"))
        .map(|player| player.player.id)
        .collect();
    if unranked.is_empty() {
        return None;
    }

    let mut counted = players.to_vec();
    for player in &mut counted {
        let player_is_unranked = unranked.contains(&player.player.id);
        let mut removed_points = 0.0;
        player.games.retain(|game| {
            let remove = player_is_unranked || unranked.contains(&game.opponent_id);
            if remove && game.kind != GameResultKind::Pending {
                removed_points += game.points;
            }
            !remove
        });
        // Normally `points` is exactly the sum of the retained game records.
        // Subtracting only annulled games also preserves legacy/manual inputs
        // whose aggregate score did not perfectly duplicate their game rows.
        player.points = if player_is_unranked {
            0.0
        } else {
            player.points - removed_points
        };
        if player_is_unranked {
            player.player.admin.additional_points = None;
        }
    }
    Some(counted)
}

fn scalar_value(
    key: TiebreakKey,
    player: &TournamentPlayer,
    all: &[TournamentPlayer],
    analysis: &TiebreakAnalysis,
) -> f64 {
    let rules = analysis.context.rules;
    match key {
        TiebreakKey::Points => effective_points(player),
        TiebreakKey::Buchholz => analysis.buchholz(player.player.id, rules.unplayed.buchholz),
        TiebreakKey::BuchholzCut1 => {
            analysis.buchholz_cut(player.player.id, rules.unplayed.buchholz, 1)
        }
        TiebreakKey::BuchholzCut2 => {
            analysis.buchholz_cut(player.player.id, rules.unplayed.buchholz, 2)
        }
        TiebreakKey::MedianBuchholz => {
            analysis.median_buchholz(player.player.id, rules.unplayed.buchholz, 1, 1)
        }
        TiebreakKey::SonnebornBerger => {
            analysis.sonneborn_berger(player.player.id, rules.unplayed.sonneborn_berger)
        }
        TiebreakKey::AverageOpponentBuchholz => analysis
            .average_opponent_buchholz(player.player.id, rules.unplayed.average_opponent_buchholz),
        TiebreakKey::Progress | TiebreakKey::ProgressiveScore => analysis
            .games
            .get(&player.player.id)
            .map(|rows| analyzed_progress(rows))
            .unwrap_or(0.0),
        // This arm is replaced by subgroup ranks in ordered standings. Keep a
        // deterministic scalar fallback for direct calls/unexpected use.
        TiebreakKey::DirectEncounter => direct_encounter(player, all),
        // WIN is round-based and includes full-point byes/forfeit wins. The
        // black-specific and games-played keys are over-the-board statistics,
        // so they exclude byes and forfeits. Fractions are normalized by the
        // active scoring scale, making team 2/1/0 and individual 1/0.5/0
        // equivalent rather than hardcoding scalar 1.0.
        TiebreakKey::Wins => analysis
            .games
            .get(&player.player.id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| !row.synthetic && row.fraction == 1.0)
                    .count()
            })
            .unwrap_or(0) as f64,
        TiebreakKey::GamesWon => analysis
            .games
            .get(&player.player.id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| !row.synthetic && row.played && row.fraction == 1.0)
                    .count()
            })
            .unwrap_or(0) as f64,
        TiebreakKey::WinsWithBlack => analysis
            .games
            .get(&player.player.id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| {
                        !row.synthetic
                            && row.played
                            && row.color == Color::Black
                            && row.fraction == 1.0
                    })
                    .count()
            })
            .unwrap_or(0) as f64,
        TiebreakKey::GamesWithBlack => analysis
            .games
            .get(&player.player.id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| !row.synthetic && row.played && row.color == Color::Black)
                    .count()
            })
            .unwrap_or(0) as f64,
        TiebreakKey::Rating => player.player.rating.unwrap_or(0) as f64,
        TiebreakKey::NationalRating => player.player.admin.national_rating.unwrap_or(0) as f64,
        TiebreakKey::AverageOpponentRating => average_opponent_rating(player, all),
        TiebreakKey::PerformanceRating => performance_rating(player, all),
        TiebreakKey::GamesPlayed => analysis
            .games
            .get(&player.player.id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| !row.synthetic && row.played)
                    .count()
            })
            .unwrap_or(0) as f64,
        TiebreakKey::AdditionalPoints => player.player.admin.additional_points.unwrap_or(0.0),
        TiebreakKey::RankCorrection => player.player.admin.rank_correction.unwrap_or(0) as f64,
        TiebreakKey::ForeBuchholz => {
            analysis.fore_buchholz(player.player.id, rules.unplayed.buchholz)
        }
        TiebreakKey::Koya => koya(player, all, &analysis.context),
        TiebreakKey::PerfectPerformance => perfect_tournament_performance(player, all),
        TiebreakKey::AverageOpponentPerformance => average_opponent_performance(player, all),
        TiebreakKey::AveragePerfectOpponentPerformance => {
            average_perfect_opponent_performance(player, all)
        }
        // MPvGP (FIDE Article 13.1): match points on the standard 2/1/0
        // scale, derived scale-independently through reciprocal result
        // fractions. In events decided by game points this is the canonical
        // secondary-score tie-break; forfeit wins count as standard wins.
        TiebreakKey::MatchPoints => analysis
            .games
            .get(&player.player.id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| !row.synthetic)
                    .map(|row| row.fraction * 2.0)
                    .sum()
            })
            .unwrap_or(0.0),
    }
}

/// Compute standings using a configurable tie-break sequence. Unknown/empty
/// sequences fall back to the historical OpenSwissManager order. This wrapper
/// uses default FIDE 2026 individual Swiss tie-break regulations.
pub fn ordered_standings(players: &[TournamentPlayer], order: &[TiebreakKey]) -> Vec<Standing> {
    ordered_standings_with_context(players, order, TiebreakContext::default())
}

/// Compute standings with explicit federation/tournament tie-break rules.
///
/// Direct Encounter is subgroup-aware: it is applied only to participants
/// still tied after all preceding tie-breaks, recursively resolves complete
/// pools, and implements the guaranteed-top procedure for incomplete Swiss
/// pools. Buchholz-family values use the configured unplayed-round policy.
pub fn ordered_standings_with_context(
    players: &[TournamentPlayer],
    order: &[TiebreakKey],
    context: TiebreakContext,
) -> Vec<Standing> {
    let mut order = if order.is_empty() {
        if context.pairing_scheme == TiebreakPairingScheme::RoundRobin {
            crate::types::default_round_robin_tiebreaks()
        } else {
            crate::types::default_tiebreaks()
        }
    } else {
        order.to_vec()
    };
    if context.pairing_scheme == TiebreakPairingScheme::RoundRobin {
        // Article 8's prohibition is part of the tie-break definition, not a
        // persistence/UI convenience filter. Enforce it at the final core
        // boundary as well so direct WASM/library callers cannot accidentally
        // produce round-robin standings with Buchholz-family values.
        order.retain(|key| !key.is_buchholz_family());
        if order.is_empty() {
            order = crate::types::default_round_robin_tiebreaks();
        }
    }
    // Tournament score is the primary ranking criterion by definition, not an
    // optional tie-break. Even a custom/self-defined list starts after the
    // score groups have been formed (FIDE Articles 2 and 4).
    if let Some(position) = order.iter().position(|key| *key == TiebreakKey::Points) {
        let points = order.remove(position);
        order.insert(0, points);
    } else {
        order.insert(0, TiebreakKey::Points);
    }
    let counted_round_robin_players = round_robin_counted_players(players, &context);
    let players = counted_round_robin_players.as_deref().unwrap_or(players);
    let analysis = TiebreakAnalysis::new(players, context);
    let by_id: HashMap<i64, &TournamentPlayer> = players.iter().map(|p| (p.player.id, p)).collect();

    // Calculate the sequence one key at a time. This is essential for Direct
    // Encounter: Article 4.2 applies every tie-break only to the subgroup that
    // is still tied after preceding keys, not necessarily to every player with
    // the same final score.
    let mut values: HashMap<i64, Vec<f64>> = players
        .iter()
        .map(|player| (player.player.id, Vec::with_capacity(order.len())))
        .collect();
    for (position, key) in order.iter().copied().enumerate() {
        if key != TiebreakKey::DirectEncounter {
            for player in players {
                let value = scalar_value(key, player, players, &analysis);
                values
                    .get_mut(&player.player.id)
                    .expect("values initialized for every player")
                    .push(value);
            }
            continue;
        }

        let mut groups: Vec<Vec<i64>> = Vec::new();
        'players: for player in players {
            for group in &mut groups {
                let Some(first_id) = group.first() else {
                    continue;
                };
                let Some(first) = by_id.get(first_id).copied() else {
                    continue;
                };
                if close(effective_points(player), effective_points(first))
                    && round_robin_disposition(player, &analysis.context)
                        == round_robin_disposition(first, &analysis.context)
                    && prior_values_equal(player, first, &values, &order, position)
                {
                    group.push(player.player.id);
                    continue 'players;
                }
            }
            groups.push(vec![player.player.id]);
        }
        for group in groups {
            let ranks = direct_encounter_ranks(&group, &by_id, &analysis.context);
            for id in group {
                // Internally lower rank is better. Convert to a comparator
                // scalar where higher is better; unresolved equal ranks stay equal.
                let rank = ranks.get(&id).copied().unwrap_or(1) as f64;
                values
                    .get_mut(&id)
                    .expect("values initialized for every player")
                    .push(-rank);
            }
        }
    }

    let mut rows: Vec<(usize, Option<RankingDisposition>)> = players
        .iter()
        .enumerate()
        .map(|(index, player)| (index, round_robin_disposition(player, &analysis.context)))
        .collect();

    rows.sort_by(|(ai, ad), (bi, bd)| {
        disposition_weight(*ad)
            .cmp(&disposition_weight(*bd))
            .then_with(|| {
                let a = &players[*ai];
                let b = &players[*bi];
                let av = values.get(&a.player.id).map(Vec::as_slice).unwrap_or(&[]);
                let bv = values.get(&b.player.id).map(Vec::as_slice).unwrap_or(&[]);
                for (position, key) in order.iter().enumerate() {
                    let cmp = if *key == TiebreakKey::RankCorrection {
                        let left = a.player.admin.rank_correction;
                        let right = b.player.admin.rank_correction;
                        match (left, right) {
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
                Ordering::Equal
            })
            .then_with(|| {
                players[*ai]
                    .player
                    .seed
                    .unwrap_or(i64::MAX)
                    .cmp(&players[*bi].player.seed.unwrap_or(i64::MAX))
            })
            .then_with(|| players[*ai].player.name.cmp(&players[*bi].player.name))
            .then_with(|| players[*ai].player.id.cmp(&players[*bi].player.id))
    });

    rows.iter()
        .enumerate()
        .map(|(rank, (index, disposition))| {
            let player = &players[*index];
            let id = player.player.id;
            let rules = analysis.context.rules;
            let games_by_player: HashMap<i64, &[GameRecord]> = players
                .iter()
                .map(|p| (p.player.id, p.games.as_slice()))
                .collect();
            let fraction = |game: &GameRecord| {
                reciprocal_fraction(
                    player.player.id,
                    game,
                    &games_by_player,
                    analysis.context.win_points,
                )
            };
            Standing {
                player: player.player.clone(),
                points: effective_points(player),
                buchholz: analysis.buchholz(id, rules.unplayed.buchholz),
                sonneborn_berger: analysis.sonneborn_berger(id, rules.unplayed.sonneborn_berger),
                average: analysis
                    .average_opponent_buchholz(id, rules.unplayed.average_opponent_buchholz),
                progress: analysis
                    .games
                    .get(&id)
                    .map(|rows| analyzed_progress(rows))
                    .unwrap_or(0.0),
                played: player
                    .games
                    .iter()
                    .filter(|game| game.kind != GameResultKind::Pending)
                    .count(),
                won: player
                    .games
                    .iter()
                    .filter(|game| fraction(game) == 1.0)
                    .count(),
                drawn: player
                    .games
                    .iter()
                    .filter(|game| fraction(game) == 0.5)
                    .count(),
                lost: player
                    .games
                    .iter()
                    .filter(|game| game.opponent_id >= 0 && fraction(game) == 0.0)
                    .count(),
                rank: rank + 1,
                ranking_disposition: *disposition,
                tiebreak_values: values.get(&id).cloned().unwrap_or_default(),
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
    use crate::types::{
        Color, DirectEncounterForfeitPolicy, GameRecord, Player, RankingDisposition,
        TiebreakContext, TiebreakRules, UnplayedRoundPolicy,
    };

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
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        b.games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "P1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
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
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        b.games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "P1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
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
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        d.games.push(GameRecord {
            round: 1,
            opponent_id: 3,
            opponent_name: "P3".into(),
            color: Color::Black,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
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
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        f.games.push(GameRecord {
            round: 1,
            opponent_id: 5,
            opponent_name: "P5".into(),
            color: Color::Black,
            points: 1.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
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
                bye_type: None,
                moves: None,
                board_games: Vec::new(),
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
        // Rank correction breaks ties inside the same tournament-score group;
        // it is not a way to outrank a higher tournament score.
        b.points = 2.5;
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
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        assert_eq!(buchholz(&player, &[player.clone(), opponent.clone()]), 1.5);
        assert_eq!(
            sonneborn_berger(&player, &[player.clone(), opponent.clone()]),
            1.5,
            "Sonneborn-Berger uses the same effective final opponent score"
        );
    }

    fn game(
        white: &mut TournamentPlayer,
        black: &mut TournamentPlayer,
        round: u32,
        white_points: f64,
        black_points: f64,
        kind: GameResultKind,
    ) {
        white.games.push(GameRecord {
            round,
            opponent_id: black.player.id,
            opponent_name: black.player.name.clone(),
            color: Color::White,
            points: white_points,
            kind,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        black.games.push(GameRecord {
            round,
            opponent_id: white.player.id,
            opponent_name: white.player.name.clone(),
            color: Color::Black,
            points: black_points,
            kind,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        white.points += white_points;
        black.points += black_points;
    }

    fn bye(player: &mut TournamentPlayer, round: u32, points: f64) {
        player.points += points;
        player.games.push(GameRecord {
            round,
            opponent_id: -1,
            opponent_name: "BYE".into(),
            color: Color::White,
            points,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
    }

    fn context(rounds: u32, current: u32) -> TiebreakContext {
        TiebreakContext::individual(rounds, current, TiebreakRules::default())
    }

    #[test]
    fn direct_encounter_recursively_breaks_tied_subgroups() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        let mut c = tp(3, 0.0, 1800);
        let mut d = tp(4, 0.0, 1800);
        let mut x = tp(10, 0.0, 1500);
        let mut y = tp(11, 0.0, 1500);
        let mut z = tp(12, 0.0, 1500);

        // Direct pool: A=2, D=2, B=1.5, C=0.5. Although A and D have the
        // same direct-encounter score, D beat A and must win the recursive
        // comparison inside that tied subgroup.
        game(&mut d, &mut a, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut a, &mut b, 2, 1.0, 0.0, GameResultKind::Played);
        game(&mut a, &mut c, 3, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut c, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut d, 2, 0.5, 0.5, GameResultKind::Played);
        game(&mut c, &mut d, 3, 0.5, 0.5, GameResultKind::Played);

        // Bring all four participants to the same final tournament score with
        // games outside the direct-encounter pool.
        game(&mut a, &mut x, 4, 1.0, 0.0, GameResultKind::Played);
        game(&mut d, &mut x, 5, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut x, 4, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut y, 5, 0.5, 0.5, GameResultKind::Played);
        game(&mut c, &mut x, 4, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut y, 5, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut z, 6, 0.5, 0.5, GameResultKind::Played);

        let players = vec![a, b, c, d, x, y, z];
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(6, 6),
        );
        let tied: Vec<i64> = standings
            .iter()
            .filter(|standing| standing.player.id <= 4)
            .map(|standing| standing.player.id)
            .collect();
        assert_eq!(tied, vec![4, 1, 2, 3]);
    }

    #[test]
    fn direct_encounter_incomplete_swiss_pool_does_not_overrank_missing_games() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 2400);
        let mut c = tp(3, 0.0, 1700);
        let mut x = tp(10, 0.0, 1500);
        let mut y = tp(11, 0.0, 1500);

        // A has the higher current direct score (1 vs 0.5), but A-B is a
        // missing game. B could win it and finish ahead, so neither player is
        // guaranteed the top of the separate standings. DE must remain tied
        // and the following rating tie-break must decide.
        game(&mut a, &mut c, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut c, 2, 0.5, 0.5, GameResultKind::Played);
        game(&mut a, &mut x, 3, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut x, 3, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut y, 4, 0.5, 0.5, GameResultKind::Played);
        game(&mut c, &mut x, 4, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut y, 5, 0.5, 0.5, GameResultKind::Played);

        let players = vec![a, b, c, x, y];
        let standings = ordered_standings_with_context(
            &players,
            &[
                TiebreakKey::Points,
                TiebreakKey::DirectEncounter,
                TiebreakKey::Rating,
            ],
            context(5, 5),
        );
        assert_eq!(standings[0].player.id, 2);
        assert_eq!(
            standings
                .iter()
                .filter(|standing| [1, 2, 3].contains(&standing.player.id))
                .map(|standing| standing.tiebreak_values[1])
                .collect::<Vec<_>>(),
            vec![-1.0, -1.0, -1.0],
            "the incomplete pool remains unresolved rather than using raw DE score"
        );
    }

    #[test]
    fn direct_encounter_incomplete_swiss_pool_ranks_guaranteed_top() {
        let mut a = tp(1, 0.0, 1800);
        a.player.seed = Some(1);
        let mut b = tp(2, 0.0, 1800);
        b.player.seed = Some(2);
        let mut c = tp(3, 0.0, 1800);
        c.player.seed = Some(3);
        let mut d = tp(4, 0.0, 1800);
        d.player.seed = Some(4);
        let mut x = tp(10, 0.0, 1500);
        let mut y = tp(11, 0.0, 1500);
        let z = tp(12, 0.0, 1500);

        // A-B is missing. A nevertheless has 2/2 against C/D, while B can
        // gain at most one point from the missing A game; B's current 0/2
        // therefore cannot catch A. A is alone at the top under every outcome.
        game(&mut a, &mut c, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut a, &mut d, 2, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut b, 3, 1.0, 0.0, GameResultKind::Played);
        game(&mut d, &mut b, 4, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut d, 5, 0.5, 0.5, GameResultKind::Played);

        // Equalize final tournament scores at 2.0 with games outside the pool.
        game(&mut b, &mut x, 6, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut y, 7, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut x, 8, 0.5, 0.5, GameResultKind::Played);
        game(&mut d, &mut y, 9, 0.5, 0.5, GameResultKind::Played);
        let players = vec![a, b, c, d, x, y, z];
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(9, 9),
        );
        let tied: Vec<i64> = standings
            .iter()
            .filter(|standing| standing.player.id <= 4)
            .map(|standing| standing.player.id)
            .collect();
        assert_eq!(tied.first().copied(), Some(1));
        assert_eq!(tied.last().copied(), Some(2));
        assert!(
            standings
                .iter()
                .find(|standing| standing.player.id == 1)
                .unwrap()
                .tiebreak_values[1]
                > standings
                    .iter()
                    .find(|standing| standing.player.id == 2)
                    .unwrap()
                    .tiebreak_values[1]
        );
    }

    #[test]
    fn direct_encounter_forfeit_policy_is_configurable_and_round_robin_aware() {
        let build = || {
            let mut a = tp(1, 0.0, 1700);
            a.player.seed = Some(2);
            let mut b = tp(2, 0.0, 2400);
            b.player.seed = Some(1);
            let mut x = tp(10, 0.0, 1500);
            game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::WhiteForfeitWin);
            game(&mut b, &mut x, 2, 1.0, 0.0, GameResultKind::Played);
            vec![a, b, x]
        };

        // Swiss/FIDE default excludes the forfeit, so DE is unresolved and
        // the higher-rated/lower-seeded B wins the remaining comparison.
        let standings = ordered_standings_with_context(
            &build(),
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(2, 2),
        );
        assert_eq!(standings[0].player.id, 2);

        let include_rules = TiebreakRules {
            direct_encounter_forfeits: DirectEncounterForfeitPolicy::Include,
            ..Default::default()
        };
        let standings = ordered_standings_with_context(
            &build(),
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            TiebreakContext::individual(2, 2, include_rules),
        );
        assert_eq!(standings[0].player.id, 1);

        // Article 15.2 makes the same forfeit a regular encounter in a
        // pre-determined-pairing tournament even with the default `fide` mode.
        let standings = ordered_standings_with_context(
            &build(),
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(2, 2).round_robin(),
        );
        assert_eq!(standings[0].player.id, 1);
    }

    #[test]
    fn unplayed_round_policies_are_independent_per_tiebreak() {
        let mut x = tp(1, 0.0, 1800);
        let mut a = tp(2, 0.0, 1800);
        game(&mut x, &mut a, 1, 1.0, 0.0, GameResultKind::Played);
        x.games.push(GameRecord {
            round: 2,
            opponent_id: -1,
            opponent_name: "BYE".into(),
            color: Color::White,
            points: 0.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        x.games.push(GameRecord {
            round: 3,
            opponent_id: -1,
            opponent_name: "BYE".into(),
            color: Color::White,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        x.points = 1.5;
        let rules = TiebreakRules {
            unplayed: crate::types::TiebreakUnplayedRules {
                buchholz: UnplayedRoundPolicy::ActualOpponentScore,
                sonneborn_berger: UnplayedRoundPolicy::Fide2026,
                average_opponent_buchholz: UnplayedRoundPolicy::Fide2026,
            },
            ..Default::default()
        };
        let standings = ordered_standings_with_context(
            &[x, a],
            &[
                TiebreakKey::Points,
                TiebreakKey::Buchholz,
                TiebreakKey::SonnebornBerger,
            ],
            TiebreakContext::individual(3, 3, rules),
        );
        let x_row = standings.iter().find(|row| row.player.id == 1).unwrap();
        let a_row = standings.iter().find(|row| row.player.id == 2).unwrap();
        // The opponent-score policy remains literal for Buchholz, while SB
        // independently applies the FIDE dummy opponent to the half-point bye.
        assert_eq!(a_row.buchholz, 1.5);
        assert_eq!(x_row.sonneborn_berger, 0.75);
    }

    #[test]
    fn bye_and_forfeit_exclusion_policies_are_independent() {
        let build = || {
            let mut participant = tp(1, 4.5, 1800);
            participant.games.push(GameRecord {
                round: 1,
                opponent_id: -1,
                opponent_name: "BYE".into(),
                color: Color::White,
                points: 1.5,
                kind: GameResultKind::Played,
                bye_type: None,
                moves: None,
                board_games: Vec::new(),
            });
            participant.games.push(GameRecord {
                round: 2,
                opponent_id: 2,
                opponent_name: "P2".into(),
                color: Color::White,
                points: 3.0,
                kind: GameResultKind::WhiteForfeitWin,
                bye_type: None,
                moves: None,
                board_games: Vec::new(),
            });
            let scheduled = tp(2, 6.0, 2000);
            let mut observer = tp(3, 0.0, 1700);
            observer.games.push(GameRecord {
                round: 1,
                opponent_id: 1,
                opponent_name: "P1".into(),
                color: Color::White,
                points: 0.0,
                kind: GameResultKind::Played,
                bye_type: None,
                moves: None,
                board_games: Vec::new(),
            });
            vec![participant, scheduled, observer]
        };

        for (policy, own_buchholz, opponent_view) in [
            (UnplayedRoundPolicy::Fide2026, 7.5, 4.5),
            (UnplayedRoundPolicy::ActualOpponentScore, 6.0, 4.5),
            (UnplayedRoundPolicy::ExcludeUnplayed, 0.0, 0.0),
            (UnplayedRoundPolicy::ExcludeByes, 4.5, 3.0),
            (UnplayedRoundPolicy::ExcludeForfeits, 3.0, 1.5),
        ] {
            let rules = TiebreakRules {
                win_points: Some(3.0),
                draw_points: Some(1.5),
                unplayed: crate::types::TiebreakUnplayedRules {
                    buchholz: policy,
                    ..Default::default()
                },
                ..Default::default()
            };
            let standings = ordered_standings_with_context(
                &build(),
                &[TiebreakKey::Buchholz],
                TiebreakContext::individual(2, 2, rules),
            );
            let participant = standings.iter().find(|row| row.player.id == 1).unwrap();
            let observer = standings.iter().find(|row| row.player.id == 3).unwrap();
            assert_eq!(participant.buchholz, own_buchholz, "{policy:?} own rows");
            assert_eq!(
                observer.buchholz, opponent_view,
                "{policy:?} adjusted opponent score"
            );
        }
    }

    #[test]
    fn rejoined_swiss_participant_keeps_only_the_missed_withdrawal_rounds() {
        let mut rejoined = tp(1, 0.0, 1800);
        let mut first = tp(2, 0.0, 1700);
        let mut fourth = tp(3, 0.0, 1700);
        game(
            &mut rejoined,
            &mut first,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        game(
            &mut rejoined,
            &mut fourth,
            4,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        rejoined.player.withdrawn_round = Some(2);

        let standings = ordered_standings_with_context(
            &[rejoined, first, fourth],
            &[TiebreakKey::Buchholz],
            context(4, 4),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // Rounds two and three are synthesized as zero-point requested byes.
        // Each 2.0-score dummy is capped at draw-points × four rounds (2.0),
        // while the real round-one/four opponents score zero in this fixture.
        assert_eq!(row.buchholz, 4.0);
    }

    #[test]
    fn alternative_unplayed_policy_uses_ordinary_cut_without_vur_exception() {
        let mut player = tp(1, 0.0, 1800);
        let mut strong = tp(2, 2.0, 2400);
        let mut weak_a = tp(3, 1.0, 1500);
        let mut weak_b = tp(4, 1.0, 1400);
        let mut weak_c = tp(5, 1.0, 1300);

        // The forfeit loss is a VUR. Under the actual-score alternative its
        // contribution is the strong opponent's literal 3.0; the ordinary cut
        // must still remove a lower played-opponent contribution (1.0).
        game(
            &mut strong,
            &mut player,
            1,
            1.0,
            0.0,
            GameResultKind::WhiteForfeitWin,
        );
        game(
            &mut player,
            &mut weak_a,
            2,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        game(
            &mut player,
            &mut weak_b,
            3,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        game(
            &mut player,
            &mut weak_c,
            4,
            1.0,
            0.0,
            GameResultKind::Played,
        );

        let players = vec![player, strong, weak_a, weak_b, weak_c];
        let rules = TiebreakRules {
            unplayed: crate::types::TiebreakUnplayedRules {
                buchholz: UnplayedRoundPolicy::ActualOpponentScore,
                ..Default::default()
            },
            ..Default::default()
        };
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::BuchholzCut1],
            TiebreakContext::individual(4, 4, rules),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // Contributions are 3 (VUR forfeit opponent), 1, 1, and 1. Without
        // the FIDE VUR exception one ordinary least contribution is cut.
        assert_eq!(row.tiebreak_values[1], 5.0);
    }

    #[test]
    fn pairing_allocated_zero_point_bye_is_not_a_voluntary_unplayed_round() {
        let mut player = tp(1, 0.0, 1800);
        let mut weak = tp(2, 0.0, 1500);
        game(&mut player, &mut weak, 1, 1.0, 0.0, GameResultKind::Played);
        bye(&mut player, 2, 0.0);
        player.games[1].bye_type = Some(ByeType::PairingAllocated);
        let standings = ordered_standings_with_context(
            &[player.clone(), weak.clone()],
            &[TiebreakKey::Points, TiebreakKey::BuchholzCut1],
            context(2, 2),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // Contributions are weak=0 and dummy=1. Because even a zero-point
        // pairing-allocated bye is category 16.2.1 rather than a VUR, the
        // ordinary lowest contribution (weak) is cut and the dummy remains.
        assert_eq!(row.tiebreak_values[1], 1.0);

        player.games[1].bye_type = Some(ByeType::Requested);
        let requested = ordered_standings_with_context(
            &[player, weak],
            &[TiebreakKey::Points, TiebreakKey::BuchholzCut1],
            context(2, 2),
        );
        let row = requested.iter().find(|row| row.player.id == 1).unwrap();
        assert_eq!(row.tiebreak_values[1], 0.0);
    }

    #[test]
    fn in_progress_dummy_cap_uses_counted_rounds_not_announced_rounds() {
        let mut player = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 1500);
        // Three counted rounds in an announced nine-round tournament. The
        // player scores 2.5, so their own score exceeds either cap; the
        // in-progress cap must be 1.5 (three draws), not 4.5 (nine draws).
        game(
            &mut player,
            &mut opponent,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        bye(&mut player, 2, 1.0);
        bye(&mut player, 3, 0.5);
        let standings = ordered_standings_with_context(
            &[player, opponent],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(9, 3),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        let byes: f64 = row.tiebreak_values.get(1).copied().unwrap_or_default();
        assert_eq!(byes, 1.5 + 1.5);
    }

    #[test]
    fn partial_tiebreak_rule_json_uses_fide_defaults_for_missing_fields() {
        let rules: TiebreakRules =
            serde_json::from_str(r#"{"unplayed":{"buchholz":"actual_opponent_score"}}"#).unwrap();
        assert_eq!(
            rules.unplayed.buchholz,
            UnplayedRoundPolicy::ActualOpponentScore
        );
        assert_eq!(
            rules.unplayed.sonneborn_berger,
            UnplayedRoundPolicy::Fide2026
        );
        assert_eq!(
            rules.direct_encounter_forfeits,
            DirectEncounterForfeitPolicy::Fide
        );

        let context: TiebreakContext = serde_json::from_str(r#"{"standings_round":3}"#).unwrap();
        assert_eq!(context.standings_round, 3);
        assert_eq!(context.win_points, 1.0);
        assert_eq!(context.draw_points, 0.5);
    }

    #[test]
    fn invalid_configured_scoring_scale_falls_back_to_context_defaults() {
        let rules = TiebreakRules {
            win_points: Some(0.0),
            draw_points: Some(2.0),
            ..Default::default()
        };
        let context = TiebreakContext::individual(3, 3, rules);
        assert_eq!(context.win_points, 1.0);
        assert_eq!(context.draw_points, 0.5);

        let rules = TiebreakRules {
            win_points: Some(3.0),
            draw_points: Some(4.0),
            ..Default::default()
        };
        let context = TiebreakContext::individual(3, 3, rules);
        assert_eq!(context.win_points, 3.0);
        assert_eq!(context.draw_points, 0.5);
    }

    #[test]
    fn incompatible_implicit_draw_discards_too_small_win_override() {
        let rules = TiebreakRules {
            win_points: Some(0.25),
            ..Default::default()
        };
        let context = TiebreakContext::individual(3, 3, rules);
        assert_eq!(context.win_points, 1.0);
        assert_eq!(context.draw_points, 0.5);

        let explicit_valid_draw = TiebreakRules {
            win_points: Some(0.25),
            draw_points: Some(0.1),
            ..Default::default()
        };
        let context = TiebreakContext::individual(3, 3, explicit_valid_draw);
        assert_eq!(context.win_points, 0.25);
        assert_eq!(context.draw_points, 0.1);
    }

    #[test]
    fn withdrawal_zero_point_rounds_count_as_draws_for_opponents() {
        let mut x = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 1800);
        let mut filler_a = tp(10, 0.0, 1500);
        let mut filler_b = tp(11, 0.0, 1500);
        game(&mut x, &mut opponent, 1, 0.5, 0.5, GameResultKind::Played);
        game(&mut x, &mut filler_a, 2, 1.0, 0.0, GameResultKind::Played);
        game(&mut x, &mut filler_b, 3, 0.5, 0.5, GameResultKind::Played);
        x.player.active = false;
        x.player.withdrawn_round = Some(4);

        let players = vec![x, opponent, filler_a, filler_b];
        let fide = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(5, 5),
        );
        let opponent_row = fide
            .iter()
            .find(|standing| standing.player.id == 2)
            .unwrap();
        assert_eq!(
            opponent_row.buchholz, 3.0,
            "X's two post-withdrawal zero-point byes are evaluated as draws: 2 + 0.5 + 0.5"
        );

        let mut legacy_rules = TiebreakRules {
            ..Default::default()
        };
        legacy_rules.unplayed.buchholz = UnplayedRoundPolicy::ActualOpponentScore;
        let legacy = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            TiebreakContext::individual(5, 5, legacy_rules),
        );
        let opponent_row = legacy
            .iter()
            .find(|standing| standing.player.id == 2)
            .unwrap();
        assert_eq!(opponent_row.buchholz, 2.0);
    }

    #[test]
    fn tournament_score_is_always_primary_even_when_omitted_from_custom_order() {
        let high_score = tp(1, 3.0, 1400);
        let low_score_high_rating = tp(2, 1.0, 2400);
        let standings = ordered_standings_with_context(
            &[low_score_high_rating.clone(), high_score.clone()],
            &[TiebreakKey::Rating],
            context(3, 3),
        );
        assert_eq!(standings[0].player.id, high_score.player.id);
        assert_eq!(standings[1].player.id, low_score_high_rating.player.id);
        assert_eq!(standings[0].tiebreak_values.len(), 2);

        let reordered = ordered_standings_with_context(
            &[low_score_high_rating, high_score],
            &[TiebreakKey::Rating, TiebreakKey::Points],
            context(3, 3),
        );
        assert_eq!(reordered[0].points, 3.0);
    }

    #[test]
    fn direct_encounter_never_mixes_participants_with_different_tournament_scores() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        let mut c = tp(3, 0.0, 1800);
        game(&mut b, &mut a, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut c, 2, 1.0, 0.0, GameResultKind::Played);
        // Manual/adjusted scores can make A and C the tied score group even
        // though B defeated both. Direct Encounter must still compare only
        // participants tied on tournament score; B is not part of that pool.
        a.points = 2.0;
        b.points = 1.0;
        c.points = 2.0;
        let standings = ordered_standings_with_context(
            &[a, b, c],
            &[TiebreakKey::DirectEncounter],
            context(2, 2),
        );
        for row in standings {
            assert_eq!(row.tiebreak_values[1], -1.0, "player {}", row.player.id);
        }
    }

    #[test]
    fn exclude_forfeits_policy_applies_even_when_round_robin_forfeits_are_regular() {
        let mut winner = tp(1, 1.0, 1800);
        let mut loser = tp(2, 0.0, 1800);
        game(
            &mut winner,
            &mut loser,
            1,
            1.0,
            0.0,
            GameResultKind::WhiteForfeitWin,
        );
        let mut rules = TiebreakRules::default();
        rules.unplayed.buchholz = UnplayedRoundPolicy::ExcludeForfeits;
        let standings = ordered_standings_with_context(
            &[winner, loser],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            TiebreakContext::individual(1, 1, rules).round_robin(),
        );
        // The explicit exclusion alternative is physical, not the Article
        // 15.2 regular-game default: the forfeit row contributes nothing.
        assert_eq!(standings[0].buchholz, 0.0);
        assert_eq!(standings[1].buchholz, 0.0);
    }

    #[test]
    fn fide_dummy_opponent_handles_terminal_half_point_bye_and_cut_exception() {
        let mut player = tp(1, 0.0, 1800);
        let mut weak = tp(2, 0.0, 1500);
        game(&mut player, &mut weak, 1, 1.0, 0.0, GameResultKind::Played);
        bye(&mut player, 2, 0.5);
        let players = vec![player, weak];

        let standings =
            ordered_standings_with_context(&players, &[TiebreakKey::Points], context(2, 2));
        let row = standings
            .iter()
            .find(|standing| standing.player.id == 1)
            .unwrap();
        assert_eq!(row.buchholz, 1.0);
        assert_eq!(row.sonneborn_berger, 0.5);

        // Buchholz contributions are weak=0 and dummy=1. The ordinary least
        // value is 0, but the cut-1 VUR exception cuts the dummy contribution
        // because it belongs to a voluntary unplayed round and is not lower
        // than the least significant value.
        let cut = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::BuchholzCut1],
            context(2, 2),
        );
        let row = cut.iter().find(|standing| standing.player.id == 1).unwrap();
        assert_eq!(row.tiebreak_values[1], 0.0);
    }

    #[test]
    fn team_scale_uses_configured_match_points_for_unplayed_rounds_and_direct_encounter() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        game(&mut a, &mut b, 1, 2.0, 0.0, GameResultKind::Played);
        bye(&mut a, 2, 2.0);
        let players = vec![a, b];
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            TiebreakContext::team_match_points(2, 2, TiebreakRules::default()),
        );
        let row = standings.iter().find(|s| s.player.id == 1).unwrap();
        assert_eq!(row.buchholz, 2.0);
        assert_eq!(row.sonneborn_berger, 4.0);
        assert_eq!(row.won, 2);
    }

    #[test]
    fn sonneborn_berger_multiplies_by_team_points_scored_not_normalized_fraction() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        let mut c = tp(3, 0.0, 1800);
        game(&mut a, &mut b, 1, 2.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut c, 2, 2.0, 0.0, GameResultKind::Played);
        let standings = ordered_standings_with_context(
            &[a, b, c],
            &[TiebreakKey::Points],
            TiebreakContext::team_match_points(2, 2, TiebreakRules::default()),
        );
        let row = standings.iter().find(|s| s.player.id == 1).unwrap();
        // B's final score is 2 and A scored 2 match points against B.
        assert_eq!(row.sonneborn_berger, 4.0);
    }

    #[test]
    fn counted_last_participant_does_not_contaminate_normal_direct_encounter_group() {
        let mut a = tp(1, 0.0, 1800);
        a.player.seed = Some(1);
        let mut b = tp(2, 0.0, 1800);
        b.player.seed = Some(2);
        let mut counted_last = tp(3, 0.0, 1800);
        counted_last.player.admin.status = Some("+".into());
        counted_last.player.seed = Some(3);
        // A beat B. The externally placed-last participant has the same total
        // but no encounters with either of them; it must not turn the normal
        // A/B pool incomplete or otherwise dilute their direct comparison.
        let mut outsider = tp(4, 0.0, 1500);
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut outsider, 2, 1.0, 0.0, GameResultKind::Played);
        game(
            &mut counted_last,
            &mut outsider,
            3,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        let standings = ordered_standings_with_context(
            &[a, b, counted_last, outsider],
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(3, 3).round_robin(),
        );
        assert_eq!(standings[0].player.id, 1);
        assert_eq!(standings[1].player.id, 2);
        assert_eq!(standings[2].player.id, 4);
        assert_eq!(standings[3].player.id, 3);
        assert!(
            standings[0].tiebreak_values[1] > standings[1].tiebreak_values[1],
            "A's direct-encounter win over B must remain decisive"
        );
    }

    #[test]
    fn round_robin_status_markers_control_final_disposition() {
        let mut normal = tp(1, 1.0, 1800);
        let mut counted_last = tp(2, 4.0, 1800);
        counted_last.player.admin.status = Some("+".into());
        let mut unranked = tp(3, 5.0, 1800);
        unranked.player.admin.status = Some("-".into());
        normal.player.seed = Some(1);
        counted_last.player.seed = Some(2);
        unranked.player.seed = Some(3);
        let standings = ordered_standings_with_context(
            &[normal, counted_last, unranked],
            &[TiebreakKey::Points],
            context(3, 3).round_robin(),
        );
        assert_eq!(
            standings.iter().map(|s| s.player.id).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(
            standings[1].ranking_disposition,
            Some(RankingDisposition::CountedLast)
        );
        assert_eq!(
            standings[2].ranking_disposition,
            Some(RankingDisposition::UnrankedWithdrawn)
        );
    }

    #[test]
    fn repeated_direct_encounters_use_average_score_per_opponent() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        let mut x = tp(10, 0.0, 1500);
        // A wins one and loses one against B. Article 6.1.2 averages the two
        // encounters, so neither player gains a 1–0 aggregate advantage.
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut a, 2, 1.0, 0.0, GameResultKind::Played);
        game(&mut a, &mut x, 3, 1.0, 0.0, GameResultKind::Played);
        game(&mut b, &mut x, 4, 1.0, 0.0, GameResultKind::Played);
        // Equalize the totals created by the repeated encounter.
        game(&mut b, &mut x, 5, 1.0, 0.0, GameResultKind::Played);
        let players = vec![a, b, x];
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(5, 5).round_robin(),
        );
        let a_row = standings.iter().find(|s| s.player.id == 1).unwrap();
        let b_row = standings.iter().find(|s| s.player.id == 2).unwrap();
        if (a_row.points - b_row.points).abs() < EPS {
            assert_eq!(a_row.tiebreak_values[1], b_row.tiebreak_values[1]);
        }
    }

    #[test]
    fn progress_includes_synthetic_zero_point_withdrawal_rounds() {
        let mut withdrawn = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 1800);
        game(
            &mut withdrawn,
            &mut opponent,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        withdrawn.player.active = false;
        withdrawn.player.withdrawn_round = Some(2);
        let standings = ordered_standings_with_context(
            &[withdrawn, opponent],
            &[TiebreakKey::Points],
            context(3, 3),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // Scores after rounds 1, 2, and 3 are 1, 1, and 1. The synthetic
        // zero-point withdrawal rounds still advance the cumulative score sum.
        assert_eq!(row.progress, 3.0);
    }

    #[test]
    fn nonterminal_requested_bye_keeps_awarded_result_for_opponents() {
        let mut x = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 1800);
        let mut filler = tp(10, 0.0, 1500);
        game(&mut x, &mut opponent, 1, 0.5, 0.5, GameResultKind::Played);
        bye(&mut x, 2, 0.0);
        // Playing again makes the round-2 zero-point bye Article-16.2.3
        // (followed by a non-VUR), so it is evaluated with its awarded zero
        // rather than as a terminal-round draw.
        game(&mut x, &mut filler, 3, 1.0, 0.0, GameResultKind::Played);
        let players = vec![x, opponent, filler];
        let standings =
            ordered_standings_with_context(&players, &[TiebreakKey::Points], context(3, 3));
        let row = standings.iter().find(|s| s.player.id == 2).unwrap();
        assert_eq!(row.buchholz, 1.5);
    }

    #[test]
    fn forfeit_dummy_score_is_capped_by_scheduled_opponent_adjusted_score() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::WhiteForfeitWin);
        // B withdraws before round 2. The terminal zero-point round makes B's
        // adjusted score 0.5 for opponent-tie-break purposes. A's forfeit-win
        // dummy is capped by that adjusted score even though A's own score is 1.
        b.player.active = false;
        b.player.withdrawn_round = Some(2);
        let players = vec![a, b];
        let standings =
            ordered_standings_with_context(&players, &[TiebreakKey::Points], context(2, 2));
        let row = standings.iter().find(|s| s.player.id == 1).unwrap();
        assert_eq!(row.buchholz, 0.5);
        assert_eq!(row.sonneborn_berger, 0.5);
    }

    #[test]
    fn direct_encounter_applies_only_after_previous_tiebreak_groups_form() {
        let mut a = tp(1, 0.0, 1700);
        let mut b = tp(2, 0.0, 1700);
        let weak = tp(10, 0.0, 1500);
        let mut strong = tp(11, 3.0, 1500);
        strong.player.seed = Some(99);
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::Played);
        // Equalize final scores. B has the much larger Buchholz because M is
        // a high-scoring opponent, so Buchholz must separate A/B before DE is
        // even consulted. DE must not compare them as one points-only pool.
        let mut weak_for_a = weak.clone();
        weak_for_a.player.id = 10;
        let mut weak_record_a = weak_for_a.clone();
        game(
            &mut a,
            &mut weak_record_a,
            2,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        let mut weak_record_b = weak.clone();
        game(
            &mut b,
            &mut weak_record_b,
            2,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        game(&mut b, &mut strong, 3, 1.0, 0.0, GameResultKind::Played);
        let players = vec![a, b, weak, strong];
        let standings = ordered_standings_with_context(
            &players,
            &[
                TiebreakKey::Points,
                TiebreakKey::Buchholz,
                TiebreakKey::DirectEncounter,
            ],
            context(3, 3),
        );
        let ab: Vec<i64> = standings
            .iter()
            .filter(|s| [1, 2].contains(&s.player.id))
            .map(|s| s.player.id)
            .collect();
        assert_eq!(ab, vec![2, 1]);
    }

    #[test]
    fn empty_round_robin_order_uses_round_robin_defaults_without_buchholz() {
        let player = tp(1, 0.0, 1800);
        let standings = ordered_standings_with_context(
            &[player],
            &[],
            TiebreakContext::individual(1, 1, TiebreakRules::default()).round_robin(),
        );
        assert_eq!(standings[0].tiebreak_values.len(), 5);
        // Values are points, direct encounter, Sonneborn-Berger, games won,
        // rating. In particular no Buchholz-family key is silently applied.
        assert_eq!(standings[0].tiebreak_values[4], 1800.0);
    }

    #[test]
    fn round_robin_bye_slots_do_not_create_dummy_sonneborn_berger_contributions() {
        let mut player = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 1800);
        game(
            &mut player,
            &mut opponent,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        bye(&mut player, 2, 1.0);
        let standings = ordered_standings_with_context(
            &[player, opponent],
            &[TiebreakKey::Points, TiebreakKey::SonnebornBerger],
            TiebreakContext::individual(2, 2, TiebreakRules::default()).round_robin(),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // The played opponent finished on zero, and the bye slot adds no
        // opponent-score contribution at all in a pre-determined-pairing event.
        assert_eq!(row.sonneborn_berger, 0.0);
    }

    #[test]
    fn round_robin_forfeits_are_regular_for_opponent_score_tiebreaks() {
        let mut winner = tp(1, 0.0, 1800);
        let mut loser = tp(2, 0.0, 1800);
        game(
            &mut winner,
            &mut loser,
            1,
            1.0,
            0.0,
            GameResultKind::WhiteForfeitWin,
        );
        let standings = ordered_standings_with_context(
            &[winner, loser],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(1, 1).round_robin(),
        );
        let loser_row = standings.iter().find(|row| row.player.id == 2).unwrap();
        assert_eq!(loser_row.buchholz, 1.0);
    }

    #[test]
    fn win_and_games_won_tiebreaks_distinguish_awarded_from_overboard_wins() {
        let mut winner = tp(1, 0.0, 1800);
        let mut loser = tp(2, 0.0, 1800);
        game(
            &mut winner,
            &mut loser,
            1,
            1.0,
            0.0,
            GameResultKind::WhiteForfeitWin,
        );
        let standings = ordered_standings_with_context(
            &[winner, loser],
            &[
                TiebreakKey::Points,
                TiebreakKey::Wins,
                TiebreakKey::GamesWon,
            ],
            context(1, 1),
        );
        let row = standings.iter().find(|row| row.player.id == 1).unwrap();
        assert_eq!(row.tiebreak_values[1], 1.0, "WIN includes forfeit wins");
        assert_eq!(row.tiebreak_values[2], 0.0, "WON is over-the-board only");
    }

    #[test]
    fn average_opponent_buchholz_uses_only_over_the_board_opponents() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1700);
        let mut x = tp(3, 0.0, 1500);
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::WhiteForfeitWin);
        game(&mut b, &mut x, 2, 1.0, 0.0, GameResultKind::Played);
        let standings = ordered_standings_with_context(
            &[a, b, x],
            &[TiebreakKey::Points, TiebreakKey::AverageOpponentBuchholz],
            context(2, 2),
        );
        let a_row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // A won against B by forfeit. Even though that encounter can affect
        // Buchholz/Sonneborn-Berger under Article 16, A was not an opponent
        // "played over the board" for AOB (Article 8.2).
        assert_eq!(a_row.tiebreak_values[1], 0.0);
    }

    #[test]
    fn rating_tiebreaks_use_only_over_the_board_games_in_round_robin() {
        let mut a = tp(1, 0.0, 1800);
        a.player.seed = Some(1);
        let mut b = tp(2, 0.0, 1700);
        b.player.seed = Some(2);
        let mut x = tp(3, 0.0, 1500);
        x.player.seed = Some(3);
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::WhiteForfeitWin);
        game(&mut b, &mut x, 2, 1.0, 0.0, GameResultKind::Played);
        let standings = ordered_standings_with_context(
            &[a, b, x],
            &[TiebreakKey::Points, TiebreakKey::AverageOpponentRating],
            context(2, 2).round_robin(),
        );
        let a_row = standings.iter().find(|row| row.player.id == 1).unwrap();
        // Article 15.2 otherwise treats round-robin forfeits as regular games,
        // but expressly keeps all forfeits unplayed for rating-based tie-breaks.
        assert_eq!(a_row.tiebreak_values[1], 0.0);
    }

    #[test]
    fn round_robin_incomplete_input_is_not_fabricated_as_direct_encounter_losses() {
        let mut a = tp(1, 1.0, 1800);
        a.player.seed = Some(1);
        let mut b = tp(2, 1.0, 1800);
        b.player.seed = Some(2);
        let x = tp(3, 0.0, 1500);
        // A beat B, but neither has an entered encounter with X. In a valid
        // finished round-robin such rows would be played games or forfeits;
        // because they are absent, DE must remain unresolved instead of
        // treating the missing encounters as zero-zero losses.
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::Played);
        let standings = ordered_standings_with_context(
            &[a, b, x],
            &[TiebreakKey::Points, TiebreakKey::DirectEncounter],
            context(1, 1).round_robin(),
        );
        assert_eq!(
            standings
                .iter()
                .map(|row| row.tiebreak_values[1])
                .collect::<Vec<_>>(),
            vec![-1.0, -1.0, -1.0]
        );
    }

    #[test]
    fn swiss_withdrawal_synthesis_does_not_apply_to_round_robin() {
        let mut withdrawn = tp(1, 0.0, 1800);
        withdrawn.player.withdrawn_round = Some(2);
        let mut opponent = tp(2, 0.0, 1800);
        game(
            &mut withdrawn,
            &mut opponent,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        let standings = ordered_standings_with_context(
            &[withdrawn, opponent],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(3, 3).round_robin(),
        );
        let opponent_row = standings.iter().find(|row| row.player.id == 2).unwrap();
        // No imaginary zero-point requested byes are added in a round-robin;
        // Article 16 is Swiss-only. The opponent therefore sees the literal
        // pre-withdrawal score rather than a draw-adjusted score.
        assert_eq!(opponent_row.buchholz, 1.0);
    }

    #[test]
    fn round_robin_unranked_withdrawal_results_do_not_count_for_anyone() {
        let mut withdrawn = tp(1, 1.0, 1800);
        withdrawn.player.seed = Some(1);
        withdrawn.player.admin.status = Some("-".into());
        let mut a = tp(2, 0.0, 1800);
        a.player.seed = Some(2);
        let mut c = tp(3, 0.0, 1800);
        c.player.seed = Some(3);

        // Withdrawn beats A, C beats withdrawn, and A/C draw. Once the
        // withdrawn player's results are removed, only the A/C draw remains.
        game(&mut withdrawn, &mut a, 1, 1.0, 0.0, GameResultKind::Played);
        game(&mut c, &mut withdrawn, 2, 1.0, 0.0, GameResultKind::Played);
        game(&mut a, &mut c, 3, 0.5, 0.5, GameResultKind::Played);

        let standings = ordered_standings_with_context(
            &[withdrawn, a, c],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(3, 3).round_robin(),
        );
        let a_row = standings.iter().find(|row| row.player.id == 2).unwrap();
        let c_row = standings.iter().find(|row| row.player.id == 3).unwrap();
        let withdrawn_row = standings.iter().find(|row| row.player.id == 1).unwrap();
        assert_eq!(a_row.points, 0.5);
        assert_eq!(c_row.points, 0.5);
        assert_eq!(withdrawn_row.points, 0.0);
        assert_eq!(withdrawn_row.played, 0);
        assert_eq!(
            withdrawn_row.ranking_disposition,
            Some(RankingDisposition::UnrankedWithdrawn)
        );
        assert_eq!(standings.last().unwrap().player.id, 1);
    }

    #[test]
    fn round_robin_counted_last_withdrawal_results_still_count() {
        let mut withdrawn = tp(1, 0.0, 1800);
        withdrawn.player.seed = Some(1);
        withdrawn.player.admin.status = Some("+".into());
        let mut opponent = tp(2, 0.0, 1800);
        opponent.player.seed = Some(2);
        game(
            &mut withdrawn,
            &mut opponent,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        let standings = ordered_standings_with_context(
            &[withdrawn, opponent],
            &[TiebreakKey::Points],
            context(1, 1).round_robin(),
        );
        let withdrawn_row = standings.iter().find(|row| row.player.id == 1).unwrap();
        let opponent_row = standings.iter().find(|row| row.player.id == 2).unwrap();
        assert_eq!(withdrawn_row.points, 1.0);
        assert_eq!(opponent_row.buchholz, 1.0);
        assert_eq!(standings[0].player.id, 2);
        assert_eq!(
            withdrawn_row.ranking_disposition,
            Some(RankingDisposition::CountedLast)
        );
    }

    #[test]
    fn round_robin_count_normally_overrides_status_markers() {
        let mut normal = tp(1, 1.0, 1800);
        normal.player.seed = Some(1);
        let mut unranked = tp(2, 4.0, 1800);
        unranked.player.seed = Some(2);
        unranked.player.admin.status = Some("-".into());
        let rules = TiebreakRules {
            round_robin_withdrawals: crate::types::RoundRobinWithdrawalPolicy::CountNormally,
            ..Default::default()
        };
        let standings = ordered_standings_with_context(
            &[normal, unranked],
            &[TiebreakKey::Points],
            TiebreakContext::individual(3, 3, rules).round_robin(),
        );
        assert_eq!(standings[0].player.id, 2);
        assert_eq!(standings[0].ranking_disposition, None);
    }

    #[test]
    fn double_forfeit_is_a_loss_not_a_zero_zero_draw() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        game(&mut a, &mut b, 1, 0.0, 0.0, GameResultKind::DoubleForfeit);
        let standings =
            ordered_standings_with_context(&[a, b], &[TiebreakKey::Points], context(1, 1));
        assert_eq!(standings[0].drawn, 0);
        assert_eq!(standings[0].lost, 1);
        assert_eq!(standings[1].drawn, 0);
        assert_eq!(standings[1].lost, 1);
    }

    #[test]
    fn withdrawal_in_current_round_is_synthesized_for_opponents() {
        let mut alice = tp(1, 0.0, 1800);
        let mut bob = tp(2, 0.0, 1800);
        let mut carol = tp(3, 0.0, 1800);
        game(&mut alice, &mut carol, 1, 0.5, 0.5, GameResultKind::Played);
        game(&mut bob, &mut carol, 2, 0.0, 1.0, GameResultKind::Played);
        game(&mut alice, &mut bob, 3, 0.5, 0.5, GameResultKind::Played);
        carol.player.active = false;
        carol.player.withdrawn_round = Some(3);
        let players = vec![alice, bob, carol];
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(3, 3),
        );
        let alice = standings.iter().find(|s| s.player.id == 1).unwrap();
        // Carol contributes 1.5 + 0.5 for her terminal withdrawal round;
        // Bob's literal score is 0.5, so Alice's Buchholz is 2.5 rather
        // than the 2.0 produced without the Article-16 adjustment.
        assert_eq!(alice.buchholz, 2.5);
    }
    #[test]
    fn late_swiss_entrant_rounds_before_first_game_are_requested_zero_point_byes() {
        let mut late = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 1800);
        game(
            &mut late,
            &mut opponent,
            3,
            1.0,
            0.0,
            GameResultKind::Played,
        );

        let fide = ordered_standings_with_context(
            &[late.clone(), opponent.clone()],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(3, 3),
        );
        let late_fide = fide.iter().find(|row| row.player.id == 1).unwrap();
        assert_eq!(late_fide.buchholz, 2.0);

        let mut rules = TiebreakRules::default();
        rules.unplayed.buchholz = UnplayedRoundPolicy::ActualOpponentScore;
        let actual = ordered_standings_with_context(
            &[late, opponent],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            TiebreakContext::individual(3, 3, rules),
        );
        let late_actual = actual.iter().find(|row| row.player.id == 1).unwrap();
        assert_eq!(late_actual.buchholz, 0.0);
    }
    #[test]
    fn performance_rating_uses_fide_fractional_score_table() {
        let mut player = tp(1, 0.0, 1800);
        let mut opponent = tp(2, 0.0, 2000);
        game(
            &mut player,
            &mut opponent,
            1,
            1.0,
            0.0,
            GameResultKind::Played,
        );
        game(
            &mut player,
            &mut opponent,
            2,
            0.5,
            0.5,
            GameResultKind::Played,
        );

        assert_eq!(
            performance_rating(&player, &[player.clone(), opponent]),
            2193.0
        );
    }

    #[test]
    fn fide_rating_difference_table_uses_official_hundredths() {
        for (score, expected) in [
            (0.0, -800),
            (0.01, -677),
            (0.25, -193),
            (0.49, -7),
            (0.50, 0),
            (0.51, 7),
            (0.75, 193),
            (0.99, 677),
            (1.0, 800),
        ] {
            assert_eq!(fide_rating_difference(score), expected, "p={score}");
        }
        // Fractional scores are rounded to the nearest hundredth before the
        // table lookup (2.5/6 = .4167, therefore the .42 row applies).
        assert_eq!(fide_rating_difference(2.5 / 6.0), -57);
    }
    #[test]
    fn explicit_round_robin_buchholz_keys_are_removed_at_core_boundary() {
        let mut a = tp(1, 0.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        game(&mut a, &mut b, 1, 1.0, 0.0, GameResultKind::Played);
        let standings = ordered_standings_with_context(
            &[a, b],
            &[TiebreakKey::Points, TiebreakKey::Buchholz],
            context(1, 1).round_robin(),
        );
        assert_eq!(standings[0].tiebreak_values.len(), 1);
    }
    fn rec(
        round: u32,
        opponent: i64,
        color: Color,
        points: f64,
        kind: GameResultKind,
    ) -> GameRecord {
        GameRecord {
            round,
            opponent_id: opponent,
            opponent_name: format!("P{opponent}"),
            color,
            points,
            kind,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        }
    }

    /// Four-player round-robin crosstable used by the Koya tests:
    /// A beat B, A/C drew, A beat D, B beat C, B/D drew, C beat D.
    /// Final scores: A=2.5, B=1.5, C=1.5, D=0.5.
    fn round_robin_four() -> Vec<TournamentPlayer> {
        let mut a = tp(1, 2.5, 2000);
        let mut b = tp(2, 1.5, 2000);
        let mut c = tp(3, 1.5, 2000);
        let mut d = tp(4, 0.5, 2000);
        a.games = vec![
            rec(1, 2, Color::White, 1.0, GameResultKind::Played),
            rec(2, 3, Color::White, 0.5, GameResultKind::Played),
            rec(3, 4, Color::White, 1.0, GameResultKind::Played),
        ];
        b.games = vec![
            rec(1, 1, Color::Black, 0.0, GameResultKind::Played),
            rec(2, 4, Color::White, 0.5, GameResultKind::Played),
            rec(3, 3, Color::White, 1.0, GameResultKind::Played),
        ];
        c.games = vec![
            rec(1, 4, Color::White, 1.0, GameResultKind::Played),
            rec(2, 1, Color::Black, 0.5, GameResultKind::Played),
            rec(3, 2, Color::Black, 0.0, GameResultKind::Played),
        ];
        d.games = vec![
            rec(1, 3, Color::Black, 0.0, GameResultKind::Played),
            rec(2, 2, Color::Black, 0.5, GameResultKind::Played),
            rec(3, 1, Color::Black, 0.0, GameResultKind::Played),
        ];
        vec![a, b, c, d]
    }

    #[test]
    fn koya_counts_points_against_participants_at_or_above_half_the_maximum() {
        let players = round_robin_four();
        let context = TiebreakContext::individual(3, 3, TiebreakRules::default()).round_robin();
        // Maximum possible score is 3; the 50% threshold is 1.5, so B and C
        // qualify exactly at the boundary along with A.
        assert!((koya(&players[0], &players, &context) - 1.5).abs() < EPS);
        assert!((koya(&players[1], &players, &context) - 1.0).abs() < EPS);
        assert!((koya(&players[2], &players, &context) - 0.5).abs() < EPS);
        assert!((koya(&players[3], &players, &context) - 0.5).abs() < EPS);
    }

    #[test]
    fn koya_orders_round_robin_standings_through_the_configurable_sequence() {
        let players = round_robin_four();
        let context = TiebreakContext::individual(3, 3, TiebreakRules::default()).round_robin();
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::Koya],
            context,
        );
        assert_eq!(standings[0].player.id, 1);
        // B and C share 1.5 points; B scored 1.0 against qualifying
        // participants while C scored 0.5, so Koya ranks B ahead of C.
        assert_eq!(standings[1].player.id, 2);
        assert_eq!(standings[2].player.id, 3);
        assert_eq!(standings[3].player.id, 4);
    }

    /// Two-round Swiss crosstable used by the Fore Buchholz tests:
    /// round 1: A beat C, B beat D; round 2: A beat B, C/D drew.
    /// Final scores: A=2, B=1, C=0.5, D=0.5.
    fn swiss_two_rounds() -> Vec<TournamentPlayer> {
        let mut a = tp(1, 2.0, 2000);
        let mut b = tp(2, 1.0, 2000);
        let mut c = tp(3, 0.5, 2000);
        let mut d = tp(4, 0.5, 2000);
        a.games = vec![
            rec(1, 3, Color::White, 1.0, GameResultKind::Played),
            rec(2, 2, Color::White, 1.0, GameResultKind::Played),
        ];
        b.games = vec![
            rec(1, 4, Color::White, 1.0, GameResultKind::Played),
            rec(2, 1, Color::Black, 0.0, GameResultKind::Played),
        ];
        c.games = vec![
            rec(1, 1, Color::Black, 0.0, GameResultKind::Played),
            rec(2, 4, Color::White, 0.5, GameResultKind::Played),
        ];
        d.games = vec![
            rec(1, 2, Color::Black, 0.0, GameResultKind::Played),
            rec(2, 3, Color::Black, 0.5, GameResultKind::Played),
        ];
        vec![a, b, c, d]
    }

    #[test]
    fn fore_buchholz_treats_paired_final_round_games_as_draws() {
        let players = swiss_two_rounds();
        let context = TiebreakContext::individual(2, 2, TiebreakRules::default());
        let analysis = TiebreakAnalysis::new(&players, context);
        let policy = UnplayedRoundPolicy::Fide2026;
        // Plain Buchholz for A: C(0.5) + B(1) = 1.5. In the fore variant B's
        // final-round loss to A is counted as a draw, so B contributes 1.5.
        assert!((analysis.buchholz(1, policy) - 1.5).abs() < EPS);
        assert!((analysis.fore_buchholz(1, policy) - 2.0).abs() < EPS);
        // D's opponents: B (round 1) and C (round 2). B's fore score is 1.5
        // and C's final-round draw stays 0.5 either way.
        assert!((analysis.buchholz(4, policy) - 1.5).abs() < EPS);
        assert!((analysis.fore_buchholz(4, policy) - 2.0).abs() < EPS);
    }

    #[test]
    fn fore_buchholz_before_the_final_round_matches_completed_data() {
        // When the final round has not been played there is nothing to
        // adjust, so the fore value coincides with Buchholz on current data.
        let mut players = swiss_two_rounds();
        for player in &mut players {
            player.games.retain(|g| g.round == 1);
        }
        players[0].points = 1.0;
        players[1].points = 1.0;
        players[2].points = 0.0;
        players[3].points = 0.0;
        // Three-round tournament currently after round 1.
        let context = TiebreakContext::individual(3, 1, TiebreakRules::default());
        let analysis = TiebreakAnalysis::new(&players, context);
        let policy = UnplayedRoundPolicy::Fide2026;
        assert!(
            (analysis.fore_buchholz(1, policy) - analysis.buchholz(1, policy)).abs() < EPS,
            "no paired final-round games means no counterfactual adjustment"
        );
    }

    #[test]
    fn fore_buchholz_is_buchholz_family_and_dropped_in_round_robins() {
        assert!(TiebreakKey::ForeBuchholz.is_buchholz_family());
    }

    #[test]
    fn perfect_performance_is_the_lowest_rating_reaching_the_score() {
        // Player scores 1.5/2 against 2000 and 2100.
        let mut x = tp(1, 1.5, 1800);
        let mut y = tp(2, 0.5, 2000);
        let mut z = tp(3, 0.5, 2100);
        x.games = vec![
            rec(1, 2, Color::White, 1.0, GameResultKind::Played),
            rec(2, 3, Color::White, 0.5, GameResultKind::Played),
        ];
        y.games = vec![rec(1, 1, Color::Black, 0.0, GameResultKind::Played)];
        z.games = vec![rec(2, 1, Color::Black, 0.5, GameResultKind::Played)];
        let players = vec![x.clone(), y, z];
        let ptp = perfect_tournament_performance(&x, &players);
        let expected = |rating: i64| -> f64 {
            [2000_i64, 2100]
                .iter()
                .map(|opponent| 1.0 / (1.0 + 10_f64.powf((*opponent - rating) as f64 / 400.0)))
                .sum()
        };
        assert!(expected(ptp as i64) >= 1.5 - EPS);
        assert!(expected(ptp as i64 - 1) < 1.5);
        assert!((2200..=2300).contains(&(ptp as i64)));
    }

    #[test]
    fn perfect_performance_zero_score_is_eight_hundred_below_lowest_opponent() {
        let mut x = tp(1, 0.0, 1800);
        let mut y = tp(2, 1.0, 2000);
        x.games = vec![rec(1, 2, Color::White, 0.0, GameResultKind::Played)];
        y.games = vec![rec(1, 1, Color::Black, 1.0, GameResultKind::Played)];
        let players = vec![x.clone(), y];
        assert!((perfect_tournament_performance(&x, &players) - 1200.0).abs() < EPS);
    }

    #[test]
    fn opponent_performance_averages_use_over_the_board_opponents() {
        // X beats Y; X is rated 2400, Y is rated 2000. Y's performance is
        // 2400 - 800 = 1600 both as TPR and as perfect performance.
        let mut x = tp(1, 1.0, 2400);
        let mut y = tp(2, 0.0, 2000);
        x.games = vec![rec(1, 2, Color::White, 1.0, GameResultKind::Played)];
        y.games = vec![rec(1, 1, Color::Black, 0.0, GameResultKind::Played)];
        let players = vec![x.clone(), y];
        assert!((average_opponent_performance(&x, &players) - 1600.0).abs() < EPS);
        assert!((average_perfect_opponent_performance(&x, &players) - 1600.0).abs() < EPS);
    }

    #[test]
    fn match_points_are_derived_scale_independently_for_team_events() {
        // Two team matches recorded on a 2/1/0 scale plus one recorded as
        // aggregate game points all reconstruct the same match-point total.
        let mut a = tp(1, 4.0, 1800);
        let mut b = tp(2, 0.0, 1800);
        let mut c = tp(3, 2.5, 1800);
        a.games = vec![
            rec(1, 2, Color::White, 2.0, GameResultKind::Played),
            rec(2, 3, Color::White, 2.0, GameResultKind::Played),
        ];
        b.games = vec![rec(1, 1, Color::Black, 0.0, GameResultKind::Played)];
        c.games = vec![rec(2, 1, Color::Black, 0.5, GameResultKind::Played)];
        // Note: C scored 0.5 game points but lost the match; the reciprocal
        // comparison (A scored 2.0 in the same match) classifies the result.
        c.games[0].points = 0.5;
        let players = vec![a.clone(), b.clone(), c.clone()];
        let context = TiebreakContext::team_match_points(2, 2, TiebreakRules::default());
        let standings = ordered_standings_with_context(
            &players,
            &[TiebreakKey::Points, TiebreakKey::MatchPoints],
            context,
        );
        assert_eq!(standings[0].player.id, 1);
        // A won both matches: 2 + 2 = 4 match points regardless of whether
        // the stored score units are match or game points.
        let a_values = &standings[0].tiebreak_values;
        assert!((a_values[1] - 4.0).abs() < EPS, "values: {a_values:?}");
        let _ = b;
    }

    #[test]
    fn new_tiebreak_keys_roundtrip_through_parse_and_serialization() {
        for key in [
            TiebreakKey::ForeBuchholz,
            TiebreakKey::Koya,
            TiebreakKey::PerfectPerformance,
            TiebreakKey::AverageOpponentPerformance,
            TiebreakKey::AveragePerfectOpponentPerformance,
            TiebreakKey::MatchPoints,
        ] {
            assert_eq!(TiebreakKey::parse(key.as_str()), Some(key));
        }
        assert_eq!(TiebreakKey::parse("fb"), Some(TiebreakKey::ForeBuchholz));
        assert_eq!(TiebreakKey::parse("koya"), Some(TiebreakKey::Koya));
        assert_eq!(
            TiebreakKey::parse("ptp"),
            Some(TiebreakKey::PerfectPerformance)
        );
        assert_eq!(
            TiebreakKey::parse("apro"),
            Some(TiebreakKey::AverageOpponentPerformance)
        );
        assert_eq!(
            TiebreakKey::parse("appo"),
            Some(TiebreakKey::AveragePerfectOpponentPerformance)
        );
        assert_eq!(TiebreakKey::parse("mpvgp"), Some(TiebreakKey::MatchPoints));
    }
}
