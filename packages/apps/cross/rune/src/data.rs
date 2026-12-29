//! Persistence and snapshot loading over `swiss_core::db::Store`. Everything
//! here runs on the UI thread inside event handlers; the queries are tiny and
//! SQLite is local, so no worker thread is needed.

use swiss_core::db::Store;
use swiss_core::types::Format;

use crate::state::{Board, State, Tab, TournamentRow};

fn db_dir() -> Option<std::path::PathBuf> {
    // `SWISS_MANAGER_DB_DIR` overrides the data dir (e2e fixture databases).
    if let Some(dir) = std::env::var_os("SWISS_MANAGER_DB_DIR") {
        return Some(std::path::PathBuf::from(dir));
    }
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
    let (cr_number, cr_security) = load_cr_config(s, id);
    s.cr_number.text = cr_number;
    s.cr_security.text = cr_security;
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
        4 => Format::TeamSwiss,
        5 => Format::TeamRoundRobin,
        6 => Format::GroupStage,
        _ => Format::Swiss,
    };
    let Some(store) = &s.store else { return };
    let groups = if format == Format::GroupStage {
        s.new_groups.text.trim().parse().unwrap_or(2).max(1)
    } else {
        1
    };
    match store.create_tournament(&name, format, rounds, groups, false, 1) {
        Ok(id) => {
            if format.is_team() {
                // Persist the configured fixed lineup size; the pairing and
                // board-validation logic read it from the tournament admin.
                if let Ok(mut meta) = store.tournament_meta(id) {
                    let boards: Option<u32> = s
                        .new_boards
                        .text
                        .trim()
                        .parse::<u32>()
                        .ok()
                        .filter(|b| *b > 0)
                        .or(Some(8));
                    meta.admin.board_count = boards.filter(|b| *b > 0);
                    meta.admin.check_board_order = true;
                    if let Ok(json) = serde_json::to_string(&meta.admin) {
                        let _ = store.update_tournament_admin_json(id, &json);
                    }
                }
            }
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
    let uid: Option<i64> = s.player_uid.text.trim().parse().ok();
    let seed = s.players.len() as i64 + 1;
    let Some(store) = &s.store else { return };
    match store.add_player_details(
        s.tid,
        &name,
        title.as_deref(),
        rating,
        None,
        Some(seed),
        non_empty(&s.player_group.text).as_deref(),
        fed.as_deref(),
        None,
        None,
        None,
        None,
        uid,
    ) {
        Ok(_) => {
            s.player_name.text.clear();
            s.player_rating.text.clear();
            s.player_title.text.clear();
            s.player_fed.text.clear();
            s.player_uid.text.clear();
            s.player_group.text.clear();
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
    s.player_uid.text = player
        .chess_results_uid
        .map(|u| u.to_string())
        .unwrap_or_default();
    s.player_group.text = player.group.clone().unwrap_or_default();
}

pub fn cancel_edit_player(s: &mut State) {
    s.editing_player = None;
    s.player_name.text.clear();
    s.player_title.text.clear();
    s.player_rating.text.clear();
    s.player_fed.text.clear();
    s.player_uid.text.clear();
    s.player_group.text.clear();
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
    player.chess_results_uid = s.player_uid.text.trim().parse().ok();
    player.group = non_empty(&s.player_group.text);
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

/// Fixed-width pairing sheet lines for one round — the layout Swiss-Manager
/// prints for the hall: table, both players with ratings, result column.
fn pairing_sheet_lines(s: &State, round: u32, results: bool) -> Vec<String> {
    use crate::pdf::{cell, rcell};
    let title = if results { "results" } else { "pairings" };
    let mut lines = vec![
        format!("{} — {} round {}", s.tname, title, round),
        format!("{} boards", s.boards.len()),
        String::new(),
        format!(
            "{} {} {} {} {}{}",
            rcell("Tbl", 4),
            cell("White", 30),
            rcell("Rtg", 5),
            cell("Black", 30),
            rcell("Rtg", 5),
            if results {
                String::from("  Res.")
            } else {
                String::new()
            },
        ),
    ];
    let rule = "-".repeat(78);
    lines.push(rule.clone());
    for (index, board) in s.boards.iter().enumerate() {
        let white = s
            .players
            .iter()
            .find(|p| p.name == board.white)
            .and_then(|p| p.rating);
        let (black_name, black_rating) = match &board.black {
            Some(name) => {
                let rating = s
                    .players
                    .iter()
                    .find(|p| &p.name == name)
                    .and_then(|p| p.rating);
                (name.clone(), rating)
            }
            None => (String::from("(bye)"), None),
        };
        let result = if results {
            format!(
                "  {}",
                cell(
                    &board
                        .result
                        .as_deref()
                        .map(crate::views::pairings::result_label)
                        .unwrap_or_default(),
                    4,
                )
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "{} {} {} {} {}{}",
            rcell(&(s.first_table + index as u32).to_string(), 4),
            cell(&board.white, 30),
            rcell(&white.map_or(String::new(), |r| r.to_string()), 5),
            cell(&black_name, 30),
            rcell(&black_rating.map_or(String::new(), |r| r.to_string()), 5),
            result,
        ));
    }
    lines
}

/// Fixed-width standings sheet lines — rank, player, score and the configured
/// tiebreak chain exactly as the standings grid displays it.
fn standings_sheet_lines(s: &State) -> Vec<String> {
    use crate::pdf::{cell, rcell};
    use crate::views::standings::{fmt_points, fmt_value, label};
    let keys: Vec<_> = s
        .tiebreaks
        .iter()
        .filter(|k| **k != swiss_core::types::TiebreakKey::Points)
        .collect();
    let mut head = format!(
        "{} {} {}",
        rcell("Rk", 4),
        cell("Player", 32),
        rcell("Pts", 5),
    );
    for key in &keys {
        head.push_str(&format!(" {}", rcell(label(**key), 9)));
    }
    let mut lines = vec![
        format!("{} — standings after round {}", s.tname, s.active_round),
        String::new(),
        head,
        "-".repeat(78),
    ];
    for (index, standing) in s.standings.iter().enumerate() {
        let mut row = format!(
            "{} {} {}",
            rcell(&(index + 1).to_string(), 4),
            cell(&standing.player.name, 32),
            rcell(&fmt_points(standing.points), 5),
        );
        for (column, key) in keys.iter().enumerate() {
            let value = standing
                .tiebreak_values
                .get(column)
                .map(|v| fmt_value(**key, *v))
                .unwrap_or_default();
            row.push_str(&format!(" {}", rcell(&value, 9)));
        }
        lines.push(row);
    }
    lines
}

/// Export one PDF print sheet into the same predictable exports folder as
/// the file reports. Sheets are generated from the loaded tournament state,
/// so they always match what the arbiter sees on screen.
pub fn export_pdf(s: &mut State, kind: &str) {
    let lines = match kind {
        "pairings" => pairing_sheet_lines(s, s.active_round, false),
        "results" => pairing_sheet_lines(s, s.active_round, true),
        "standings" => standings_sheet_lines(s),
        "starting-rank" => player_list_lines(s, false),
        "alphabetical" => player_list_lines(s, true),
        "cross-table" => cross_table_lines(s),
        _ => return,
    };
    if s.tid == 0 {
        return;
    }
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
    let round = if kind == "pairings" || kind == "results" {
        format!("-r{}", s.active_round)
    } else {
        String::new()
    };
    let path = dir.join(format!("{slug}-{kind}{round}.pdf"));
    match std::fs::write(&path, crate::pdf::text_pdf(&lines)) {
        Ok(()) => s.notice = format!("Exported {}", path.display()),
        Err(error) => s.notice = format!("cannot write {}: {error}", path.display()),
    }
}

/// chess-results.com upload credentials live in a line-based sidecar
/// (`tid tournament_number security_id` per line) next to the database, the
/// same view-layer pattern as the venue table offsets.
fn cr_path(s: &State) -> Option<std::path::PathBuf> {
    if s.db_path.as_os_str().is_empty() {
        return None;
    }
    let stem = s.db_path.file_stem()?.to_str()?.to_string();
    Some(s.db_path.with_file_name(format!("{stem}.chessresults.txt")))
}

fn load_cr_config(s: &State, tid: i64) -> (String, String) {
    let Some(path) = cr_path(s) else {
        return (String::new(), String::new());
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return (String::new(), String::new());
    };
    for line in text.lines() {
        let mut parts = line.splitn(3, char::is_whitespace).peekable();
        if parts.next().and_then(|v| v.parse::<i64>().ok()) == Some(tid) {
            return (
                parts.next().unwrap_or_default().to_string(),
                parts.next().unwrap_or_default().to_string(),
            );
        }
    }
    (String::new(), String::new())
}

/// Persist the chess-results tournament number and security id for the
/// active tournament, replacing any previous line for it.
pub fn save_cr_config(s: &mut State) {
    let Some(path) = cr_path(s) else { return };
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| {
            line.split_whitespace()
                .next()
                .and_then(|v| v.parse::<i64>().ok())
                != Some(s.tid)
        })
        .map(str::to_string)
        .collect();
    let number = s.cr_number.text.trim().to_string();
    let security = s.cr_security.text.trim().to_string();
    if !number.is_empty() || !security.is_empty() {
        lines.push(format!("{} {} {}", s.tid, number, security));
    }
    match std::fs::write(&path, lines.join("\n") + "\n") {
        Ok(()) => s.notice = String::from("chess-results.com settings saved."),
        Err(error) => s.notice = format!("cannot write {}: {error}", path.display()),
    }
}

/// POST one text body with curl, mirroring the CLI transport so both
/// applications behave identically against chess-results.com.
fn curl_post(url: &str, body: &str) -> Result<String, String> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let mut child = Command::new("curl")
        .args(["-sS", "-f", "-X", "POST", "--data-binary", "@-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("failed to start curl: {error}"))?;
    child
        .stdin
        .as_mut()
        .ok_or_else(|| String::from("failed to open curl stdin"))?
        .write_all(body.as_bytes())
        .map_err(|error| format!("failed to write to curl: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("failed to wait for curl: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "chess-results.com upload failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Upload the active round's results to chess-results.com. The XML uses the
/// server's transport encoding (`<`/`>` sent as `{`/`}`) exactly like the
/// CLI — chess-results.com rejects plain XML in this endpoint.
pub fn upload_round_to_chess_results(s: &mut State) {
    let number = s.cr_number.text.trim().to_string();
    let security = s.cr_security.text.trim().to_string();
    if number.is_empty() || security.len() != 32 {
        s.notice = String::from(
            "Enter the chess-results tournament number and 32-character security id first.",
        );
        return;
    }
    if s.active_round == 0 {
        s.notice = String::from("No round has been paired yet.");
        return;
    }
    let Some(store) = &s.store else { return };
    let players = store.tournament_players(s.tid).unwrap_or_default();
    if !players.iter().any(|p| p.player.chess_results_uid.is_some()) {
        s.notice = String::from(
            "No player has a chess-results Uid — fill the CR-Uid column in the players list first.",
        );
        return;
    }
    let xml = swiss_core::report::chess_results_xml(&players, &number, &security, s.active_round);
    let body = xml.replace('<', "{").replace('>', "}");
    match curl_post("https://chess-results.com/xml.aspx?key1=UpdResult", &body) {
        Ok(response) => {
            save_cr_config(s);
            s.notice = if response.is_empty() {
                format!(
                    "Round {} results uploaded to chess-results.com.",
                    s.active_round
                )
            } else {
                format!(
                    "Round {} uploaded — server answered: {}",
                    s.active_round,
                    response.chars().take(200).collect::<String>()
                )
            };
        }
        Err(error) => s.notice = error,
    }
}

/// Open the roster panel for one team participant.
pub fn open_roster(s: &mut State, team_id: i64) {
    s.roster_team = Some(team_id);
    s.roster_name.text.clear();
    s.roster_rating.text.clear();
}

pub fn close_roster(s: &mut State) {
    s.roster_team = None;
}

/// Write a mutated roster back through the player record — the roster rides
/// inside the player admin metadata, so the ordinary update path persists it.
fn save_roster(s: &mut State, team_id: i64, roster: Vec<swiss_core::types::TeamPlayer>) {
    let Some(index) = s.players.iter().position(|p| p.id == team_id) else {
        return;
    };
    let mut player = s.players[index].clone();
    player.admin.roster = roster;
    let Some(store) = &s.store else { return };
    match store.update_player_record(&player) {
        Ok(()) => {
            s.notice = String::new();
            reload_players(s);
        }
        Err(error) => s.notice = format!("Could not save roster: {error}"),
    }
}

/// Append a member to the team's lineup on the next free board. Stable ids
/// are team-local and never reused within one save, so board games recorded
/// against them stay valid even after later removals.
pub fn add_roster_member(s: &mut State) {
    let Some(team_id) = s.roster_team else { return };
    let name = s.roster_name.text.trim().to_string();
    if name.is_empty() {
        s.notice = String::from("Roster member name is required");
        return;
    }
    let Some(index) = s.players.iter().position(|p| p.id == team_id) else {
        return;
    };
    let mut roster = s.players[index].admin.roster.clone();
    let next_board = roster
        .iter()
        .filter_map(|m| m.board_number)
        .max()
        .unwrap_or(0)
        + 1;
    // Ids must be unique within the roster; derive a compact unique one.
    let mut serial = roster.len() as u64 + 1;
    let mut candidate = format!("p{serial}");
    while roster.iter().any(|m| m.id == candidate) {
        serial += 1;
        candidate = format!("p{serial}");
    }
    roster.push(swiss_core::types::TeamPlayer {
        id: candidate,
        name: name.clone(),
        rating: s.roster_rating.text.trim().parse().ok(),
        board_number: Some(next_board),
        ..Default::default()
    });
    s.roster_name.text.clear();
    s.roster_rating.text.clear();
    save_roster(s, team_id, roster);
}

/// Remove one member from the lineup. Board numbers of later members shift
/// up so the lineup stays a contiguous board order.
pub fn remove_roster_member(s: &mut State, member_id: &str) {
    let Some(team_id) = s.roster_team else { return };
    let Some(index) = s.players.iter().position(|p| p.id == team_id) else {
        return;
    };
    let member_id = member_id.to_string();
    let mut roster: Vec<_> = s.players[index]
        .admin
        .roster
        .iter()
        .filter(|m| m.id != member_id)
        .cloned()
        .collect();
    roster.sort_by_key(|m| m.board_number.unwrap_or(u32::MAX));
    for (position, member) in roster.iter_mut().enumerate() {
        member.board_number = Some(position as u32 + 1);
    }
    save_roster(s, team_id, roster);
}

/// Move one member up or down the board order by swapping board numbers
/// with its neighbor — the lineup substitution/edit arbiters make when a
/// team changes its board order before the round.
pub fn move_roster_member(s: &mut State, member_id: &str, delta: i64) {
    let Some(team_id) = s.roster_team else { return };
    let Some(index) = s.players.iter().position(|p| p.id == team_id) else {
        return;
    };
    let mut roster = s.players[index].admin.roster.clone();
    roster.sort_by_key(|m| m.board_number.unwrap_or(u32::MAX));
    let Some(position) = roster.iter().position(|m| m.id == member_id) else {
        return;
    };
    let target = position as i64 + delta;
    if target < 0 || target >= roster.len() as i64 {
        return;
    }
    roster.swap(position, target as usize);
    for (position, member) in roster.iter_mut().enumerate() {
        member.board_number = Some(position as u32 + 1);
    }
    save_roster(s, team_id, roster);
}

/// Validation problems of the currently open roster, rendered in the panel
/// so the arbiter sees lineup errors before the round is paired.
pub fn roster_problems(s: &State, team_id: i64) -> Vec<String> {
    let Some(player) = s.players.iter().find(|p| p.id == team_id) else {
        return Vec::new();
    };
    let board_count = s
        .store
        .as_ref()
        .and_then(|store| store.tournament_meta(s.tid).ok())
        .and_then(|meta| meta.admin.board_count);
    swiss_core::team::validate_roster(&player.name, &player.admin.roster, board_count, true)
}

/// Open the board-entry panel for one team match. Entered board results
/// reset per match so a half-finished sheet never leaks into the next one.
pub fn open_team_entry(s: &mut State, board: usize) {
    if s.team_entry == Some(board) {
        s.team_entry = None;
        s.team_board_results.clear();
        s.team_subs.clear();
    } else {
        s.team_entry = Some(board);
        s.team_board_results.clear();
        s.team_subs.clear();
    }
}

/// Record one board's white-side points inside the open match sheet.
pub fn enter_team_board(s: &mut State, board_number: u32, white_points: f64) {
    s.team_board_results.insert(
        board_number,
        (white_points, swiss_core::types::GameResultKind::Played),
    );
}

/// Record one board's forfeit — the white-side player wins or loses by
/// default, stored with its kind so reports render +−/−+ correctly.
pub fn enter_team_board_forfeit(s: &mut State, board_number: u32, white_wins: bool) {
    let (points, kind) = if white_wins {
        (1.0, swiss_core::types::GameResultKind::WhiteForfeitWin)
    } else {
        (0.0, swiss_core::types::GameResultKind::BlackForfeitWin)
    };
    s.team_board_results.insert(board_number, (points, kind));
}

/// The two teams of the open match with their board-ordered active rosters,
/// or None when the panel is closed or a team lacks a structured roster.
pub fn team_entry_lineup(
    s: &State,
) -> Option<(
    usize,
    Vec<swiss_core::types::TeamPlayer>,
    Vec<swiss_core::types::TeamPlayer>,
)> {
    let index = s.team_entry?;
    let board = s.boards.get(index)?;
    let black = board.black.as_ref()?;
    let first = s.players.iter().find(|p| p.name == board.white)?;
    let second = s.players.iter().find(|p| &p.name == black)?;
    let active = |p: &swiss_core::types::Player| -> Vec<swiss_core::types::TeamPlayer> {
        let mut roster: Vec<_> = p
            .admin
            .roster
            .iter()
            .filter(|m| m.active)
            .cloned()
            .collect();
        roster.sort_by_key(|m| m.board_number.unwrap_or(u32::MAX));
        roster
    };
    Some((index, active(first), active(second)))
}

/// Submit the open match sheet: build color-accurate board games with the
/// alternating-colors rule (the aggregate-white team has White on the odd
/// boards), derive the match outcome and aggregate from the sheet, and let
/// the core validation be the final gate.
pub fn record_team_match(s: &mut State) {
    let Some((index, first_roster, second_roster)) = team_entry_lineup(s) else {
        return;
    };
    let board_count = sheet_board_count(s, first_roster.len(), second_roster.len());
    if board_count == 0 {
        s.notice = String::from("Both teams need a lineup before results can be entered.");
        return;
    }
    let mut boards = Vec::new();
    for number in 1..=board_count {
        let Some((white_points, kind)) = s.team_board_results.get(&number).copied() else {
            s.notice = format!("Board {number} has no result yet — finish the sheet first.");
            return;
        };
        let black_points = match white_points {
            x if (x - 1.0).abs() < f64::EPSILON => 0.0,
            x if (x - 0.5).abs() < f64::EPSILON => 0.5,
            _ => 1.0,
        };
        // Odd boards: the first team plays White; even boards it plays Black.
        let odd = number % 2 == 1;
        let (first_member, second_member) =
            board_assignment(s, &first_roster, &second_roster, number);
        let (white_member, black_member) = if odd {
            (first_member, second_member)
        } else {
            (second_member, first_member)
        };
        let (Some(white), Some(black)) = (white_member, black_member) else {
            s.notice = format!("Board {number} has no lineup member on one side.");
            return;
        };
        boards.push(swiss_core::types::TeamBoardGame {
            board: number,
            white_player_id: white.id.clone(),
            black_player_id: black.id.clone(),
            white_player_name: white.name.clone(),
            black_player_name: black.name.clone(),
            white_points,
            black_points,
            kind,
            moves: None,
        });
    }
    let totals = swiss_core::team::team_board_totals(&boards);
    let score = if (totals.0 - totals.1).abs() < 0.001 {
        0.5
    } else if totals.0 > totals.1 {
        1.0
    } else {
        0.0
    };
    let Some(board) = s.boards.get(index) else {
        return;
    };
    let white = board.white.clone();
    let Some(black) = board.black.clone() else {
        return;
    };
    let round = s.active_round;
    let Some(store) = &s.store else { return };
    match store.record_result_with_kind_moves_points_and_boards(
        s.tid,
        round,
        &white,
        &black,
        score,
        swiss_core::types::GameResultKind::Played,
        None,
        Some(totals),
        Some(&boards),
    ) {
        Ok(()) => {
            s.notice = String::new();
            s.team_entry = None;
            s.team_board_results.clear();
            s.team_subs.clear();
            reload_boards(s);
            reload_standings(s);
        }
        Err(error) => s.notice = format!("Could not record the match: {error}"),
    }
}

/// Fixed-width player list — the starting-rank or alphabetical wall printout
/// posted before round 1.
fn player_list_lines(s: &State, alphabetical: bool) -> Vec<String> {
    use crate::pdf::{cell, rcell};
    let mut players: Vec<_> = s.players.iter().collect();
    if alphabetical {
        players.sort_by_key(|p| p.name.to_lowercase());
    } else {
        players.sort_by_key(|p| p.seed.unwrap_or(i64::MAX));
    }
    let title = if alphabetical {
        "alphabetical list"
    } else {
        "starting-rank list"
    };
    let mut lines = vec![
        format!("{} — {}", s.tname, title),
        format!("{} participants", players.len()),
        String::new(),
        format!(
            "{} {} {} {} {}",
            rcell("No", 4),
            cell("Name", 32),
            cell("Title", 6),
            rcell("Rtg", 5),
            cell("Fed", 4),
        ),
        "-".repeat(56),
    ];
    for (index, player) in players.iter().enumerate() {
        let number = if alphabetical {
            index as i64 + 1
        } else {
            player.seed.unwrap_or(index as i64 + 1)
        };
        lines.push(format!(
            "{} {} {} {} {}",
            rcell(&number.to_string(), 4),
            cell(&player.name, 32),
            cell(player.title.as_deref().unwrap_or(""), 6),
            rcell(&player.rating.map_or(String::new(), |r| r.to_string()), 5),
            cell(player.federation.as_deref().unwrap_or(""), 4),
        ));
    }
    lines
}

/// Round-by-round cross table in compact arbiter notation — opponent start
/// number, color, and the scored points per round.
fn cross_table_lines(s: &State) -> Vec<String> {
    use crate::pdf::{cell, rcell};
    let Some(store) = &s.store else {
        return Vec::new();
    };
    let players = store.tournament_players(s.tid).unwrap_or_default();
    let rounds = players
        .iter()
        .flat_map(|p| p.games.iter().map(|g| g.round))
        .max()
        .unwrap_or(0);
    if rounds == 0 {
        return vec![format!("{} — no rounds played yet", s.tname)];
    }
    let mut head = format!("{} {}", rcell("Rk", 4), cell("Player", 28));
    for round in 1..=rounds {
        head.push_str(&format!(" {}", rcell(&format!("R{round}"), 6)));
    }
    head.push_str(&format!(" {}", rcell("Pts", 5)));
    let mut lines = vec![
        format!("{} — cross table", s.tname),
        String::new(),
        head,
        "-".repeat(78),
    ];
    // Rows follow the live standings order — the same ranking the arbiter
    // sees in the standings grid.
    let by_name: std::collections::HashMap<_, _> =
        players.iter().map(|p| (p.player.name.clone(), p)).collect();
    for (index, standing) in s.standings.iter().enumerate() {
        let Some(player) = by_name.get(&standing.player.name) else {
            continue;
        };
        let mut row = format!(
            "{} {}",
            rcell(&(index + 1).to_string(), 4),
            cell(&player.player.name, 28)
        );
        for round in 1..=rounds {
            let cell_text = player
                .games
                .iter()
                .find(|g| g.round == round)
                .map(|game| {
                    let pts = if game.points.fract() == 0.0 {
                        format!("{}", game.points as i64)
                    } else {
                        format!("{}", game.points)
                    };
                    if game.opponent_id < 0 {
                        format!("b{}", pts)
                    } else {
                        let color = match game.color {
                            swiss_core::types::Color::White => "w",
                            _ => "b",
                        };
                        let opponent_seed = players
                            .iter()
                            .find(|p| p.player.id == game.opponent_id)
                            .and_then(|p| p.player.seed)
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| String::from("?"));
                        format!("{}{}{}", opponent_seed, color, pts)
                    }
                })
                .unwrap_or_default();
            row.push_str(&format!(" {}", rcell(&cell_text, 6)));
        }
        let pts = if standing.points.fract() == 0.0 {
            format!("{}", standing.points as i64)
        } else {
            format!("{:.1}", standing.points)
        };
        row.push_str(&format!(" {}", rcell(&pts, 5)));
        lines.push(row);
    }
    lines
}

/// The boards in one match sheet: the tournament's configured lineup size
/// when set, otherwise the largest roster — reserves beyond the configured
/// count are substitutes, not extra boards.
pub fn sheet_board_count(s: &State, first_len: usize, second_len: usize) -> u32 {
    s.store
        .as_ref()
        .and_then(|store| store.tournament_meta(s.tid).ok())
        .and_then(|meta| meta.admin.board_count)
        .unwrap_or(first_len.max(second_len) as u32)
}

/// Resolve the lineup member each team fields on one board, applying any
/// per-round substitution override. Returns (first-team member, second-team
/// member) as cloned roster entries so view and recording share one truth.
pub fn board_assignment(
    s: &State,
    first_roster: &[swiss_core::types::TeamPlayer],
    second_roster: &[swiss_core::types::TeamPlayer],
    board: u32,
) -> (
    Option<swiss_core::types::TeamPlayer>,
    Option<swiss_core::types::TeamPlayer>,
) {
    let position = (board - 1) as usize;
    let overrides = s.team_subs.get(&board);
    let pick = |roster: &[swiss_core::types::TeamPlayer], override_id: Option<&String>| {
        if let Some(id) = override_id {
            roster.iter().find(|m| &m.id == id).cloned()
        } else {
            roster.get(position).cloned()
        }
    };
    (
        pick(first_roster, overrides.and_then(|o| o.0.as_ref())),
        pick(second_roster, overrides.and_then(|o| o.1.as_ref())),
    )
}

/// Cycle one side of one board to the next eligible roster member — the
/// per-round substitution arbiters record when a team fields a reserve.
/// Members already assigned elsewhere in the sheet are skipped; cycling back
/// to the board-order default clears the override.
pub fn cycle_substitute(s: &mut State, board: u32, first_team: bool) {
    let Some((_index, first_roster, second_roster)) = team_entry_lineup(s) else {
        return;
    };
    let roster = if first_team {
        &first_roster
    } else {
        &second_roster
    };
    if roster.len() < 2 {
        return;
    }
    let position = (board - 1) as usize;
    let default_id = roster.get(position).map(|m| m.id.clone());
    let current = board_assignment(s, &first_roster, &second_roster, board);
    let current_id = if first_team {
        current.0.map(|m| m.id)
    } else {
        current.1.map(|m| m.id)
    };
    // Members fielded on other boards of this sheet are ineligible.
    let board_count = sheet_board_count(s, first_roster.len(), second_roster.len());
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    for other in 1..=board_count {
        if other == board {
            continue;
        }
        let assignment = board_assignment(s, &first_roster, &second_roster, other);
        let member = if first_team {
            assignment.0
        } else {
            assignment.1
        };
        if let Some(member) = member {
            used.insert(member.id);
        }
    }
    // Walk the roster cyclically from the current member to the next one not
    // used elsewhere in the sheet.
    let start = current_id
        .as_ref()
        .and_then(|id| roster.iter().position(|m| &m.id == id))
        .unwrap_or(position);
    let mut next_id = None;
    for step in 1..=roster.len() {
        let candidate = &roster[(start + step) % roster.len()];
        if !used.contains(&candidate.id) {
            next_id = Some(candidate.id.clone());
            break;
        }
    }
    // Landing back on the default means the sheet uses the plain roster
    // order again — no override needed.
    let override_id = if next_id == default_id { None } else { next_id };
    let mut entry = s.team_subs.get(&board).cloned().unwrap_or((None, None));
    if first_team {
        entry.0 = override_id;
    } else {
        entry.1 = override_id;
    }
    if entry.0.is_none() && entry.1.is_none() {
        s.team_subs.remove(&board);
    } else {
        s.team_subs.insert(board, entry);
    }
}

/// Arm substitution for one side of an unfinished board — clicking a player
/// name in the pairings grid picks who gets replaced.
pub fn arm_substitution(s: &mut State, board: usize, white_side: bool) {
    if s.boards
        .get(board)
        .is_some_and(|b| b.result.is_none() && b.black.is_some())
    {
        s.sub_armed = Some((board, white_side));
    }
}

pub fn cancel_substitution(s: &mut State) {
    s.sub_armed = None;
}

/// Players free in the active round: not paired on any board and without a
/// bye — the legal replacement pool for a substitution.
pub fn substitution_pool(s: &State) -> Vec<String> {
    // Only real pairings make a player busy — the bye player is the classic
    // substitution candidate, and the core transfers their bye row away.
    let busy: std::collections::HashSet<&str> = s
        .boards
        .iter()
        .filter(|b| b.black.is_some())
        .flat_map(|b| vec![b.white.as_str(), b.black.as_deref().unwrap_or_default()])
        .collect();
    s.players
        .iter()
        .filter(|p| p.active && !busy.contains(p.name.as_str()))
        .map(|p| p.name.clone())
        .collect()
}

/// Execute the armed substitution with the chosen replacement.
pub fn substitute_player(s: &mut State, replacement: &str) {
    let Some((board, white_side)) = s.sub_armed else {
        return;
    };
    let Some(row) = s.boards.get(board) else {
        return;
    };
    let paired = if white_side {
        row.white.clone()
    } else {
        match &row.black {
            Some(black) => black.clone(),
            None => return,
        }
    };
    let replacement = replacement.to_string();
    let round = s.active_round;
    let Some(store) = &s.store else { return };
    match store.substitute_player(s.tid, round, &paired, &replacement) {
        Ok(()) => {
            s.notice = String::new();
            s.sub_armed = None;
            reload_boards(s);
        }
        Err(error) => s.notice = format!("Could not substitute: {error}"),
    }
}

/// Open the game-notation editor for a finished board, seeded with any
/// movetext already recorded — arbiters correct notation as often as they
/// enter it fresh.
pub fn open_moves_editor(s: &mut State, board: usize) {
    if !s.boards.get(board).is_some_and(|b| b.finished()) {
        return;
    }
    s.moves_board = Some(board);
    s.moves_text.text = String::new();
    if let (Some(store), Some(row)) = (&s.store, s.boards.get(board)) {
        let white = row.white.clone();
        if let Some(game) = store
            .tournament_players(s.tid)
            .unwrap_or_default()
            .into_iter()
            .find(|p| p.player.name == white)
            .and_then(|p| p.games.into_iter().find(|g| g.round == s.active_round))
        {
            s.moves_text.text = game.moves.unwrap_or_default();
        }
    }
}

pub fn close_moves_editor(s: &mut State) {
    s.moves_board = None;
    s.moves_text.text.clear();
}

/// Save the movetext: validate the SAN against the board's existing result
/// and re-record through the overwrite path, which merges the moves into the
/// stored game without touching anything else.
pub fn save_moves(s: &mut State) {
    let Some(board) = s.moves_board else { return };
    let input = s.moves_text.text.trim().to_string();
    let Some(row) = s.boards.get(board) else {
        return;
    };
    if row.result.is_none() {
        s.notice = String::from("Enter the result before the notation.");
        return;
    }
    let white = row.white.clone();
    let Some(black) = row.black.clone() else {
        return;
    };
    let round = s.active_round;
    let Some(store) = &s.store else { return };
    // The stored game carries both the score and the exact result kind, so
    // the overwrite replays them faithfully — including forfeit kinds.
    let Some(game) = store
        .tournament_players(s.tid)
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.player.name == white)
        .and_then(|p| p.games.into_iter().find(|g| g.round == round))
    else {
        s.notice = String::from("No recorded game found for this board.");
        return;
    };
    let score = game.points;
    let kind = game.kind;
    if !input.is_empty() {
        let expected = match (score, kind) {
            (x, _) if (x - 1.0).abs() < f64::EPSILON => "1-0",
            (x, _) if x.abs() < f64::EPSILON => "0-1",
            _ => "1/2-1/2",
        };
        let validation = swiss_core::pgn::validate_movetext_for_result(&input, Some(expected));
        if validation.is_none_or(|game| {
            game.diagnostics
                .iter()
                .any(|d| d.severity == swiss_core::pgn::PgnSeverity::Error)
        }) {
            s.notice = String::from("The notation is not valid SAN for the board's result.");
            return;
        }
    }
    let moves = if input.is_empty() {
        None
    } else {
        Some(input.as_str())
    };
    match store.record_result_with_kind_and_moves(s.tid, round, &white, &black, score, kind, moves)
    {
        Ok(()) => {
            s.notice = String::new();
            close_moves_editor(s);
            reload_boards(s);
        }
        Err(error) => s.notice = format!("Could not save the notation: {error}"),
    }
}

/// The predictable import folder — arbiters drop the registration files they
/// receive (TRF, CSV, Swiss-Manager or chess-results XML) here, and the
/// import panel picks them up without a file dialog.
fn import_dir() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    Some(
        home.join("Documents")
            .join("OpenSwissManager")
            .join("import"),
    )
}

/// Player files currently sitting in the import folder.
pub fn importable_files() -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = import_dir()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    matches!(
                        ext.to_ascii_lowercase().as_str(),
                        "csv" | "xml" | "trf" | "txt"
                    )
                })
        })
        .collect();
    files.sort();
    files
}

/// Import every player in one file. The core parser auto-detects TRF, CSV,
/// Swiss-Manager XML and chess-results XML; players already registered under
/// the same name are skipped so re-importing after a corrections file only
/// adds the difference.
pub fn import_players_file(s: &mut State, path: &std::path::Path) {
    let Ok(contents) = std::fs::read_to_string(path) else {
        s.notice = format!("cannot read {}", path.display());
        return;
    };
    let imported = swiss_core::import::parse_players(&contents);
    if imported.is_empty() {
        s.notice = format!("no players found in {}", path.display());
        return;
    }
    let Some(store) = &s.store else { return };
    let mut added = 0usize;
    let mut skipped = 0usize;
    for player in &imported {
        if s.players
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&player.name))
        {
            skipped += 1;
            continue;
        }
        let seed = s.players.len() as i64 + added as i64 + 1;
        if store
            .add_player_details(
                s.tid,
                &player.name,
                player.title.as_deref(),
                player.rating,
                player.fide_id,
                player.seed.or(Some(seed)),
                player.group.as_deref(),
                player.federation.as_deref(),
                player.sex.as_deref(),
                player.birth_date.as_deref(),
                player.club.as_deref(),
                player.national_id.as_deref(),
                player.chess_results_uid,
            )
            .is_ok()
        {
            added += 1;
        }
    }
    reload_players(s);
    s.notice = format!(
        "Imported {added} player{} from {}{}",
        if added == 1 { "" } else { "s" },
        path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        if skipped > 0 {
            format!(" — {skipped} already registered")
        } else {
            String::new()
        },
    );
    if added > 0 {
        s.import_open = false;
    }
}

/// XML files in the exports folder eligible for initial publication on
/// chess-results.com. chess-results.com's initial-upload schema is not
/// public, so the file must be prepared in their format — exactly the same
/// constraint the CLI documents.
pub fn publishable_xml_files() -> Vec<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let mut files: Vec<_> = home
        .map(|h| h.join("Documents").join("OpenSwissManager"))
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
        })
        .collect();
    files.sort();
    files
}

fn html_tag_attr(tag: &str, attr: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{}=\"", attr.to_ascii_lowercase());
    let mut idx = 0;
    while let Some(pos) = lower[idx..].find(&needle).map(|p| p + idx) {
        let start = pos + needle.len();
        if let Some(end) = tag[start..].find('"') {
            return Some(tag[start..start + end].to_string());
        }
        idx = pos + 2;
    }
    None
}

fn hidden_inputs(html: &str) -> Vec<(String, String)> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(pos) = lower[offset..].find("<input").map(|p| p + offset) {
        let Some(end_rel) = lower[pos..].find('>') else {
            break;
        };
        let end = pos + end_rel + 1;
        let tag = &html[pos..end];
        if html_tag_attr(tag, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("hidden")) {
            if let (Some(name), Some(value)) = (
                html_tag_attr(tag, "name"),
                html_tag_attr(tag, "value").or(Some(String::new())),
            ) {
                out.push((name, value));
            }
        }
        offset = end;
    }
    out
}

/// Publish a prepared chess-results XML file through the public
/// UploadXml.aspx form — the same ASP.NET multipart round-trip the CLI
/// automates: load the form for cookies and view state, then POST every
/// hidden input plus the file.
pub fn publish_xml_to_chess_results(s: &mut State, path: &std::path::Path) {
    use std::process::Command;
    let url = "https://chess-results.com/UploadXml.aspx";
    let cookie = std::env::temp_dir().join(format!(
        "openswissmanager-cr-cookies-{}.txt",
        std::process::id()
    ));
    let cookie_arg = cookie.to_string_lossy().to_string();
    let form = Command::new("curl")
        .args(["-sS", "-f", "-L", "-b", &cookie_arg, "-c", &cookie_arg, url])
        .output();
    let Ok(form) = form else {
        s.notice = String::from("could not start curl for the chess-results upload");
        return;
    };
    if !form.status.success() {
        let _ = std::fs::remove_file(&cookie);
        s.notice = format!(
            "could not load the chess-results upload form: {}",
            String::from_utf8_lossy(&form.stderr).trim()
        );
        return;
    }
    let Ok(form_html) = String::from_utf8(form.stdout) else {
        let _ = std::fs::remove_file(&cookie);
        s.notice = String::from("chess-results.com returned non-UTF-8 form HTML");
        return;
    };
    let hidden = hidden_inputs(&form_html);
    if !hidden.iter().any(|(name, _)| name == "__VIEWSTATE") {
        let _ = std::fs::remove_file(&cookie);
        s.notice = String::from("chess-results upload form did not contain ASP.NET view state");
        return;
    }
    let mut args = vec![
        "-sS".to_string(),
        "-f".to_string(),
        "-L".to_string(),
        "-b".to_string(),
        cookie_arg.clone(),
        "-c".to_string(),
        cookie_arg,
    ];
    for (name, value) in hidden {
        args.push("-F".to_string());
        args.push(format!("{name}={value}"));
    }
    args.push("-F".to_string());
    args.push(format!("txt_File=@{};type=text/xml", path.display()));
    args.push("-F".to_string());
    args.push("cb_upload=Upload tournament".to_string());
    args.push(url.to_string());
    let output = Command::new("curl").args(&args).output();
    let _ = std::fs::remove_file(&cookie);
    match output {
        Ok(output) if output.status.success() => {
            s.notice = format!(
                "Published {} to chess-results.com.",
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            );
        }
        Ok(output) => {
            s.notice = format!(
                "chess-results.com publication failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Err(error) => s.notice = format!("could not run curl: {error}"),
    }
}
