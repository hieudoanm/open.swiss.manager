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
}
