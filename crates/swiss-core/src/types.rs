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
        matches!(self, Self::RoundRobin | Self::TeamRoundRobin)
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
    WinsWithBlack,
    GamesWithBlack,
    Rating,
    NationalRating,
    AverageOpponentRating,
    PerformanceRating,
    GamesPlayed,
    AdditionalPoints,
    RankCorrection,
}

impl TiebreakKey {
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
            "wins" | "won" => Self::Wins,
            "wins_with_black" | "black_wins" => Self::WinsWithBlack,
            "games_with_black" | "black_games" => Self::GamesWithBlack,
            "rating" | "elo" => Self::Rating,
            "national_rating" => Self::NationalRating,
            "average_opponent_rating" | "aro" => Self::AverageOpponentRating,
            "performance_rating" | "performance" => Self::PerformanceRating,
            "games_played" | "played" => Self::GamesPlayed,
            "additional_points" | "points_added" | "ptsadd" => Self::AdditionalPoints,
            "rank_correction" | "rankcorr" => Self::RankCorrection,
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
            Self::WinsWithBlack => "wins_with_black",
            Self::GamesWithBlack => "games_with_black",
            Self::Rating => "rating",
            Self::NationalRating => "national_rating",
            Self::AverageOpponentRating => "average_opponent_rating",
            Self::PerformanceRating => "performance_rating",
            Self::GamesPlayed => "games_played",
            Self::AdditionalPoints => "additional_points",
            Self::RankCorrection => "rank_correction",
        }
    }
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

/// Money-prize definition. `ties` controls sharing policy in reports:
/// `share`, `tiebreak`, or `manual` are accepted labels.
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
}

/// Tournament-level administration settings. Kept as structured data so the
/// same document can drive CLI, WASM, desktop, print, and future federation
/// adapters without a proliferation of incompatible columns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentAdmin {
    #[serde(default = "default_tiebreaks")]
    pub tiebreaks: Vec<TiebreakKey>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statusline: Option<String>,
    #[serde(default)]
    pub min_games_board_list: usize,
    #[serde(default)]
    pub rating_categories: Vec<RatingCategory>,
    #[serde(default)]
    pub money_prizes: Vec<MoneyPrize>,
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

impl Default for TournamentAdmin {
    fn default() -> Self {
        Self {
            tiebreaks: default_tiebreaks(),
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
            statusline: None,
            min_games_board_list: 0,
            rating_categories: Vec::new(),
            money_prizes: Vec::new(),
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
    /// ECF rating code, DSB member id, Swiss code, or Czech LOK id).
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
    #[serde(default, flatten)]
    pub admin: PlayerAdmin,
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
    /// Optional PGN movetext in SAN form, without the final result token.
    #[serde(default)]
    pub moves: Option<String>,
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
    /// Values in the configured tournament tie-break order, useful for
    /// rendering user-selectable columns without recomputing them.
    #[serde(default)]
    pub tiebreak_values: Vec<f64>,
}
