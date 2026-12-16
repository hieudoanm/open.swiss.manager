use crate::types::{Acceleration, Color, GameResultKind, Pairing, TournamentPlayer};
use std::collections::HashMap;

/// Options affecting Swiss pairing. The defaults reproduce the standard,
/// non-accelerated system with White as the round-one initial colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairingOptions {
    pub acceleration: Acceleration,
    /// Total advertised rounds; required to calculate Baku virtual points.
    pub total_rounds: u32,
    /// Initial colour determined before round 1. OpenSwissManager defaults to
    /// White when no draw-of-lots result is supplied.
    pub initial_color: Color,
    /// Points awarded for a win in the primary score. Individual chess uses
    /// 1.0; team competitions commonly use 2.0 match points.
    pub win_points: f64,
}

impl Default for PairingOptions {
    fn default() -> Self {
        Self {
            acceleration: Acceleration::None,
            total_rounds: 0,
            initial_color: Color::White,
            win_points: 1.0,
        }
    }
}

/// Tournament pairing number: the player's seed when present. The stable
/// player id is the final tie-breaker for events that do not use explicit seeds.
fn tpn(p: &TournamentPlayer) -> i64 {
    p.player.seed.unwrap_or(i64::MAX / 2)
}

/// FIDE pairing order: score descending, then TPN ascending. Rating and id are
/// deterministic fallbacks for incomplete/local data.
fn compare_pairing_order(a: &TournamentPlayer, b: &TournamentPlayer) -> std::cmp::Ordering {
    b.points
        .partial_cmp(&a.points)
        .unwrap_or(std::cmp::Ordering::Equal)
        .then(tpn(a).cmp(&tpn(b)))
        .then(
            b.player
                .rating
                .unwrap_or(0)
                .cmp(&a.player.rating.unwrap_or(0)),
        )
        .then(a.player.id.cmp(&b.player.id))
}

fn sort_pairing_order(players: &mut [TournamentPlayer]) {
    players.sort_by(compare_pairing_order);
}

/// Initial seeding order: seed, then rating, then stable player id.
fn sort_initial_order(players: &mut [TournamentPlayer]) {
    players.sort_by(|a, b| {
        a.player
            .seed
            .unwrap_or(i64::MAX)
            .cmp(&b.player.seed.unwrap_or(i64::MAX))
            .then(
                b.player
                    .rating
                    .unwrap_or(0)
                    .cmp(&a.player.rating.unwrap_or(0)),
            )
            .then(a.player.id.cmp(&b.player.id))
    });
}

fn real_games(p: &TournamentPlayer) -> impl Iterator<Item = &crate::types::GameRecord> {
    // Byes have no colour in FIDE terms even though old records encode them
    // with White for convenience. Ignore them throughout colour allocation.
    p.games
        .iter()
        .filter(|g| g.opponent_id != -1 && g.kind == GameResultKind::Played)
}

fn color_difference(p: &TournamentPlayer) -> i64 {
    real_games(p).fold(0_i64, |diff, g| match g.color {
        Color::White => diff + 1,
        Color::Black => diff - 1,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PreferenceStrength {
    None,
    Mild,
    Strong,
    Absolute,
}

#[derive(Debug, Clone, Copy)]
struct ColorPreference {
    color: Option<Color>,
    strength: PreferenceStrength,
}

fn color_preference(p: &TournamentPlayer) -> ColorPreference {
    let games: Vec<_> = real_games(p).collect();
    if games.is_empty() {
        return ColorPreference {
            color: None,
            strength: PreferenceStrength::None,
        };
    }

    let diff = color_difference(p);
    let last_two_same =
        games.len() >= 2 && games[games.len() - 1].color == games[games.len() - 2].color;
    if diff.abs() > 1 || last_two_same {
        let color = if last_two_same {
            games[games.len() - 1].color.other()
        } else if diff > 0 {
            Color::Black
        } else {
            Color::White
        };
        return ColorPreference {
            color: Some(color),
            strength: PreferenceStrength::Absolute,
        };
    }

    if diff == 1 {
        return ColorPreference {
            color: Some(Color::Black),
            strength: PreferenceStrength::Strong,
        };
    }
    if diff == -1 {
        return ColorPreference {
            color: Some(Color::White),
            strength: PreferenceStrength::Strong,
        };
    }

    ColorPreference {
        color: games.last().map(|g| g.color.other()),
        strength: PreferenceStrength::Mild,
    }
}

fn preference_miss(p: &TournamentPlayer, assigned: Color) -> i64 {
    let pref = color_preference(p);
    if pref.color.is_none_or(|c| c == assigned) {
        return 0;
    }
    match pref.strength {
        PreferenceStrength::Absolute => 100,
        PreferenceStrength::Strong => 10,
        PreferenceStrength::Mild => 2,
        PreferenceStrength::None => 0,
    }
}

fn would_exceed_color_limits(p: &TournamentPlayer, assigned: Color) -> i64 {
    let diff = color_difference(p) + if assigned == Color::White { 1 } else { -1 };
    let mut penalty = if diff.abs() > 2 { 25 } else { 0 };
    let games: Vec<_> = real_games(p).collect();
    if games.len() >= 2
        && games[games.len() - 1].color == assigned
        && games[games.len() - 2].color == assigned
    {
        penalty += 20;
    }
    penalty
}

fn orientation_penalty(white: &TournamentPlayer, black: &TournamentPlayer) -> i64 {
    preference_miss(white, Color::White)
        + preference_miss(black, Color::Black)
        + would_exceed_color_limits(white, Color::White)
        + would_exceed_color_limits(black, Color::Black)
}

fn color_in_round(p: &TournamentPlayer, round: u32) -> Option<Color> {
    real_games(p).find(|g| g.round == round).map(|g| g.color)
}

/// Article 5 colour allocation, approximated deterministically. Preference
/// strength dominates; exact ties use the latest round in which the players
/// had opposite colours, then the higher-ranked player's preference, then TPN
/// parity and the initial colour.
fn choose_a_white(a: &TournamentPlayer, b: &TournamentPlayer, initial_color: Color) -> bool {
    let a_white = orientation_penalty(a, b);
    let b_white = orientation_penalty(b, a);
    if a_white != b_white {
        return a_white < b_white;
    }

    let max_round = a
        .games
        .iter()
        .chain(b.games.iter())
        .map(|g| g.round)
        .max()
        .unwrap_or(0);
    for round in (1..=max_round).rev() {
        match (color_in_round(a, round), color_in_round(b, round)) {
            (Some(Color::White), Some(Color::Black)) => return false,
            (Some(Color::Black), Some(Color::White)) => return true,
            _ => {}
        }
    }

    let pref_a = color_preference(a);
    if let Some(color) = pref_a.color {
        return color == Color::White;
    }
    let pref_b = color_preference(b);
    if let Some(color) = pref_b.color {
        return color == Color::Black;
    }

    // `a` is the higher-ranked player in the engine's sorted pairing pools.
    // Odd TPN receives the initial colour; even TPN receives the opposite.
    let higher_gets_initial = tpn(a) % 2 == 1;
    (initial_color == Color::White) == higher_gets_initial
}

fn color_orientation(
    a: &TournamentPlayer,
    b: &TournamentPlayer,
    initial_color: Color,
) -> (bool, i64) {
    let a_is_white = choose_a_white(a, b, initial_color);
    let penalty = if a_is_white {
        orientation_penalty(a, b)
    } else {
        orientation_penalty(b, a)
    };
    (a_is_white, penalty)
}

fn have_met(a: &TournamentPlayer, b_id: i64) -> bool {
    // A forfeit is not a played game for the absolute no-rematch criterion;
    // the same players may be paired again later.
    a.games
        .iter()
        .any(|g| g.opponent_id == b_id && g.kind == GameResultKind::Played)
}

fn incompatible_absolute_colors(a: &TournamentPlayer, b: &TournamentPlayer) -> bool {
    let pa = color_preference(a);
    let pb = color_preference(b);
    pa.strength == PreferenceStrength::Absolute
        && pb.strength == PreferenceStrength::Absolute
        && pa.color.is_some()
        && pa.color == pb.color
}

/// (hard violations, downfloat score penalty, colour penalty, shape penalty).
/// Lexicographic ordering makes rematches and forbidden same-absolute-colour
/// pairings effectively impossible whenever a compliant pairing exists.
type Cost = (i64, i64, i64, i64);

fn zero_cost() -> Cost {
    (0, 0, 0, 0)
}

fn add_cost(a: Cost, b: Cost) -> Cost {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3)
}

fn pair_cost(pool: &[TournamentPlayer], i: usize, j: usize, initial_color: Color) -> Cost {
    let a = &pool[i];
    let b = &pool[j];
    let hard = i64::from(have_met(a, b.player.id) || have_met(b, a.player.id))
        + i64::from(incompatible_absolute_colors(a, b));
    let (_, color_penalty) = color_orientation(a, b, initial_color);
    // In a homogeneous Dutch bracket the first half initially meets the second
    // half. Preferring distance `len/2` reproduces that structure while still
    // allowing the matcher to transpose pairings for colours/rematches.
    let ideal = (pool.len() / 2).max(1) as i64;
    let distance = (j as i64 - i as i64).abs();
    let shape = (distance - ideal).abs() * 2;
    (hard, 0, color_penalty, shape)
}

type MatchSolution = Option<(Cost, Vec<(usize, usize)>)>;

struct Matcher<'a> {
    pool: &'a [TournamentPlayer],
    initial_color: Color,
    memo: HashMap<(u32, bool), MatchSolution>,
}

impl<'a> Matcher<'a> {
    fn new(pool: &'a [TournamentPlayer], initial_color: Color) -> Self {
        Self {
            pool,
            initial_color,
            memo: HashMap::new(),
        }
    }

    fn solve(&mut self, mask: u32, skipped: bool) -> Option<(Cost, Vec<(usize, usize)>)> {
        if mask == 0 {
            return Some((zero_cost(), Vec::new()));
        }
        let key = (mask, skipped);
        if let Some(cached) = self.memo.get(&key) {
            return cached.clone();
        }

        let n = self.pool.len();
        let first = (0..n).find(|&i| mask & (1 << i) != 0)?;
        let mut best: Option<(Cost, Vec<(usize, usize)>)> = None;

        // In an odd bracket exactly one player remains as a downfloater. Every
        // candidate is considered: lower scores float first, and the tiny index
        // bias makes the lower-ranked player win otherwise-equal comparisons.
        if !skipped && n % 2 == 1 {
            for skip in 0..n {
                if mask & (1 << skip) == 0 {
                    continue;
                }
                let skip_penalty =
                    (self.pool[skip].points * 1000.0).round() as i64 - skip.min(500) as i64;
                if let Some((rest_cost, rest_pairs)) = self.solve(mask & !(1 << skip), true) {
                    let cost = add_cost((0, skip_penalty, 0, 0), rest_cost);
                    if best.as_ref().is_none_or(|(best_cost, _)| cost < *best_cost) {
                        best = Some((cost, rest_pairs));
                    }
                }
            }
        }

        for other in (first + 1)..n {
            if mask & (1 << other) == 0 {
                continue;
            }
            let next_mask = mask & !(1 << first) & !(1 << other);
            if let Some((rest_cost, mut rest_pairs)) = self.solve(next_mask, skipped) {
                let cost = add_cost(
                    pair_cost(self.pool, first, other, self.initial_color),
                    rest_cost,
                );
                rest_pairs.push((first, other));
                if best.as_ref().is_none_or(|(best_cost, _)| cost < *best_cost) {
                    best = Some((cost, rest_pairs));
                }
            }
        }

        self.memo.insert(key, best.clone());
        best
    }
}

/// Exhaustively minimise pairing cost for brackets up to 16 players. Larger
/// brackets use the deterministic greedy fallback; this keeps WASM pairing
/// responsive in very large first/second-round events.
fn pair_pool_exact(
    pool: &[TournamentPlayer],
    round: u32,
    initial_color: Color,
) -> Option<(Vec<Pairing>, Vec<TournamentPlayer>)> {
    if pool.len() > 16 {
        return None;
    }
    let mask = if pool.len() == 32 {
        u32::MAX
    } else {
        (1_u32 << pool.len()) - 1
    };
    let mut matcher = Matcher::new(pool, initial_color);
    let (_, pairs) = matcher.solve(mask, false)?;
    let mut paired = vec![false; pool.len()];
    let mut out = Vec::new();
    for (i, j) in pairs {
        paired[i] = true;
        paired[j] = true;
        out.push(emit_pair(&pool[i], &pool[j], round, initial_color));
    }
    let leftovers = pool
        .iter()
        .enumerate()
        .filter(|(i, _)| !paired[*i])
        .map(|(_, p)| p.clone())
        .collect();
    Some((out, leftovers))
}

fn pair_pool_greedy(
    pool: &[TournamentPlayer],
    round: u32,
    initial_color: Color,
) -> (Vec<Pairing>, Vec<TournamentPlayer>) {
    let mut indexes: Vec<usize> = (0..pool.len()).collect();
    let mut out = Vec::new();
    while indexes.len() > 1 {
        let i = indexes.remove(0);
        let mut best: Option<(usize, Cost)> = None;
        for (pos, &j) in indexes.iter().enumerate() {
            let cost = pair_cost(pool, i, j, initial_color);
            if best.as_ref().is_none_or(|(_, old)| cost < *old) {
                best = Some((pos, cost));
            }
        }
        let Some((pos, _)) = best else { break };
        let j = indexes.remove(pos);
        out.push(emit_pair(&pool[i], &pool[j], round, initial_color));
    }
    let leftovers = indexes.into_iter().map(|i| pool[i].clone()).collect();
    (out, leftovers)
}

fn pair_pool(
    pool: &[TournamentPlayer],
    round: u32,
    initial_color: Color,
) -> (Vec<Pairing>, Vec<TournamentPlayer>) {
    pair_pool_exact(pool, round, initial_color)
        .unwrap_or_else(|| pair_pool_greedy(pool, round, initial_color))
}

fn emit_pair(
    a: &TournamentPlayer,
    b: &TournamentPlayer,
    round: u32,
    initial_color: Color,
) -> Pairing {
    let (a_is_white, _) = color_orientation(a, b, initial_color);
    let (white_id, black_id) = if a_is_white {
        (Some(a.player.id), Some(b.player.id))
    } else {
        (Some(b.player.id), Some(a.player.id))
    };
    Pairing {
        round,
        white_id,
        black_id,
        bye: false,
        bracket: None,
        group: None,
    }
}

fn emit_bye(p: &TournamentPlayer, round: u32) -> Pairing {
    Pairing {
        round,
        white_id: Some(p.player.id),
        black_id: None,
        bye: true,
        bracket: None,
        group: None,
    }
}

/// FIDE-style non-accelerated first round: top half meets bottom half. With
/// an odd field the lowest seed receives the pairing-allocated bye. Board-one
/// colour follows `initial_color`; colours alternate down the pairing list.
fn pair_first_round(
    players: &[TournamentPlayer],
    round: u32,
    initial_color: Color,
) -> Vec<Pairing> {
    let mut ordered = players.to_vec();
    sort_initial_order(&mut ordered);
    let mut bye_player: Option<TournamentPlayer> = None;
    if ordered.len() % 2 == 1 {
        bye_player = ordered.pop();
    }
    let games = ordered.len() / 2;
    let mut out = Vec::new();
    for board in 0..games {
        let top = &ordered[board];
        let bottom = &ordered[board + games];
        let top_gets_initial = board % 2 == 0;
        let top_white = (initial_color == Color::White) == top_gets_initial;
        let (white_id, black_id) = if top_white {
            (Some(top.player.id), Some(bottom.player.id))
        } else {
            (Some(bottom.player.id), Some(top.player.id))
        };
        out.push(Pairing {
            round,
            white_id,
            black_id,
            bye: false,
            bracket: None,
            group: None,
        });
    }
    if let Some(p) = bye_player {
        out.push(emit_bye(&p, round));
    }
    out
}

fn had_unplayed_win_or_pab(p: &TournamentPlayer) -> bool {
    p.games
        .iter()
        .any(|g| g.opponent_id == -1 && g.points >= 1.0)
}

/// Choose the lowest-ranked eligible player for the pairing-allocated bye.
/// Players who already had a PAB or scored a full point without playing are
/// skipped unless every candidate is ineligible.
fn take_pairing_allocated_bye(players: &mut Vec<TournamentPlayer>) -> Option<TournamentPlayer> {
    if players.len().is_multiple_of(2) {
        return None;
    }
    let index = players
        .iter()
        .rposition(|p| !had_unplayed_win_or_pab(p))
        .unwrap_or(players.len() - 1);
    Some(players.remove(index))
}

fn pair_score_groups(
    players: &[TournamentPlayer],
    round: u32,
    initial_color: Color,
) -> Vec<Pairing> {
    let mut active = players.to_vec();
    sort_pairing_order(&mut active);
    let pab = take_pairing_allocated_bye(&mut active);

    // Stable grouping by equal (possibly acceleration-adjusted) score, descending.
    let mut groups: Vec<Vec<TournamentPlayer>> = Vec::new();
    for p in active {
        if groups
            .last()
            .and_then(|g: &Vec<TournamentPlayer>| g.first())
            .is_some_and(|q| q.points == p.points)
        {
            groups.last_mut().unwrap().push(p);
        } else {
            groups.push(vec![p]);
        }
    }

    let mut out = Vec::new();
    let mut carried: Vec<TournamentPlayer> = Vec::new();
    for group in groups {
        let mut pool = carried;
        pool.extend(group);
        sort_pairing_order(&mut pool);
        let (mut pairs, leftovers) = pair_pool(&pool, round, initial_color);
        out.append(&mut pairs);
        carried = leftovers;
    }

    // Correct brackets normally leave at most one downfloater. If several
    // remain because of a pathological rematch/colour lattice, pair them as a
    // last resort rather than silently dropping entrants.
    while carried.len() > 1 {
        let a = carried.remove(0);
        let b = carried.remove(0);
        out.push(emit_pair(&a, &b, round, initial_color));
    }
    if let Some(p) = carried.pop() {
        out.push(emit_bye(&p, round));
    }
    if let Some(p) = pab {
        out.push(emit_bye(&p, round));
    }
    out
}

/// Baku group size: the first half rounded up to the nearest even number,
/// equivalently `2 * ceil(N / 4)` capped at N.
pub fn baku_group_a_size(n: usize) -> usize {
    (2 * n.div_ceil(4)).min(n)
}

/// Apply C.04.7 Baku virtual points to a private copy of the pairing list.
/// Real scores and standings are never modified; only bracketing/sorting in
/// this pairing invocation uses the inflated pairing score.
pub(crate) fn apply_baku(
    players: &[TournamentPlayer],
    round: u32,
    total_rounds: u32,
    win_points: f64,
) -> Vec<TournamentPlayer> {
    if total_rounds == 0 {
        return players.to_vec();
    }
    let accelerated_rounds = total_rounds.div_ceil(2);
    let full_point_rounds = accelerated_rounds.div_ceil(2);
    let virtual_points = if round <= full_point_rounds {
        win_points
    } else if round <= accelerated_rounds {
        win_points / 2.0
    } else {
        0.0
    };
    if virtual_points == 0.0 {
        return players.to_vec();
    }

    let mut initial = players.to_vec();
    sort_initial_order(&mut initial);
    let ga_size = baku_group_a_size(initial.len());
    let ga: std::collections::HashSet<i64> =
        initial.iter().take(ga_size).map(|p| p.player.id).collect();
    players
        .iter()
        .cloned()
        .map(|mut p| {
            if ga.contains(&p.player.id) {
                p.points += virtual_points;
            }
            p
        })
        .collect()
}

/// Swiss pairing. Round 1 in non-accelerated events uses the standard top-half /
/// bottom-half split. Later rounds — and every round of a Baku-accelerated
/// event — use score brackets, downfloating, rematch avoidance, FIDE colour
/// preferences, PAB eligibility, and deterministic exact matching for ordinary
/// club-sized brackets.
///
/// This is a substantially closer Dutch-system implementation, but it still
/// does not claim bit-for-bit JaVaFo certification: heterogeneous-bracket
/// Limbo handling, repeated-float history, and the final-round topscorer
/// exceptions are approximated.
pub fn pair_round(players: &[TournamentPlayer], round: u32) -> Vec<Pairing> {
    pair_round_with_options(players, round, PairingOptions::default())
}

/// Swiss pairing with explicit acceleration/colour options.
pub fn pair_round_with_options(
    players: &[TournamentPlayer],
    round: u32,
    options: PairingOptions,
) -> Vec<Pairing> {
    let active: Vec<TournamentPlayer> = players
        .iter()
        .filter(|p| p.player.active)
        .cloned()
        .collect();
    if active.len() < 2 {
        return Vec::new();
    }
    if round == 1 && options.acceleration == Acceleration::None {
        return pair_first_round(&active, round, options.initial_color);
    }
    let pairing_players = match options.acceleration {
        Acceleration::None => active,
        Acceleration::Baku => apply_baku(&active, round, options.total_rounds, options.win_points),
    };
    pair_score_groups(&pairing_players, round, options.initial_color)
}

/// Circle-method round-robin schedule (n-1 rounds even, n rounds odd).
pub fn round_robin(players: &[TournamentPlayer], rounds: u32) -> Vec<Pairing> {
    let active: Vec<&TournamentPlayer> = players.iter().filter(|p| p.player.active).collect();
    let n = active.len();
    if n < 2 {
        return Vec::new();
    }
    let mut ids: Vec<i64> = active.iter().map(|p| p.player.id).collect();
    if n % 2 == 1 {
        ids.push(-1); // bye marker
    }
    let m = ids.len();
    let mut out = Vec::new();
    for r in 0..rounds.min((m - 1) as u32) {
        let round = r + 1;
        for k in 0..m / 2 {
            let a = ids[k];
            let b = ids[m - 1 - k];
            if a == -1 && b == -1 {
                continue;
            }
            if a == -1 {
                out.push(Pairing {
                    round,
                    white_id: Some(b),
                    black_id: None,
                    bye: true,
                    bracket: None,
                    group: None,
                });
            } else if b == -1 {
                out.push(Pairing {
                    round,
                    white_id: Some(a),
                    black_id: None,
                    bye: true,
                    bracket: None,
                    group: None,
                });
            } else {
                let (w, bl) = if (r + k as u32).is_multiple_of(2) {
                    (a, b)
                } else {
                    (b, a)
                };
                out.push(Pairing {
                    round,
                    white_id: Some(w),
                    black_id: Some(bl),
                    bye: false,
                    bracket: None,
                    group: None,
                });
            }
        }
        ids[..m - 1].rotate_right(1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{GameRecord, GameResultKind, Player};
    use std::collections::HashSet;

    fn player(id: i64, rating: i64) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: format!("P{id}"),
                title: None,
                rating: Some(rating),
                fide_id: None,
                seed: Some(id),
                group: None,
                active: true,
                withdrawn_round: None,
                federation: None,
                sex: None,
                birth_date: None,
                club: None,
                national_id: None,
                chess_results_uid: None,
                ..Default::default()
            },
            points: 0.0,
            games: vec![],
        }
    }

    fn unordered(pairs: &[Pairing]) -> HashSet<(i64, i64)> {
        pairs
            .iter()
            .filter(|p| !p.bye)
            .map(|p| {
                let a = p.white_id.unwrap();
                let b = p.black_id.unwrap();
                if a < b {
                    (a, b)
                } else {
                    (b, a)
                }
            })
            .collect()
    }

    #[test]
    fn round_one_pairs_top_half_against_bottom_half() {
        let players: Vec<_> = (1..=8).map(|i| player(i, 2400 - i * 10)).collect();
        let pairs = pair_round(&players, 1);
        assert_eq!(pairs.len(), 4);
        let ids = unordered(&pairs);
        assert!(ids.contains(&(1, 5)));
        assert!(ids.contains(&(2, 6)));
        assert!(ids.contains(&(3, 7)));
        assert!(ids.contains(&(4, 8)));
    }

    #[test]
    fn inactive_players_are_not_paired() {
        let mut players: Vec<_> = (1..=4).map(|i| player(i, 2400 - i * 10)).collect();
        players[1].player.active = false;
        let pairs = pair_round(&players, 1);
        let ids: HashSet<i64> = pairs
            .iter()
            .flat_map(|p| [p.white_id, p.black_id].into_iter().flatten())
            .collect();
        assert!(!ids.contains(&2));
    }

    #[test]
    fn equal_score_group_pairs_top_half_against_bottom_half() {
        let mut players: Vec<_> = (1..=8).map(|i| player(i, 2400 - i * 10)).collect();
        // Give the top four and bottom four distinct equal-score brackets.
        for p in &mut players[..4] {
            p.points = 1.0;
        }
        let pairs = pair_round(&players, 2);
        let ids = unordered(&pairs);
        assert!(ids.contains(&(1, 3)), "expected 1-3 in {ids:?}");
        assert!(ids.contains(&(2, 4)), "expected 2-4 in {ids:?}");
        assert!(ids.contains(&(5, 7)), "expected 5-7 in {ids:?}");
        assert!(ids.contains(&(6, 8)), "expected 6-8 in {ids:?}");
    }

    #[test]
    fn odd_score_bracket_downfloats_the_lowest_ranked_player() {
        let mut players: Vec<_> = (1..=6).map(|i| player(i, 2400 - i * 10)).collect();
        for p in &mut players[..3] {
            p.points = 1.0;
        }
        let pairs = pair_round(&players, 2);
        let ids = unordered(&pairs);
        assert!(ids.contains(&(1, 2)), "expected 1-2 in {ids:?}");
        assert!(ids.contains(&(3, 5)), "expected 3-5 in {ids:?}");
        assert!(ids.contains(&(4, 6)), "expected 4-6 in {ids:?}");
    }

    #[test]
    fn pairing_allocated_bye_is_not_repeated() {
        let mut players: Vec<_> = (1..=5).map(|i| player(i, 2400 - i * 10)).collect();
        players[4].points = 1.0;
        players[4].games.push(GameRecord {
            round: 1,
            opponent_id: -1,
            opponent_name: "BYE".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
        });
        let pairs = pair_round(&players, 2);
        let bye = pairs.iter().find(|p| p.bye).expect("one bye");
        assert_ne!(bye.white_id, Some(5));
        assert_eq!(bye.white_id, Some(4));
    }

    #[test]
    fn forfeits_do_not_count_as_played_rematches() {
        let mut players: Vec<_> = (1..=2).map(|i| player(i, 2400 - i * 10)).collect();
        players[0].points = 1.0;
        players[0].games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "P2".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
        });
        players[1].games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "P1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::WhiteForfeitWin,
            bye_type: None,
            moves: None,
        });
        let pairs = pair_round(&players, 2);
        assert_eq!(pairs.len(), 1);
        assert!(!pairs[0].bye);
    }

    #[test]
    fn baku_first_round_pairs_upper_half_internally() {
        let players: Vec<_> = (1..=8).map(|i| player(i, 2400 - i * 10)).collect();
        let pairs = pair_round_with_options(
            &players,
            1,
            PairingOptions {
                acceleration: Acceleration::Baku,
                total_rounds: 9,
                initial_color: Color::White,
                ..Default::default()
            },
        );
        let ids = unordered(&pairs);
        assert!(ids.contains(&(1, 3)), "expected 1-3 in {ids:?}");
        assert!(ids.contains(&(2, 4)), "expected 2-4 in {ids:?}");
        assert!(ids.contains(&(5, 7)), "expected 5-7 in {ids:?}");
        assert!(ids.contains(&(6, 8)), "expected 6-8 in {ids:?}");
    }

    #[test]
    fn rematches_are_avoided_when_alternative_exists() {
        let mut players: Vec<_> = (1..=4).map(|i| player(i, 2400 - i * 10)).collect();
        for p in &mut players {
            p.points = 1.0;
        }
        players[0].games.push(GameRecord {
            round: 1,
            opponent_id: 3,
            opponent_name: "P3".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
        });
        players[2].games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "P1".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
        });
        let pairs = pair_round(&players, 2);
        let ids = unordered(&pairs);
        assert!(!ids.contains(&(1, 3)));
    }
}
