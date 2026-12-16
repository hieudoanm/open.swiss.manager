//! Offline tournament-state packages and deterministic synchronization.
//!
//! The package is deliberately implementation-neutral JSON: it contains the
//! tournament metadata plus complete player records and game histories. It can
//! be emailed, archived, inspected, or transferred between CLI/desktop copies
//! without requiring chess-results.com or another live service.

use crate::report::TournamentMeta;
use crate::types::{GameRecord, TournamentPlayer};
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
    use crate::types::{Color, Format, GameResultKind, Player};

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
        });
        let encoded = encode_package(&meta, &[remote.clone()]).unwrap();
        let decoded = decode_package(&encoded).unwrap();
        assert_eq!(decoded.players[0].games[0].moves.as_deref(), Some("1. e4"));
        let merged = merge_players(&[tp(1)], &decoded.players);
        assert_eq!(merged[0].points, 1.0);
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
        });

        let merged = merge_players(&[local_a, local_b], &[remote_a, remote_b, remote_c]);
        let alice = merged.iter().find(|p| p.player.name == "Alice").unwrap();
        let carol = merged.iter().find(|p| p.player.name == "Carol").unwrap();
        assert_eq!(alice.games[0].opponent_id, 20);
        assert_eq!(carol.games[0].opponent_id, 20);
        assert!(!merged.iter().any(|p| p.player.id == 3));
    }
}
