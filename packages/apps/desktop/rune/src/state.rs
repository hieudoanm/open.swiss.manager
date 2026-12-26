//! Central UI state: the SQLite store handle, the cached snapshots the views
//! render, and every input buffer. Rune views are synchronous and
//! single-threaded, so store mutations run directly inside event handlers and
//! the affected snapshots reload immediately after.

use rune::TextEdit;
use swiss_core::db::Store;
use swiss_core::types::{Format, Player, Standing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    List,
    Workspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Players,
    Pairings,
    Standings,
    Reports,
}

impl Tab {
    pub fn index(self) -> usize {
        match self {
            Tab::Players => 0,
            Tab::Pairings => 1,
            Tab::Standings => 2,
            Tab::Reports => 3,
        }
    }

    pub fn from_index(index: usize) -> Tab {
        match index {
            1 => Tab::Pairings,
            2 => Tab::Standings,
            3 => Tab::Reports,
            _ => Tab::Players,
        }
    }
}

/// One row of the tournament list.
pub struct TournamentRow {
    pub id: i64,
    pub name: String,
    pub format: Format,
    pub rounds: u32,
    pub current_round: u32,
    pub players: usize,
}

/// One pairing board of the round being viewed.
pub struct Board {
    pub white: String,
    pub black: Option<String>,
    pub result: Option<String>,
}

impl Board {
    pub fn finished(&self) -> bool {
        self.result.is_some()
    }
}

pub struct State {
    pub store: Option<Store>,
    pub fatal: String,
    pub notice: String,

    pub screen: Screen,
    pub tab: Tab,

    // Tournament list screen.
    pub tournaments: Vec<TournamentRow>,
    pub create_open: bool,
    pub new_name: TextEdit,
    pub new_rounds: TextEdit,
    pub new_format: usize,
    /// Board count for team competitions — fixed lineup size per match.
    pub new_boards: TextEdit,
    /// Group count for group-stage tournaments.
    pub new_groups: TextEdit,

    // Workspace screen.
    pub tid: i64,
    pub tname: String,
    pub tformat: Format,
    pub total_rounds: u32,
    pub current_round: u32,
    pub active_round: u32,
    pub players: Vec<Player>,
    pub boards: Vec<Board>,
    pub standings: Vec<Standing>,
    /// The tournament's configured tiebreak chain, aligned with
    /// `Standing::tiebreak_values`.
    pub tiebreaks: Vec<swiss_core::types::TiebreakKey>,

    /// Tournament pending a second confirming click before deletion.
    pub confirm_delete: Option<i64>,
    /// Round pending a second confirming click before unpairing.
    pub confirm_unpair: Option<u32>,

    /// Player being edited (id), when a row's edit action is active — the
    /// entry row becomes a save/cancel editor seeded with the player's data.
    pub editing_player: Option<i64>,

    // Player entry inputs.
    pub player_name: TextEdit,
    pub player_title: TextEdit,
    pub player_rating: TextEdit,
    pub player_fed: TextEdit,
    /// chess-results.com unique player id — required for result uploads.
    pub player_uid: TextEdit,
    /// Group letter for group-stage tournaments (A, B, …).
    pub player_group: TextEdit,
    /// chess-results.com tournament/database number for result uploads.
    pub cr_number: TextEdit,
    /// chess-results.com 32-character security id for result uploads.
    pub cr_security: TextEdit,

    // Keyboard-first result entry: index into `boards`.
    pub keyboard_board: Option<usize>,
    /// Players holding a requested bye for the next unpaired round.
    pub next_byes: Vec<String>,
    /// The tournament's configured bye score (usually 0.5 or 1.0).
    pub bye_points: f64,

    /// Board whose finished result is being corrected — its cell renders the
    /// entry buttons again until a result is entered.
    pub correcting_board: Option<usize>,

    /// Projector mode: large-type high-contrast rendering for hall displays.
    pub projector: bool,

    /// Team roster panel: the team participant being edited, if any.
    pub roster_team: Option<i64>,
    pub roster_name: TextEdit,
    pub roster_rating: TextEdit,
    /// Team match expanded for board-level result entry (board index in
    /// `boards`), with the entered per-board white points keyed by board.
    pub team_entry: Option<usize>,
    pub team_board_results:
        std::collections::HashMap<u32, (f64, swiss_core::types::GameResultKind)>,
    /// Player import panel open flag — lists files found in the import
    /// folder for one-click bulk registration.
    pub import_open: bool,
    /// Game-notation entry: the board whose movetext is being edited.
    pub moves_board: Option<usize>,
    pub moves_text: TextEdit,
    /// Individual-pairing substitution being armed: (board index, replacing
    /// the white side). The replacement panel lists players free in the round.
    pub sub_armed: Option<(usize, bool)>,
    /// Per-round lineup substitution: board number → overriding roster member
    /// ids for (first team, second team). Absent entries use the roster's
    /// board-order default.
    pub team_subs: std::collections::HashMap<u32, (Option<String>, Option<String>)>,
    // Tournament information shown on report headers.
    pub info_city: TextEdit,
    pub info_federation: TextEdit,
    pub info_start: TextEdit,
    pub info_end: TextEdit,
    pub info_arbiter: TextEdit,
    pub info_deputy: TextEdit,
    pub info_time_control: TextEdit,

    // Venue: physical table number of board 1 in multi-section halls.
    pub first_table: u32,
    pub first_table_edit: TextEdit,

    /// Path of the opened database — the venue sidecar lives next to it so
    /// tests stay isolated in the temp dir.
    pub db_path: std::path::PathBuf,
    /// Light/dark override; `System` follows the OS appearance.
    pub theme: ThemeMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// `RUNE_THEME=light|dark|system` overrides the OS appearance (used by e2e).
    pub fn from_env() -> Self {
        match std::env::var("RUNE_THEME").as_deref() {
            Ok("light") => Self::Light,
            Ok("dark") => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn effective(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Auto",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

impl State {
    pub fn new() -> State {
        let (store, fatal) = match crate::data::open_store() {
            Ok(store) => (Some(store), String::new()),
            Err(error) => (None, error),
        };
        let mut state = Self::with(store, fatal);
        state.db_path = crate::data::db_file().unwrap_or_default();
        // E2e deep-links: `SWISS_MANAGER_OPEN=<id|name-substring>` opens a
        // tournament straight into the workspace; `SWISS_MANAGER_TAB` picks
        // the section (players|pairings|standings|reports).
        if let Ok(want) = std::env::var("SWISS_MANAGER_OPEN") {
            let want = want.to_lowercase();
            let id = state
                .tournaments
                .iter()
                .find(|t| t.id.to_string() == want || t.name.to_lowercase().contains(&want))
                .map(|t| t.id);
            if let Some(id) = id {
                crate::data::open_tournament(&mut state, id);
                if let Ok(tab) = std::env::var("SWISS_MANAGER_TAB") {
                    state.tab = match tab.as_str() {
                        "pairings" => Tab::Pairings,
                        "standings" => Tab::Standings,
                        "reports" => Tab::Reports,
                        _ => Tab::Players,
                    };
                }
                state.projector = std::env::var_os("SWISS_MANAGER_PROJECTOR").is_some();
            }
        }
        state
    }

    /// Build a state around an explicit store — the entry point hands in the
    /// user's database while tests hand in a temporary file.
    pub fn with(store: Option<Store>, fatal: String) -> State {
        let mut state = State {
            store,
            fatal,
            notice: String::new(),
            screen: Screen::List,
            tab: Tab::Players,
            tournaments: Vec::new(),
            create_open: false,
            new_name: TextEdit::default(),
            new_rounds: TextEdit::new(String::from("7")),
            new_format: 0,
            new_boards: TextEdit::default(),
            new_groups: TextEdit::default(),
            tid: 0,
            tname: String::new(),
            tformat: Format::Swiss,
            total_rounds: 0,
            current_round: 0,
            active_round: 1,
            players: Vec::new(),
            boards: Vec::new(),
            standings: Vec::new(),
            tiebreaks: Vec::new(),
            confirm_delete: None,
            confirm_unpair: None,
            editing_player: None,
            player_name: TextEdit::default(),
            player_title: TextEdit::default(),
            player_rating: TextEdit::default(),
            player_fed: TextEdit::default(),
            player_uid: TextEdit::default(),
            player_group: TextEdit::default(),
            cr_number: TextEdit::default(),
            cr_security: TextEdit::default(),
            roster_team: None,
            roster_name: TextEdit::default(),
            roster_rating: TextEdit::default(),
            team_entry: None,
            team_board_results: std::collections::HashMap::new(),
            team_subs: std::collections::HashMap::new(),
            sub_armed: None,
            moves_board: None,
            moves_text: TextEdit::default(),
            import_open: false,
            keyboard_board: None,
            next_byes: Vec::new(),
            bye_points: 0.5,
            correcting_board: None,
            projector: false,
            info_city: TextEdit::default(),
            info_federation: TextEdit::default(),
            info_start: TextEdit::default(),
            info_end: TextEdit::default(),
            info_arbiter: TextEdit::default(),
            info_deputy: TextEdit::default(),
            info_time_control: TextEdit::default(),
            first_table: 1,
            first_table_edit: TextEdit::default(),
            db_path: std::path::PathBuf::new(),
            theme: ThemeMode::from_env(),
        };
        crate::data::reload_tournaments(&mut state);
        state
    }

    /// Constructor around a temporary database file — used by integration
    /// tests, which compile as separate crates without `cfg(test)`.
    pub fn test() -> State {
        // The wall clock alone is not unique enough: macOS granularity is
        // microseconds and parallel test threads can start in the same tick,
        // which made them share one database file and interfere (the
        // historical flaky failure). An atomic sequence makes collisions
        // impossible.
        static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "swiss-rune-test-{}-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        let store = Store::open(path.to_str().unwrap_or_default()).ok();
        let mut state = State::with(store, String::new());
        state.db_path = path;
        state
    }
}
