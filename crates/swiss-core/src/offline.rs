//! Offline tournament-state packages and deterministic synchronization.
//!
//! The package is deliberately implementation-neutral JSON: it contains the
//! tournament metadata plus complete player records and game histories. It can
//! be emailed, archived, inspected, or transferred between CLI/desktop copies
//! without requiring chess-results.com or another live service.

use crate::report::TournamentMeta;
use crate::types::{GameRecord, TeamPlayer, TournamentPlayer};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const OFFLINE_PACKAGE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineTournamentPackage {
    pub format: String,
    pub version: u32,
    pub tournament: TournamentMeta,
    pub players: Vec<TournamentPlayer>,
    /// Group count used by group-stage formats. Optional for backwards
    /// compatibility with version-1 packages written before schedule options
    /// were serialized.
    #[serde(default)]
    pub groups: Option<usize>,
    #[serde(default)]
    pub third_place: Option<bool>,
    /// Round-robin leg count (normally 1 or 2).
    #[serde(default)]
    pub legs: Option<u32>,
}

pub fn encode_package(meta: &TournamentMeta, players: &[TournamentPlayer]) -> Result<String> {
    encode_package_with_options(meta, players, None, None, None)
}

pub fn encode_package_with_options(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    groups: Option<usize>,
    third_place: Option<bool>,
    legs: Option<u32>,
) -> Result<String> {
    let package = OfflineTournamentPackage {
        format: "openswissmanager-offline-tournament".into(),
        version: OFFLINE_PACKAGE_VERSION,
        tournament: meta.clone(),
        players: players.to_vec(),
        groups,
        third_place,
        legs,
    };
    Ok(serde_json::to_string_pretty(&package)?)
}

pub fn decode_package(input: &str) -> Result<OfflineTournamentPackage> {
    let package: OfflineTournamentPackage =
        serde_json::from_str(input).context("invalid offline tournament package JSON")?;
    if package.format != "openswissmanager-offline-tournament" {
        bail!("not an OpenSwissManager offline tournament package");
    }
    if package.version > OFFLINE_PACKAGE_VERSION {
        bail!(
            "offline package version {} is newer than supported version {}",
            package.version,
            OFFLINE_PACKAGE_VERSION
        );
    }
    Ok(package)
}

fn player_key(player: &crate::types::Player) -> String {
    if let Some(fide) = player.fide_id {
        return format!("fide:{fide}");
    }
    if let Some(national) = player.national_id.as_deref().filter(|v| !v.is_empty()) {
        return format!("national:{}", national.to_ascii_lowercase());
    }
    if let Some(seed) = player.seed {
        return format!("seed:{seed}");
    }
    format!(
        "name:{}",
        player
            .name
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    )
}

fn game_key(game: &GameRecord) -> (u32, i64, String) {
    (game.round, game.opponent_id, format!("{:?}", game.color))
}

fn merge_team_player(local: &TeamPlayer, remote: &TeamPlayer) -> TeamPlayer {
    let mut merged = local.clone();
    macro_rules! fill {
        ($field:ident) => {
            if merged.$field.is_none() {
                merged.$field = remote.$field.clone();
            }
        };
    }
    fill!(title);
    fill!(rating);
    fill!(national_rating);
    fill!(fide_id);
    fill!(federation);
    fill!(sex);
    fill!(birth_date);
    fill!(club);
    fill!(national_id);
    fill!(region);
    fill!(chess_results_uid);
    fill!(family_name);
    fill!(given_name);
    fill!(board_number);
    merged
}

/// Union structured rosters by stable team-local player id. Existing local
/// identity/name/active corrections win, while missing optional metadata and
/// roster members added on another offline copy are preserved.
fn merge_rosters(local: &[TeamPlayer], remote: &[TeamPlayer]) -> Vec<TeamPlayer> {
    let mut merged = local.to_vec();
    for remote_player in remote {
        if let Some(index) = merged
            .iter()
            .position(|player| player.id == remote_player.id)
        {
            merged[index] = merge_team_player(&merged[index], remote_player);
        } else {
            merged.push(remote_player.clone());
        }
    }
    merged.sort_by(|a, b| {
        a.board_number
            .unwrap_or(u32::MAX)
            .cmp(&b.board_number.unwrap_or(u32::MAX))
            .then(a.name.cmp(&b.name))
            .then(a.id.cmp(&b.id))
    });
    merged
}

fn merge_team_board_game(
    local: &crate::types::TeamBoardGame,
    remote: &crate::types::TeamBoardGame,
) -> crate::types::TeamBoardGame {
    // As with aggregate results, local corrections win. Remote data still
    // completes missing stable identities/display snapshots/movetext in a
    // partially migrated local sheet.
    let mut merged = local.clone();
    if merged.white_player_id.trim().is_empty() {
        merged.white_player_id = remote.white_player_id.clone();
    }
    if merged.black_player_id.trim().is_empty() {
        merged.black_player_id = remote.black_player_id.clone();
    }
    if merged.white_player_name.trim().is_empty() {
        merged.white_player_name = remote.white_player_name.clone();
    }
    if merged.black_player_name.trim().is_empty() {
        merged.black_player_name = remote.black_player_name.clone();
    }
    if merged.moves.as_deref().is_none_or(str::is_empty) && remote.moves.is_some() {
        merged.moves = remote.moves.clone();
    }
    merged
}

fn merge_team_board_games(
    local: &[crate::types::TeamBoardGame],
    remote: &[crate::types::TeamBoardGame],
) -> Vec<crate::types::TeamBoardGame> {
    let mut merged: BTreeMap<u32, crate::types::TeamBoardGame> = local
        .iter()
        .cloned()
        .map(|board| (board.board, board))
        .collect();
    for remote_board in remote {
        merged
            .entry(remote_board.board)
            .and_modify(|local_board| {
                *local_board = merge_team_board_game(local_board, remote_board);
            })
            .or_insert_with(|| remote_board.clone());
    }
    merged.into_values().collect()
}

fn merge_game(local: &GameRecord, remote: &GameRecord) -> GameRecord {
    // Prefer a played/forfeit result over pending; otherwise prefer remote
    // movetext when present while retaining local result/kind information.
    if local.kind == crate::types::GameResultKind::Pending
        && remote.kind != crate::types::GameResultKind::Pending
    {
        return remote.clone();
    }
    let mut merged = local.clone();
    if merged.moves.as_deref().is_none_or(str::is_empty) && remote.moves.is_some() {
        merged.moves = remote.moves.clone();
    }
    merged.board_games = merge_team_board_games(&merged.board_games, &remote.board_games);
    merged
}

/// Merge a remote/offline copy into local player histories. Matching uses
/// FIDE id, national id, starting rank, then normalized name. New remote
/// players are appended; existing games are keyed by round/opponent/color.
pub fn merge_players(
    local: &[TournamentPlayer],
    remote: &[TournamentPlayer],
) -> Vec<TournamentPlayer> {
    let mut out = local.to_vec();
    let mut positions: BTreeMap<String, usize> = out
        .iter()
        .enumerate()
        .map(|(i, p)| (player_key(&p.player), i))
        .collect();

    // Package player ids are local to the writer's database/serialization.
    // Resolve every remote id before merging so opponent references are
    // translated into the local id space instead of silently pointing at the
    // wrong participant when two offline copies assigned different ids.
    let remote_ids: HashSet<i64> = remote.iter().map(|p| p.player.id).collect();
    let mut used_ids: HashSet<i64> = out.iter().map(|p| p.player.id).collect();
    let mut next_id = used_ids.iter().max().copied().unwrap_or(0) + 1;
    let mut assignments: HashMap<i64, (Option<usize>, i64)> = HashMap::new();
    for remote_player in remote {
        let key = player_key(&remote_player.player);
        let position = positions.get(&key).copied().or_else(|| {
            out.iter().position(|candidate| {
                candidate
                    .player
                    .name
                    .eq_ignore_ascii_case(&remote_player.player.name)
            })
        });
        let target_id = if let Some(position) = position {
            out[position].player.id
        } else {
            while used_ids.contains(&next_id) {
                next_id += 1;
            }
            used_ids.insert(next_id);
            next_id
        };
        assignments.insert(remote_player.player.id, (position, target_id));
    }

    let remap_games = |games: &[GameRecord]| -> Vec<GameRecord> {
        games
            .iter()
            .map(|game| {
                let mut copy = game.clone();
                if copy.opponent_id >= 0 && remote_ids.contains(&copy.opponent_id) {
                    if let Some((_, target_id)) = assignments.get(&copy.opponent_id) {
                        copy.opponent_id = *target_id;
                    }
                }
                copy
            })
            .collect()
    };

    for remote_player in remote {
        let key = player_key(&remote_player.player);
        let remapped_games = remap_games(&remote_player.games);
        let (position, target_id) = assignments
            .get(&remote_player.player.id)
            .copied()
            .unwrap_or((None, remote_player.player.id));
        if let Some(position) = position {
            let target = &mut out[position];
            let mut games: BTreeMap<(u32, i64, String), GameRecord> = target
                .games
                .iter()
                .cloned()
                .map(|game| (game_key(&game), game))
                .collect();
            for remote_game in &remapped_games {
                let key = game_key(remote_game);
                games
                    .entry(key)
                    .and_modify(|local_game| *local_game = merge_game(local_game, remote_game))
                    .or_insert_with(|| remote_game.clone());
            }
            target.games = games.into_values().collect();
            target.games.sort_by_key(|game| game.round);
            target.points = target.games.iter().map(|game| game.points).sum();
            // Fill missing identity/admin metadata without overwriting local edits.
            macro_rules! fill {
                ($field:ident) => {
                    if target.player.$field.is_none() {
                        target.player.$field = remote_player.player.$field.clone();
                    }
                };
            }
            fill!(title);
            fill!(rating);
            fill!(fide_id);
            fill!(federation);
            fill!(sex);
            fill!(birth_date);
            fill!(club);
            fill!(national_id);
            fill!(chess_results_uid);
            macro_rules! fill_admin {
                ($field:ident) => {
                    if target.player.admin.$field.is_none() {
                        target.player.admin.$field = remote_player.player.admin.$field.clone();
                    }
                };
            }
            fill_admin!(family_name);
            fill_admin!(given_name);
            fill_admin!(short_name);
            fill_admin!(national_rating);
            fill_admin!(k_factor);
            fill_admin!(player_type);
            fill_admin!(club_number);
            fill_admin!(club_name);
            fill_admin!(board_number);
            fill_admin!(team_number);
            fill_admin!(rank_correction);
            fill_admin!(additional_points);
            fill_admin!(pairing_order);
            fill_admin!(status);
            fill_admin!(source);
            target.player.admin.roster = merge_rosters(
                &target.player.admin.roster,
                &remote_player.player.admin.roster,
            );
        } else {
            let mut copy = remote_player.clone();
            copy.player.id = target_id;
            copy.games = remapped_games;
            copy.points = copy.games.iter().map(|game| game.points).sum();
            positions.insert(key, out.len());
            out.push(copy);
        }
    }
    out
}

/// Human-readable state differences for reviewing synchronization before merge.
pub fn diff_players(local: &[TournamentPlayer], remote: &[TournamentPlayer]) -> Vec<String> {
    let mut differences = Vec::new();
    let remote_keys: BTreeMap<String, &TournamentPlayer> =
        remote.iter().map(|p| (player_key(&p.player), p)).collect();
    let local_keys: BTreeMap<String, &TournamentPlayer> =
        local.iter().map(|p| (player_key(&p.player), p)).collect();
    for (key, remote_player) in &remote_keys {
        let Some(local_player) = local_keys.get(key) else {
            differences.push(format!("remote-only player: {}", remote_player.player.name));
            continue;
        };
        if (local_player.points - remote_player.points).abs() > 0.001 {
            differences.push(format!(
                "{}: points local {:.1}, remote {:.1}",
                local_player.player.name, local_player.points, remote_player.points
            ));
        }
        if local_player.games.len() != remote_player.games.len() {
            differences.push(format!(
                "{}: game count local {}, remote {}",
                local_player.player.name,
                local_player.games.len(),
                remote_player.games.len()
            ));
        }
    }
    for key in local_keys.keys() {
        if !remote_keys.contains_key(key) {
            differences.push(format!(
                "local-only player: {}",
                local_keys[key].player.name
            ));
        }
    }
    differences
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Color, Format, GameResultKind, Player, TeamPlayer};

    fn tp(id: i64) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: format!("P{id}"),
                seed: Some(id),
                ..Default::default()
            },
            points: 0.0,
            games: vec![],
        }
    }

    #[test]
    fn package_round_trip_and_merge() {
        let meta = TournamentMeta::new("Test", Format::Swiss, 1);
        let mut remote = tp(1);
        remote.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "P2".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: Some("1. e4".into()),
            board_games: Vec::new(),
        });
        let encoded = encode_package(&meta, &[remote.clone()]).unwrap();
        let decoded = decode_package(&encoded).unwrap();
        assert_eq!(decoded.players[0].games[0].moves.as_deref(), Some("1. e4"));
        let merged = merge_players(&[tp(1)], &decoded.players);
        assert_eq!(merged[0].points, 1.0);
    }

    #[test]
    fn merge_preserves_board_games_and_fills_missing_structured_roster() {
        let mut local = tp(1);
        local.player.admin.roster.push(TeamPlayer {
            id: "local-sub".into(),
            name: "Local Substitute".into(),
            board_number: Some(2),
            ..Default::default()
        });
        let mut remote = tp(1);
        remote.player.admin.roster.push(TeamPlayer {
            id: "b1".into(),
            name: "Board One".into(),
            board_number: Some(1),
            ..Default::default()
        });
        remote.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Opponent".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: vec![crate::types::TeamBoardGame {
                board: 1,
                white_player_id: "b1".into(),
                black_player_id: "x1".into(),
                white_player_name: "Board One".into(),
                black_player_name: "Opponent One".into(),
                white_points: 1.0,
                black_points: 0.0,
                kind: GameResultKind::Played,
                moves: Some("1. d4".into()),
            }],
        });

        let merged = merge_players(&[local], &[remote]);
        assert_eq!(merged[0].player.admin.roster.len(), 2);
        assert_eq!(merged[0].player.admin.roster[0].id, "b1");
        assert_eq!(merged[0].player.admin.roster[1].id, "local-sub");
        assert_eq!(merged[0].games[0].board_games.len(), 1);
        assert_eq!(
            merged[0].games[0].board_games[0].moves.as_deref(),
            Some("1. d4")
        );
    }

    #[test]
    fn merge_combines_partial_board_sheets_without_overriding_local_corrections() {
        let board_game = |board: u32,
                          white_id: &str,
                          black_id: &str,
                          white_points: f64,
                          black_points: f64,
                          moves: Option<&str>| {
            crate::types::TeamBoardGame {
                board,
                white_player_id: white_id.into(),
                black_player_id: black_id.into(),
                white_player_name: String::new(),
                black_player_name: String::new(),
                white_points,
                black_points,
                kind: GameResultKind::Played,
                moves: moves.map(str::to_string),
            }
        };
        let game = |boards| GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Opponent".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: boards,
        };
        let mut local = tp(1);
        local
            .games
            .push(game(vec![board_game(1, "", "", 0.5, 0.5, None)]));
        let mut remote = tp(1);
        remote.games.push(game(vec![
            board_game(1, "a1", "b1", 1.0, 0.0, Some("1. e4 e5")),
            board_game(2, "b2", "a2", 0.0, 1.0, None),
        ]));

        let merged = merge_players(&[local], &[remote]);
        let boards = &merged[0].games[0].board_games;
        assert_eq!(boards.len(), 2);
        assert_eq!(boards[0].white_points, 0.5);
        assert_eq!(boards[0].black_points, 0.5);
        assert_eq!(boards[0].white_player_id, "a1");
        assert_eq!(boards[0].black_player_id, "b1");
        assert_eq!(boards[0].moves.as_deref(), Some("1. e4 e5"));
        assert_eq!(boards[1].board, 2);
        assert_eq!(boards[1].white_player_id, "b2");
    }

    #[test]
    fn merge_remaps_remote_player_ids_in_game_references() {
        let mut local_a = tp(10);
        local_a.player.name = "Alice".into();
        let mut local_b = tp(20);
        local_b.player.name = "Bob".into();

        let mut remote_a = tp(1);
        remote_a.player.name = "Alice".into();
        remote_a.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Bob".into(),
            color: Color::White,
            points: 1.0,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let mut remote_b = tp(2);
        remote_b.player.name = "Bob".into();
        let mut remote_c = tp(3);
        remote_c.player.name = "Carol".into();
        remote_c.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Bob".into(),
            color: Color::White,
            points: 0.5,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });

        let merged = merge_players(&[local_a, local_b], &[remote_a, remote_b, remote_c]);
        let alice = merged.iter().find(|p| p.player.name == "Alice").unwrap();
        let carol = merged.iter().find(|p| p.player.name == "Carol").unwrap();
        assert_eq!(alice.games[0].opponent_id, 20);
        assert_eq!(carol.games[0].opponent_id, 20);
        assert!(!merged.iter().any(|p| p.player.id == 3));
    }
}
