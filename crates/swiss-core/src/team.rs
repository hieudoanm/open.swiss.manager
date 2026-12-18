//! Independent board-level team-player model.
//!
//! Team tournament participants remain the entities that are paired and ranked.
//! This module interprets their structured rosters and the color-accurate board
//! games stored on team-match game records. It deliberately keeps the legacy
//! flat `board_number`/`team_number` participant attributes as a fallback for
//! old data, but structured rosters take precedence whenever present.

use crate::types::{
    Color, GameRecord, GameResultKind, Player, PlayerAdmin, TeamBoardGame, TeamPlayer,
    TournamentPlayer,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type PerformanceEntries = HashMap<i64, (String, String, Option<i64>, Option<u32>)>;

fn effective_rating(player: &TeamPlayer) -> i64 {
    player.rating.or(player.national_rating).unwrap_or(0)
}

/// Roster entries in board order, with stable insertion order as a fallback
/// for incomplete legacy data.
pub fn sorted_roster(player: &Player) -> Vec<&TeamPlayer> {
    let mut roster: Vec<&TeamPlayer> = player.admin.roster.iter().collect();
    roster.sort_by(|a, b| {
        a.board_number
            .unwrap_or(u32::MAX)
            .cmp(&b.board_number.unwrap_or(u32::MAX))
            .then(a.name.cmp(&b.name))
            .then(a.id.cmp(&b.id))
    });
    roster
}

pub fn has_structured_rosters(players: &[TournamentPlayer]) -> bool {
    players.iter().any(|p| !p.player.admin.roster.is_empty())
}

pub fn has_board_games(players: &[TournamentPlayer]) -> bool {
    players
        .iter()
        .flat_map(|p| p.games.iter())
        .any(|g| !g.board_games.is_empty())
}

/// Validate one structured roster. `board_count` is the configured match
/// board count when known; `enforce_board_order` checks that effective ratings
/// do not increase from board 1 downward.
pub fn validate_roster(
    team_name: &str,
    roster: &[TeamPlayer],
    board_count: Option<u32>,
    enforce_board_order: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();
    let mut boards = BTreeSet::new();
    let active_roster: Vec<&TeamPlayer> = roster.iter().filter(|player| player.active).collect();

    for player in roster {
        if player.id.trim().is_empty() {
            problems.push(format!(
                "team {team_name}: roster player {} has an empty stable id",
                player.name
            ));
        } else if !ids.insert(player.id.trim().to_string()) {
            problems.push(format!(
                "team {team_name}: duplicate roster player id '{}' ({})",
                player.id, player.name
            ));
        }
        if player.name.trim().is_empty() {
            problems.push(format!(
                "team {team_name}: roster player {} has an empty name",
                player.id
            ));
        }
        match player.board_number {
            Some(0) => problems.push(format!(
                "team {team_name}: {} has invalid board number 0",
                player.name
            )),
            // Board numbers are a lineup ordering, not a lifetime identity.
            // Inactive historical players may share a board with the active
            // substitute who replaced them; duplication is invalid only within
            // the currently active roster.
            Some(board) if player.active && !boards.insert(board) => problems.push(format!(
                "team {team_name}: duplicate active board number {board} ({})",
                player.name
            )),
            None => problems.push(format!(
                "team {team_name}: {} has no board number",
                player.name
            )),
            _ => {}
        }
    }

    if let Some(max) = boards.iter().max().copied() {
        for board in 1..max {
            if !boards.contains(&board) {
                problems.push(format!("team {team_name}: missing board number {board}"));
            }
        }
    }
    if let Some(count) = board_count {
        if count > 0 && active_roster.len() < count as usize {
            problems.push(format!(
                "team {team_name}: active roster has {} players but board count is {count}",
                active_roster.len()
            ));
        }
        for board in 1..=count {
            if !boards.contains(&board) {
                problems.push(format!(
                    "team {team_name}: missing required board number {board}"
                ));
            }
        }
    }

    if enforce_board_order {
        let mut ordered: Vec<&TeamPlayer> = active_roster.clone();
        ordered.sort_by_key(|p| p.board_number.unwrap_or(u32::MAX));
        for pair in ordered.windows(2) {
            let upper = pair[0];
            let lower = pair[1];
            if upper.board_number.is_some()
                && lower.board_number.is_some()
                && effective_rating(upper) < effective_rating(lower)
            {
                problems.push(format!(
                    "team {team_name}: board-order violation — {} (board {}, rating {}) is below {} (board {}, rating {})",
                    upper.name,
                    upper.board_number.unwrap_or_default(),
                    effective_rating(upper),
                    lower.name,
                    lower.board_number.unwrap_or_default(),
                    effective_rating(lower)
                ));
            }
        }
    }
    problems
}

pub fn validate_rosters(
    players: &[TournamentPlayer],
    board_count: Option<u32>,
    enforce_board_order: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    for team in players {
        if team.player.admin.roster.is_empty() {
            problems.push(format!("team {}: no structured roster", team.player.name));
        } else {
            problems.extend(validate_roster(
                &team.player.name,
                &team.player.admin.roster,
                board_count,
                enforce_board_order,
            ));
        }
    }
    problems
}

fn roster_map(player: &Player) -> HashMap<&str, &TeamPlayer> {
    player
        .admin
        .roster
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect()
}

/// Aggregate points for the team that had White on board 1 (the aggregate
/// white/first team) and its opponent. Odd boards use the orientation stored
/// directly in the board game; even boards reverse it because team colors
/// alternate down the match sheet.
pub fn team_board_totals(boards: &[TeamBoardGame]) -> (f64, f64) {
    let mut first_team = 0.0;
    let mut second_team = 0.0;
    for board in boards {
        if board.board % 2 == 1 {
            first_team += board.white_points;
            second_team += board.black_points;
        } else {
            first_team += board.black_points;
            second_team += board.white_points;
        }
    }
    (first_team, second_team)
}

fn validate_lineup_order(
    label: &str,
    boards: &[&TeamBoardGame],
    first_team: bool,
    first_roster: &HashMap<&str, &TeamPlayer>,
    second_roster: &HashMap<&str, &TeamPlayer>,
    problems: &mut Vec<String>,
) {
    let mut ordered: Vec<(&TeamBoardGame, &TeamPlayer)> = Vec::new();
    for board in boards.iter().copied() {
        let odd = board.board % 2 == 1;
        let id = if first_team == odd {
            board.white_player_id.as_str()
        } else {
            board.black_player_id.as_str()
        };
        let entry = if first_team {
            first_roster.get(id)
        } else {
            second_roster.get(id)
        };
        if let Some(entry) = entry {
            ordered.push((board, entry));
        }
    }
    ordered.sort_by_key(|(board, _)| board.board);
    for pair in ordered.windows(2) {
        let upper = pair[0].1;
        let lower = pair[1].1;
        if effective_rating(upper) < effective_rating(lower) {
            problems.push(format!(
                "{label}: board-order violation — {} (board {}, rating {}) is below {} (board {}, rating {})",
                upper.name,
                pair[0].0.board,
                effective_rating(upper),
                lower.name,
                pair[1].0.board,
                effective_rating(lower)
            ));
        }
    }
}

/// Validate a complete structured team-match sheet. `first_team` is the team
/// paired as aggregate White — defined by this model as the team with White on
/// board 1. Board colors alternate down the sheet.
pub fn validate_board_match(
    first_team: &Player,
    second_team: &Player,
    boards: &[TeamBoardGame],
    board_count: Option<u32>,
    enforce_board_order: bool,
    expected_totals: Option<(f64, f64)>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let first_roster = roster_map(first_team);
    let second_roster = roster_map(second_team);
    if first_roster.is_empty() {
        problems.push(format!("team {}: no structured roster", first_team.name));
    }
    if second_roster.is_empty() {
        problems.push(format!("team {}: no structured roster", second_team.name));
    }

    let mut seen_boards = BTreeSet::new();
    let mut first_lineup = BTreeSet::new();
    let mut second_lineup = BTreeSet::new();
    let mut board_refs = Vec::new();

    for board in boards {
        if board.board == 0 {
            problems.push("board 0 is invalid; board numbering starts at 1".to_string());
            continue;
        }
        if !seen_boards.insert(board.board) {
            problems.push(format!("duplicate board number {}", board.board));
        }
        if board.white_player_id.trim().is_empty() || board.black_player_id.trim().is_empty() {
            problems.push(format!(
                "board {}: missing white or black player id",
                board.board
            ));
        }
        if !board.valid_individual_points() {
            problems.push(format!(
                "board {}: invalid reciprocal individual points {}-{} for {:?}",
                board.board, board.white_points, board.black_points, board.kind
            ));
        }
        if matches!(board.kind, GameResultKind::Pending) {
            problems.push(format!(
                "board {}: pending is not a completed board result",
                board.board
            ));
        }
        board_refs.push(board);

        let odd = board.board % 2 == 1;
        let (white_owner_first, black_owner_first) =
            if odd { (true, false) } else { (false, true) };
        let white_roster = if white_owner_first {
            &first_roster
        } else {
            &second_roster
        };
        let black_roster = if black_owner_first {
            &first_roster
        } else {
            &second_roster
        };
        let white_entry = white_roster.get(board.white_player_id.as_str());
        let black_entry = black_roster.get(board.black_player_id.as_str());
        if white_entry.is_none() {
            problems.push(format!(
                "board {}: white player id '{}' does not belong to the expected team roster",
                board.board, board.white_player_id
            ));
        }
        if black_entry.is_none() {
            problems.push(format!(
                "board {}: black player id '{}' does not belong to the expected team roster",
                board.board, board.black_player_id
            ));
        }
        if let Some(entry) = white_entry {
            if !entry.active {
                problems.push(format!(
                    "board {}: white player {} is inactive",
                    board.board, entry.name
                ));
            }
        }
        if let Some(entry) = black_entry {
            if !entry.active {
                problems.push(format!(
                    "board {}: black player {} is inactive",
                    board.board, entry.name
                ));
            }
        }

        let first_id = if odd {
            board.white_player_id.as_str()
        } else {
            board.black_player_id.as_str()
        };
        let second_id = if odd {
            board.black_player_id.as_str()
        } else {
            board.white_player_id.as_str()
        };
        if !first_lineup.insert(first_id.to_string()) {
            problems.push(format!(
                "team {} uses the same board player more than once",
                first_team.name
            ));
        }
        if !second_lineup.insert(second_id.to_string()) {
            problems.push(format!(
                "team {} uses the same board player more than once",
                second_team.name
            ));
        }
    }

    if let Some(count) = board_count {
        if count > 0 {
            for board_no in 1..=count {
                if !seen_boards.contains(&board_no) {
                    problems.push(format!("missing result for board {board_no}"));
                }
            }
        }
    } else if let Some(max) = seen_boards.iter().max().copied() {
        for board_no in 1..max {
            if !seen_boards.contains(&board_no) {
                problems.push(format!("missing result for board {board_no}"));
            }
        }
    }

    if enforce_board_order {
        validate_lineup_order(
            &first_team.name,
            &board_refs,
            true,
            &first_roster,
            &second_roster,
            &mut problems,
        );
        validate_lineup_order(
            &second_team.name,
            &board_refs,
            false,
            &first_roster,
            &second_roster,
            &mut problems,
        );
    }

    if let Some(expected) = expected_totals {
        let actual = team_board_totals(boards);
        if (actual.0 - expected.0).abs() > 0.001 || (actual.1 - expected.1).abs() > 0.001 {
            problems.push(format!(
                "board aggregate {:.1}-{:.1} does not match entered team score {:.1}-{:.1}",
                actual.0, actual.1, expected.0, expected.1
            ));
        }
    }
    problems
}

fn team_player_to_player(synthetic_id: i64, team_name: &str, entry: &TeamPlayer) -> Player {
    Player {
        id: synthetic_id,
        name: entry.name.clone(),
        title: entry.title.clone(),
        rating: entry.rating,
        fide_id: entry.fide_id,
        seed: entry.board_number.map(i64::from),
        group: Some(team_name.to_string()),
        active: entry.active,
        withdrawn_round: None,
        federation: entry.federation.clone(),
        sex: entry.sex.clone(),
        birth_date: entry.birth_date.clone(),
        club: entry.club.clone(),
        national_id: entry.national_id.clone(),
        chess_results_uid: entry.chess_results_uid,
        admin: PlayerAdmin {
            family_name: entry.family_name.clone(),
            given_name: entry.given_name.clone(),
            national_rating: entry.national_rating,
            region: entry.region.clone(),
            board_number: entry.board_number,
            source: Some("team_roster".to_string()),
            ..Default::default()
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn ensure_materialized_board_player<'a>(
    ids: &mut HashMap<(i64, &'a str), i64>,
    index: &mut HashMap<i64, usize>,
    out: &mut Vec<TournamentPlayer>,
    next_id: &mut i64,
    team_id: i64,
    team_name: &str,
    player_id: &'a str,
    snapshot_name: &str,
    board: u32,
) -> i64 {
    if let Some(existing) = ids.get(&(team_id, player_id)).copied() {
        return existing;
    }
    let synthetic = *next_id;
    *next_id += 1;
    let name = if snapshot_name.trim().is_empty() {
        player_id.to_string()
    } else {
        snapshot_name.trim().to_string()
    };
    let entry = TeamPlayer {
        id: player_id.to_string(),
        name,
        board_number: Some(board),
        active: false,
        ..Default::default()
    };
    ids.insert((team_id, player_id), synthetic);
    index.insert(synthetic, out.len());
    out.push(TournamentPlayer {
        player: team_player_to_player(synthetic, team_name, &entry),
        points: 0.0,
        games: Vec::new(),
    });
    synthetic
}

/// Materialize independent board-level players and their individual game
/// histories from structured team rosters/results. Synthetic numeric ids are
/// stable within one materialization and are required by existing reporting
/// and rating-export code, while the source stable string ids remain scoped by
/// team. Board games are read once from the aggregate white team's copy to
/// avoid duplicating reciprocal team game records.
pub fn board_level_players(players: &[TournamentPlayer]) -> Vec<TournamentPlayer> {
    let mut ids: HashMap<(i64, &str), i64> = HashMap::new();
    let mut out = Vec::new();
    let mut next_id = 1_i64;
    let team_names: HashMap<i64, &str> = players
        .iter()
        .map(|team| (team.player.id, team.player.name.as_str()))
        .collect();

    for team in players {
        for entry in sorted_roster(&team.player) {
            let synthetic = next_id;
            next_id += 1;
            ids.insert((team.player.id, entry.id.as_str()), synthetic);
            out.push(TournamentPlayer {
                player: team_player_to_player(synthetic, &team.player.name, entry),
                points: 0.0,
                games: Vec::new(),
            });
        }
    }
    let mut index = HashMap::new();
    for (i, player) in out.iter().enumerate() {
        index.insert(player.player.id, i);
    }

    for team in players {
        for game in &team.games {
            if game.color != Color::White || game.opponent_id <= 0 || game.board_games.is_empty() {
                continue;
            }
            let second_team_id = game.opponent_id;
            for board in &game.board_games {
                let odd = board.board % 2 == 1;
                let (white_team, black_team) = if odd {
                    (team.player.id, second_team_id)
                } else {
                    (second_team_id, team.player.id)
                };
                // Historical board results must survive later roster
                // substitutions/removals. Current roster entries carry full
                // metadata; missing historical identities are materialized as
                // inactive players using the result snapshot name rather than
                // silently dropping rating-relevant games.
                let white_id = ensure_materialized_board_player(
                    &mut ids,
                    &mut index,
                    &mut out,
                    &mut next_id,
                    white_team,
                    team_names.get(&white_team).copied().unwrap_or(""),
                    &board.white_player_id,
                    &board.white_player_name,
                    board.board,
                );
                let black_id = ensure_materialized_board_player(
                    &mut ids,
                    &mut index,
                    &mut out,
                    &mut next_id,
                    black_team,
                    team_names.get(&black_team).copied().unwrap_or(""),
                    &board.black_player_id,
                    &board.black_player_name,
                    board.board,
                );
                let white_name = if board.white_player_name.is_empty() {
                    out[index[&white_id]].player.name.clone()
                } else {
                    board.white_player_name.clone()
                };
                let black_name = if board.black_player_name.is_empty() {
                    out[index[&black_id]].player.name.clone()
                } else {
                    board.black_player_name.clone()
                };
                let records = [
                    (
                        white_id,
                        black_id,
                        black_name.clone(),
                        Color::White,
                        board.white_points,
                    ),
                    (
                        black_id,
                        white_id,
                        white_name.clone(),
                        Color::Black,
                        board.black_points,
                    ),
                ];
                for (owner, opponent, opponent_name, color, points) in records {
                    if let Some(owner_index) = index.get(&owner).copied() {
                        out[owner_index].points += points;
                        out[owner_index].games.push(GameRecord {
                            round: game.round,
                            opponent_id: opponent,
                            opponent_name,
                            color,
                            points,
                            kind: board.kind,
                            bye_type: None,
                            moves: board.moves.clone(),
                            board_games: Vec::new(),
                        });
                    }
                }
            }
        }
    }
    out
}

/// Number of independent played board games represented by team data.
pub fn board_level_game_count(players: &[TournamentPlayer]) -> usize {
    players
        .iter()
        .flat_map(|p| p.games.iter())
        .filter(|g| g.color == Color::White)
        .map(|g| g.board_games.len())
        .sum()
}

/// Snapshot rows used by board-performance reports.
#[derive(Debug, Clone)]
pub struct BoardPerformanceRow {
    pub board: u32,
    pub player_name: String,
    pub team_name: String,
    pub played: usize,
    pub score: f64,
    pub performance: f64,
}

/// Exact FIDE fractional performance table difference, duplicated here in a
/// small pure form so board rows do not need synthetic tournament standings.
fn performance_difference(percentage: f64) -> f64 {
    crate::tiebreak::performance_rating_difference(percentage)
}

#[allow(clippy::too_many_arguments)]
fn ensure_performance_identity<'a>(
    ids: &mut HashMap<(i64, &'a str), i64>,
    entries: &mut PerformanceEntries,
    next_id: &mut i64,
    team_id: i64,
    team_name: &str,
    player_id: &'a str,
    snapshot_name: &str,
    board: u32,
) -> i64 {
    if let Some(existing) = ids.get(&(team_id, player_id)).copied() {
        return existing;
    }
    let synthetic = *next_id;
    *next_id += 1;
    let name = if snapshot_name.trim().is_empty() {
        player_id.to_string()
    } else {
        snapshot_name.trim().to_string()
    };
    ids.insert((team_id, player_id), synthetic);
    entries.insert(synthetic, (name, team_name.to_string(), None, Some(board)));
    synthetic
}

pub fn board_performance_rows(players: &[TournamentPlayer]) -> Vec<BoardPerformanceRow> {
    // Build the same deterministic team-scoped synthetic identity mapping used
    // by `board_level_players`. Keeping the identity in the aggregation key is
    // what makes equally named players and cross-round substitutions safe.
    let mut ids: HashMap<(i64, &str), i64> = HashMap::new();
    let mut entries: PerformanceEntries = HashMap::new();
    let mut next_id = 1_i64;
    let team_names: HashMap<i64, &str> = players
        .iter()
        .map(|team| (team.player.id, team.player.name.as_str()))
        .collect();
    for team in players {
        for entry in sorted_roster(&team.player) {
            let synthetic = next_id;
            next_id += 1;
            ids.insert((team.player.id, entry.id.as_str()), synthetic);
            entries.insert(
                synthetic,
                (
                    entry.name.clone(),
                    team.player.name.clone(),
                    entry.rating.or(entry.national_rating),
                    entry.board_number,
                ),
            );
        }
    }

    #[derive(Default)]
    struct Accumulator {
        played: usize,
        score: f64,
        opponent_rating_sum: i64,
        rated_opponents: usize,
    }

    let mut stats: BTreeMap<(u32, i64), Accumulator> = BTreeMap::new();
    // Include roster members even before they have a result; the report's
    // minimum-games filter decides whether they are displayed.
    for (synthetic, (_, _, _, board)) in &entries {
        if let Some(board) = board {
            stats.entry((*board, *synthetic)).or_default();
        }
    }

    for team in players {
        for game in &team.games {
            if game.color != Color::White || game.opponent_id <= 0 {
                continue;
            }
            let second_team_id = game.opponent_id;
            for board in &game.board_games {
                // Board-performance statistics are chess-performance data:
                // forfeits and other unplayed results remain in independent
                // player histories but do not count as played games here.
                if board.kind != GameResultKind::Played {
                    continue;
                }
                let odd = board.board % 2 == 1;
                let (white_team, black_team) = if odd {
                    (team.player.id, second_team_id)
                } else {
                    (second_team_id, team.player.id)
                };
                let white_id = ensure_performance_identity(
                    &mut ids,
                    &mut entries,
                    &mut next_id,
                    white_team,
                    team_names.get(&white_team).copied().unwrap_or(""),
                    &board.white_player_id,
                    &board.white_player_name,
                    board.board,
                );
                let black_id = ensure_performance_identity(
                    &mut ids,
                    &mut entries,
                    &mut next_id,
                    black_team,
                    team_names.get(&black_team).copied().unwrap_or(""),
                    &board.black_player_id,
                    &board.black_player_name,
                    board.board,
                );
                for (player_id, opponent_id, points) in [
                    (white_id, black_id, board.white_points),
                    (black_id, white_id, board.black_points),
                ] {
                    let stat = stats.entry((board.board, player_id)).or_default();
                    stat.played += 1;
                    stat.score += points;
                    if let Some((_, _, Some(opponent_rating), _)) = entries.get(&opponent_id) {
                        stat.opponent_rating_sum += opponent_rating;
                        stat.rated_opponents += 1;
                    }
                }
            }
        }
    }

    stats
        .into_iter()
        .filter_map(|((board, player_id), stat)| {
            let (player_name, team_name, _, _) = entries.get(&player_id)?.clone();
            let performance = if stat.played > 0 && stat.rated_opponents > 0 {
                stat.opponent_rating_sum as f64 / stat.rated_opponents as f64
                    + performance_difference(stat.score / stat.played as f64)
            } else {
                0.0
            };
            Some(BoardPerformanceRow {
                board,
                player_name,
                team_name,
                played: stat.played,
                score: stat.score,
                performance,
            })
        })
        .collect()
}
