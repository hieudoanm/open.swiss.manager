use crate::tiebreak;
use crate::types::{Color, Pairing, TournamentPlayer};

/// Rank key: points, then Buchholz, then Sonneborn-Berger, then rating.
fn rank_key(p: &TournamentPlayer, all: &[TournamentPlayer]) -> (f64, f64, f64, i64) {
    (
        p.points,
        tiebreak::buchholz(p, all),
        tiebreak::sonneborn_berger(p, all),
        p.player.rating.unwrap_or(0),
    )
}

fn sort_by_rank(players: &mut [TournamentPlayer], all: &[TournamentPlayer]) {
    let keys: Vec<_> = players.iter().map(|p| rank_key(p, all)).collect();
    let mut idx: Vec<usize> = (0..players.len()).collect();
    idx.sort_by(|&a, &b| {
        keys[b]
            .partial_cmp(&keys[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let sorted: Vec<TournamentPlayer> = idx.iter().map(|&i| players[i].clone()).collect();
    players.clone_from_slice(&sorted);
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

/// Color choice for `p` against `opp`: prefer the minority color, avoid a
/// third consecutive game of the same color.
fn preferred_color(p: &TournamentPlayer) -> Color {
    let (w, b) = tiebreak::color_counts(&p.games);
    let last = p.games.last().map(|g| g.color);
    if w > b {
        Color::Black
    } else if b > w {
        Color::White
    } else {
        // balanced — alternate
        match last {
            Some(Color::White) => Color::Black,
            _ => Color::White,
        }
    }
}

fn colors_ok(p: &TournamentPlayer, c: Color) -> bool {
    // shortcut: allow at most 3 consecutive games of one color — approximated
    // by "don't exceed a 3-game color deficit streak" via last-two check.
    let last_two = &p.games[p.games.len().saturating_sub(2)..];
    !(last_two.len() == 2 && last_two.iter().all(|g| g.color == c) && last_two[0].color == c)
}

fn orientation_penalty(white: &TournamentPlayer, black: &TournamentPlayer) -> i64 {
    let mut penalty = 0;
    if preferred_color(white) != Color::White {
        penalty += 2;
    }
    if preferred_color(black) != Color::Black {
        penalty += 2;
    }
    if !colors_ok(white, Color::White) {
        penalty += 20;
    }
    if !colors_ok(black, Color::Black) {
        penalty += 20;
    }
    penalty
}

/// Pick the lower-cost color orientation. A small deterministic preference for
/// the higher-ranked player keeps colors stable when everything else is equal.
fn color_orientation(a: &TournamentPlayer, b: &TournamentPlayer) -> (bool, i64) {
    let a_white = orientation_penalty(a, b);
    let b_white = orientation_penalty(b, a);
    if b_white < a_white {
        (false, b_white)
    } else {
        (true, a_white)
    }
}

fn pairing_cost(a: &TournamentPlayer, b: &TournamentPlayer, distance: usize) -> (i64, i64, usize) {
    let rematch = i64::from(tiebreak::have_met(a, b.player.id)) * 10_000;
    let (_, color_penalty) = color_orientation(a, b);
    (rematch, color_penalty, distance)
}

fn emit_pair(a: &TournamentPlayer, b: &TournamentPlayer, round: u32) -> Pairing {
    let (a_is_white, _) = color_orientation(a, b);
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

/// FIDE-style first-round ordering: top half meets bottom half rather than
/// adjacent seeds. With an odd field the lowest seed receives the pairing-
/// allocated bye. Colors alternate down the pairing list.
fn pair_first_round(players: &[TournamentPlayer], round: u32) -> Vec<Pairing> {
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
        // Alternate colors while keeping deterministic output.
        let (white_id, black_id) = if board % 2 == 0 {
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

/// Greedy pairing inside one score-group pool. Cost ordering strongly avoids
/// rematches, then color violations, then rank separation. This is not a full
/// FIDE Dutch arbiter engine, but it implements the important practical
/// constraints without the exponential matching blow-up.
fn pair_pool(pool: &[TournamentPlayer], round: u32) -> (Vec<Pairing>, Vec<TournamentPlayer>) {
    let mut indexes: Vec<usize> = (0..pool.len()).collect();
    let mut out = Vec::new();
    while indexes.len() > 1 {
        let i = indexes.remove(0);
        let mut best: Option<(usize, (i64, i64, usize))> = None;
        for (pos, &j) in indexes.iter().enumerate() {
            let distance = pos + 1;
            let cost = pairing_cost(&pool[i], &pool[j], distance);
            if best.as_ref().is_none_or(|(_, old)| cost < *old) {
                best = Some((pos, cost));
            }
        }
        let Some((pos, _)) = best else { break };
        let j = indexes.remove(pos);
        out.push(emit_pair(&pool[i], &pool[j], round));
    }
    let leftovers = indexes.into_iter().map(|i| pool[i].clone()).collect();
    (out, leftovers)
}

/// Swiss pairing (Dutch-system approximation): rank players, keep them inside
/// score groups, float one odd player down to the next group, avoid rematches
/// where possible, and balance colors. Round 1 uses the correct top-half /
/// bottom-half split. Odd fields assign the bye to the lowest-ranked remaining
/// player.
///
/// shortcut: full FIDE Dutch (all floater exchange rules, color-entropy
/// minimization, forbidden scorerule edge cases) is not implemented. The
/// engine is deterministic and suitable for club-scale events, but it is not
/// a certified replacement for the proprietary swiss-manager.at engine.
pub fn pair_round(players: &[TournamentPlayer], round: u32) -> Vec<Pairing> {
    let mut active: Vec<TournamentPlayer> = players
        .iter()
        .filter(|p| p.player.active)
        .cloned()
        .collect();
    let n = active.len();
    if n < 2 {
        return Vec::new();
    }
    if round == 1 {
        return pair_first_round(&active, round);
    }

    sort_by_rank(&mut active, players);

    // Stable grouping by equal score, descending.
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
        sort_by_rank(&mut pool, players);
        let (mut pairs, leftovers) = pair_pool(&pool, round);
        out.append(&mut pairs);
        carried = leftovers;
    }

    // With correct score-group floating, at most one player should remain. If
    // several remain because of a pathological rematch lattice, pair them as a
    // last resort rather than silently dropping them.
    while carried.len() > 1 {
        let a = carried.remove(0);
        let b = carried.remove(0);
        out.push(emit_pair(&a, &b, round));
    }
    if let Some(p) = carried.pop() {
        out.push(emit_bye(&p, round));
    }
    out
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
    use crate::types::Player;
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
            },
            points: 0.0,
            games: vec![],
        }
    }

    #[test]
    fn round_one_pairs_top_half_against_bottom_half() {
        let players: Vec<_> = (1..=8).map(|i| player(i, 2400 - i * 10)).collect();
        let pairs = pair_round(&players, 1);
        assert_eq!(pairs.len(), 4);
        let mut ids: Vec<(i64, i64)> = pairs
            .iter()
            .map(|p| (p.white_id.unwrap(), p.black_id.unwrap()))
            .collect();
        ids.sort();
        let entrants: HashSet<i64> = ids.iter().flat_map(|(a, b)| [*a, *b]).collect();
        assert_eq!(entrants.len(), 8);
        assert!(ids
            .iter()
            .any(|(a, b)| (*a == 1 && *b == 5) || (*a == 5 && *b == 1)));
        assert!(!ids
            .iter()
            .any(|(a, b)| (*a == 1 && *b == 2) || (*a == 2 && *b == 1)));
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
}
