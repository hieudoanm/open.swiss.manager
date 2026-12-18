use serde::{Deserialize, Serialize};

fn default_active() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Format {
    Swiss,
    RoundRobin,
    TeamSwiss,
    TeamRoundRobin,
    SingleElimination,
    DoubleElimination,
    GroupStage,
    DoubleRoundRobin,
}

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Format::parse(&value)
            .or(match value.as_str() {
                "Swiss" => Some(Self::Swiss),
                "RoundRobin" => Some(Self::RoundRobin),
                "TeamSwiss" => Some(Self::TeamSwiss),
                "TeamRoundRobin" => Some(Self::TeamRoundRobin),
                "SingleElimination" => Some(Self::SingleElimination),
                "DoubleElimination" => Some(Self::DoubleElimination),
                "GroupStage" => Some(Self::GroupStage),
                "DoubleRoundRobin" => Some(Self::DoubleRoundRobin),
                _ => None,
            })
            .ok_or_else(|| serde::de::Error::custom(format!("unknown format: {value}")))
    }
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "swiss" => Self::Swiss,
            "round_robin" | "round-robin" => Self::RoundRobin,
            "team_swiss" | "team-swiss" => Self::TeamSwiss,
            "team_round_robin" | "team-round-robin" => Self::TeamRoundRobin,
            "single_elimination" | "single-elimination" => Self::SingleElimination,
            "double_elimination" | "double-elimination" => Self::DoubleElimination,
            "group_stage" | "group-stage" => Self::GroupStage,
            "double_round_robin" | "double-round-robin" => Self::DoubleRoundRobin,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Swiss => "swiss",
            Self::RoundRobin => "round_robin",
            Self::TeamSwiss => "team_swiss",
            Self::TeamRoundRobin => "team_round_robin",
            Self::SingleElimination => "single_elimination",
            Self::DoubleElimination => "double_elimination",
            Self::GroupStage => "group_stage",
            Self::DoubleRoundRobin => "double_round_robin",
        }
    }

    pub fn is_swiss(self) -> bool {
        matches!(self, Self::Swiss | Self::TeamSwiss)
    }

    pub fn is_round_robin(self) -> bool {
        matches!(
            self,
            Self::RoundRobin | Self::TeamRoundRobin | Self::DoubleRoundRobin
        )
    }

    pub fn is_team(self) -> bool {
        matches!(self, Self::TeamSwiss | Self::TeamRoundRobin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Acceleration {
    #[default]
    None,
    Baku,
}

impl Acceleration {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "none" | "standard" => Self::None,
            "baku" | "baku-acceleration" | "baku_acceleration" => Self::Baku,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Baku => "baku",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bracket {
    Winners,
    Losers,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn other(self) -> Self {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

/// Tie-break identifiers configurable per tournament. Values are serialized
/// in snake_case so they can be stored compactly in SQLite/JSON documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TiebreakKey {
    Points,
    Buchholz,
    BuchholzCut1,
    BuchholzCut2,
    MedianBuchholz,
    SonnebornBerger,
    AverageOpponentBuchholz,
    Progress,
    ProgressiveScore,
    DirectEncounter,
    Wins,
    GamesWon,
    WinsWithBlack,
    GamesWithBlack,
    Rating,
    NationalRating,
    AverageOpponentRating,
    PerformanceRating,
    GamesPlayed,
    AdditionalPoints,
    RankCorrection,
    ForeBuchholz,
    Koya,
    PerfectPerformance,
    AverageOpponentPerformance,
    AveragePerfectOpponentPerformance,
    MatchPoints,
}

impl TiebreakKey {
    /// Buchholz-family tie-breaks are defined only for Swiss tournaments under
    /// FIDE 2026 Article 8 and must not be used in round-robins.
    pub fn is_buchholz_family(self) -> bool {
        matches!(
            self,
            Self::Buchholz
                | Self::BuchholzCut1
                | Self::BuchholzCut2
                | Self::MedianBuchholz
                | Self::AverageOpponentBuchholz
                | Self::ForeBuchholz
        )
    }

    pub fn parse(input: &str) -> Option<Self> {
        let normalized = input
            .trim()
            .to_ascii_lowercase()
            .replace(['-', ' ', '/'], "_");
        Some(match normalized.as_str() {
            "points" | "score" => Self::Points,
            "buchholz" | "bh" => Self::Buchholz,
            "buchholz_cut1" | "buchholz_cut_1" | "bh_cut1" => Self::BuchholzCut1,
            "buchholz_cut2" | "buchholz_cut_2" | "bh_cut2" => Self::BuchholzCut2,
            "median_buchholz" | "median" => Self::MedianBuchholz,
            "sonneborn_berger" | "sonneborn" | "sb" => Self::SonnebornBerger,
            "average_opponent_buchholz" | "average" | "aob" => Self::AverageOpponentBuchholz,
            "progress" => Self::Progress,
            "progressive_score" | "progressive" | "cumulative" => Self::ProgressiveScore,
            "direct_encounter" | "head_to_head" | "h2h" => Self::DirectEncounter,
            "wins" | "win" => Self::Wins,
            "games_won" | "won" | "gameswon" => Self::GamesWon,
            "wins_with_black" | "black_wins" => Self::WinsWithBlack,
            "games_with_black" | "black_games" => Self::GamesWithBlack,
            "rating" | "elo" => Self::Rating,
            "national_rating" => Self::NationalRating,
            "average_opponent_rating" | "aro" => Self::AverageOpponentRating,
            "performance_rating" | "performance" => Self::PerformanceRating,
            "games_played" | "played" => Self::GamesPlayed,
            "additional_points" | "points_added" | "ptsadd" => Self::AdditionalPoints,
            "rank_correction" | "rankcorr" => Self::RankCorrection,
            "fore_buchholz" | "fore" | "fb" => Self::ForeBuchholz,
            "koya" | "koya_system" | "ks" => Self::Koya,
            "perfect_performance" | "perfect_tournament_performance" | "ptp" => {
                Self::PerfectPerformance
            }
            "average_opponent_performance" | "apro" => Self::AverageOpponentPerformance,
            "average_perfect_opponent_performance"
            | "average_perfect_performance_of_opponents"
            | "appo" => Self::AveragePerfectOpponentPerformance,
            "match_points" | "mp" | "mpvgp" => Self::MatchPoints,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Points => "points",
            Self::Buchholz => "buchholz",
            Self::BuchholzCut1 => "buchholz_cut1",
            Self::BuchholzCut2 => "buchholz_cut2",
            Self::MedianBuchholz => "median_buchholz",
            Self::SonnebornBerger => "sonneborn_berger",
            Self::AverageOpponentBuchholz => "average_opponent_buchholz",
            Self::Progress => "progress",
            Self::ProgressiveScore => "progressive_score",
            Self::DirectEncounter => "direct_encounter",
            Self::Wins => "wins",
            Self::GamesWon => "games_won",
            Self::WinsWithBlack => "wins_with_black",
            Self::GamesWithBlack => "games_with_black",
            Self::Rating => "rating",
            Self::NationalRating => "national_rating",
            Self::AverageOpponentRating => "average_opponent_rating",
            Self::PerformanceRating => "performance_rating",
            Self::GamesPlayed => "games_played",
            Self::AdditionalPoints => "additional_points",
            Self::RankCorrection => "rank_correction",
            Self::ForeBuchholz => "fore_buchholz",
            Self::Koya => "koya",
            Self::PerfectPerformance => "perfect_performance",
            Self::AverageOpponentPerformance => "average_opponent_performance",
            Self::AveragePerfectOpponentPerformance => "average_perfect_opponent_performance",
            Self::MatchPoints => "match_points",
        }
    }
}

/// How unplayed rounds affect opponent-score tie-breaks. The default follows
/// the FIDE Tie-Break Regulations effective 1 March 2026; the other modes are
/// explicit tournament/federation overrides permitted by Article 16.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UnplayedRoundPolicy {
    /// Full FIDE Article 16 handling: terminal voluntary rounds count as
    /// draws for opponents, dummy opponents are used for the player's own
    /// tie-break, and the cut-1 VUR exception is applied.
    #[default]
    Fide2026,
    /// Historical OpenSwissManager behavior: use awarded points and final
    /// opponent scores exactly as recorded, with no withdrawal synthesis.
    ActualOpponentScore,
    /// Ignore unplayed rounds as tie-break schedule rows and subtract their
    /// awarded points from opponent scores used by other participants.
    ExcludeUnplayed,
    /// Article 16.6 alternative: omit bye rows (rounds without a scheduled
    /// opponent) while retaining FIDE handling for forfeits. Awarded bye
    /// points are removed from adjusted scores used by other participants.
    ExcludeByes,
    /// Article 16.6 alternative: omit forfeit rows while retaining FIDE
    /// handling for byes. Awarded forfeit points are removed from adjusted
    /// scores used by other participants.
    ExcludeForfeits,
}

impl UnplayedRoundPolicy {
    pub fn parse(input: &str) -> Option<Self> {
        let normalized = input
            .trim()
            .to_ascii_lowercase()
            .replace(['-', ' ', '/'], "_");
        Some(match normalized.as_str() {
            "fide" | "fide2026" | "fide_2026" | "article16" | "article_16" => Self::Fide2026,
            "actual" | "actual_opponent_score" | "legacy" | "awarded" => Self::ActualOpponentScore,
            "exclude" | "exclude_unplayed" | "ignore_unplayed" => Self::ExcludeUnplayed,
            "exclude_byes" | "without_byes" | "no_byes" => Self::ExcludeByes,
            "exclude_forfeits" | "without_forfeits" | "no_forfeits" => Self::ExcludeForfeits,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fide2026 => "fide2026",
            Self::ActualOpponentScore => "actual_opponent_score",
            Self::ExcludeUnplayed => "exclude_unplayed",
            Self::ExcludeByes => "exclude_byes",
            Self::ExcludeForfeits => "exclude_forfeits",
        }
    }
}

/// Whether forfeits count as direct encounters. `Fide` is context-dependent:
/// Swiss forfeits are excluded by default while pre-determined-pairing
/// tournaments treat them as regular games under Article 15.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DirectEncounterForfeitPolicy {
    #[default]
    Fide,
    Include,
    Exclude,
}

impl DirectEncounterForfeitPolicy {
    pub fn parse(input: &str) -> Option<Self> {
        Some(
            match input
                .trim()
                .to_ascii_lowercase()
                .replace(['-', ' '], "_")
                .as_str()
            {
                "fide" | "default" | "article_6" => Self::Fide,
                "include" | "included" | "count" => Self::Include,
                "exclude" | "excluded" | "ignore" => Self::Exclude,
                _ => return None,
            },
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fide => "fide",
            Self::Include => "include",
            Self::Exclude => "exclude",
        }
    }
}

/// Round-robin handling of Swiss-Manager-style participant status markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoundRobinWithdrawalPolicy {
    /// `-` results are retained for rating/history but excluded from final
    /// scores and tie-breaks; `+` points count but the participant is
    /// placed below normally ranked participants.
    #[default]
    StatusMarkers,
    /// Rank every participant strictly by score and tie-breaks.
    CountNormally,
}

impl RoundRobinWithdrawalPolicy {
    pub fn parse(input: &str) -> Option<Self> {
        Some(
            match input
                .trim()
                .to_ascii_lowercase()
                .replace(['-', ' '], "_")
                .as_str()
            {
                "status" | "status_markers" | "swiss_manager" | "markers" => Self::StatusMarkers,
                "count" | "count_normally" | "normal" | "ignore_status" => Self::CountNormally,
                _ => return None,
            },
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::StatusMarkers => "status_markers",
            Self::CountNormally => "count_normally",
        }
    }
}

/// Per-tie-break unplayed-round policy. Cut and median Buchholz variants use
/// the Buchholz policy. Average opponent Buchholz has a separate policy
/// because it is an indirect opponent-score tie-break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TiebreakUnplayedRules {
    pub buchholz: UnplayedRoundPolicy,
    pub sonneborn_berger: UnplayedRoundPolicy,
    pub average_opponent_buchholz: UnplayedRoundPolicy,
}

impl Default for TiebreakUnplayedRules {
    fn default() -> Self {
        Self {
            buchholz: UnplayedRoundPolicy::Fide2026,
            sonneborn_berger: UnplayedRoundPolicy::Fide2026,
            average_opponent_buchholz: UnplayedRoundPolicy::Fide2026,
        }
    }
}

/// Tournament/federation tie-break regulations. These settings are data, not
/// code feature flags, so the same tournament document produces identical
/// standings in the CLI, WASM engine, desktop application, and reports.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TiebreakRules {
    pub unplayed: TiebreakUnplayedRules,
    pub direct_encounter_forfeits: DirectEncounterForfeitPolicy,
    pub round_robin_withdrawals: RoundRobinWithdrawalPolicy,
    /// Optional federation/team scoring override. When absent, individual
    /// tournaments use 1/0.5 and team match-point tournaments use 2/1.
    pub win_points: Option<f64>,
    pub draw_points: Option<f64>,
}

impl TiebreakRules {
    /// Validate explicit federation/team scoring-scale overrides against the
    /// scale that would be used when an override is absent. Invalid partial
    /// input is rejected rather than silently reinterpreted: for example a
    /// win value below the implicit draw value cannot form a scoring scale.
    pub fn validate_point_overrides(
        &self,
        default_win_points: f64,
        default_draw_points: f64,
    ) -> Result<(), String> {
        if self
            .win_points
            .is_some_and(|points| !points.is_finite() || points <= 0.0)
        {
            return Err("tie-break win points must be positive".to_string());
        }
        if self
            .draw_points
            .is_some_and(|points| !points.is_finite() || points < 0.0)
        {
            return Err("tie-break draw points must not be negative".to_string());
        }
        let win = self.win_points.unwrap_or(default_win_points);
        let draw = self.draw_points.unwrap_or(default_draw_points);
        if draw > win {
            return Err(format!(
                "tie-break draw points ({draw}) must not exceed win points ({win})"
            ));
        }
        Ok(())
    }
}

impl Default for TiebreakRules {
    fn default() -> Self {
        Self {
            unplayed: TiebreakUnplayedRules::default(),
            direct_encounter_forfeits: DirectEncounterForfeitPolicy::Fide,
            round_robin_withdrawals: RoundRobinWithdrawalPolicy::StatusMarkers,
            win_points: None,
            draw_points: None,
        }
    }
}

/// Pairing topology relevant to tie-break law. Round-robin tournaments have
/// pre-determined pairings (FIDE Article 15); Swiss tournaments use Article 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TiebreakPairingScheme {
    #[default]
    Swiss,
    RoundRobin,
}

fn default_tiebreak_win_points() -> f64 {
    1.0
}

fn default_tiebreak_draw_points() -> f64 {
    0.5
}

/// Runtime information needed for exact tie-break semantics but not present in
/// a player's game history alone (for example the number of scheduled rounds).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TiebreakContext {
    pub pairing_scheme: TiebreakPairingScheme,
    pub rules: TiebreakRules,
    /// Current/latest round included in the standings. Missing rounds after a
    /// withdrawal are synthesized only up to this round, never into the future.
    pub standings_round: u32,
    /// Total number of rounds scheduled for the tournament.
    pub scheduled_rounds: u32,
    #[serde(default = "default_tiebreak_win_points")]
    pub win_points: f64,
    #[serde(default = "default_tiebreak_draw_points")]
    pub draw_points: f64,
}

impl Default for TiebreakContext {
    fn default() -> Self {
        Self {
            pairing_scheme: TiebreakPairingScheme::Swiss,
            rules: TiebreakRules::default(),
            standings_round: 0,
            scheduled_rounds: 0,
            win_points: 1.0,
            draw_points: 0.5,
        }
    }
}

impl TiebreakContext {
    pub fn individual(rounds: u32, standings_round: u32, rules: TiebreakRules) -> Self {
        let mut context = Self {
            scheduled_rounds: rounds,
            standings_round,
            rules,
            ..Default::default()
        };
        context.apply_rule_point_overrides();
        context
    }

    pub fn team_match_points(rounds: u32, standings_round: u32, rules: TiebreakRules) -> Self {
        let mut context = Self::individual(rounds, standings_round, rules);
        context.win_points = 2.0;
        context.draw_points = 1.0;
        context.apply_rule_point_overrides();
        context
    }

    pub fn round_robin(mut self) -> Self {
        self.pairing_scheme = TiebreakPairingScheme::RoundRobin;
        self
    }

    pub fn apply_rule_point_overrides(&mut self) {
        let default_win = self.win_points;
        let default_draw = self.draw_points;
        let valid_win = self
            .rules
            .win_points
            .is_some_and(|points| points.is_finite() && points > 0.0);
        let valid_draw = self
            .rules
            .draw_points
            .is_some_and(|points| points.is_finite() && points >= 0.0);
        if valid_win {
            self.win_points = self.rules.win_points.unwrap_or(default_win);
        }
        if valid_draw {
            self.draw_points = self.rules.draw_points.unwrap_or(default_draw);
        }
        if self.draw_points > self.win_points {
            // An incompatible explicit draw is discarded first. If the
            // format's default draw is still impossible under an explicit
            // win scale (for example win=0.25 with the standard draw=0.5),
            // the win override is discarded as well so the resulting scale
            // always satisfies 0 <= draw <= win.
            if valid_draw {
                self.draw_points = default_draw;
            }
            if self.draw_points > self.win_points {
                self.win_points = default_win;
                self.draw_points = default_draw;
            }
        }
    }
}

/// How a participant is disposed in a round-robin final ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankingDisposition {
    /// Points count, but tournament regulations place the participant last
    /// among ranked participants (Swiss-Manager status `+`).
    CountedLast,
    /// Results are retained but the participant is outside the final ranking
    /// (Swiss-Manager status `-`).
    UnrankedWithdrawn,
}

pub fn default_tiebreaks() -> Vec<TiebreakKey> {
    vec![
        TiebreakKey::Points,
        TiebreakKey::Buchholz,
        TiebreakKey::SonnebornBerger,
        TiebreakKey::AverageOpponentBuchholz,
        TiebreakKey::Progress,
        TiebreakKey::Rating,
    ]
}

/// Default off-the-board sequence for pre-determined round-robin formats.
/// FIDE 2026 Article 8 explicitly says Buchholz-family tie-breaks must not be
/// used in round-robins, so the round-robin default uses encounter/result
/// based criteria instead.
pub fn default_round_robin_tiebreaks() -> Vec<TiebreakKey> {
    vec![
        TiebreakKey::Points,
        TiebreakKey::DirectEncounter,
        TiebreakKey::SonnebornBerger,
        TiebreakKey::GamesWon,
        TiebreakKey::Rating,
    ]
}

pub fn default_tiebreaks_for_format(format: Format) -> Vec<TiebreakKey> {
    if format.is_round_robin() {
        default_round_robin_tiebreaks()
    } else {
        default_tiebreaks()
    }
}

/// Administrative player fields used by Swiss-Manager-style workflows but
/// not needed by the pairing algorithm itself. The struct is flattened into
/// Player JSON, keeping the interchange format convenient and backward
/// compatible.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerAdmin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_rating: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k_factor: Option<i64>,
    /// Age/sex/category type such as U12, U20, S50 or a custom class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_name: Option<String>,
    /// Federation-specific state/province/region code (for example the
    /// two-letter state required by US Chess rating reports).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_number: Option<u32>,
    /// Lower values manually sort ahead when rank_correction is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_correction: Option<i64>,
    /// Qualification/playoff/manual points added to displayed score.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_points: Option<f64>,
    /// Preferred ordering in printed pairing/result lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing_order: Option<i64>,
    /// Round-robin status (`+`, `-`, or federation-specific custom text).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Rating-list/manual-input source marker such as FID, AUT, or manual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Independent board-level players belonging to this team participant.
    /// The roster is flattened into player JSON as `roster` for backwards-
    /// compatible interchange with existing player administrative metadata.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roster: Vec<TeamPlayer>,
}

/// An independent player in a team participant's roster. Unlike the legacy
/// flat `board_number`/`team_number` participant attributes, this identity is
/// stable across board substitutions and carries the personal/rating data
/// needed for board statistics, PGN, and federation rating reports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamPlayer {
    /// Stable team-local identifier. It need not be globally unique; a board
    /// game is additionally scoped by the two participating teams.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_rating: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fide_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_id: Option<String>,
    /// Federation-specific state/province/region code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chess_results_uid: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_number: Option<u32>,
    #[serde(default = "default_active")]
    pub active: bool,
}

impl Default for TeamPlayer {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            title: None,
            rating: None,
            national_rating: None,
            fide_id: None,
            federation: None,
            sex: None,
            birth_date: None,
            club: None,
            national_id: None,
            region: None,
            chess_results_uid: None,
            family_name: None,
            given_name: None,
            board_number: None,
            active: true,
        }
    }
}

/// One color-accurate board game inside a team match. Player ids refer to the
/// stable `TeamPlayer` identities in the two team rosters; names are retained
/// as a display snapshot so old reports remain readable after a later roster
/// correction. `white_points`/`black_points` are individual board points
/// (normally 1, 0.5, or 0), not team match points.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamBoardGame {
    pub board: u32,
    pub white_player_id: String,
    pub black_player_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub white_player_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub black_player_name: String,
    pub white_points: f64,
    pub black_points: f64,
    #[serde(default)]
    pub kind: GameResultKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves: Option<String>,
}

impl TeamBoardGame {
    pub fn totals(&self) -> (f64, f64) {
        (self.white_points, self.black_points)
    }

    pub fn valid_individual_points(&self) -> bool {
        let valid =
            |points: f64| points.is_finite() && (points == 0.0 || points == 0.5 || points == 1.0);
        valid(self.white_points)
            && valid(self.black_points)
            && match self.kind {
                GameResultKind::WhiteForfeitWin => {
                    self.white_points == 1.0 && self.black_points == 0.0
                }
                GameResultKind::BlackForfeitWin => {
                    self.white_points == 0.0 && self.black_points == 1.0
                }
                GameResultKind::DoubleForfeit => {
                    self.white_points == 0.0 && self.black_points == 0.0
                }
                GameResultKind::Pending => true,
                GameResultKind::Played => {
                    (self.white_points + self.black_points - 1.0).abs() < f64::EPSILON
                }
            }
    }
}

/// Rating-category prize definition. Bounds are inclusive; omitted bounds are
/// open. `types` optionally restricts the prize to player_type values.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatingCategory {
    pub name: String,
    #[serde(default)]
    pub min_rating: Option<i64>,
    #[serde(default)]
    pub max_rating: Option<i64>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default = "default_category_lines")]
    pub lines: usize,
}

fn default_category_lines() -> usize {
    3
}

/// Prize/award kind. Monetary prizes use `amount`; non-money prizes use the
/// printable `award` description and may keep amount at zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrizeKind {
    #[default]
    Money,
    NonMoney,
}

impl PrizeKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "money" | "cash" => Some(Self::Money),
            "non_money" | "nonmoney" | "trophy" | "award" => Some(Self::NonMoney),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Money => "money",
            Self::NonMoney => "non_money",
        }
    }
}

/// Tie handling for one prize. `ShareAdjacentPlaces` is meaningful for prizes
/// in the same explicitly named series: tied participants pool the adjacent
/// place amounts they occupy and share that pool equally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrizeTiePolicy {
    ShareEqually,
    TiebreakOrder,
    Manual,
    ShareAdjacentPlaces,
}

impl PrizeTiePolicy {
    pub fn parse(value: &str) -> Option<Self> {
        match value
            .trim()
            .to_ascii_lowercase()
            .replace(['-', ' '], "_")
            .as_str()
        {
            "share" | "shared" | "split" | "share_equally" | "equal" | "equally" => {
                Some(Self::ShareEqually)
            }
            "tiebreak" | "tiebreak_order" | "tie_break" | "tie_break_order" => {
                Some(Self::TiebreakOrder)
            }
            "manual" => Some(Self::Manual),
            "share_adjacent"
            | "split_adjacent"
            | "share_adjacent_places"
            | "split_adjacent_places" => Some(Self::ShareAdjacentPlaces),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShareEqually => "share_equally",
            Self::TiebreakOrder => "tiebreak_order",
            Self::Manual => "manual",
            Self::ShareAdjacentPlaces => "share_adjacent_places",
        }
    }
}

/// What happens to a prize share when its provisional winner cannot accept it
/// (most commonly because the tournament enforces one prize per player).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrizeRedistribution {
    /// Give the unavailable share to the next eligible participant after the
    /// original prize group.
    #[default]
    NextEligible,
    /// Divide the unavailable share among the remaining tied recipients.
    ShareAmongTied,
    /// Leave the share unpaid/unawarded and record it in the audit.
    Unassigned,
}

impl PrizeRedistribution {
    pub fn parse(value: &str) -> Option<Self> {
        match value
            .trim()
            .to_ascii_lowercase()
            .replace(['-', ' '], "_")
            .as_str()
        {
            "next" | "next_eligible" | "redistribute" => Some(Self::NextEligible),
            "tied" | "share_among_tied" | "among_tied" => Some(Self::ShareAmongTied),
            "none" | "unassigned" | "withhold" => Some(Self::Unassigned),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::NextEligible => "next_eligible",
            Self::ShareAmongTied => "share_among_tied",
            Self::Unassigned => "unassigned",
        }
    }
}

/// Structured prize eligibility. All specified conditions are cumulative.
/// Rating/player-type conditions may either reference a configured rating
/// category or be written directly here. Group names are tournament groups;
/// player types include inferred age categories such as U12/U20.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrizeEligibility {
    /// Exact final overall standing positions eligible for the prize.
    #[serde(default)]
    pub overall_places: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_overall_place: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_overall_place: Option<usize>,
    /// Place within the eligible/category subgroup. This is the explicit form
    /// of the legacy top-level `place` field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_place: Option<usize>,
    /// Configured rating-category name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_rating: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rating: Option<i64>,
    /// Whether a player without either selected rating is eligible for
    /// rating-bounded prizes. Defaults to true for compatibility with the
    /// legacy lowest-category behavior.
    #[serde(default = "default_true")]
    pub include_unrated: bool,
    #[serde(default)]
    pub player_types: Vec<String>,
    #[serde(default)]
    pub sexes: Vec<String>,
    #[serde(default)]
    pub federations: Vec<String>,
    #[serde(default)]
    pub clubs: Vec<String>,
    #[serde(default)]
    pub groups: Vec<String>,
}

/// Manual arbiter allocation. `player` may be a player name, starting number,
/// or numeric internal player id. If amount is omitted, the remaining prize
/// pool is shared equally among unspecified manual rows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrizeManualAllocation {
    pub player: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
}

/// Prize definition. The legacy top-level `category`, `place`, and `ties`
/// fields remain accepted; structured `eligibility` and `tie_policy` take
/// precedence when present. A prize place means the nth distinct score group
/// inside the eligible candidate pool, so tied occupants are evaluated as one
/// prize group before the selected tie policy is applied. Lower `priority`
/// values are allocated first when one-prize-per-player conflict resolution
/// is enabled. Rows sharing `series` and using `share_adjacent_places` are
/// pooled across the adjacent occupied final places. When a series share is
/// redistributed to the next eligible participant, redistribution starts after
/// the final place covered by that series so a participant cannot receive both
/// a normal series place and an earlier redistributed share.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyPrize {
    pub name: String,
    pub amount: f64,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub place: Option<usize>,
    #[serde(default)]
    pub ties: Option<String>,
    #[serde(default)]
    pub kind: PrizeKind,
    /// Printable non-money award description, such as a trophy or medal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub award: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    /// Adjacent-place prize series name, for example `overall`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie_policy: Option<PrizeTiePolicy>,
    #[serde(default)]
    pub eligibility: PrizeEligibility,
    /// Per-prize override of the tournament one-prize-per-player rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_per_player: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redistribution: Option<PrizeRedistribution>,
    #[serde(default)]
    pub manual_allocations: Vec<PrizeManualAllocation>,
    /// Simple equal-share manual winner names/seeds retained for hand-written
    /// tournament documents. Prefer `manual_allocations` for exact amounts.
    #[serde(default)]
    pub manual_winners: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for PrizeEligibility {
    fn default() -> Self {
        Self {
            overall_places: Vec::new(),
            min_overall_place: None,
            max_overall_place: None,
            category_place: None,
            category: None,
            min_rating: None,
            max_rating: None,
            include_unrated: true,
            player_types: Vec::new(),
            sexes: Vec::new(),
            federations: Vec::new(),
            clubs: Vec::new(),
            groups: Vec::new(),
        }
    }
}

impl PrizeEligibility {
    pub fn validate(&self, prize_name: &str) -> Result<(), String> {
        if self.overall_places.contains(&0) {
            return Err(format!(
                "prize '{prize_name}' overall places must be positive"
            ));
        }
        if self.min_overall_place == Some(0) || self.max_overall_place == Some(0) {
            return Err(format!(
                "prize '{prize_name}' overall place bounds must be positive"
            ));
        }
        if let (Some(min), Some(max)) = (self.min_overall_place, self.max_overall_place) {
            if min > max {
                return Err(format!(
                    "prize '{prize_name}' minimum overall place exceeds maximum overall place"
                ));
            }
        }
        if self.category_place == Some(0) {
            return Err(format!(
                "prize '{prize_name}' category/subgroup place must be positive"
            ));
        }
        if let (Some(min), Some(max)) = (self.min_rating, self.max_rating) {
            if min > max {
                return Err(format!(
                    "prize '{prize_name}' minimum rating exceeds maximum rating"
                ));
            }
        }
        Ok(())
    }
}

impl MoneyPrize {
    /// Validate structural invariants independent of a particular standings
    /// table. Unknown category names are runtime eligibility warnings rather
    /// than structural errors because categories can be edited independently.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("prize name must not be empty".to_string());
        }
        if !self.amount.is_finite() || self.amount < 0.0 {
            return Err(format!(
                "prize '{}' amount must be a finite non-negative number",
                self.name
            ));
        }
        if self.place == Some(0) {
            return Err(format!("prize '{}' place must be positive", self.name));
        }
        if self.tie_policy.is_none()
            && self
                .ties
                .as_deref()
                .is_some_and(|ties| PrizeTiePolicy::parse(ties).is_none())
        {
            return Err(format!(
                "prize '{}' has unknown legacy tie policy '{}'",
                self.name,
                self.ties.as_deref().unwrap_or_default()
            ));
        }
        if self.effective_kind() == PrizeKind::NonMoney
            && self
                .award
                .as_deref()
                .map(str::trim)
                .unwrap_or_default()
                .is_empty()
        {
            return Err(format!(
                "non-money prize '{}' requires a printable award description",
                self.name
            ));
        }
        if self
            .manual_winners
            .iter()
            .any(|player| player.trim().is_empty())
        {
            return Err(format!(
                "prize '{}' contains a manual winner without a player",
                self.name
            ));
        }
        for allocation in &self.manual_allocations {
            if allocation.player.trim().is_empty() {
                return Err(format!(
                    "prize '{}' contains a manual allocation without a player",
                    self.name
                ));
            }
            if allocation
                .amount
                .is_some_and(|amount| !amount.is_finite() || amount < 0.0)
            {
                return Err(format!(
                    "prize '{}' manual amounts must be finite non-negative numbers",
                    self.name
                ));
            }
        }
        self.eligibility.validate(&self.name)
    }

    pub fn effective_kind(&self) -> PrizeKind {
        if self.kind == PrizeKind::Money && self.amount == 0.0 && self.award.is_some() {
            PrizeKind::NonMoney
        } else {
            self.kind
        }
    }

    pub fn effective_tie_policy(&self) -> PrizeTiePolicy {
        self.tie_policy
            .or_else(|| self.ties.as_deref().and_then(PrizeTiePolicy::parse))
            .unwrap_or(PrizeTiePolicy::ShareEqually)
    }
}

/// Tournament-wide prize-conflict policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrizeRules {
    /// When enabled, a participant keeps only the highest-priority award and
    /// lower-priority shares are redistributed or withheld as configured.
    #[serde(default)]
    pub one_prize_per_player: bool,
    #[serde(default)]
    pub redistribution: PrizeRedistribution,
}

impl Default for PrizeRules {
    fn default() -> Self {
        Self {
            one_prize_per_player: false,
            redistribution: PrizeRedistribution::NextEligible,
        }
    }
}

/// Tournament-level administration settings. Kept as structured data so the
/// same document can drive CLI, WASM, desktop, print, and future federation
/// adapters without a proliferation of incompatible columns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentAdmin {
    #[serde(default = "default_tiebreaks")]
    pub tiebreaks: Vec<TiebreakKey>,
    /// Federation/tournament-specific tie-break regulations.
    #[serde(default)]
    pub tiebreak_rules: TiebreakRules,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remarks: Option<String>,
    #[serde(default)]
    pub sites: Vec<String>,
    /// Optional per-round dates/times in ISO or Swiss-Manager yyyy/mm/dd form.
    #[serde(default)]
    pub round_dates: Vec<String>,
    #[serde(default)]
    pub age_groups: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutoff_date: Option<String>,
    #[serde(default = "default_bye_points")]
    pub bye_points: f64,
    #[serde(default = "default_team_bye_points")]
    pub team_bye_points: f64,
    /// national | international; controls start-rank sort preference.
    #[serde(default = "default_sorting")]
    pub sorting: String,
    #[serde(default)]
    pub check_board_order: bool,
    /// matchpoints | gamepoints for team Swiss pairing/standings.
    #[serde(default = "default_team_points")]
    pub team_points: String,
    /// Board count needed to determine the game-points scoring scale in team
    /// tournaments. `None` means one board for individual-like serialization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statusline: Option<String>,
    #[serde(default)]
    pub min_games_board_list: usize,
    #[serde(default)]
    pub rating_categories: Vec<RatingCategory>,
    #[serde(default)]
    pub money_prizes: Vec<MoneyPrize>,
    #[serde(default)]
    pub prize_rules: PrizeRules,
}

fn default_bye_points() -> f64 {
    1.0
}
fn default_team_bye_points() -> f64 {
    2.0
}
fn default_sorting() -> String {
    "international".into()
}
fn default_team_points() -> String {
    "matchpoints".into()
}

impl TournamentAdmin {
    pub fn validate_prize_configuration(&self) -> Result<(), String> {
        for prize in &self.money_prizes {
            prize.validate()?;
        }
        Ok(())
    }
}

impl Default for TournamentAdmin {
    fn default() -> Self {
        Self {
            tiebreaks: default_tiebreaks(),
            tiebreak_rules: TiebreakRules::default(),
            remarks: None,
            sites: Vec::new(),
            round_dates: Vec::new(),
            age_groups: Vec::new(),
            cutoff_date: None,
            bye_points: 1.0,
            team_bye_points: 2.0,
            sorting: default_sorting(),
            check_board_order: false,
            team_points: default_team_points(),
            board_count: None,
            statusline: None,
            min_games_board_list: 0,
            rating_categories: Vec::new(),
            money_prizes: Vec::new(),
            prize_rules: PrizeRules::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: i64,
    pub name: String,
    pub title: Option<String>,
    pub rating: Option<i64>,
    pub fide_id: Option<i64>,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default)]
    pub group: Option<String>,
    /// false after exclusion/withdrawal; history is retained for tiebreaks
    /// and rating reports, but the player is omitted from future pairings.
    #[serde(default = "default_active")]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_round: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club: Option<String>,
    /// Federation-specific national rating/member identifier (for example an
    /// ECF rating code, DSB member id, Swiss code, KNSB relation number,
    /// ICU number, USCF id, or Czech LOK id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_id: Option<String>,
    /// chess-results.com unique player id (not the starting rank), used by
    /// the public result-upload XML interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chess_results_uid: Option<i64>,
    #[serde(default, flatten)]
    pub admin: PlayerAdmin,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            title: None,
            rating: None,
            fide_id: None,
            seed: None,
            group: None,
            active: true,
            withdrawn_round: None,
            federation: None,
            sex: None,
            birth_date: None,
            club: None,
            national_id: None,
            chess_results_uid: None,
            admin: PlayerAdmin::default(),
        }
    }
}

/// One row in a locally managed rating-list database. This intentionally uses
/// the same administrative shape as tournament players so entries can be
/// copied into tournaments or used to refresh player data without loss.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RatingListEntry {
    #[serde(default)]
    pub id: i64,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fide_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_id: Option<String>,
    /// chess-results.com unique player id when the list source carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chess_results_uid: Option<i64>,
    #[serde(default, flatten)]
    pub admin: PlayerAdmin,
}

/// Provenance attached to one immutable rating-list version.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RatingListProvenance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_cadence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_last_modified: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_etag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_size: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// How a game result was reached. Forfeits affect external result-upload
/// codes even though their tournament points are the same as ordinary results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GameResultKind {
    #[default]
    Played,
    /// White wins by forfeit/no-show (`+:-` internally, `+` for chess-results).
    WhiteForfeitWin,
    /// Black wins by forfeit/no-show (`-:+` internally, `-` for chess-results).
    BlackForfeitWin,
    /// Both players forfeit (`-:-` internally, `D` for chess-results).
    DoubleForfeit,
    /// A pairing exists but no result has been entered. This variant is used
    /// only by print-layout serialization paths; scoring/report generation
    /// paths continue to omit pending games.
    Pending,
}

impl GameResultKind {
    pub fn stored_result(self, score: f64) -> &'static str {
        match self {
            Self::Played => {
                if score == 1.0 {
                    "1-0"
                } else if score == 0.0 {
                    "0-1"
                } else {
                    "1/2-1/2"
                }
            }
            Self::WhiteForfeitWin => "+:-",
            Self::BlackForfeitWin => "-:+",
            Self::DoubleForfeit => "-:-",
            Self::Pending => "*",
        }
    }

    pub fn from_stored_result(result: &str) -> Self {
        match result {
            "+:-" => Self::WhiteForfeitWin,
            "-:+" => Self::BlackForfeitWin,
            "-:-" => Self::DoubleForfeit,
            _ => Self::Played,
        }
    }

    pub fn chess_results_code(self, points: f64) -> &'static str {
        match self {
            Self::WhiteForfeitWin => "+",
            Self::BlackForfeitWin => "-",
            Self::DoubleForfeit => "D",
            Self::Pending => "*",
            Self::Played => {
                if points == 1.0 {
                    "1"
                } else if points == 0.5 {
                    "x"
                } else {
                    "0"
                }
            }
        }
    }
}

/// Administrative origin of a bye. Article 16.2.1 covers pairing-allocated
/// byes regardless of their configured score, while half/zero-point requested
/// byes belong to Articles 16.2.3/16.2.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ByeType {
    PairingAllocated,
    Requested,
}

impl ByeType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PairingAllocated => "pairing_allocated",
            Self::Requested => "requested",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pairing_allocated" | "pairing-allocated" | "pab" => Some(Self::PairingAllocated),
            "requested" | "request" => Some(Self::Requested),
            _ => None,
        }
    }
}

/// One completed (or pending) game for a player.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRecord {
    pub round: u32,
    pub opponent_id: i64,
    pub opponent_name: String,
    pub color: Color,
    /// Points scored by this player: 1.0 win, 0.5 draw, 0.0 loss.
    pub points: f64,
    /// Whether the score was played or produced by a forfeit.
    #[serde(default)]
    pub kind: GameResultKind,
    /// Administrative bye origin. `None` means a real game or legacy data;
    /// legacy byes fall back to score-based Article 16 classification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bye_type: Option<ByeType>,
    /// Optional PGN movetext in SAN form, without the final result token.
    #[serde(default)]
    pub moves: Option<String>,
    /// Color-accurate board-level games for team matches. This vector is empty
    /// for individual games and for legacy team results that only preserved an
    /// aggregate score.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board_games: Vec<TeamBoardGame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentPlayer {
    pub player: Player,
    pub points: f64,
    pub games: Vec<GameRecord>,
}

impl TournamentPlayer {
    pub fn won(&self) -> usize {
        self.games.iter().filter(|g| g.points == 1.0).count()
    }
    pub fn drawn(&self) -> usize {
        self.games.iter().filter(|g| g.points == 0.5).count()
    }
    pub fn lost(&self) -> usize {
        self.games.iter().filter(|g| g.points == 0.0).count()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pairing {
    pub round: u32,
    pub white_id: Option<i64>,
    pub black_id: Option<i64>,
    /// True when this row is a bye (white_id set, black_id None).
    pub bye: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bracket: Option<Bracket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Standing {
    pub player: Player,
    pub points: f64,
    pub buchholz: f64,
    pub sonneborn_berger: f64,
    pub average: f64,
    pub progress: f64,
    pub played: usize,
    pub won: usize,
    pub drawn: usize,
    pub lost: usize,
    pub rank: usize,
    /// Round-robin withdrawal/status disposition. Absent means normally ranked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranking_disposition: Option<RankingDisposition>,
    /// Values in the configured tournament tie-break order, useful for
    /// rendering user-selectable columns without recomputing them.
    #[serde(default)]
    pub tiebreak_values: Vec<f64>,
}

impl Standing {
    /// Display rank used in final ranking lists. A `-` round-robin withdrawal
    /// is outside the ranking even though the struct retains a deterministic
    /// numeric ordering key for sorting/interchange.
    pub fn rank_label(&self) -> String {
        if self.ranking_disposition == Some(RankingDisposition::UnrankedWithdrawn) {
            "-".to_string()
        } else {
            self.rank.to_string()
        }
    }
}
