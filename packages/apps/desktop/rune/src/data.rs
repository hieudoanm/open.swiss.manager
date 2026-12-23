//! Persistence and snapshot loading over `swiss_core::db::Store`. Everything
//! here runs on the UI thread inside event handlers; the queries are tiny and
//! SQLite is local, so no worker thread is needed.

use swiss_core::db::Store;
use swiss_core::types::Format;

use crate::state::{Board, State, Tab, TournamentRow};

fn db_dir() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    #[cfg(target_os = "macos")]
    {
        Some(home.join("Library/Application Support/OpenSwissManager"))
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or(home);
        Some(base.join("OpenSwissManager"))
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        Some(base.join("openswissmanager"))
    }
}

pub fn db_file() -> Option<std::path::PathBuf> {
    Some(db_dir()?.join("swiss-manager.db"))
}

pub fn open_store() -> Result<Store, String> {
    let dir = db_dir().ok_or_else(|| String::from("cannot locate a home directory"))?;
    if let Err(error) = std::fs::create_dir_all(&dir) {
        return Err(format!("cannot create {}: {error}", dir.display()));
    }
    let path = dir.join("swiss-manager.db");
    Store::open(path.to_str().unwrap_or_default())
        .map_err(|error| format!("cannot open {}: {error}", path.display()))
}

pub fn reload_tournaments(s: &mut State) {
    let Some(store) = &s.store else { return };
    let Ok(rows) = store.tournaments() else {
        return;
    };
    s.tournaments = rows
        .into_iter()
        .map(|(id, name, format, rounds, current_round)| {
            let players = store.players(id).map(|p| p.len()).unwrap_or(0);
            TournamentRow {
                id,
                name,
                format,
                rounds,
                current_round,
                players,
            }
        })
        .collect();
}

pub fn reload_players(s: &mut State) {
    if let Some(store) = &s.store {
        s.players = store.players(s.tid).unwrap_or_default();
    }
}

pub fn reload_boards(s: &mut State) {
    if let Some(store) = &s.store {
        s.boards = store
            .round_pairings(s.tid, s.active_round)
            .unwrap_or_default()
            .into_iter()
            .map(|(white, black, result)| Board {
                white,
                black,
                result,
            })
            .collect();
    }
    if s.keyboard_board.is_none() {
        s.keyboard_board = s
            .boards
            .iter()
            .position(|board| !board.finished() && board.black.is_some());
    }
}

pub fn reload_standings(s: &mut State) {
    if let Some(store) = &s.store {
        s.standings = store.standings(s.tid).unwrap_or_default();
    }
}

fn reload_next_byes(s: &mut State) {
    if let Some(store) = &s.store {
        s.next_byes = store
            .round_pairings(s.tid, s.current_round + 1)
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, black, _)| black.is_none())
            .map(|(white, _, _)| white)
            .collect();
    }
}

/// Toggle the tournament-standard requested bye for a player in the next
/// unpaired round — the everyday "I cannot play round 4" workflow. The bye
/// must be granted before pairing; the pairing engine already skips players
/// holding one.
pub fn toggle_bye(s: &mut State, name: &str) {
    let Some(store) = &s.store else { return };
    let round = s.current_round + 1;
    if round > s.total_rounds {
        s.notice = String::from("The tournament has no further rounds.");
        return;
    }
    let result = if s.next_byes.iter().any(|n| n == name) {
        store.remove_bye(s.tid, round, name)
    } else {
        store.assign_bye(s.tid, round, name, s.bye_points)
    };
    match result {
        Ok(()) => {
            s.notice = String::new();
            reload_next_byes(s);
        }
        Err(error) => s.notice = format!("Could not assign bye: {error}"),
    }
}

pub fn reload_workspace(s: &mut State) {
    if let Some(store) = &s.store {
        s.bye_points = store
            .tournament_meta(s.tid)
            .map(|meta| meta.admin.bye_points)
            .unwrap_or(0.5);
        if let Ok((name, format, rounds, current)) = store.tournament(s.tid) {
            s.tname = name;
            s.tformat = format;
            s.total_rounds = rounds;
            s.current_round = current;
        }
        s.tiebreaks = store
            .tournament_meta(s.tid)
            .map(|meta| meta.admin.tiebreaks)
            .unwrap_or_else(|_| swiss_core::types::default_tiebreaks_for_format(s.tformat));
    }
    reload_players(s);
    reload_boards(s);
    reload_standings(s);
    reload_next_byes(s);
}

/// Venue table offsets live in a small line-based sidecar (`tid first_table`
/// per line) next to the database — a view-layer concern kept out of the
/// core schema.
fn venue_path(s: &State) -> Option<std::path::PathBuf> {
    if s.db_path.as_os_str().is_empty() {
        return None;
    }
    // One sidecar per database file so parallel test databases never share
    // state: `<db-stem>.venue.txt` next to the database.
    let stem = s.db_path.file_stem()?.to_str()?.to_string();
    Some(s.db_path.with_file_name(format!("{stem}.venue.txt")))
}

fn load_first_table(s: &State, tid: i64) -> u32 {
    let Some(path) = venue_path(s) else { return 1 };
    let Ok(text) = std::fs::read_to_string(path) else {
        return 1;
    };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next().and_then(|v| v.parse::<i64>().ok()) == Some(tid) {
            return parts
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(1)
                .max(1);
        }
    }
    1
}

pub fn set_first_table(s: &mut State) {
    let value = s
        .first_table_edit
        .text
        .trim()
        .parse::<u32>()
        .unwrap_or(1)
        .max(1);
    s.first_table = value;
    s.first_table_edit.text = value.to_string();
    let Some(path) = venue_path(s) else { return };
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter(|line| {
            line.split_whitespace()
                .next()
                .and_then(|v| v.parse::<i64>().ok())
                != Some(s.tid)
        })
        .map(String::from)
        .collect();
    lines.push(format!("{} {}", s.tid, value));
    let _ = std::fs::write(path, lines.join("\n"));
    s.notice = format!("Board 1 plays at table {value}.");
}

pub fn open_tournament(s: &mut State, id: i64) {
    s.tid = id;
    s.screen = crate::state::Screen::Workspace;
    s.keyboard_board = None;
    s.confirm_delete = None;
    s.first_table = load_first_table(s, id);
    s.first_table_edit.text = s.first_table.to_string();
    if let Some(store) = &s.store {
        if let Ok(meta) = store.tournament_meta(id) {
            s.info_city.text = meta.city.clone().unwrap_or_default();
            s.info_federation.text = meta.federation.clone().unwrap_or_default();
            s.info_start.text = meta.start_date.clone().unwrap_or_default();
            s.info_end.text = meta.end_date.clone().unwrap_or_default();
            s.info_arbiter.text = meta.chief_arbiter.clone().unwrap_or_default();
            s.info_deputy.text = meta.deputy_arbiter.clone().unwrap_or_default();
            s.info_time_control.text = meta.time_control.clone().unwrap_or_default();
        }
    }
    reload_workspace(s);
    // Pairings when play has started, players list while setting up —
    // the same default the original Swiss-Manager workflow implies.
    s.tab = if s.current_round > 0 {
        Tab::Pairings
    } else {
        Tab::Players
    };
    s.active_round = s.current_round.max(1);
    reload_boards(s);
}

pub fn close_tournament(s: &mut State) {
    s.screen = crate::state::Screen::List;
    reload_tournaments(s);
}

pub fn create_tournament(s: &mut State) {
    let name = s.new_name.text.trim().to_string();
    if name.is_empty() {
        s.notice = String::from("Tournament name is required");
        return;
    }
    let rounds: u32 = s.new_rounds.text.trim().parse().unwrap_or(7).max(1);
    let format = match s.new_format {
        1 => Format::RoundRobin,
        2 => Format::SingleElimination,
        3 => Format::DoubleRoundRobin,
        _ => Format::Swiss,
    };
    let Some(store) = &s.store else { return };
    match store.create_tournament(&name, format, rounds, 1, false, 1) {
        Ok(id) => {
            s.new_name.text.clear();
            s.create_open = false;
            s.notice = String::new();
            open_tournament(s, id);
        }
        Err(error) => s.notice = format!("Could not create tournament: {error}"),
    }
}

pub fn add_player(s: &mut State) {
    let name = s.player_name.text.trim().to_string();
    if name.is_empty() {
        s.notice = String::from("Player name is required");
        return;
    }
    let title = non_empty(&s.player_title.text);
    let fed = non_empty(&s.player_fed.text);
    let rating: Option<i64> = s.player_rating.text.trim().parse().ok();
    let seed = s.players.len() as i64 + 1;
    let Some(store) = &s.store else { return };
    match store.add_player_details(
        s.tid,
        &name,
        title.as_deref(),
        rating,
        None,
        Some(seed),
        None,
        fed.as_deref(),
        None,
        None,
        None,
        None,
        None,
    ) {
        Ok(_) => {
            s.player_name.text.clear();
            s.player_rating.text.clear();
            s.player_title.text.clear();
            s.player_fed.text.clear();
            s.notice = String::new();
            reload_players(s);
        }
        Err(error) => s.notice = format!("Could not add player: {error}"),
    }
}

/// Save the report-header details back onto the tournament.
pub fn save_tournament_info(s: &mut State) {
    let Some(store) = &s.store else { return };
    let Ok(mut meta) = store.tournament_meta(s.tid) else {
        s.notice = String::from("cannot read tournament metadata");
        return;
    };
    let take = |text: &str| {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    };
    meta.city = take(&s.info_city.text);
    meta.federation = take(&s.info_federation.text);
    meta.start_date = take(&s.info_start.text);
    meta.end_date = take(&s.info_end.text);
    meta.chief_arbiter = take(&s.info_arbiter.text);
    meta.deputy_arbiter = take(&s.info_deputy.text);
    meta.time_control = take(&s.info_time_control.text);
    match store.update_tournament_details(s.tid, &meta) {
        Ok(()) => s.notice = String::from("Tournament information saved."),
        Err(error) => s.notice = format!("Could not save tournament information: {error}"),
    }
}

/// Deletion is irreversible: the first click arms the row, the second
/// confirms. Any other click on the row disarms it.
pub fn delete_tournament(s: &mut State, id: i64) {
    if s.confirm_delete != Some(id) {
        s.confirm_delete = Some(id);
        s.notice = String::from("Press delete again to permanently remove the tournament.");
        return;
    }
    let Some(store) = &s.store else { return };
    match store.delete_tournament(id) {
        Ok(()) => {
            s.confirm_delete = None;
            s.notice = String::from("Tournament deleted.");
            reload_tournaments(s);
        }
        Err(error) => s.notice = format!("Could not delete tournament: {error}"),
    }
}

/// The entry row is shared between adding and editing: route its submit.
pub fn submit_player_row(s: &mut State) {
    if s.editing_player.is_some() {
        save_edit_player(s);
    } else {
        add_player(s);
    }
}

pub fn begin_edit_player(s: &mut State, id: i64) {
    let Some(player) = s.players.iter().find(|p| p.id == id) else {
        return;
    };
    s.editing_player = Some(id);
    s.player_name.text = player.name.clone();
    s.player_title.text = player.title.clone().unwrap_or_default();
    s.player_rating.text = player.rating.map(|r| r.to_string()).unwrap_or_default();
    s.player_fed.text = player.federation.clone().unwrap_or_default();
}

pub fn cancel_edit_player(s: &mut State) {
    s.editing_player = None;
    s.player_name.text.clear();
    s.player_title.text.clear();
    s.player_rating.text.clear();
    s.player_fed.text.clear();
}

/// Save the edit row back onto the player record. Name, title, rating and
/// federation corrections are the everyday fixes before round 1 — rating
/// corrections must be possible right up to the report export.
pub fn save_edit_player(s: &mut State) {
    let Some(id) = s.editing_player else {
        return;
    };
    let name = s.player_name.text.trim().to_string();
    if name.is_empty() {
        s.notice = String::from("Player name is required");
        return;
    }
    let Some(index) = s.players.iter().position(|p| p.id == id) else {
        cancel_edit_player(s);
        return;
    };
    let mut player = s.players[index].clone();
    player.name = name;
    player.title = {
        let t = s.player_title.text.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    };
    player.rating = s.player_rating.text.trim().parse().ok();
    player.federation = {
        let f = s.player_fed.text.trim();
        if f.is_empty() {
            None
        } else {
            Some(f.to_string())
        }
    };
    let Some(store) = &s.store else { return };
    match store.update_player_record(&player) {
        Ok(()) => {
            cancel_edit_player(s);
            s.notice = String::new();
            reload_players(s);
            reload_standings(s);
        }
        Err(error) => s.notice = format!("Could not save player: {error}"),
    }
}

pub fn withdraw_player(s: &mut State, name: &str) {
    if let Some(store) = &s.store {
        match store.exclude_player(s.tid, name, None) {
            Ok(()) => {
                reload_players(s);
                reload_standings(s);
            }
            Err(error) => s.notice = format!("Could not withdraw player: {error}"),
        }
    }
}

pub fn reenter_player(s: &mut State, name: &str) {
    if let Some(store) = &s.store {
        match store.continue_player(s.tid, name) {
            Ok(()) => reload_players(s),
            Err(error) => s.notice = format!("Could not re-enter player: {error}"),
        }
    }
}

/// Pair the round shown in the pairings view (or the next unpaired round).
/// Unpair the latest round — same arm-then-confirm pattern as deletion,
/// since the pairings vanish irrecoverably.
pub fn unpair_round(s: &mut State) {
    if s.confirm_unpair != Some(s.active_round) {
        s.confirm_unpair = Some(s.active_round);
        s.notice = String::from("Press unpair again to remove this round's pairings.");
        return;
    }
    let Some(store) = &s.store else { return };
    match store.unpair_round(s.tid, s.active_round) {
        Ok(removed) => {
            s.confirm_unpair = None;
            s.notice = format!("Removed {removed} pairings — the round can be paired again.");
            reload_workspace(s);
        }
        Err(error) => {
            s.confirm_unpair = None;
            s.notice = format!("Could not unpair: {error}");
        }
    }
}

pub fn pair_round(s: &mut State) {
    let round = s.current_round + 1;
    let Some(store) = &s.store else { return };
    match store.pair_round(s.tid, round) {
        Ok(_) => {
            s.notice = String::new();
            s.current_round = round;
            s.active_round = round;
            s.keyboard_board = None;
            reload_boards(s);
            reload_standings(s);
        }
        Err(error) => s.notice = format!("Could not pair round {round}: {error}"),
    }
}

pub fn set_active_round(s: &mut State, round: u32) {
    s.active_round = round;
    s.keyboard_board = None;
    reload_boards(s);
}

/// Record a result on a board from the white player's perspective:
/// 1.0 white wins, 0.5 draw, 0.0 black wins.
pub fn enter_result(s: &mut State, board: usize, score: f64) {
    enter_result_kind(s, board, score, swiss_core::types::GameResultKind::Played);
}

/// Enter a result, overwriting any previous one on the board. Results are
/// correctable right up to the report export — misclicks are the everyday
/// case in a playing hall, and forfeit outcomes ride the same path.
pub fn enter_result_kind(
    s: &mut State,
    board: usize,
    score: f64,
    kind: swiss_core::types::GameResultKind,
) {
    let Some(row) = s.boards.get(board) else {
        return;
    };
    if row.finished() && s.correcting_board != Some(board) {
        return;
    }
    let Some(black) = &row.black else { return };
    let white = row.white.clone();
    let black = black.clone();
    let round = s.active_round;
    let Some(store) = &s.store else { return };
    match store.record_result_with_kind(s.tid, round, &white, &black, score, kind) {
        Ok(()) => {
            s.notice = String::new();
            s.correcting_board = None;
            reload_boards(s);
            reload_standings(s);
            advance_keyboard(s, board);
        }
        Err(error) => s.notice = format!("Could not record result: {error}"),
    }
}

/// Swap the board's colors — the manual color-allocation correction,
/// available until a result binds the outcome to the colors played.
pub fn swap_colors(s: &mut State, board: usize) {
    let Some(row) = s.boards.get(board) else {
        return;
    };
    if row.finished() {
        s.notice = String::from("The board already has a result — colors are bound to it.");
        return;
    }
    let Some(black) = &row.black else { return };
    let white = row.white.clone();
    let black = black.clone();
    let round = s.active_round;
    let Some(store) = &s.store else { return };
    match store.swap_colors(s.tid, round, &white, &black) {
        Ok(()) => {
            s.notice = String::new();
            reload_boards(s);
        }
        Err(error) => s.notice = format!("Could not swap colors: {error}"),
    }
}

/// Arm a finished board for correction: its cell shows the entry buttons.
pub fn correct_result(s: &mut State, board: usize) {
    if s.boards.get(board).is_some_and(|b| b.finished()) {
        s.correcting_board = Some(board);
    }
}

/// Move the keyboard entry cursor to the next unfinished board after `after`.
fn advance_keyboard(s: &mut State, after: usize) {
    let count = s.boards.len();
    if count == 0 {
        s.keyboard_board = None;
        return;
    }
    for step in 1..=count {
        let index = (after + step) % count;
        let board = &s.boards[index];
        if !board.finished() && board.black.is_some() {
            s.keyboard_board = Some(index);
            return;
        }
    }
    s.keyboard_board = None;
}

pub fn move_keyboard(s: &mut State, step: i64) {
    let count = s.boards.len() as i64;
    if count == 0 {
        return;
    }
    let current = s.keyboard_board.unwrap_or(0) as i64;
    s.keyboard_board = Some(((current + step).rem_euclid(count)) as usize);
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Export one report kind into `~/Documents/OpenSwissManager/` — predictable,
/// discoverable, and outside the database so arbiters can attach the files
/// to e-mail or upload them straight away.
pub fn export_report(s: &mut State, kind: &str) {
    let Some(store) = &s.store else { return };
    let meta = match store.tournament_meta(s.tid) {
        Ok(meta) => meta,
        Err(error) => {
            s.notice = format!("cannot read tournament metadata: {error}");
            return;
        }
    };
    let players = store.tournament_players(s.tid).unwrap_or_default();
    let standings = store.standings(s.tid).unwrap_or_default();
    let (stem, contents) = match kind {
        "trf" => (
            "trf16",
            swiss_core::report::trf16(&meta, &players, &standings),
        ),
        "pgn" => ("games", swiss_core::report::pgn_export(&meta, &players)),
        "players-xml" => (
            "players",
            swiss_core::report::swiss_manager_players_xml(&players),
        ),
        "results-xml" => (
            "results",
            swiss_core::report::swiss_manager_results_xml(&players),
        ),
        _ => return,
    };
    let ext = match kind {
        "trf" => "trf",
        "pgn" => "pgn",
        _ => "xml",
    };
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let Some(home) = home else {
        s.notice = String::from("cannot locate the home directory");
        return;
    };
    let dir = home.join("Documents").join("OpenSwissManager");
    if let Err(error) = std::fs::create_dir_all(&dir) {
        s.notice = format!("cannot create {}: {error}", dir.display());
        return;
    }
    let slug: String = s
        .tname
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let path = dir.join(format!("{slug}-{stem}.{ext}"));
    match std::fs::write(&path, contents) {
        Ok(()) => s.notice = format!("Exported {}", path.display()),
        Err(error) => s.notice = format!("cannot write {}: {error}", path.display()),
    }
}
