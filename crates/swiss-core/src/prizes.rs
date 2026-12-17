//! Deterministic prize eligibility, tie-sharing, conflict-resolution, and
//! audit engine.
//!
//! The engine is deliberately explicit rather than trying to hide arbiter
//! decisions: every skipped, tied, ineligible, withheld, redistributed, or
//! awarded share is represented in the audit output.

use crate::admin::assign_player_types;
use crate::report::TournamentMeta;
use crate::tiebreak;
use crate::types::{
    MoneyPrize, Player, PrizeKind, PrizeManualAllocation, PrizeRedistribution, PrizeTiePolicy,
    RankingDisposition, RatingCategory, Standing, TournamentPlayer,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

const EPS: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrizeAllocationStatus {
    Awarded,
    Unassigned,
    Withheld,
}

impl PrizeAllocationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Awarded => "awarded",
            Self::Unassigned => "unassigned",
            Self::Withheld => "withheld",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrizeAuditOutcome {
    Awarded,
    Redistributed,
    Ineligible,
    AlreadyAwarded,
    NotSelected,
    TiedNotAwarded,
    ManualMissing,
    ManualIneligible,
    PrizeUnassigned,
    Withheld,
}

impl PrizeAuditOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Awarded => "awarded",
            Self::Redistributed => "redistributed",
            Self::Ineligible => "ineligible",
            Self::AlreadyAwarded => "already_awarded",
            Self::NotSelected => "not_selected",
            Self::TiedNotAwarded => "tied_not_awarded",
            Self::ManualMissing => "manual_missing",
            Self::ManualIneligible => "manual_ineligible",
            Self::PrizeUnassigned => "prize_unassigned",
            Self::Withheld => "withheld",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrizeAllocation {
    pub prize_indices: Vec<usize>,
    pub prize_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    pub kind: PrizeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_rank: Option<usize>,
    pub amount: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub award: Option<String>,
    pub status: PrizeAllocationStatus,
    pub reason: String,
    #[serde(default)]
    pub manual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrizeAuditEntry {
    pub prize_index: usize,
    pub prize_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_name: Option<String>,
    pub outcome: PrizeAuditOutcome,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrizeAllocationReport {
    pub allocations: Vec<PrizeAllocation>,
    pub audit: Vec<PrizeAuditEntry>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct PrizeUnit {
    indices: Vec<usize>,
    first_index: usize,
    priority: i64,
    series: Option<String>,
}

#[derive(Debug, Default)]
struct AwardEntry {
    amount: f64,
    manual: bool,
    reasons: Vec<String>,
}

type AwardMap = BTreeMap<usize, AwardEntry>;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}

fn normalized(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn list_contains(values: &[String], actual: Option<&str>) -> bool {
    actual.is_some_and(|actual| {
        let actual = normalized(actual);
        values.iter().any(|value| normalized(value) == actual)
    })
}

fn selected_rating(player: &Player, sorting: &str) -> Option<i64> {
    if sorting == "national" {
        player.admin.national_rating.or(player.rating)
    } else {
        player.rating.or(player.admin.national_rating)
    }
}

fn rating(player: &Player, sorting: &str) -> i64 {
    selected_rating(player, sorting).unwrap_or(0)
}

fn category_matches(player: &Player, category: &RatingCategory, sorting: &str) -> bool {
    let rating = rating(player, sorting);
    if category.min_rating.is_some_and(|min| rating < min)
        || category.max_rating.is_some_and(|max| rating > max)
    {
        return false;
    }
    if !category.types.is_empty() {
        let Some(kind) = player.admin.player_type.as_deref() else {
            return false;
        };
        return category
            .types
            .iter()
            .any(|expected| normalized(expected) == normalized(kind));
    }
    true
}

fn display_name(player: &Player) -> String {
    player
        .admin
        .short_name
        .as_deref()
        .unwrap_or(&player.name)
        .to_string()
}

fn target_place(prize: &MoneyPrize) -> usize {
    prize
        .eligibility
        .category_place
        .or(prize.place)
        .unwrap_or(1)
        .max(1)
}

fn add_award(
    awards: &mut AwardMap,
    player_index: usize,
    amount: f64,
    reason: impl Into<String>,
    manual: bool,
) {
    let entry = awards.entry(player_index).or_default();
    entry.amount += amount;
    entry.manual |= manual;
    let reason = reason.into();
    if !reason.is_empty() && !entry.reasons.contains(&reason) {
        entry.reasons.push(reason);
    }
}

struct Allocator<'a> {
    meta: &'a TournamentMeta,
    standings: Vec<Standing>,
    allocations: Vec<PrizeAllocation>,
    audit: Vec<PrizeAuditEntry>,
    warnings: Vec<String>,
    earned: HashMap<i64, String>,
}

impl<'a> Allocator<'a> {
    fn new(meta: &'a TournamentMeta, standings: Vec<Standing>) -> Self {
        Self {
            meta,
            standings,
            allocations: Vec::new(),
            audit: Vec::new(),
            warnings: Vec::new(),
            earned: HashMap::new(),
        }
    }

    fn prize(&self, unit: &PrizeUnit) -> &'a MoneyPrize {
        &self.meta.admin.money_prizes[unit.first_index]
    }

    fn unit_name(&self, unit: &PrizeUnit) -> String {
        unit.series
            .clone()
            .unwrap_or_else(|| self.meta.admin.money_prizes[unit.first_index].name.clone())
    }

    fn unit_one_per_player(&self, unit: &PrizeUnit) -> bool {
        self.prize(unit)
            .one_per_player
            .unwrap_or(self.meta.admin.prize_rules.one_prize_per_player)
    }

    fn redistribution(&self, unit: &PrizeUnit) -> PrizeRedistribution {
        self.prize(unit)
            .redistribution
            .unwrap_or(self.meta.admin.prize_rules.redistribution)
    }

    fn audit(
        &mut self,
        unit: &PrizeUnit,
        standing_index: Option<usize>,
        outcome: PrizeAuditOutcome,
        reason: impl Into<String>,
    ) {
        let prize = self.prize(unit);
        let player = standing_index.map(|index| &self.standings[index].player);
        self.audit.push(PrizeAuditEntry {
            prize_index: unit.first_index,
            prize_name: prize.name.clone(),
            player_id: player.map(|player| player.id),
            player_name: player.map(display_name),
            outcome,
            reason: reason.into(),
        });
    }

    fn blocked_by(&self, unit: &PrizeUnit, standing_index: usize) -> Option<String> {
        if !self.unit_one_per_player(unit) {
            return None;
        }
        self.earned
            .get(&self.standings[standing_index].player.id)
            .cloned()
    }

    fn push_unassigned(
        &mut self,
        unit: &PrizeUnit,
        amount: f64,
        status: PrizeAllocationStatus,
        reason: impl Into<String>,
    ) {
        let prize = self.prize(unit);
        let reason = reason.into();
        self.allocations.push(PrizeAllocation {
            prize_indices: unit.indices.clone(),
            prize_name: self.unit_name(unit),
            series: unit.series.clone(),
            kind: prize.effective_kind(),
            player_id: None,
            player_name: None,
            final_rank: None,
            amount,
            currency: prize.currency.clone(),
            award: prize.award.clone(),
            status,
            reason: reason.clone(),
            manual: false,
        });
        self.audit(
            unit,
            None,
            if status == PrizeAllocationStatus::Withheld {
                PrizeAuditOutcome::Withheld
            } else {
                PrizeAuditOutcome::PrizeUnassigned
            },
            reason,
        );
    }

    fn eligibility_failures(&self, prize: &MoneyPrize, standing: &Standing) -> Vec<String> {
        let player = &standing.player;
        let mut failures = Vec::new();
        if standing.ranking_disposition == Some(RankingDisposition::UnrankedWithdrawn) {
            failures.push("player is an unranked round-robin withdrawal".to_string());
        }

        let eligibility = &prize.eligibility;
        if !eligibility.overall_places.is_empty()
            && !eligibility.overall_places.contains(&standing.rank)
        {
            failures.push(format!(
                "overall place {} is not in {:?}",
                standing.rank, eligibility.overall_places
            ));
        }
        if eligibility
            .min_overall_place
            .is_some_and(|min| standing.rank < min)
        {
            failures.push(format!(
                "overall place {} is above minimum eligible place {}",
                standing.rank,
                eligibility.min_overall_place.unwrap()
            ));
        }
        if eligibility
            .max_overall_place
            .is_some_and(|max| standing.rank > max)
        {
            failures.push(format!(
                "overall place {} is below maximum eligible place {}",
                standing.rank,
                eligibility.max_overall_place.unwrap()
            ));
        }

        if let Some(category_name) = eligibility
            .category
            .as_deref()
            .or(prize.category.as_deref())
        {
            match self
                .meta
                .admin
                .rating_categories
                .iter()
                .find(|category| category.name == category_name)
            {
                Some(category) => {
                    if !category_matches(player, category, &self.meta.admin.sorting) {
                        failures.push(format!(
                            "player does not satisfy rating category '{category_name}'"
                        ));
                    }
                }
                None => failures.push(format!("unknown rating category '{category_name}'")),
            }
        }

        let has_rating_constraint = eligibility.category.is_some()
            || prize.category.is_some()
            || eligibility.min_rating.is_some()
            || eligibility.max_rating.is_some();
        if has_rating_constraint
            && !eligibility.include_unrated
            && selected_rating(player, &self.meta.admin.sorting).is_none()
        {
            failures.push("player has no rating in the selected rating list".to_string());
        }
        let rating = rating(player, &self.meta.admin.sorting);
        if eligibility.min_rating.is_some_and(|min| rating < min) {
            failures.push(format!("rating {rating} is below the minimum"));
        }
        if eligibility.max_rating.is_some_and(|max| rating > max) {
            failures.push(format!("rating {rating} is above the maximum"));
        }
        if !eligibility.player_types.is_empty()
            && !list_contains(
                &eligibility.player_types,
                player.admin.player_type.as_deref(),
            )
        {
            failures.push("player type/age category is not eligible".to_string());
        }
        if !eligibility.sexes.is_empty()
            && !list_contains(&eligibility.sexes, player.sex.as_deref())
        {
            failures.push("sex category is not eligible".to_string());
        }
        if !eligibility.federations.is_empty()
            && !list_contains(&eligibility.federations, player.federation.as_deref())
        {
            failures.push("federation is not eligible".to_string());
        }
        if !eligibility.clubs.is_empty() {
            let club_matches = list_contains(&eligibility.clubs, player.club.as_deref())
                || list_contains(&eligibility.clubs, player.admin.club_name.as_deref());
            if !club_matches {
                failures.push("club is not eligible".to_string());
            }
        }
        if !eligibility.groups.is_empty()
            && !list_contains(&eligibility.groups, player.group.as_deref())
        {
            failures.push("tournament group is not eligible".to_string());
        }
        failures
    }

    fn eligible_candidates(&mut self, unit: &PrizeUnit) -> Vec<usize> {
        let prize = self.prize(unit).clone();
        let mut candidates = Vec::new();
        for index in 0..self.standings.len() {
            let failures = {
                let standing = &self.standings[index];
                self.eligibility_failures(&prize, standing)
            };
            if failures.is_empty() {
                candidates.push(index);
            } else {
                self.audit(
                    unit,
                    Some(index),
                    PrizeAuditOutcome::Ineligible,
                    failures.join("; "),
                );
            }
        }
        candidates
    }

    fn score_groups(candidates: &[usize], standings: &[Standing]) -> Vec<Vec<usize>> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for index in candidates.iter().copied() {
            let points = standings[index].points;
            if let Some(last) = groups.last_mut() {
                if close(standings[last[0]].points, points) {
                    last.push(index);
                    continue;
                }
            }
            groups.push(vec![index]);
        }
        groups
    }

    fn target_group(
        &self,
        prize: &MoneyPrize,
        candidates: &[usize],
    ) -> Option<(Vec<usize>, usize)> {
        let groups = Self::score_groups(candidates, &self.standings);
        let target_place = target_place(prize);
        let end_ordinal = groups
            .get(target_place - 1)
            .and_then(|group| group.last().copied())
            .and_then(|last| candidates.iter().position(|index| *index == last))
            .unwrap_or(0);
        groups
            .get(target_place - 1)
            .map(|group| (group.clone(), end_ordinal + 1))
    }

    fn next_eligible_after(
        &self,
        unit: &PrizeUnit,
        candidates: &[usize],
        start_ordinal: usize,
        awards: &AwardMap,
    ) -> Option<usize> {
        candidates
            .iter()
            .skip(start_ordinal)
            .copied()
            .find(|index| !awards.contains_key(index) && self.blocked_by(unit, *index).is_none())
    }

    #[allow(clippy::too_many_arguments)]
    fn withhold_or_redistribute(
        &mut self,
        unit: &PrizeUnit,
        candidates: &[usize],
        start_ordinal: usize,
        awards: &mut AwardMap,
        tied_recipients: &[usize],
        amount: f64,
        source: &str,
    ) {
        match self.redistribution(unit) {
            PrizeRedistribution::ShareAmongTied if !tied_recipients.is_empty() => {
                let share = amount / tied_recipients.len() as f64;
                for index in tied_recipients.iter().copied() {
                    add_award(
                        awards,
                        index,
                        share,
                        format!("redistributed share from {source}"),
                        false,
                    );
                    self.audit(
                        unit,
                        Some(index),
                        PrizeAuditOutcome::Redistributed,
                        format!("received part of unavailable share from {source}"),
                    );
                }
            }
            PrizeRedistribution::ShareAmongTied | PrizeRedistribution::NextEligible => {
                if let Some(index) =
                    self.next_eligible_after(unit, candidates, start_ordinal, awards)
                {
                    add_award(
                        awards,
                        index,
                        amount,
                        format!("redistributed from {source}"),
                        false,
                    );
                    self.audit(
                        unit,
                        Some(index),
                        PrizeAuditOutcome::Redistributed,
                        format!("next eligible recipient after {source}"),
                    );
                } else {
                    self.push_unassigned(
                        unit,
                        amount,
                        PrizeAllocationStatus::Unassigned,
                        format!("no next eligible recipient for unavailable share from {source}"),
                    );
                }
            }
            PrizeRedistribution::Unassigned => {
                self.push_unassigned(
                    unit,
                    amount,
                    PrizeAllocationStatus::Withheld,
                    format!("share from {source} withheld by redistribution policy"),
                );
            }
        }
    }

    fn resolve_player(&self, token: &str) -> Option<usize> {
        let token = token.trim();
        self.standings.iter().position(|standing| {
            normalized(&standing.player.name) == normalized(token)
                || standing
                    .player
                    .admin
                    .short_name
                    .as_deref()
                    .is_some_and(|name| normalized(name) == normalized(token))
                || standing
                    .player
                    .seed
                    .is_some_and(|seed| seed.to_string() == token)
                || standing.player.id.to_string() == token
        })
    }

    fn manual_specs(prize: &MoneyPrize) -> Vec<PrizeManualAllocation> {
        if !prize.manual_allocations.is_empty() {
            return prize.manual_allocations.clone();
        }
        prize
            .manual_winners
            .iter()
            .map(|player| PrizeManualAllocation {
                player: player.clone(),
                amount: None,
            })
            .collect()
    }

    fn allocate_manual(&mut self, unit: &PrizeUnit, candidates: &[usize], awards: &mut AwardMap) {
        let prize = self.prize(unit).clone();
        let specs = Self::manual_specs(&prize);
        if specs.is_empty() {
            self.push_unassigned(
                unit,
                prize.amount,
                PrizeAllocationStatus::Unassigned,
                "manual tie policy has no manual allocations",
            );
            return;
        }
        let specified: f64 = specs.iter().filter_map(|spec| spec.amount).sum();
        if specified > prize.amount + EPS && prize.effective_kind() == PrizeKind::Money {
            self.warnings.push(format!(
                "manual allocations for '{}' exceed the prize amount ({specified:.2} > {:.2})",
                prize.name, prize.amount
            ));
        }
        let unspecified = specs.iter().filter(|spec| spec.amount.is_none()).count();
        let unspecified_share = if unspecified > 0 {
            ((prize.amount - specified).max(0.0)) / unspecified as f64
        } else {
            0.0
        };
        if unspecified == 0 && specified + EPS < prize.amount {
            let remainder = prize.amount - specified;
            self.warnings.push(format!(
                "manual allocations for '{}' leave {:.2} unallocated",
                prize.name, remainder
            ));
            self.push_unassigned(
                unit,
                remainder,
                PrizeAllocationStatus::Unassigned,
                "manual allocations do not use the complete prize amount",
            );
        }

        // Resolve and apply valid manual rows first. This prevents automatic
        // redistribution caused by an earlier invalid row from consuming a
        // player who is explicitly named by a later valid manual row.
        let resolved: Vec<(PrizeManualAllocation, f64, Option<usize>)> = specs
            .into_iter()
            .map(|spec| {
                let amount = spec.amount.unwrap_or(unspecified_share);
                let index = self.resolve_player(&spec.player);
                (spec, amount, index)
            })
            .collect();
        let mut manually_awarded = HashSet::new();
        for (_spec, amount, index) in &resolved {
            let Some(index) = index.map(|index| index) else {
                continue;
            };
            if self
                .eligibility_failures(&prize, &self.standings[index])
                .is_empty()
                && self.blocked_by(unit, index).is_none()
            {
                add_award(
                    awards,
                    index,
                    *amount,
                    "manual arbiter allocation".to_string(),
                    true,
                );
                manually_awarded.insert(index);
            }
        }

        for (spec, amount, index) in resolved {
            let Some(index) = index else {
                self.audit(
                    unit,
                    None,
                    PrizeAuditOutcome::ManualMissing,
                    format!("manual player '{}' was not found", spec.player),
                );
                self.withhold_or_redistribute(
                    unit,
                    candidates,
                    0,
                    awards,
                    &[],
                    amount,
                    &format!("missing manual allocation to {}", spec.player),
                );
                continue;
            };
            if manually_awarded.contains(&index) {
                continue;
            }
            let failures = self.eligibility_failures(&prize, &self.standings[index]);
            let start_ordinal = candidates
                .iter()
                .position(|candidate| *candidate == index)
                .map(|position| position + 1)
                .unwrap_or(0);
            if !failures.is_empty() {
                self.audit(
                    unit,
                    Some(index),
                    PrizeAuditOutcome::ManualIneligible,
                    failures.join("; "),
                );
                self.withhold_or_redistribute(
                    unit,
                    candidates,
                    start_ordinal,
                    awards,
                    &[],
                    amount,
                    &format!("ineligible manual allocation to {}", spec.player),
                );
                continue;
            }
            if let Some(existing) = self.blocked_by(unit, index) {
                self.audit(
                    unit,
                    Some(index),
                    PrizeAuditOutcome::AlreadyAwarded,
                    format!("already awarded higher-priority prize '{existing}'"),
                );
                self.withhold_or_redistribute(
                    unit,
                    candidates,
                    start_ordinal,
                    awards,
                    &[],
                    amount,
                    &display_name(&self.standings[index].player),
                );
            }
        }
    }

    fn allocate_single(&mut self, unit: &PrizeUnit) {
        let prize = self.prize(unit).clone();
        let candidates = self.eligible_candidates(unit);
        if candidates.is_empty() {
            self.push_unassigned(
                unit,
                prize.amount,
                PrizeAllocationStatus::Unassigned,
                "no eligible participants",
            );
            return;
        }
        let mut audited = HashSet::new();
        let policy = prize.effective_tie_policy();
        if prize.tie_policy.is_none()
            && prize
                .ties
                .as_deref()
                .is_some_and(|ties| PrizeTiePolicy::parse(ties).is_none())
        {
            self.warnings.push(format!(
                "prize '{}' has unknown legacy tie policy '{}'; using share_equally",
                prize.name,
                prize.ties.as_deref().unwrap_or_default()
            ));
        }
        if policy == PrizeTiePolicy::ShareAdjacentPlaces && unit.series.is_none() {
            self.warnings.push(format!(
                "prize '{}' uses share_adjacent_places without a series; treating it as share_equally",
                prize.name
            ));
        }

        let mut awards = AwardMap::new();

        if policy == PrizeTiePolicy::Manual {
            self.allocate_manual(unit, &candidates, &mut awards);
        } else if let Some((target, target_end)) = self.target_group(&prize, &candidates) {
            match policy {
                PrizeTiePolicy::ShareEqually | PrizeTiePolicy::ShareAdjacentPlaces => {
                    let active: Vec<usize> = target
                        .iter()
                        .copied()
                        .filter(|index| self.blocked_by(unit, *index).is_none())
                        .collect();
                    if self.redistribution(unit) == PrizeRedistribution::ShareAmongTied
                        && !active.is_empty()
                    {
                        let share = prize.amount / active.len() as f64;
                        for index in active.iter().copied() {
                            let reason = if active.len() > 1 {
                                "shared tied prize"
                            } else {
                                "awarded to the eligible prize-place participant"
                            };
                            add_award(&mut awards, index, share, reason, false);
                            audited.insert(index);
                        }
                        for index in target
                            .iter()
                            .copied()
                            .filter(|index| !active.contains(index))
                        {
                            self.audit(
                                unit,
                                Some(index),
                                PrizeAuditOutcome::AlreadyAwarded,
                                "tied player already has a higher-priority prize; share divided among remaining tied recipients",
                            );
                            audited.insert(index);
                        }
                    } else {
                        let share = prize.amount / target.len() as f64;
                        for index in target.iter().copied() {
                            if let Some(existing) = self.blocked_by(unit, index) {
                                self.audit(
                                    unit,
                                    Some(index),
                                    PrizeAuditOutcome::AlreadyAwarded,
                                    format!("already awarded higher-priority prize '{existing}'"),
                                );
                                audited.insert(index);
                                self.withhold_or_redistribute(
                                    unit,
                                    &candidates,
                                    target_end,
                                    &mut awards,
                                    &active,
                                    share,
                                    &display_name(&self.standings[index].player),
                                );
                            } else {
                                let reason = if target.len() > 1 {
                                    "shared tied prize"
                                } else {
                                    "awarded to the eligible prize-place participant"
                                };
                                add_award(&mut awards, index, share, reason, false);
                                audited.insert(index);
                            }
                        }
                    }
                }
                PrizeTiePolicy::TiebreakOrder => {
                    let winner = target
                        .iter()
                        .copied()
                        .find(|index| self.blocked_by(unit, *index).is_none());
                    if let Some(winner) = winner {
                        add_award(
                            &mut awards,
                            winner,
                            prize.amount,
                            "best tied participant by final tie-break order",
                            false,
                        );
                        audited.insert(winner);
                        for index in target.iter().copied().filter(|index| *index != winner) {
                            if self.blocked_by(unit, index).is_some() {
                                self.audit(
                                    unit,
                                    Some(index),
                                    PrizeAuditOutcome::AlreadyAwarded,
                                    "tied player already has a higher-priority prize",
                                );
                            } else {
                                self.audit(
                                    unit,
                                    Some(index),
                                    PrizeAuditOutcome::TiedNotAwarded,
                                    "tied on score but ranked later by the final tie-break order",
                                );
                            }
                            audited.insert(index);
                        }
                    } else {
                        for index in target.iter().copied() {
                            self.audit(
                                unit,
                                Some(index),
                                PrizeAuditOutcome::AlreadyAwarded,
                                "all tied participants already have higher-priority prizes",
                            );
                            audited.insert(index);
                        }
                        self.withhold_or_redistribute(
                            unit,
                            &candidates,
                            target_end,
                            &mut awards,
                            &[],
                            prize.amount,
                            "the complete tied prize group",
                        );
                    }
                }
                PrizeTiePolicy::Manual => unreachable!("manual handled above"),
            }
        } else {
            self.push_unassigned(
                unit,
                prize.amount,
                PrizeAllocationStatus::Unassigned,
                "no eligible participant at the configured prize place",
            );
        }

        self.finish_unit(unit, candidates, awards, audited);
    }

    fn allocate_series(&mut self, unit: &PrizeUnit) {
        let first = self.prize(unit).clone();
        if unit.indices.len() > 1 {
            let reference = serde_json::to_string(&first.eligibility).unwrap_or_default();
            for index in unit.indices.iter().skip(1) {
                let other = &self.meta.admin.money_prizes[*index];
                if serde_json::to_string(&other.eligibility).unwrap_or_default() != reference
                    || other.category != first.category
                {
                    self.warnings.push(format!(
                        "prize series '{}' mixes different eligibility definitions; the first prize's eligibility is used for the whole series",
                        unit.series.clone().unwrap_or_default()
                    ));
                    break;
                }
            }
        }
        let candidates = self.eligible_candidates(unit);
        if candidates.is_empty() {
            self.push_unassigned(
                unit,
                unit.indices
                    .iter()
                    .map(|index| self.meta.admin.money_prizes[*index].amount)
                    .sum(),
                PrizeAllocationStatus::Unassigned,
                "no eligible participants for prize series",
            );
            return;
        }
        let mut awards = AwardMap::new();
        let mut audited = HashSet::new();
        let groups = Self::score_groups(&candidates, &self.standings);
        let ordinal: HashMap<usize, usize> = candidates
            .iter()
            .enumerate()
            .map(|(ordinal, index)| (*index, ordinal))
            .collect();
        let start_place = unit
            .indices
            .iter()
            .map(|index| target_place(&self.meta.admin.money_prizes[*index]))
            .min()
            .unwrap_or(1)
            .max(1);
        let series_groups: Vec<Vec<usize>> = groups
            .into_iter()
            .skip(start_place.saturating_sub(1))
            .collect();
        let mut slot = 0usize;
        let mut series_end_ordinal = 0usize;
        {
            let mut simulated_slot = 0usize;
            for group in &series_groups {
                if simulated_slot >= unit.indices.len() {
                    break;
                }
                let take = group.len().min(unit.indices.len() - simulated_slot);
                simulated_slot += take;
                series_end_ordinal = group
                    .iter()
                    .filter_map(|index| ordinal.get(index).copied())
                    .max()
                    .unwrap_or(0)
                    + 1;
            }
        }
        for group in series_groups {
            if slot >= unit.indices.len() {
                break;
            }
            let take = group.len().min(unit.indices.len() - slot);
            let slot_indices = &unit.indices[slot..slot + take];
            let pool: f64 = slot_indices
                .iter()
                .map(|index| self.meta.admin.money_prizes[*index].amount)
                .sum();
            slot += take;
            let active: Vec<usize> = group
                .iter()
                .copied()
                .filter(|index| self.blocked_by(unit, *index).is_none())
                .collect();
            if self.redistribution(unit) == PrizeRedistribution::ShareAmongTied
                && !active.is_empty()
            {
                let share = pool / active.len() as f64;
                for index in active.iter().copied() {
                    add_award(
                        &mut awards,
                        index,
                        share,
                        "adjacent-place prize pool shared equally",
                        false,
                    );
                    audited.insert(index);
                }
                for index in group
                    .iter()
                    .copied()
                    .filter(|index| !active.contains(index))
                {
                    self.audit(
                        unit,
                        Some(index),
                        PrizeAuditOutcome::AlreadyAwarded,
                        "tied player already has a higher-priority prize; series pool divided among remaining tied recipients",
                    );
                    audited.insert(index);
                }
            } else {
                let share = pool / group.len() as f64;
                for index in group.iter().copied() {
                    if self.blocked_by(unit, index).is_some() {
                        self.audit(
                            unit,
                            Some(index),
                            PrizeAuditOutcome::AlreadyAwarded,
                            "tied player already has a higher-priority prize",
                        );
                        audited.insert(index);
                        self.withhold_or_redistribute(
                            unit,
                            &candidates,
                            series_end_ordinal,
                            &mut awards,
                            &active,
                            share,
                            &display_name(&self.standings[index].player),
                        );
                    } else {
                        add_award(
                            &mut awards,
                            index,
                            share,
                            "adjacent-place prize pool shared equally",
                            false,
                        );
                        audited.insert(index);
                    }
                }
            }
        }
        for remaining in unit.indices.iter().skip(slot) {
            let prize = &self.meta.admin.money_prizes[*remaining];
            self.push_unassigned(
                unit,
                prize.amount,
                PrizeAllocationStatus::Unassigned,
                format!(
                    "no remaining eligible score group for series prize '{}'",
                    prize.name
                ),
            );
        }
        self.finish_unit(unit, candidates, awards, audited);
    }

    fn finish_unit(
        &mut self,
        unit: &PrizeUnit,
        candidates: Vec<usize>,
        awards: AwardMap,
        mut audited: HashSet<usize>,
    ) {
        let prize = self.prize(unit).clone();
        for (index, award) in awards.iter() {
            let player = &self.standings[*index].player;
            let reason = if award.reasons.is_empty() {
                "awarded".to_string()
            } else {
                award.reasons.join("; ")
            };
            self.allocations.push(PrizeAllocation {
                prize_indices: unit.indices.clone(),
                prize_name: self.unit_name(unit),
                series: unit.series.clone(),
                kind: prize.effective_kind(),
                player_id: Some(player.id),
                player_name: Some(display_name(player)),
                final_rank: Some(self.standings[*index].rank),
                amount: award.amount,
                currency: prize.currency.clone(),
                award: prize.award.clone(),
                status: PrizeAllocationStatus::Awarded,
                reason: reason.clone(),
                manual: award.manual,
            });
            self.audit(unit, Some(*index), PrizeAuditOutcome::Awarded, reason);
            audited.insert(*index);
        }
        for index in candidates {
            if !audited.contains(&index) {
                self.audit(
                    unit,
                    Some(index),
                    PrizeAuditOutcome::NotSelected,
                    "eligible but outside the selected prize place or manual allocation",
                );
            }
        }
        // Track every awarded unit, even when that unit itself permits repeat
        // prizes. A later prize that enforces one-prize-per-player still needs
        // to know that the participant has already received an award.
        let label = self.unit_name(unit);
        for index in awards.keys() {
            self.earned
                .insert(self.standings[*index].player.id, label.clone());
        }
    }
}

fn build_units(prizes: &[MoneyPrize]) -> Vec<PrizeUnit> {
    let mut units = Vec::new();
    let mut series: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, prize) in prizes.iter().enumerate() {
        if prize.effective_tie_policy() == PrizeTiePolicy::ShareAdjacentPlaces {
            if let Some(name) = prize
                .series
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                series.entry(name.to_string()).or_default().push(index);
                continue;
            }
        }
        units.push(PrizeUnit {
            indices: vec![index],
            first_index: index,
            priority: prize.priority.unwrap_or(i64::MAX),
            series: None,
        });
    }
    for (name, mut indices) in series {
        indices.sort_by_key(|index| {
            (
                target_place(&prizes[*index]),
                prizes[*index].priority.unwrap_or(i64::MAX),
                *index,
            )
        });
        let first_index = indices[0];
        let priority = indices
            .iter()
            .filter_map(|index| prizes[*index].priority)
            .min()
            .unwrap_or(i64::MAX);
        units.push(PrizeUnit {
            indices,
            first_index,
            priority,
            series: Some(name),
        });
    }
    units.sort_by_key(|unit| (unit.priority, unit.first_index));
    units
}

/// Allocate all configured prizes deterministically. Standings and tie-break
/// order are computed with the same tournament context as the administrative
/// ranking reports, so `tiebreak_order` follows the published final order.
pub fn allocate_prizes(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
) -> PrizeAllocationReport {
    let mut players = players.to_vec();
    assign_player_types(meta, &mut players);
    let current_round = players
        .iter()
        .flat_map(|player| player.games.iter().map(|game| game.round))
        .max()
        .unwrap_or(0);
    let standings = tiebreak::ordered_standings_with_context(
        &players,
        &meta.admin.tiebreaks,
        meta.tiebreak_context(current_round),
    );
    let mut allocator = Allocator::new(meta, standings);
    let currencies: HashSet<&str> = meta
        .admin
        .money_prizes
        .iter()
        .filter_map(|prize| prize.currency.as_deref().map(str::trim))
        .filter(|currency| !currency.is_empty())
        .collect();
    if currencies.len() > 1 {
        allocator.warnings.push(
            "prize configuration mixes multiple currencies; total awarded money is a numeric sum only"
                .to_string(),
        );
    }
    let mut named_series: BTreeMap<&str, Vec<&MoneyPrize>> = BTreeMap::new();
    for prize in &meta.admin.money_prizes {
        if let Some(series) = prize
            .series
            .as_deref()
            .map(str::trim)
            .filter(|series| !series.is_empty())
        {
            named_series.entry(series).or_default().push(prize);
        }
    }
    for (series, prizes) in named_series {
        if prizes.len() > 1
            && prizes
                .iter()
                .any(|prize| prize.effective_tie_policy() != PrizeTiePolicy::ShareAdjacentPlaces)
        {
            allocator.warnings.push(format!(
                "prize series '{series}' contains rows without share_adjacent_places; those rows are allocated independently"
            ));
        }
        let mut places: Vec<usize> = prizes.iter().map(|prize| target_place(prize)).collect();
        places.sort_unstable();
        if prizes.len() > 1 && places.windows(2).any(|pair| pair[0] == pair[1]) {
            allocator.warnings.push(format!(
                "prize series '{series}' contains duplicate or implicit target places; input order is used after explicit places"
            ));
        }
    }
    for prize in &meta.admin.money_prizes {
        if prize.effective_tie_policy() != PrizeTiePolicy::Manual
            && !Allocator::manual_specs(prize).is_empty()
        {
            allocator.warnings.push(format!(
                "prize '{}' contains manual allocations but its tie policy is not manual; those rows are ignored",
                prize.name
            ));
        }
    }
    for unit in build_units(&meta.admin.money_prizes) {
        if unit.series.is_some() && unit.indices.len() > 1 {
            allocator.allocate_series(&unit);
        } else {
            allocator.allocate_single(&unit);
        }
    }
    PrizeAllocationReport {
        allocations: allocator.allocations,
        audit: allocator.audit,
        warnings: allocator.warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        Color, Format, GameRecord, GameResultKind, PrizeEligibility, PrizeRules, TournamentPlayer,
    };

    fn player(id: i64, rating: i64) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                seed: Some(id),
                name: format!("Player {id}"),
                rating: Some(rating),
                ..Default::default()
            },
            points: 0.0,
            games: vec![],
        }
    }

    fn game(a: &mut TournamentPlayer, b: &mut TournamentPlayer, round: u32, ap: f64, bp: f64) {
        a.games.push(GameRecord {
            round,
            opponent_id: b.player.id,
            opponent_name: b.player.name.clone(),
            color: Color::White,
            points: ap,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        a.points += ap;
        b.games.push(GameRecord {
            round,
            opponent_id: a.player.id,
            opponent_name: a.player.name.clone(),
            color: Color::Black,
            points: bp,
            kind: GameResultKind::Played,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        b.points += bp;
    }

    fn meta() -> TournamentMeta {
        TournamentMeta::new("Prizes", Format::Swiss, 3)
    }

    fn prize(name: &str, amount: f64, place: usize) -> MoneyPrize {
        MoneyPrize {
            name: name.into(),
            amount,
            category: None,
            place: Some(place),
            ties: None,
            kind: PrizeKind::Money,
            award: None,
            currency: None,
            priority: None,
            series: None,
            tie_policy: None,
            eligibility: PrizeEligibility::default(),
            one_per_player: None,
            redistribution: None,
            manual_allocations: vec![],
            manual_winners: vec![],
        }
    }

    #[test]
    fn equal_sharing_splits_the_configured_score_group() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        let mut c = player(3, 1800);
        game(&mut a, &mut c, 1, 0.5, 0.5);
        game(&mut b, &mut c, 2, 0.5, 0.5);
        game(&mut a, &mut b, 3, 0.5, 0.5);
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize("First", 100.0, 1)];
        let report = allocate_prizes(&meta, &[a, b, c]);
        let awarded: Vec<_> = report
            .allocations
            .iter()
            .filter(|row| row.status == PrizeAllocationStatus::Awarded)
            .collect();
        assert_eq!(awarded.len(), 3);
        assert!((awarded[0].amount - 100.0 / 3.0).abs() < EPS);
    }

    #[test]
    fn adjacent_place_series_pools_occupied_places() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        let mut c = player(3, 1800);
        game(&mut a, &mut c, 1, 1.0, 0.0);
        game(&mut b, &mut c, 2, 1.0, 0.0);
        game(&mut a, &mut b, 3, 0.5, 0.5);
        let mut first = prize("First", 100.0, 1);
        first.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
        first.series = Some("overall".into());
        first.priority = Some(1);
        let mut second = prize("Second", 60.0, 2);
        second.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
        second.series = Some("overall".into());
        second.priority = Some(1);
        let mut meta = meta();
        meta.admin.money_prizes = vec![first, second];
        let report = allocate_prizes(&meta, &[a, b, c]);
        let awarded: Vec<_> = report
            .allocations
            .iter()
            .filter(|row| row.status == PrizeAllocationStatus::Awarded)
            .collect();
        assert_eq!(awarded.len(), 2);
        assert!((awarded[0].amount - 80.0).abs() < EPS);
        assert!((awarded[1].amount - 80.0).abs() < EPS);
    }

    #[test]
    fn series_honors_the_first_explicitly_configured_place() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        let mut c = player(3, 1800);
        game(&mut a, &mut b, 1, 1.0, 0.0);
        game(&mut a, &mut c, 2, 1.0, 0.0);
        game(&mut b, &mut c, 3, 1.0, 0.0);
        let mut second = prize("Second", 100.0, 2);
        second.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
        second.series = Some("minor overall".into());
        let mut third = prize("Third", 50.0, 3);
        third.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
        third.series = Some("minor overall".into());
        let mut meta = meta();
        meta.admin.money_prizes = vec![second, third];
        let report = allocate_prizes(&meta, &[a, b, c]);
        let awarded: Vec<_> = report
            .allocations
            .iter()
            .filter(|row| row.status == PrizeAllocationStatus::Awarded)
            .collect();
        assert_eq!(awarded.len(), 2);
        assert_eq!(awarded[0].player_id, Some(2));
        assert!((awarded[0].amount - 100.0).abs() < EPS);
        assert_eq!(awarded[1].player_id, Some(3));
        assert!((awarded[1].amount - 50.0).abs() < EPS);
    }

    #[test]
    fn one_prize_per_player_redistributes_lower_priority_award() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        game(&mut a, &mut b, 1, 1.0, 0.0);
        let mut overall = prize("Overall", 500.0, 1);
        overall.priority = Some(1);
        overall.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        let mut senior = prize("Senior", 100.0, 1);
        senior.priority = Some(2);
        senior.eligibility.player_types = vec!["S50".into()];
        let mut meta = meta();
        meta.admin.prize_rules = PrizeRules {
            one_prize_per_player: true,
            redistribution: PrizeRedistribution::NextEligible,
        };
        meta.admin.money_prizes = vec![overall, senior];
        let mut players = vec![a, b];
        for player in &mut players {
            player.player.admin.player_type = Some("S50".into());
        }
        let report = allocate_prizes(&meta, &players);
        let senior_rows: Vec<_> = report
            .allocations
            .iter()
            .filter(|row| row.prize_name == "Senior")
            .collect();
        assert_eq!(senior_rows.len(), 1);
        assert_eq!(senior_rows[0].player_id, Some(2));
        assert!(report.audit.iter().any(|row| {
            row.player_id == Some(1) && row.outcome == PrizeAuditOutcome::AlreadyAwarded
        }));
    }

    #[test]
    fn structured_eligibility_filters_type_sex_group_and_rating_with_audit() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1750);
        game(&mut a, &mut b, 1, 1.0, 0.0);
        a.player.sex = Some("M".into());
        a.player.group = Some("A".into());
        a.player.admin.player_type = Some("U20".into());
        b.player.sex = Some("F".into());
        b.player.group = Some("A".into());
        b.player.admin.player_type = Some("U20".into());
        let mut prize = prize("Best eligible", 100.0, 1);
        prize.eligibility.sexes = vec!["F".into()];
        prize.eligibility.groups = vec!["A".into()];
        prize.eligibility.player_types = vec!["U20".into()];
        prize.eligibility.max_rating = Some(1800);
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a, b]);
        assert_eq!(report.allocations[0].player_id, Some(2));
        assert!(report.audit.iter().any(|row| {
            row.player_id == Some(1) && row.outcome == PrizeAuditOutcome::Ineligible
        }));
    }

    #[test]
    fn manual_allocations_support_exact_amounts_and_equal_remainder() {
        let a = player(1, 2000);
        let b = player(2, 1900);
        let c = player(3, 1800);
        let mut prize = prize("Manual", 100.0, 1);
        prize.tie_policy = Some(PrizeTiePolicy::Manual);
        prize.manual_allocations = vec![
            PrizeManualAllocation {
                player: "Player 1".into(),
                amount: Some(70.0),
            },
            PrizeManualAllocation {
                player: "2".into(),
                amount: None,
            },
        ];
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a, b, c]);
        let amount_for = |id| {
            report
                .allocations
                .iter()
                .find(|row| row.player_id == Some(id))
                .map(|row| row.amount)
        };
        assert_eq!(amount_for(1), Some(70.0));
        assert_eq!(amount_for(2), Some(30.0));
        assert_eq!(amount_for(3), None);
        assert!(report.allocations.iter().all(|row| row.manual));
    }

    #[test]
    fn tiebreak_order_selects_the_best_final_ranked_tied_participant() {
        let a = player(1, 2000);
        let b = player(2, 1500);
        let mut prize = prize("First", 100.0, 1);
        prize.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a, b]);
        assert_eq!(report.allocations[0].player_id, Some(1));
        assert!(report.audit.iter().any(|row| {
            row.player_id == Some(2) && row.outcome == PrizeAuditOutcome::TiedNotAwarded
        }));
    }

    #[test]
    fn manual_rows_without_manual_policy_are_explicitly_warned() {
        let a = player(1, 2000);
        let mut prize = prize("First", 100.0, 1);
        prize.manual_allocations = vec![PrizeManualAllocation {
            player: "Player 1".into(),
            amount: Some(100.0),
        }];
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a]);
        assert!(report
            .warnings
            .iter()
            .any(|warning| warning.contains("tie policy is not manual")));
    }

    #[test]
    fn non_money_prize_produces_printable_award_recipient() {
        let a = player(1, 2000);
        let mut prize = prize("Best performance", 0.0, 1);
        prize.kind = PrizeKind::NonMoney;
        prize.award = Some("Trophy".into());
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a]);
        assert_eq!(report.allocations[0].kind, PrizeKind::NonMoney);
        assert_eq!(report.allocations[0].award.as_deref(), Some("Trophy"));
        assert_eq!(report.allocations[0].amount, 0.0);
    }

    #[test]
    fn legacy_money_prize_json_defaults_to_compatible_rules() {
        let prize: MoneyPrize = serde_json::from_str(
            r#"{"name":"First","amount":100.0,"category":"U1800","place":1,"ties":"share"}"#,
        )
        .unwrap();
        assert_eq!(prize.effective_kind(), PrizeKind::Money);
        assert_eq!(prize.effective_tie_policy(), PrizeTiePolicy::ShareEqually);
        assert!(prize.manual_allocations.is_empty());
    }

    #[test]
    fn share_among_tied_redistributes_a_blocked_share_inside_the_tied_group() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        game(&mut a, &mut b, 1, 0.5, 0.5);
        let mut overall = prize("Overall", 100.0, 1);
        overall.priority = Some(1);
        overall.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        let mut special = prize("Special", 60.0, 1);
        special.priority = Some(2);
        special.redistribution = Some(PrizeRedistribution::ShareAmongTied);
        let mut meta = meta();
        meta.admin.prize_rules = PrizeRules {
            one_prize_per_player: true,
            redistribution: PrizeRedistribution::NextEligible,
        };
        meta.admin.money_prizes = vec![overall, special];
        let report = allocate_prizes(&meta, &[a, b]);
        let special_rows: Vec<_> = report
            .allocations
            .iter()
            .filter(|row| row.prize_name == "Special")
            .collect();
        assert_eq!(special_rows.len(), 1);
        assert_eq!(special_rows[0].player_id, Some(2));
        assert!((special_rows[0].amount - 60.0).abs() < EPS);
    }

    #[test]
    fn unassigned_redistribution_withholds_only_the_blocked_share() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        game(&mut a, &mut b, 1, 0.5, 0.5);
        let mut overall = prize("Overall", 100.0, 1);
        overall.priority = Some(1);
        overall.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        let mut special = prize("Special", 60.0, 1);
        special.priority = Some(2);
        special.redistribution = Some(PrizeRedistribution::Unassigned);
        let mut meta = meta();
        meta.admin.prize_rules.one_prize_per_player = true;
        meta.admin.money_prizes = vec![overall, special];
        let report = allocate_prizes(&meta, &[a, b]);
        assert!(report.allocations.iter().any(|row| {
            row.prize_name == "Special"
                && row.player_id == Some(2)
                && (row.amount - 30.0).abs() < EPS
        }));
        assert!(report.allocations.iter().any(|row| {
            row.prize_name == "Special"
                && row.status == PrizeAllocationStatus::Withheld
                && (row.amount - 30.0).abs() < EPS
        }));
    }

    #[test]
    fn manual_missing_player_cannot_consume_a_later_valid_manual_recipient() {
        let a = player(1, 2000);
        let b = player(2, 1900);
        let c = player(3, 1800);
        let mut prize = prize("Manual", 100.0, 1);
        prize.tie_policy = Some(PrizeTiePolicy::Manual);
        prize.manual_allocations = vec![
            PrizeManualAllocation {
                player: "missing".into(),
                amount: Some(20.0),
            },
            PrizeManualAllocation {
                player: "Player 1".into(),
                amount: None,
            },
        ];
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a, b, c]);
        let amount_for = |id| {
            report
                .allocations
                .iter()
                .filter(|row| row.player_id == Some(id))
                .map(|row| row.amount)
                .sum::<f64>()
        };
        assert_eq!(amount_for(1), 80.0);
        assert_eq!(amount_for(2), 20.0);
        assert_eq!(amount_for(3), 0.0);
    }

    #[test]
    fn exact_manual_rows_leave_an_explicit_unassigned_remainder() {
        let a = player(1, 2000);
        let mut prize = prize("Manual", 100.0, 1);
        prize.tie_policy = Some(PrizeTiePolicy::Manual);
        prize.manual_allocations = vec![PrizeManualAllocation {
            player: "Player 1".into(),
            amount: Some(70.0),
        }];
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[a]);
        assert!(report
            .allocations
            .iter()
            .any(|row| { row.player_id == Some(1) && (row.amount - 70.0).abs() < EPS }));
        assert!(report.allocations.iter().any(|row| {
            row.status == PrizeAllocationStatus::Unassigned && (row.amount - 30.0).abs() < EPS
        }));
    }

    #[test]
    fn series_uses_structured_category_place_order() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        game(&mut a, &mut b, 1, 1.0, 0.0);
        let mut second = prize("Second", 50.0, 1);
        second.place = None;
        second.eligibility.category_place = Some(2);
        second.series = Some("overall".into());
        second.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
        let mut first = prize("First", 100.0, 1);
        first.place = None;
        first.eligibility.category_place = Some(1);
        first.series = Some("overall".into());
        first.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
        let mut meta = meta();
        meta.admin.money_prizes = vec![second, first];
        let report = allocate_prizes(&meta, &[a, b]);
        let amount_for = |id| {
            report
                .allocations
                .iter()
                .find(|row| row.player_id == Some(id))
                .map(|row| row.amount)
        };
        assert_eq!(amount_for(1), Some(100.0));
        assert_eq!(amount_for(2), Some(50.0));
    }

    #[test]
    fn invalid_structural_prize_configuration_is_rejected() {
        let mut invalid = prize("Bad", -1.0, 1);
        assert!(invalid.validate().is_err());
        invalid = prize("Trophy", 0.0, 1);
        invalid.kind = PrizeKind::NonMoney;
        assert!(invalid.validate().is_err());
        invalid.eligibility.min_overall_place = Some(3);
        invalid.eligibility.max_overall_place = Some(2);
        invalid.award = Some("Trophy".into());
        assert!(invalid.validate().is_err());

        let mut empty_allocation = prize("Manual", 100.0, 1);
        empty_allocation.manual_allocations = vec![PrizeManualAllocation {
            player: "".into(),
            amount: None,
        }];
        assert!(empty_allocation.validate().is_err());
        let mut empty_winner = prize("Manual", 100.0, 1);
        empty_winner.manual_winners = vec!["".into()];
        assert!(empty_winner.validate().is_err());
        let mut unknown_ties = prize("Unknown", 100.0, 1);
        unknown_ties.ties = Some("sometimes".into());
        assert!(unknown_ties.validate().is_err());
    }

    #[test]
    fn per_prize_one_per_player_sees_earlier_awards_even_when_globally_disabled() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        game(&mut a, &mut b, 1, 0.5, 0.5);
        let mut first = prize("First", 100.0, 1);
        first.priority = Some(1);
        first.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        let mut second = prize("Second", 60.0, 1);
        second.priority = Some(2);
        second.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        second.one_per_player = Some(true);
        let mut meta = meta();
        meta.admin.money_prizes = vec![first, second];
        let report = allocate_prizes(&meta, &[a, b]);
        let second_row = report
            .allocations
            .iter()
            .find(|row| row.prize_name == "Second" && row.player_id.is_some())
            .expect("second prize recipient");
        assert_eq!(second_row.player_id, Some(2));
    }

    #[test]
    fn series_redistribution_starts_after_the_final_place_covered_by_the_series() {
        let mut a = player(1, 2000);
        let mut b = player(2, 1900);
        let mut c = player(3, 1800);
        let mut d = player(4, 1700);
        game(&mut a, &mut c, 1, 1.0, 0.0);
        game(&mut b, &mut c, 2, 1.0, 0.0);
        game(&mut a, &mut b, 3, 0.5, 0.5);
        game(&mut c, &mut d, 4, 1.0, 0.0);

        let mut higher = prize("Higher", 10.0, 1);
        higher.priority = Some(1);
        higher.tie_policy = Some(PrizeTiePolicy::TiebreakOrder);
        let mut series_rows = Vec::new();
        for (name, amount, place) in [
            ("First", 100.0, 1usize),
            ("Second", 50.0, 2),
            ("Third", 25.0, 3),
        ] {
            let mut row = prize(name, amount, place);
            row.priority = Some(2);
            row.series = Some("overall".into());
            row.tie_policy = Some(PrizeTiePolicy::ShareAdjacentPlaces);
            series_rows.push(row);
        }
        let mut meta = meta();
        meta.admin.prize_rules.one_prize_per_player = true;
        meta.admin.money_prizes = vec![higher];
        meta.admin.money_prizes.extend(series_rows);
        let report = allocate_prizes(&meta, &[a, b, c, d]);
        let series_amount = |id| {
            report
                .allocations
                .iter()
                .filter(|row| row.series.as_deref() == Some("overall") && row.player_id == Some(id))
                .map(|row| row.amount)
                .sum::<f64>()
        };
        let higher_winner = report
            .allocations
            .iter()
            .find(|row| row.prize_name == "Higher")
            .and_then(|row| row.player_id)
            .expect("higher prize winner");
        let other_tied_player = if higher_winner == 1 { 2 } else { 1 };
        assert_eq!(series_amount(other_tied_player), 75.0);
        assert_eq!(series_amount(3), 25.0);
        assert_eq!(series_amount(4), 75.0);
    }

    #[test]
    fn unrated_player_can_be_excluded_from_rating_bounded_prizes() {
        let mut unrated = player(1, 2000);
        unrated.player.rating = None;
        unrated.player.admin.national_rating = None;
        let rated = player(2, 1500);
        let mut prize = prize("U1800", 100.0, 1);
        prize.eligibility.max_rating = Some(1800);
        prize.eligibility.include_unrated = false;
        let mut meta = meta();
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[unrated, rated]);
        assert_eq!(report.allocations[0].player_id, Some(2));
        assert!(report.audit.iter().any(|row| {
            row.player_id == Some(1)
                && row.outcome == PrizeAuditOutcome::Ineligible
                && row.reason.contains("no rating")
        }));
    }

    #[test]
    fn unranked_round_robin_withdrawal_is_ineligible_for_prizes() {
        let mut withdrawn = player(1, 2000);
        withdrawn.player.admin.status = Some("-".into());
        let mut active = player(2, 1900);
        game(&mut withdrawn, &mut active, 1, 1.0, 0.0);
        let mut meta = TournamentMeta::new("Round robin", Format::RoundRobin, 1);
        meta.admin.money_prizes = vec![prize("First", 100.0, 1)];
        let report = allocate_prizes(&meta, &[withdrawn, active]);
        assert_eq!(report.allocations[0].player_id, Some(2));
        assert!(report.audit.iter().any(|row| {
            row.player_id == Some(1)
                && row.outcome == PrizeAuditOutcome::Ineligible
                && row.reason.contains("unranked round-robin withdrawal")
        }));
    }

    #[test]
    fn configured_rating_category_controls_eligibility() {
        let high = player(1, 2000);
        let low = player(2, 1700);
        let mut prize = prize("Best U1800", 100.0, 1);
        prize.category = Some("U1800".into());
        let mut meta = meta();
        meta.admin.rating_categories = vec![RatingCategory {
            name: "U1800".into(),
            min_rating: None,
            max_rating: Some(1800),
            types: vec![],
            lines: 1,
        }];
        meta.admin.money_prizes = vec![prize];
        let report = allocate_prizes(&meta, &[high, low]);
        assert_eq!(report.allocations[0].player_id, Some(2));
        assert!(report
            .audit
            .iter()
            .any(|row| { row.player_id == Some(1) && row.reason.contains("rating category") }));
    }
}
