//! Identity-safe tournament-player refresh planning from rating-list entries.
//!
//! Matching is deliberately staged and conservative: FIDE id, national id,
//! chess-results UID, then exact normalized identity. A weak name match is
//! never allowed to disambiguate a stronger conflicting identifier silently.

use crate::types::{Player, RatingListEntry};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingMatchKind {
    FideId,
    NationalId,
    ChessResultsUid,
    ExactIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingRefreshStatus {
    Updated,
    Unchanged,
    Ambiguous,
    Unmatched,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingFieldChange {
    pub field: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatingRefreshRow {
    pub player_key: String,
    pub player_name: String,
    pub status: RatingRefreshStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_kind: Option<RatingMatchKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_entry_name: Option<String>,
    #[serde(default)]
    pub changes: Vec<RatingFieldChange>,
    /// Identifier conflicts preserved rather than overwritten. Applying the
    /// preview with overwrite_identifiers=true turns these into ordinary
    /// changes only after the arbiter has reviewed them.
    #[serde(default)]
    pub conflicts: Vec<RatingFieldChange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_player: Option<Player>,
    #[serde(default)]
    pub candidate_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RatingRefreshSummary {
    pub updated: usize,
    pub unchanged: usize,
    pub ambiguous: usize,
    pub unmatched: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RatingRefreshReport {
    pub summary: RatingRefreshSummary,
    pub rows: Vec<RatingRefreshRow>,
}

/// Locale-independent token-sort identity key. The desktop implementation
/// additionally removes Unicode combining marks; ASCII tournament data, which
/// accounts for the federation interchange formats currently supported, is
/// exactly equivalent. Ambiguities are always safer than forced matches.
pub fn rating_identity_key(input: &str) -> String {
    let mut normalized = String::new();
    let mut last_space = true;
    for ch in input.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() {
            normalized.push(ch);
            last_space = false;
        } else if !last_space {
            normalized.push(' ');
            last_space = true;
        }
    }
    let mut tokens = normalized
        .split_whitespace()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    tokens.sort();
    tokens.join(" ")
}

fn normalized_id(input: &str) -> String {
    input.trim().to_ascii_lowercase()
}

fn identity_key(entry: &RatingListEntry) -> String {
    if let Some(id) = entry.fide_id {
        return format!("fide:{id}");
    }
    if let Some(id) = entry
        .national_id
        .as_deref()
        .filter(|id| !id.trim().is_empty())
    {
        return format!("nat:{}", normalized_id(id));
    }
    if let Some(id) = entry.chess_results_uid {
        return format!("cr:{id}");
    }
    format!(
        "name:{}|{}|{}",
        rating_identity_key(&entry.name),
        entry.birth_date.as_deref().unwrap_or(""),
        entry.federation.as_deref().unwrap_or("")
    )
}

fn dedupe_entries<'a>(
    entries: impl IntoIterator<Item = &'a RatingListEntry>,
) -> Vec<&'a RatingListEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for entry in entries {
        if seen.insert(identity_key(entry)) {
            out.push(entry);
        }
    }
    out
}

/// Resolve the staged match for one player among candidates already known to
/// share at least one exact identifier/name key. Multiple distinct candidate
/// identities are ambiguous rather than arbitrarily ordered.
pub fn staged_rating_match<'a>(
    player: &Player,
    candidates: &'a [RatingListEntry],
) -> (Option<RatingMatchKind>, Vec<&'a RatingListEntry>) {
    if let Some(fide_id) = player.fide_id {
        let matches = dedupe_entries(
            candidates
                .iter()
                .filter(|entry| entry.fide_id == Some(fide_id)),
        );
        if !matches.is_empty() {
            return (Some(RatingMatchKind::FideId), matches);
        }
    }
    if let Some(national_id) = player
        .national_id
        .as_deref()
        .filter(|id| !id.trim().is_empty())
    {
        let wanted = normalized_id(national_id);
        let matches = dedupe_entries(candidates.iter().filter(|entry| {
            entry
                .national_id
                .as_deref()
                .is_some_and(|id| normalized_id(id) == wanted)
        }));
        if !matches.is_empty() {
            return (Some(RatingMatchKind::NationalId), matches);
        }
    }
    if let Some(uid) = player.chess_results_uid {
        let matches = dedupe_entries(
            candidates
                .iter()
                .filter(|entry| entry.chess_results_uid == Some(uid)),
        );
        if !matches.is_empty() {
            return (Some(RatingMatchKind::ChessResultsUid), matches);
        }
    }
    let wanted = rating_identity_key(&player.name);
    let matches = dedupe_entries(
        candidates
            .iter()
            .filter(|entry| !wanted.is_empty() && rating_identity_key(&entry.name) == wanted),
    );
    if !matches.is_empty() {
        return (Some(RatingMatchKind::ExactIdentity), matches);
    }
    (None, Vec::new())
}

fn display_option<T: ToString>(value: &Option<T>) -> Option<String> {
    value.as_ref().map(ToString::to_string)
}

fn change(field: &str, before: Option<String>, after: Option<String>) -> RatingFieldChange {
    RatingFieldChange {
        field: field.to_string(),
        before,
        after,
    }
}

fn apply_text(
    player: &mut Player,
    changes: &mut Vec<RatingFieldChange>,
    field: &str,
    current: Option<String>,
    incoming: Option<String>,
    assign: impl FnOnce(&mut Player, Option<String>),
) {
    if incoming.is_none() || current == incoming {
        return;
    }
    changes.push(change(field, current, incoming.clone()));
    assign(player, incoming);
}

fn apply_number<T: Copy + ToString + PartialEq>(
    changes: &mut Vec<RatingFieldChange>,
    field: &str,
    current: Option<T>,
    incoming: Option<T>,
    mut assign: impl FnMut(Option<T>),
) {
    if incoming.is_none() || current == incoming {
        return;
    }
    changes.push(change(
        field,
        display_option(&current),
        display_option(&incoming),
    ));
    assign(incoming);
}

fn apply_identifier<T: Copy + ToString + PartialEq>(
    changes: &mut Vec<RatingFieldChange>,
    conflicts: &mut Vec<RatingFieldChange>,
    overwrite_identifiers: bool,
    field: &str,
    current: Option<T>,
    incoming: Option<T>,
    mut assign: impl FnMut(Option<T>),
) {
    if incoming.is_none() || current == incoming {
        return;
    }
    let item = change(field, display_option(&current), display_option(&incoming));
    if current.is_some() && !overwrite_identifiers {
        conflicts.push(item);
    } else {
        changes.push(item);
        assign(incoming);
    }
}

fn apply_identifier_text(
    changes: &mut Vec<RatingFieldChange>,
    conflicts: &mut Vec<RatingFieldChange>,
    overwrite_identifiers: bool,
    field: &str,
    current: Option<String>,
    incoming: Option<String>,
    assign: impl FnOnce(Option<String>),
) {
    if incoming.is_none() || current == incoming {
        return;
    }
    let item = change(field, current.clone(), incoming.clone());
    if current.is_some() && !overwrite_identifiers {
        conflicts.push(item);
    } else {
        changes.push(item);
        assign(incoming);
    }
}

/// Produce a reviewable refresh row for one player. Sparse source rows only
/// replace fields they actually contain. Existing non-empty FIDE/national/
/// chess-results identifiers are preserved as conflicts unless the caller has
/// explicitly enabled identifier overwrite after review.
pub fn plan_player_rating_refresh(
    player_key: impl Into<String>,
    player: &Player,
    candidates: &[RatingListEntry],
    overwrite_identifiers: bool,
) -> RatingRefreshRow {
    let player_key = player_key.into();
    let (kind, matches) = staged_rating_match(player, candidates);
    let Some(kind) = kind else {
        return RatingRefreshRow {
            player_key,
            player_name: player.name.clone(),
            status: RatingRefreshStatus::Unmatched,
            match_kind: None,
            matched_entry_name: None,
            changes: Vec::new(),
            conflicts: Vec::new(),
            updated_player: None,
            candidate_count: 0,
        };
    };
    if matches.len() != 1 {
        return RatingRefreshRow {
            player_key,
            player_name: player.name.clone(),
            status: RatingRefreshStatus::Ambiguous,
            match_kind: Some(kind),
            matched_entry_name: None,
            changes: Vec::new(),
            conflicts: Vec::new(),
            updated_player: None,
            candidate_count: matches.len(),
        };
    }

    let entry = matches[0];
    let mut updated = player.clone();
    let mut changes = Vec::new();
    let mut conflicts = Vec::new();

    apply_identifier(
        &mut changes,
        &mut conflicts,
        overwrite_identifiers,
        "fide_id",
        player.fide_id,
        entry.fide_id,
        |value| updated.fide_id = value,
    );
    let current_national = player.national_id.clone();
    let incoming_national = entry.national_id.clone();
    apply_identifier_text(
        &mut changes,
        &mut conflicts,
        overwrite_identifiers,
        "national_id",
        current_national,
        incoming_national,
        |value| updated.national_id = value,
    );
    apply_identifier(
        &mut changes,
        &mut conflicts,
        overwrite_identifiers,
        "chess_results_uid",
        player.chess_results_uid,
        entry.chess_results_uid,
        |value| updated.chess_results_uid = value,
    );

    apply_text(
        &mut updated,
        &mut changes,
        "name",
        Some(player.name.clone()),
        Some(entry.name.clone()).filter(|value| !value.is_empty()),
        |player, value| {
            if let Some(value) = value {
                player.name = value;
            }
        },
    );
    apply_text(
        &mut updated,
        &mut changes,
        "title",
        player.title.clone(),
        entry.title.clone(),
        |player, value| player.title = value,
    );
    apply_number(
        &mut changes,
        "rating",
        player.rating,
        entry.rating,
        |value| updated.rating = value,
    );
    apply_text(
        &mut updated,
        &mut changes,
        "federation",
        player.federation.clone(),
        entry.federation.clone(),
        |player, value| player.federation = value,
    );
    apply_text(
        &mut updated,
        &mut changes,
        "sex",
        player.sex.clone(),
        entry.sex.clone(),
        |player, value| player.sex = value,
    );
    apply_text(
        &mut updated,
        &mut changes,
        "birth_date",
        player.birth_date.clone(),
        entry.birth_date.clone(),
        |player, value| player.birth_date = value,
    );
    apply_text(
        &mut updated,
        &mut changes,
        "club",
        player.club.clone(),
        entry.club.clone(),
        |player, value| player.club = value,
    );

    macro_rules! admin_text {
        ($field:ident, $name:literal) => {{
            let current = player.admin.$field.clone();
            let incoming = entry.admin.$field.clone();
            if incoming.is_some() && current != incoming {
                changes.push(change($name, current, incoming.clone()));
                updated.admin.$field = incoming;
            }
        }};
    }
    admin_text!(family_name, "family_name");
    admin_text!(given_name, "given_name");
    admin_text!(short_name, "short_name");
    admin_text!(player_type, "player_type");
    admin_text!(club_number, "club_number");
    admin_text!(club_name, "club_name");
    admin_text!(region, "region");
    admin_text!(source, "source");

    if entry.admin.national_rating.is_some()
        && player.admin.national_rating != entry.admin.national_rating
    {
        changes.push(change(
            "national_rating",
            display_option(&player.admin.national_rating),
            display_option(&entry.admin.national_rating),
        ));
        updated.admin.national_rating = entry.admin.national_rating;
    }
    if entry.admin.k_factor.is_some() && player.admin.k_factor != entry.admin.k_factor {
        changes.push(change(
            "k_factor",
            display_option(&player.admin.k_factor),
            display_option(&entry.admin.k_factor),
        ));
        updated.admin.k_factor = entry.admin.k_factor;
    }

    let status = if changes.is_empty() {
        RatingRefreshStatus::Unchanged
    } else {
        RatingRefreshStatus::Updated
    };
    RatingRefreshRow {
        player_key,
        player_name: player.name.clone(),
        status,
        match_kind: Some(kind),
        matched_entry_name: Some(entry.name.clone()),
        changes,
        conflicts,
        updated_player: Some(updated),
        candidate_count: 1,
    }
}

fn push_index(map: &mut HashMap<String, Vec<usize>>, key: String, index: usize) {
    if !key.is_empty() {
        map.entry(key).or_default().push(index);
    }
}

/// Plan a complete tournament refresh with indexed exact-key lookup. The
/// candidates passed to each row remain bounded even for very large lists.
pub fn plan_rating_refresh(
    players: &[(String, Player)],
    entries: &[RatingListEntry],
    overwrite_identifiers: bool,
) -> RatingRefreshReport {
    let mut fide = HashMap::<i64, Vec<usize>>::new();
    let mut national = HashMap::<String, Vec<usize>>::new();
    let mut chess_results = HashMap::<i64, Vec<usize>>::new();
    let mut names = HashMap::<String, Vec<usize>>::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(id) = entry.fide_id {
            fide.entry(id).or_default().push(index);
        }
        if let Some(id) = entry.national_id.as_deref() {
            push_index(&mut national, normalized_id(id), index);
        }
        if let Some(id) = entry.chess_results_uid {
            chess_results.entry(id).or_default().push(index);
        }
        push_index(&mut names, rating_identity_key(&entry.name), index);
    }

    let mut rows = Vec::new();
    let mut summary = RatingRefreshSummary::default();
    for (key, player) in players {
        let mut candidate_indices = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |indices: Option<&Vec<usize>>| {
            if let Some(indices) = indices {
                for index in indices {
                    if seen.insert(*index) {
                        candidate_indices.push(*index);
                    }
                }
            }
        };
        add(player.fide_id.and_then(|id| fide.get(&id)));
        add(player
            .national_id
            .as_deref()
            .and_then(|id| national.get(&normalized_id(id))));
        add(player
            .chess_results_uid
            .and_then(|id| chess_results.get(&id)));
        add(names.get(&rating_identity_key(&player.name)));
        let candidates = candidate_indices
            .iter()
            .map(|index| entries[*index].clone())
            .collect::<Vec<_>>();
        let row =
            plan_player_rating_refresh(key.clone(), player, &candidates, overwrite_identifiers);
        match row.status {
            RatingRefreshStatus::Updated => summary.updated += 1,
            RatingRefreshStatus::Unchanged => summary.unchanged += 1,
            RatingRefreshStatus::Ambiguous => summary.ambiguous += 1,
            RatingRefreshStatus::Unmatched => summary.unmatched += 1,
        }
        rows.push(row);
    }
    RatingRefreshReport { summary, rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, fide: i64, rating: i64) -> RatingListEntry {
        RatingListEntry {
            name: name.to_string(),
            fide_id: Some(fide),
            rating: Some(rating),
            ..Default::default()
        }
    }

    #[test]
    fn match_precedence_is_fide_then_national_then_uid_then_identity() {
        let player = Player {
            name: "Alice Example".to_string(),
            fide_id: Some(1),
            national_id: Some("N1".to_string()),
            chess_results_uid: Some(7),
            ..Default::default()
        };
        let candidates = vec![
            entry("Wrong Name", 1, 2000),
            RatingListEntry {
                name: "Alice Example".to_string(),
                national_id: Some("N1".to_string()),
                chess_results_uid: Some(7),
                ..Default::default()
            },
        ];
        let row = plan_player_rating_refresh("p", &player, &candidates, false);
        assert_eq!(row.match_kind, Some(RatingMatchKind::FideId));
        assert_eq!(row.matched_entry_name.as_deref(), Some("Wrong Name"));
    }

    #[test]
    fn duplicate_same_identity_is_not_ambiguous_but_distinct_names_are() {
        let player = Player {
            name: "Alice Example".to_string(),
            ..Default::default()
        };
        let duplicate = vec![
            entry("Alice Example", 1, 2000),
            entry("Alice Example", 1, 2000),
        ];
        let row = plan_player_rating_refresh("p", &player, &duplicate, false);
        assert_eq!(row.status, RatingRefreshStatus::Updated);

        let ambiguous = vec![
            entry("Alice Example", 1, 2000),
            entry("Alice Example", 2, 2000),
        ];
        let row = plan_player_rating_refresh("p", &player, &ambiguous, false);
        assert_eq!(row.status, RatingRefreshStatus::Ambiguous);
    }

    #[test]
    fn conflicting_identifiers_are_preserved_unless_explicitly_overwritten() {
        let player = Player {
            name: "Alice Example".to_string(),
            national_id: Some("MANUAL".to_string()),
            ..Default::default()
        };
        let candidates = vec![RatingListEntry {
            name: "Alice Example".to_string(),
            national_id: Some("NEW".to_string()),
            rating: Some(2100),
            ..Default::default()
        }];
        let row = plan_player_rating_refresh("p", &player, &candidates, false);
        assert_eq!(row.conflicts.len(), 1);
        assert_eq!(
            row.updated_player.as_ref().unwrap().national_id.as_deref(),
            Some("MANUAL")
        );
        assert_eq!(row.updated_player.as_ref().unwrap().rating, Some(2100));

        let row = plan_player_rating_refresh("p", &player, &candidates, true);
        assert!(row.conflicts.is_empty());
        assert_eq!(
            row.updated_player.as_ref().unwrap().national_id.as_deref(),
            Some("NEW")
        );
    }
}
