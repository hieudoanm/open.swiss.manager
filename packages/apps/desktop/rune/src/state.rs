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

    // Player entry inputs.
    pub player_name: TextEdit,
    pub player_title: TextEdit,
    pub player_rating: TextEdit,
    pub player_fed: TextEdit,

    // Keyboard-first result entry: index into `boards`.
    pub keyboard_board: Option<usize>,

    /// Projector mode: large-type high-contrast rendering for hall displays.
    pub projector: bool,

    // Venue: physical table number of board 1 in multi-section halls.
    pub first_table: u32,
    pub first_table_edit: TextEdit,

    /// Path of the opened database — the venue sidecar lives next to it so
    /// tests stay isolated in the temp dir.
    pub db_path: std::path::PathBuf,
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
            player_name: TextEdit::default(),
            player_title: TextEdit::default(),
            player_rating: TextEdit::default(),
            player_fed: TextEdit::default(),
            keyboard_board: None,
            projector: false,
            first_table: 1,
            first_table_edit: TextEdit::default(),
            db_path: std::path::PathBuf::new(),
        };
        crate::data::reload_tournaments(&mut state);
        state
    }

    /// Constructor around a temporary database file — used by integration
    /// tests, which compile as separate crates without `cfg(test)`.
    pub fn test() -> State {
        let path = std::env::temp_dir().join(format!(
            "swiss-rune-test-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let store = Store::open(path.to_str().unwrap_or_default()).ok();
        let mut state = State::with(store, String::new());
        state.db_path = path;
        state
    }
}
