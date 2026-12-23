use crate::external_pairing::ExternalPairingEngine;
use crate::pairing;
use crate::report::TournamentMeta;
use crate::schedule::{self, Ctx, ScheduleOpts};
use crate::tiebreak;
use crate::types::{
    Acceleration, ByeType, Color, Format, GameRecord, GameResultKind, Pairing, Player,
    RatingListEntry, RatingListProvenance, Standing, TeamBoardGame, TournamentPlayer,
};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};

pub struct Store {
    conn: Connection,
}

/// (id, name, format, rounds, current_round)
pub type TournamentInfo = (i64, String, Format, u32, u32);

/// Locally installed rating-list version summary.
pub type RatingListSummary = (i64, String, Option<String>, usize, String);

/// Complete installed rating-list version metadata, including managed-source
/// provenance and whether this version is the active representation of its source.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RatingListInfo {
    pub id: i64,
    pub name: String,
    pub source: Option<String>,
    pub entry_count: usize,
    pub imported_at: String,
    pub active: bool,
    pub provenance: Option<RatingListProvenance>,
}

/// (white name, black name or None for bye, result or None if pending)
pub type RoundRow = (String, Option<String>, Option<String>);

type StoredGameRow = (
    u32,
    i64,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<f64>,
    Option<f64>,
    Option<String>,
    Option<String>,
);

/// Stored pairing options for schedule-driven formats.
#[derive(Clone, Copy)]
struct Opts {
    groups: usize,
    third_place: bool,
    legs: u32,
    acceleration: Acceleration,
}

fn ensure_column(conn: &Connection, table: &str, col: &str, ddl: &str) -> Result<()> {
    let mut st = conn.prepare(&format!("PRAGMA table_info({})", table))?;
    let cols: Vec<String> = st
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !cols.iter().any(|c| c == col) {
        conn.execute(&format!("ALTER TABLE {} ADD COLUMN {}", table, ddl), [])?;
    }
    Ok(())
}

/// Points a side scores from a stored result string.
/// '1-0' white wins, '0-1' black wins, '1/2-1/2' draw; NULL = pending.
fn points_for(result: &Option<String>, white_side: bool) -> Option<f64> {
    match result.as_deref() {
        Some("1-0") | Some("+:-") => Some(if white_side { 1.0 } else { 0.0 }),
        Some("0-1") | Some("-:+") => Some(if white_side { 0.0 } else { 1.0 }),
        Some("1/2-1/2") => Some(0.5),
        Some("-:-") => Some(0.0),
        _ => None,
    }
}

/// Formats where every match must produce a winner (no draws).
fn decisive_only(f: Format) -> bool {
    matches!(
        f,
        Format::SingleElimination | Format::DoubleElimination | Format::GroupStage
    )
}

fn sanitize_tiebreaks_for_format(format: Format, tiebreaks: &mut Vec<crate::types::TiebreakKey>) {
    if format.is_round_robin() {
        // The historical default is a Swiss-only sequence. Treat it as the
        // unspecified/default value rather than as an intentional round-robin
        // configuration, then remove any explicitly added Buchholz-family keys.
        if *tiebreaks == crate::types::default_tiebreaks() {
            *tiebreaks = crate::types::default_round_robin_tiebreaks();
        } else {
            tiebreaks.retain(|key| !key.is_buchholz_family());
            if tiebreaks.is_empty() {
                *tiebreaks = crate::types::default_round_robin_tiebreaks();
            }
        }
    }
}

fn validate_admin_configuration_for_format(
    format: Format,
    admin: &crate::types::TournamentAdmin,
) -> Result<()> {
    let mut meta = TournamentMeta::new("", format, 0);
    meta.admin = admin.clone();
    if let Err(error) = meta.validate_tiebreak_rule_scale() {
        bail!(error);
    }
    if let Err(error) = admin.validate_prize_configuration() {
        bail!(error);
    }
    Ok(())
}

impl Store {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path).with_context(|| format!("open {}", path))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS tournaments(
               id INTEGER PRIMARY KEY, name TEXT NOT NULL, format TEXT NOT NULL,
               rounds INTEGER NOT NULL, current_round INTEGER NOT NULL DEFAULT 0,
               acceleration TEXT NOT NULL DEFAULT 'none',
               groups_n INTEGER NOT NULL DEFAULT 4,
               third_place INTEGER NOT NULL DEFAULT 0,
               legs INTEGER NOT NULL DEFAULT 2,
               created_at TEXT NOT NULL DEFAULT (datetime('now')));
             CREATE TABLE IF NOT EXISTS players(
               id INTEGER PRIMARY KEY, tournament_id INTEGER NOT NULL,
               name TEXT NOT NULL, title TEXT, rating INTEGER, fide_id INTEGER,
               seed INTEGER, grp TEXT, active INTEGER NOT NULL DEFAULT 1,
               withdrawn_round INTEGER, federation TEXT, sex TEXT, birth_date TEXT, club TEXT,
               chess_results_uid INTEGER,
               UNIQUE(tournament_id, name));
             CREATE TABLE IF NOT EXISTS games(
               id INTEGER PRIMARY KEY, tournament_id INTEGER NOT NULL,
               round INTEGER NOT NULL, white_id INTEGER NOT NULL,
               black_id INTEGER, result TEXT, moves TEXT,
               white_points REAL, black_points REAL, bye_type TEXT,
               bracket TEXT, grp TEXT,
               UNIQUE(tournament_id, round, white_id));
             CREATE TABLE IF NOT EXISTS rating_lists(
               id INTEGER PRIMARY KEY, name TEXT NOT NULL, source TEXT,
               imported_at TEXT NOT NULL DEFAULT (datetime('now')),
               source_key TEXT, provenance_json TEXT,
               active INTEGER NOT NULL DEFAULT 1);
             CREATE TABLE IF NOT EXISTS rating_entries(
               id INTEGER PRIMARY KEY, list_id INTEGER NOT NULL,
               name TEXT NOT NULL, title TEXT, rating INTEGER, fide_id INTEGER,
               federation TEXT, sex TEXT, birth_date TEXT, club TEXT,
               national_id TEXT, chess_results_uid INTEGER, admin_json TEXT,
               FOREIGN KEY(list_id) REFERENCES rating_lists(id));
             CREATE INDEX IF NOT EXISTS idx_players_tournament_seed ON players(tournament_id, seed);
             CREATE INDEX IF NOT EXISTS idx_players_lower_name ON players(tournament_id, lower(name));
             CREATE INDEX IF NOT EXISTS idx_rating_entries_name ON rating_entries(name);
             CREATE INDEX IF NOT EXISTS idx_rating_entries_fide ON rating_entries(fide_id);
             CREATE INDEX IF NOT EXISTS idx_rating_entries_national ON rating_entries(national_id)",
        )?;
        // v1 → v2 migration for existing databases
        ensure_column(&conn, "players", "seed", "seed INTEGER")?;
        ensure_column(&conn, "players", "grp", "grp TEXT")?;
        ensure_column(
            &conn,
            "players",
            "active",
            "active INTEGER NOT NULL DEFAULT 1",
        )?;
        ensure_column(
            &conn,
            "players",
            "withdrawn_round",
            "withdrawn_round INTEGER",
        )?;
        ensure_column(&conn, "players", "federation", "federation TEXT")?;
        ensure_column(&conn, "players", "sex", "sex TEXT")?;
        ensure_column(&conn, "players", "birth_date", "birth_date TEXT")?;
        ensure_column(&conn, "players", "club", "club TEXT")?;
        ensure_column(&conn, "players", "national_id", "national_id TEXT")?;
        ensure_column(
            &conn,
            "players",
            "chess_results_uid",
            "chess_results_uid INTEGER",
        )?;
        ensure_column(
            &conn,
            "rating_entries",
            "chess_results_uid",
            "chess_results_uid INTEGER",
        )?;
        ensure_column(&conn, "rating_lists", "source_key", "source_key TEXT")?;
        ensure_column(
            &conn,
            "rating_lists",
            "provenance_json",
            "provenance_json TEXT",
        )?;
        ensure_column(
            &conn,
            "rating_lists",
            "active",
            "active INTEGER NOT NULL DEFAULT 1",
        )?;
        for (col, ddl) in [
            ("city", "city TEXT"),
            ("federation", "federation TEXT"),
            ("start_date", "start_date TEXT"),
            ("end_date", "end_date TEXT"),
            ("chief_arbiter", "chief_arbiter TEXT"),
            ("deputy_arbiter", "deputy_arbiter TEXT"),
            ("time_control", "time_control TEXT"),
        ] {
            ensure_column(&conn, "tournaments", col, ddl)?;
        }
        ensure_column(
            &conn,
            "tournaments",
            "acceleration",
            "acceleration TEXT NOT NULL DEFAULT 'none'",
        )?;
        ensure_column(&conn, "players", "admin_json", "admin_json TEXT")?;
        ensure_column(&conn, "tournaments", "admin_json", "admin_json TEXT")?;
        ensure_column(&conn, "games", "moves", "moves TEXT")?;
        ensure_column(&conn, "games", "white_points", "white_points REAL")?;
        ensure_column(&conn, "games", "bye_type", "bye_type TEXT")?;
        ensure_column(&conn, "games", "black_points", "black_points REAL")?;
        ensure_column(&conn, "games", "bracket", "bracket TEXT")?;
        ensure_column(&conn, "games", "grp", "grp TEXT")?;
        ensure_column(&conn, "games", "boards_json", "boards_json TEXT")?;
        ensure_column(
            &conn,
            "tournaments",
            "groups_n",
            "groups_n INTEGER NOT NULL DEFAULT 4",
        )?;
        ensure_column(
            &conn,
            "tournaments",
            "third_place",
            "third_place INTEGER NOT NULL DEFAULT 0",
        )?;
        ensure_column(
            &conn,
            "tournaments",
            "legs",
            "legs INTEGER NOT NULL DEFAULT 2",
        )?;
        Ok(Self { conn })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_tournament(
        &self,
        name: &str,
        format: Format,
        rounds: u32,
        groups: usize,
        third_place: bool,
        legs: u32,
    ) -> Result<i64> {
        self.create_tournament_with_meta(
            &TournamentMeta::new(name, format, rounds),
            format,
            rounds,
            groups,
            third_place,
            legs,
        )
    }

    /// Create a tournament including arbiter/report metadata.
    pub fn create_tournament_with_meta(
        &self,
        meta: &TournamentMeta,
        format: Format,
        rounds: u32,
        groups: usize,
        third_place: bool,
        legs: u32,
    ) -> Result<i64> {
        let mut admin = meta.admin.clone();
        sanitize_tiebreaks_for_format(format, &mut admin.tiebreaks);
        validate_admin_configuration_for_format(format, &admin)?;
        self.conn.execute(
            "INSERT INTO tournaments(name, format, rounds, acceleration, groups_n, third_place, legs, city, federation, start_date, end_date, chief_arbiter, deputy_arbiter, time_control, admin_json) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                meta.name,
                format.as_str(),
                rounds as i64,
                meta.acceleration.as_str(),
                groups as i64,
                third_place as i64,
                legs as i64,
                meta.city,
                meta.federation,
                meta.start_date,
                meta.end_date,
                meta.chief_arbiter,
                meta.deputy_arbiter,
                meta.time_control,
                serde_json::to_string(&admin).ok()
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn tournaments(&self) -> Result<Vec<TournamentInfo>> {
        let mut st = self.conn.prepare(
            "SELECT id, name, format, rounds, current_round FROM tournaments ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                Format::parse(&r.get::<_, String>(2)?).unwrap_or(Format::Swiss),
                r.get::<_, i64>(3)? as u32,
                r.get::<_, i64>(4)? as u32,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn tournament(&self, tid: i64) -> Result<(String, Format, u32, u32)> {
        self.conn
            .query_row(
                "SELECT name, format, rounds, current_round FROM tournaments WHERE id=?1",
                params![tid],
                |r| {
                    Ok((
                        r.get(0)?,
                        Format::parse(&r.get::<_, String>(1)?).unwrap_or(Format::Swiss),
                        r.get::<_, i64>(2)? as u32,
                        r.get::<_, i64>(3)? as u32,
                    ))
                },
            )
            .with_context(|| format!("tournament {} not found", tid))
    }

    /// Report metadata for a tournament.
    /// Remove the pairings of a round that has no recorded results yet,
    /// rolling the tournament back so it can be paired again. Refuses once
    /// any result exists — correcting individual results is the supported
    /// path from that point on. Returns the number of removed pairings.
    pub fn unpair_round(&self, tid: i64, round: u32) -> Result<usize> {
        let (_, _, _, current_round) = self.tournament(tid)?;
        if round != current_round {
            bail!("only the latest paired round can be unpaired");
        }
        let recorded: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round=?2 AND result IS NOT NULL",
            params![tid, round as i64],
            |r| r.get(0),
        )?;
        if recorded > 0 {
            bail!(
                "round {round} already has {recorded} recorded result(s) — correct results instead of unpairing"
            );
        }
        let removed = self.conn.execute(
            "DELETE FROM games WHERE tournament_id=?1 AND round=?2",
            params![tid, round as i64],
        )?;
        self.conn.execute(
            "UPDATE tournaments SET current_round=?2 WHERE id=?1",
            params![tid, round as i64 - 1],
        )?;
        Ok(removed)
    }

    /// Update the printable tournament details — city, federation, dates,
    /// arbiters and time control — without touching format, rounds or admin
    /// configuration. These are the fields report headers are rendered from.
    pub fn update_tournament_details(&self, tid: i64, meta: &TournamentMeta) -> Result<()> {
        self.conn.execute(
            "UPDATE tournaments SET city=?2, federation=?3, start_date=?4, end_date=?5, chief_arbiter=?6, deputy_arbiter=?7, time_control=?8 WHERE id=?1",
            params![
                tid,
                meta.city,
                meta.federation,
                meta.start_date,
                meta.end_date,
                meta.chief_arbiter,
                meta.deputy_arbiter,
                meta.time_control,
            ],
        )?;
        Ok(())
    }

    /// Delete a tournament with all its players and games. There is no
    /// recovery — callers must confirm intent before invoking this.
    pub fn delete_tournament(&self, tid: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM games WHERE tournament_id=?1", params![tid])?;
        self.conn
            .execute("DELETE FROM players WHERE tournament_id=?1", params![tid])?;
        self.conn
            .execute("DELETE FROM tournaments WHERE id=?1", params![tid])?;
        Ok(())
    }

    pub fn tournament_meta(&self, tid: i64) -> Result<TournamentMeta> {
        let mut meta: TournamentMeta = self
            .conn
            .query_row(
                "SELECT name, city, federation, start_date, end_date, chief_arbiter, deputy_arbiter, time_control, rounds, format, acceleration, admin_json FROM tournaments WHERE id=?1",
                params![tid],
                |r| {
                    let format = Format::parse(&r.get::<_, String>(9)?).unwrap_or(Format::Swiss);
                    Ok(TournamentMeta {
                        name: r.get(0)?,
                        city: r.get(1)?,
                        federation: r.get(2)?,
                        start_date: r.get(3)?,
                        end_date: r.get(4)?,
                        chief_arbiter: r.get(5)?,
                        deputy_arbiter: r.get(6)?,
                        time_control: r.get(7)?,
                        rounds: r.get::<_, i64>(8)? as u32,
                        format: Some(format),
                        acceleration: Acceleration::parse(&r.get::<_, String>(10)?)
                            .unwrap_or(Acceleration::None),
                        admin: r
                            .get::<_, Option<String>>(11)?
                            .and_then(|json| serde_json::from_str(&json).ok())
                            .unwrap_or_default(),
                    })
                },
            )
            .with_context(|| format!("tournament {} not found", tid))?;
        sanitize_tiebreaks_for_format(
            meta.format.unwrap_or(Format::Swiss),
            &mut meta.admin.tiebreaks,
        );
        Ok(meta)
    }

    /// Format creation options needed to reproduce deterministic schedules in
    /// offline-state packages: group count, third-place playoff, and RR legs.
    pub fn schedule_options(&self, tid: i64) -> Result<(usize, bool, u32)> {
        let opts = self.opts(tid)?;
        Ok((opts.groups, opts.third_place, opts.legs))
    }

    fn opts(&self, tid: i64) -> Result<Opts> {
        self.conn
            .query_row(
                "SELECT groups_n, third_place, legs, acceleration FROM tournaments WHERE id=?1",
                params![tid],
                |r| {
                    Ok(Opts {
                        groups: r.get::<_, i64>(0)? as usize,
                        third_place: r.get::<_, i64>(1)? != 0,
                        legs: r.get::<_, i64>(2)? as u32,
                        acceleration: Acceleration::parse(&r.get::<_, String>(3)?)
                            .unwrap_or(Acceleration::None),
                    })
                },
            )
            .with_context(|| format!("tournament {} not found", tid))
    }

    fn set_round(&self, tid: i64, round: u32) -> Result<()> {
        self.conn.execute(
            "UPDATE tournaments SET current_round=?2 WHERE id=?1",
            params![tid, round as i64],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_player(
        &self,
        tid: i64,
        name: &str,
        title: Option<&str>,
        rating: Option<i64>,
        fide_id: Option<i64>,
        seed: Option<i64>,
        group: Option<&str>,
    ) -> Result<i64> {
        self.add_player_details(
            tid, name, title, rating, fide_id, seed, group, None, None, None, None, None, None,
        )
    }

    /// Add a player including federation/report metadata.
    #[allow(clippy::too_many_arguments)]
    pub fn add_player_details(
        &self,
        tid: i64,
        name: &str,
        title: Option<&str>,
        rating: Option<i64>,
        fide_id: Option<i64>,
        seed: Option<i64>,
        group: Option<&str>,
        federation: Option<&str>,
        sex: Option<&str>,
        birth_date: Option<&str>,
        club: Option<&str>,
        national_id: Option<&str>,
        chess_results_uid: Option<i64>,
    ) -> Result<i64> {
        let player = Player {
            name: name.to_string(),
            title: title.map(str::to_string),
            rating,
            fide_id,
            seed,
            group: group.map(str::to_string),
            federation: federation.map(str::to_string),
            sex: sex.map(str::to_string),
            birth_date: birth_date.map(str::to_string),
            club: club.map(str::to_string),
            national_id: national_id.map(str::to_string),
            chess_results_uid,
            ..Default::default()
        };
        self.add_player_record(tid, &player)
    }

    /// Add a complete player record, preserving flattened administrative
    /// metadata in a JSON column for forward-compatible evolution.
    pub fn add_player_record(&self, tid: i64, player: &Player) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO players(tournament_id, name, title, rating, fide_id, seed, grp, federation, sex, birth_date, club, national_id, chess_results_uid, admin_json) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![
                tid,
                player.name,
                player.title,
                player.rating,
                player.fide_id,
                player.seed,
                player.group,
                player.federation,
                player.sex,
                player.birth_date,
                player.club,
                player.national_id,
                player.chess_results_uid,
                serde_json::to_string(&player.admin).ok()
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Replace a player's mutable administrative/identity metadata by database id.
    pub fn update_player_record(&self, player: &Player) -> Result<()> {
        self.conn.execute(
            "UPDATE players SET name=?2,title=?3,rating=?4,fide_id=?5,seed=?6,grp=?7,federation=?8,sex=?9,birth_date=?10,club=?11,national_id=?12,chess_results_uid=?13,admin_json=?14 WHERE id=?1",
            params![
                player.id,
                player.name,
                player.title,
                player.rating,
                player.fide_id,
                player.seed,
                player.group,
                player.federation,
                player.sex,
                player.birth_date,
                player.club,
                player.national_id,
                player.chess_results_uid,
                serde_json::to_string(&player.admin).ok()
            ],
        )?;
        Ok(())
    }

    /// Merge a JSON object into a tournament's structured admin metadata. Keys
    /// use the serialized TournamentAdmin field names.
    pub fn update_tournament_admin_json(&self, tid: i64, json: &str) -> Result<()> {
        let mut admin: crate::types::TournamentAdmin = serde_json::from_str(json)
            .with_context(|| "tournament admin JSON must use TournamentAdmin field names")?;
        if admin.tiebreaks.is_empty() {
            admin.tiebreaks = crate::types::default_tiebreaks();
        }
        let (_, format, _, _) = self.tournament(tid)?;
        sanitize_tiebreaks_for_format(format, &mut admin.tiebreaks);
        validate_admin_configuration_for_format(format, &admin)?;
        self.conn.execute(
            "UPDATE tournaments SET admin_json=?2 WHERE id=?1",
            params![tid, serde_json::to_string(&admin)?],
        )?;
        Ok(())
    }

    /// Merge a JSON object into a player's structured admin metadata.
    pub fn update_player_admin_json(&self, player_id: i64, json: &str) -> Result<()> {
        let admin: crate::types::PlayerAdmin = serde_json::from_str(json)
            .with_context(|| "player admin JSON must use PlayerAdmin field names")?;
        self.conn.execute(
            "UPDATE players SET admin_json=?2 WHERE id=?1",
            params![player_id, serde_json::to_string(&admin)?],
        )?;
        Ok(())
    }

    /// Attach a chess-results.com `Uid` to an already registered player.
    /// Starting rank is the most reliable key because chess-results.com
    /// explicitly distinguishes it from `Uid`; exact case-insensitive name is
    /// a fallback for small/local events. Returns whether a row was updated.
    pub fn assign_chess_results_uid(
        &self,
        tid: i64,
        seed: Option<i64>,
        name: &str,
        uid: i64,
        national_id: Option<&str>,
    ) -> Result<bool> {
        if let Some(seed) = seed {
            let rows = self.conn.execute(
                "UPDATE players SET chess_results_uid=?1, national_id=COALESCE(?4, national_id) WHERE tournament_id=?2 AND seed=?3",
                params![uid, tid, seed, national_id],
            )?;
            if rows > 0 {
                return Ok(true);
            }
        }
        let rows = self.conn.execute(
            "UPDATE players SET chess_results_uid=?1, national_id=COALESCE(?4, national_id) WHERE tournament_id=?2 AND lower(name)=lower(?3)",
            params![uid, tid, name, national_id],
        )?;
        Ok(rows > 0)
    }

    pub fn players(&self, tid: i64) -> Result<Vec<Player>> {
        let mut st = self.conn.prepare(
            "SELECT id, name, title, rating, fide_id, seed, grp, active, withdrawn_round, federation, sex, birth_date, club, national_id, chess_results_uid, admin_json FROM players WHERE tournament_id=?1 ORDER BY id",
        )?;
        let rows = st.query_map(params![tid], |r| {
            Ok(Player {
                id: r.get(0)?,
                name: r.get(1)?,
                title: r.get(2)?,
                rating: r.get(3)?,
                fide_id: r.get(4)?,
                seed: r.get(5)?,
                group: r.get(6)?,
                active: r.get::<_, i64>(7)? != 0,
                withdrawn_round: r.get::<_, Option<i64>>(8)?.map(|v| v as u32),
                federation: r.get(9)?,
                sex: r.get(10)?,
                birth_date: r.get(11)?,
                club: r.get(12)?,
                national_id: r.get(13)?,
                chess_results_uid: r.get(14)?,
                admin: r
                    .get::<_, Option<String>>(15)?
                    .and_then(|json| serde_json::from_str(&json).ok())
                    .unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Players with points and per-player game history.
    pub fn tournament_players(&self, tid: i64) -> Result<Vec<TournamentPlayer>> {
        let players = self.players(tid)?;
        let meta = self.tournament_meta(tid)?;
        let scoring = meta.tiebreak_context(0);
        let scale = move |points: f64| {
            if points >= 1.0 - f64::EPSILON {
                scoring.win_points
            } else if (points - 0.5).abs() < f64::EPSILON {
                scoring.draw_points
            } else {
                0.0
            }
        };
        // (round, white_id, black_id, result, moves, explicit white/black points)
        let mut st = self.conn.prepare(
            "SELECT round, white_id, black_id, result, moves, white_points, black_points, bye_type, boards_json FROM games WHERE tournament_id=?1 ORDER BY round, id",
        )?;
        let rows: Vec<StoredGameRow> = st
            .query_map(params![tid], |r| {
                Ok((
                    r.get::<_, i64>(0)? as u32,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let names: std::collections::HashMap<i64, String> =
            players.iter().map(|p| (p.id, p.name.clone())).collect();
        let mut out: Vec<TournamentPlayer> = players
            .into_iter()
            .map(|p| TournamentPlayer {
                player: p,
                points: 0.0,
                games: Vec::new(),
            })
            .collect();
        let idx: std::collections::HashMap<i64, usize> = out
            .iter()
            .enumerate()
            .map(|(i, p)| (p.player.id, i))
            .collect();

        for (round, w, b, result, moves, white_points, black_points, bye_type, boards_json) in rows
        {
            let board_games: Vec<TeamBoardGame> = boards_json
                .as_deref()
                .and_then(|json| serde_json::from_str(json).ok())
                .unwrap_or_default();
            if let Some(&wi) = idx.get(&w) {
                let tp = &mut out[wi];
                match b {
                    // bye: 1 point, phantom opponent -1
                    None => {
                        // Pairing-allocated byes default to one point. Manually
                        // assigned byes reuse the stored result string to carry
                        // full (1-0), half (1/2-1/2), or zero (0-1) points.
                        let pts = white_points
                            .unwrap_or_else(|| scale(points_for(&result, true).unwrap_or(1.0)));
                        tp.points += pts;
                        tp.games.push(GameRecord {
                            round,
                            opponent_id: -1,
                            opponent_name: "BYE".into(),
                            color: Color::White,
                            points: pts,
                            kind: result
                                .as_deref()
                                .map(GameResultKind::from_stored_result)
                                .unwrap_or_default(),
                            bye_type: bye_type.as_deref().and_then(ByeType::parse),
                            moves: moves.clone(),
                            board_games: board_games.clone(),
                        });
                    }
                    Some(bid) => {
                        if let Some(res) =
                            white_points.or_else(|| points_for(&result, true).map(scale))
                        {
                            tp.points += res;
                            tp.games.push(GameRecord {
                                round,
                                opponent_id: bid,
                                opponent_name: names.get(&bid).cloned().unwrap_or_default(),
                                color: Color::White,
                                points: res,
                                kind: result
                                    .as_deref()
                                    .map(GameResultKind::from_stored_result)
                                    .unwrap_or_default(),
                                bye_type: None,
                                moves: moves.clone(),
                                board_games: board_games.clone(),
                            });
                        }
                    }
                }
            }
            if let Some(bid) = b {
                if let Some(&bi) = idx.get(&bid) {
                    let tp = &mut out[bi];
                    if let Some(res) =
                        black_points.or_else(|| points_for(&result, false).map(scale))
                    {
                        tp.points += res;
                        tp.games.push(GameRecord {
                            round,
                            opponent_id: w,
                            opponent_name: names.get(&w).cloned().unwrap_or_default(),
                            color: Color::Black,
                            points: res,
                            kind: result
                                .as_deref()
                                .map(GameResultKind::from_stored_result)
                                .unwrap_or_default(),
                            bye_type: None,
                            moves: moves.clone(),
                            board_games: board_games.clone(),
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    /// Insert one game row.
    #[allow(clippy::too_many_arguments)]
    fn insert_game(
        &self,
        tid: i64,
        round: u32,
        white: Option<i64>,
        black: Option<i64>,
        result: Option<&str>,
        bracket: Option<&str>,
        grp: Option<&str>,
    ) -> Result<()> {
        self.insert_game_scored(tid, round, white, black, result, bracket, grp, None, None)
    }

    /// Insert one game row, optionally preserving exact side points when they
    /// cannot be represented by the compact result string (for example a
    /// two-match-point team bye or a configurable half-point bye).
    #[allow(clippy::too_many_arguments)]
    fn insert_game_scored(
        &self,
        tid: i64,
        round: u32,
        white: Option<i64>,
        black: Option<i64>,
        result: Option<&str>,
        bracket: Option<&str>,
        grp: Option<&str>,
        points: Option<(Option<f64>, Option<f64>)>,
        bye_type: Option<ByeType>,
    ) -> Result<()> {
        // games.white_id is NOT NULL in v1 schema; byes use white_id with
        // black NULL. For TBD slots (shouldn't happen post-resolution)
        // skip the row.
        let Some(w) = white else { return Ok(()) };
        let (white_points, black_points) = points.unwrap_or((None, None));
        self.conn.execute(
            "INSERT INTO games(tournament_id, round, white_id, black_id, result, white_points, black_points, bracket, grp, bye_type) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![tid, round as i64, w, black, result, white_points, black_points, bracket, grp, bye_type.map(ByeType::as_str)],
        )?;
        Ok(())
    }

    fn stored_result_for_bye(points: f64) -> &'static str {
        if points >= 1.0 {
            "1-0"
        } else if points > 0.0 {
            "1/2-1/2"
        } else {
            // Keep a zero-point bye a played zero rather than marking the
            // recipient as involved in a double forfeit.
            "0-1"
        }
    }

    /// Generate and store pairings for `round`, then advance current_round.
    pub fn pair_round(&self, tid: i64, round: u32) -> Result<Vec<Pairing>> {
        self.pair_round_maybe_external(tid, round, None)
    }

    /// Generate pairings with a specialist external Dutch-system engine.
    /// This is available for individual Swiss tournaments; team Swiss uses a
    /// different FIDE pairing system and therefore keeps the built-in path.
    fn external_pairing_context(
        &self,
        tid: i64,
        round: u32,
        players: &[TournamentPlayer],
    ) -> Result<(TournamentMeta, std::collections::HashSet<i64>)> {
        let (_, format, _, _) = self.tournament(tid)?;
        if format != Format::Swiss {
            bail!("external FIDE Dutch engines pair individual Swiss tournaments only");
        }
        let pending_previous: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round<?2 AND black_id IS NOT NULL AND result IS NULL",
            params![tid, round as i64],
            |r| r.get(0),
        )?;
        if pending_previous > 0 {
            bail!(
                "external Dutch pairing requires completed results for all earlier rounds ({} pending)",
                pending_previous
            );
        }
        let mut assigned_statement = self
            .conn
            .prepare("SELECT white_id, black_id FROM games WHERE tournament_id=?1 AND round=?2")?;
        let assigned: std::collections::HashSet<i64> = assigned_statement
            .query_map(params![tid, round as i64], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .flat_map(|(white, black)| [Some(white), black].into_iter().flatten())
            .collect();
        let unavailable = players
            .iter()
            .filter(|player| !player.player.active || assigned.contains(&player.player.id))
            .map(|player| player.player.id)
            .collect();
        Ok((self.tournament_meta(tid)?, unavailable))
    }

    /// Build the deterministic TRF(x) input that would be sent to an external
    /// exact FIDE Dutch pairing engine for `round`. This is a read-only
    /// interchange/debugging surface; it does not create or alter pairings.
    pub fn external_pairing_input(
        &self,
        tid: i64,
        round: u32,
        javafo_compatible: bool,
    ) -> Result<String> {
        let players = self.tournament_players(tid)?;
        let (meta, unavailable) = self.external_pairing_context(tid, round, &players)?;
        crate::external_pairing::pairing_trfx(
            &meta,
            &players,
            round,
            &unavailable,
            javafo_compatible,
        )
    }

    pub fn pair_round_external(
        &self,
        tid: i64,
        round: u32,
        engine: &ExternalPairingEngine,
    ) -> Result<Vec<Pairing>> {
        self.pair_round_maybe_external(tid, round, Some(engine))
    }

    fn pair_round_maybe_external(
        &self,
        tid: i64,
        round: u32,
        external_engine: Option<&ExternalPairingEngine>,
    ) -> Result<Vec<Pairing>> {
        let (_, format, _rounds, current) = self.tournament(tid)?;
        if round != current + 1 {
            bail!("round {} is not next (current: {})", round, current);
        }
        let players = self.tournament_players(tid)?;
        if players.len() < 2 {
            bail!("need at least 2 players");
        }
        if format.is_swiss() {
            return self.pair_swiss(tid, round, &players, external_engine);
        }
        let existing: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round=?2",
            params![tid, round as i64],
            |r| r.get(0),
        )?;
        if existing > 0 {
            bail!("round {} already paired", round);
        }
        self.pair_scheduled(tid, round, format, &players)
    }

    fn pair_swiss(
        &self,
        tid: i64,
        round: u32,
        players: &[TournamentPlayer],
        external_engine: Option<&ExternalPairingEngine>,
    ) -> Result<Vec<Pairing>> {
        let (_, format, rounds, _) = self.tournament(tid)?;
        if round > rounds {
            bail!("tournament already finished ({} rounds)", rounds);
        }

        // Manual pairings/byes may already exist for this round. Pair only the
        // active players who are not already assigned.
        let mut st = self
            .conn
            .prepare("SELECT white_id, black_id FROM games WHERE tournament_id=?1 AND round=?2")?;
        let assigned: std::collections::HashSet<i64> = st
            .query_map(params![tid, round as i64], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .flat_map(|(w, b)| [Some(w), b].into_iter().flatten())
            .collect();
        let unpaired: Vec<TournamentPlayer> = players
            .iter()
            .filter(|p| p.player.active && !assigned.contains(&p.player.id))
            .cloned()
            .collect();
        if unpaired.is_empty() {
            self.set_round(tid, round)?;
            return Ok(Vec::new());
        }

        let mut pairs = if unpaired.len() == 1 {
            vec![Pairing {
                round,
                white_id: Some(unpaired[0].player.id),
                black_id: None,
                bye: true,
                bracket: None,
                group: None,
            }]
        } else if let Some(engine) = external_engine {
            if format.is_team() {
                bail!(
                    "external FIDE Dutch engines pair individual Swiss tournaments, not team Swiss"
                );
            }
            let (meta, unavailable) = self.external_pairing_context(tid, round, players)?;
            crate::external_pairing::pair_with_external_engine(
                engine,
                &meta,
                players,
                round,
                &unavailable,
            )?
        } else {
            pairing::pair_round_with_options(
                &unpaired,
                round,
                pairing::PairingOptions {
                    acceleration: self.opts(tid)?.acceleration,
                    total_rounds: rounds,
                    win_points: if format.is_team()
                        && self.tournament_meta(tid)?.admin.team_points != "gamepoints"
                    {
                        2.0
                    } else {
                        1.0
                    },
                    ..Default::default()
                },
            )
        };
        let admin = self.tournament_meta(tid)?.admin;
        let configured_bye_points = if format.is_team() {
            admin.team_bye_points
        } else {
            admin.bye_points
        };
        // Keep output stable for arbiters: real games first, bye last.
        pairs.sort_by_key(|p| p.bye);
        for p in &pairs {
            let result = p
                .bye
                .then_some(Self::stored_result_for_bye(configured_bye_points));
            let points = p.bye.then_some((Some(configured_bye_points), None));
            self.insert_game_scored(
                tid,
                round,
                p.white_id,
                p.black_id,
                result,
                None,
                None,
                points,
                p.bye.then_some(ByeType::PairingAllocated),
            )?;
        }
        self.set_round(tid, round)?;
        Ok(pairs)
    }

    /// Schedule-driven formats: regenerate the plan, resolve slots against
    /// completed games, insert the requested round.
    fn pair_scheduled(
        &self,
        tid: i64,
        round: u32,
        format: Format,
        players: &[TournamentPlayer],
    ) -> Result<Vec<Pairing>> {
        let o = self.opts(tid)?;
        let sopts = ScheduleOpts {
            rounds: 0,
            groups: o.groups,
            third_place: o.third_place,
            legs: o.legs,
            current_round: round - 1,
            acceleration: o.acceleration,
        };
        let sched = schedule::schedule(format, players, &sopts);
        let Some(pr) = sched.rounds.iter().find(|r| r.round == round) else {
            bail!("round {} does not exist for this format", round);
        };
        let ctx = Ctx {
            players,
            sched: &sched,
        };
        let mut out = Vec::new();
        for pair in &pr.pairs {
            let w = ctx.resolve(&pair.white);
            let b = pair.black.as_ref().and_then(|s| ctx.resolve(s));
            if pair.bye {
                // RR bye: record as an automatic win (chess convention)
                if let Some(wi) = w {
                    let wid = players[wi].player.id;
                    let admin = self.tournament_meta(tid)?.admin;
                    let bye_points = if format.is_team() {
                        admin.team_bye_points
                    } else {
                        admin.bye_points
                    };
                    self.insert_game_scored(
                        tid,
                        round,
                        Some(wid),
                        None,
                        Some(Self::stored_result_for_bye(bye_points)),
                        None,
                        pair.group.as_deref(),
                        Some((Some(bye_points), None)),
                        Some(ByeType::PairingAllocated),
                    )?;
                    out.push(Pairing {
                        round,
                        white_id: Some(wid),
                        black_id: None,
                        bye: true,
                        bracket: pr.bracket,
                        group: pair.group.clone(),
                    });
                }
                continue;
            }
            let (Some(wi), Some(bi)) = (w, b) else {
                bail!(
                    "round {} has unresolved pairings — complete earlier rounds first",
                    round
                );
            };
            let (wid, bid) = (players[wi].player.id, players[bi].player.id);
            let bracket = pr.bracket.map(|b| match b {
                crate::types::Bracket::Winners => "winners",
                crate::types::Bracket::Losers => "losers",
                crate::types::Bracket::Final => "final",
            });
            self.insert_game(
                tid,
                round,
                Some(wid),
                Some(bid),
                None,
                bracket,
                pair.group.as_deref(),
            )?;
            out.push(Pairing {
                round,
                white_id: Some(wid),
                black_id: Some(bid),
                bye: false,
                bracket: pr.bracket,
                group: pair.group.clone(),
            });
        }
        self.set_round(tid, round)?;
        Ok(out)
    }

    fn player_id(&self, tid: i64, name: &str) -> Result<i64> {
        self.players(tid)?
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .map(|p| p.id)
            .ok_or_else(|| anyhow::anyhow!("player not found: {}", name))
    }

    fn pairing_count_for(&self, tid: i64, round: u32, player_id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round=?2 AND (white_id=?3 OR black_id=?3)",
            params![tid, round as i64, player_id],
            |r| r.get(0),
        )?)
    }

    /// Manually set one pairing before the automatic round pairing is run.
    /// The automatic pairer leaves both players untouched when it fills the
    /// remainder of the round.
    pub fn set_pairing(&self, tid: i64, round: u32, white: &str, black: &str) -> Result<()> {
        let wid = self.player_id(tid, white)?;
        let bid = self.player_id(tid, black)?;
        if wid == bid {
            bail!("a player cannot be paired against themselves");
        }
        for id in [wid, bid] {
            if self.pairing_count_for(tid, round, id)? > 0 {
                bail!("player already has a pairing in round {}", round);
            }
        }
        self.insert_game(tid, round, Some(wid), Some(bid), None, None, None)
    }

    /// Manually assign a full-point (1.0), half-point (0.5), or zero-point
    /// (0.0) bye before automatic pairing fills the rest of the round.
    pub fn assign_bye(&self, tid: i64, round: u32, player: &str, points: f64) -> Result<()> {
        self.assign_bye_with_type(tid, round, player, points, ByeType::Requested)
    }

    /// Assign a bye with an explicit administrative origin. Manual corrections
    /// normally use `Requested`; `PairingAllocated` is available when repairing
    /// or reconstructing a round originally produced by the pairing engine.
    pub fn assign_bye_with_type(
        &self,
        tid: i64,
        round: u32,
        player: &str,
        points: f64,
        bye_type: ByeType,
    ) -> Result<()> {
        let (_, format, _, _) = self.tournament(tid)?;
        if !points.is_finite() || points < 0.0 {
            bail!("bye points must be a non-negative number");
        }
        if !format.is_team() && ![0.0, 0.5, 1.0].contains(&points) {
            bail!("individual bye points must be 0, 0.5, or 1");
        }
        let pid = self.player_id(tid, player)?;
        if self.pairing_count_for(tid, round, pid)? > 0 {
            bail!("player already has a pairing in round {}", round);
        }
        let result = Self::stored_result_for_bye(points);
        self.insert_game_scored(
            tid,
            round,
            Some(pid),
            None,
            Some(result),
            None,
            None,
            Some((Some(points), None)),
            Some(bye_type),
        )
    }

    /// Swap the colors of an unplayed pairing. Color-allocation corrections
    /// are only meaningful before a result exists — afterwards the recorded
    /// outcome is bound to the colors it was played with.
    pub fn swap_colors(&self, tid: i64, round: u32, white: &str, black: &str) -> Result<()> {
        let wid = self.player_id(tid, white)?;
        let bid = self.player_id(tid, black)?;
        let recorded: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?4 AND result IS NOT NULL",
            params![tid, round as i64, wid, bid],
            |r| r.get(0),
        )?;
        if recorded > 0 {
            bail!("the board already has a result — colors are bound to it");
        }
        let updated = self.conn.execute(
            "UPDATE games SET white_id=?4, black_id=?3 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?4",
            params![tid, round as i64, wid, bid],
        )?;
        if updated == 0 {
            bail!("no such pairing in round {round}");
        }
        Ok(())
    }

    /// Replace one player in an unfinished pairing with another player who
    /// is not paired in the round — the manual substitution arbiters make
    /// when the pairing engine's output needs a correction (for example a
    /// player who should not have been paired). The substitution is refused
    /// once the board has a result, when the replacement is already paired
    /// in the round, or when the replacement is the same player.
    pub fn substitute_player(
        &self,
        tid: i64,
        round: u32,
        paired: &str,
        replacement: &str,
    ) -> Result<()> {
        let pid = self.player_id(tid, paired)?;
        let rid = self.player_id(tid, replacement)?;
        if pid == rid {
            bail!("the replacement is the same player");
        }
        // The substituted board must exist and be unfinished.
        let board: Option<(i64, Option<i64>, Option<String>)> = {
            use rusqlite::OptionalExtension;
            let mut st = self.conn.prepare(
                "SELECT white_id, black_id, result FROM games WHERE tournament_id=?1 AND round=?2 AND (white_id=?3 OR black_id=?3) AND black_id IS NOT NULL",
            )?;
            st.query_row(params![tid, round as i64, pid], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?
        };
        let Some((wid, bid, result)) = board else {
            bail!("{paired} has no pairing in round {round}");
        };
        if result.is_some() {
            bail!("the board already has a result — substitutions belong before play");
        }
        // The replacement must be free in this round: no real pairing. A
        // pairing-allocated bye is not busy — the classic substitution is the
        // bye player stepping in while the replaced player leaves the round
        // unpaired (whether they inherit a bye is a separate arbiter call).
        let busy: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round=?2 AND black_id IS NOT NULL AND (white_id=?3 OR black_id=?3)",
            params![tid, round as i64, rid],
            |r| r.get(0),
        )?;
        if busy > 0 {
            bail!("{replacement} is already paired in round {round}");
        }
        let bid = bid.ok_or_else(|| anyhow::anyhow!("bye rows cannot be substituted"))?;
        // The bye transfers to the substituted player: the pairing-allocated
        // bye belongs to whoever ends the round unpaired, including its
        // scored points. The two rows pass each other through a negative
        // sentinel because (tournament, round, white_id) is unique and
        // SQLite checks it per statement — player ids are always positive,
        // so the sentinel can never collide with a real row.
        let sentinel = -(rid.max(1) + 1_000_000);
        self.conn.execute(
            "UPDATE games SET white_id=?4 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id IS NULL",
            params![tid, round as i64, rid, sentinel],
        )?;
        let (new_white, new_black) = if wid == pid { (rid, bid) } else { (wid, rid) };
        self.conn.execute(
            "UPDATE games SET white_id=?4, black_id=?5 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?6",
            params![tid, round as i64, wid, new_white, new_black, bid],
        )?;
        self.conn.execute(
            "UPDATE games SET white_id=?4 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id IS NULL",
            params![tid, round as i64, sentinel, pid],
        )?;
        Ok(())
    }

    /// Remove a previously assigned bye before the round is paired —
    /// correcting a misclick must not require unpairing anything. Only
    /// bye rows (no opponent) are removed; paired games are untouched.
    pub fn remove_bye(&self, tid: i64, round: u32, player: &str) -> Result<()> {
        let pid = self.player_id(tid, player)?;
        self.conn.execute(
            "DELETE FROM games WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id IS NULL",
            params![tid, round as i64, pid],
        )?;
        Ok(())
    }

    /// Exclude/withdraw a player from future pairings while preserving their
    /// results for tiebreaks and reports.
    pub fn exclude_player(&self, tid: i64, player: &str, round: Option<u32>) -> Result<()> {
        let pid = self.player_id(tid, player)?;
        let inferred_round = match round {
            Some(round) => Some(round),
            None => {
                let (_, _, _, current_round) = self.tournament(tid)?;
                if current_round == 0 {
                    Some(1)
                } else {
                    let pending: i64 = self.conn.query_row(
                        "SELECT COUNT(*) FROM games WHERE tournament_id=?1 AND round=?2 AND black_id IS NOT NULL AND result IS NULL",
                        params![tid, current_round as i64],
                        |row| row.get(0),
                    )?;
                    Some(if pending > 0 {
                        current_round
                    } else {
                        current_round + 1
                    })
                }
            }
        };
        // A player can withdraw, re-enter, and withdraw again. Keep the
        // earliest first-missed round unless the arbiter explicitly supplies a
        // correction; the tie-break analyzer skips rounds for which real games
        // exist, so retaining the full history is exact rather than cumulative.
        let stored_round: Option<i64> = self.conn.query_row(
            "SELECT withdrawn_round FROM players WHERE tournament_id=?1 AND id=?2",
            params![tid, pid],
            |row| row.get(0),
        )?;
        let effective_round = match round {
            Some(explicit) => Some(explicit),
            None => match (stored_round.map(|value| value as u32), inferred_round) {
                (Some(stored), Some(inferred)) => Some(stored.min(inferred)),
                (Some(stored), None) => Some(stored),
                (None, inferred) => inferred,
            },
        };
        self.conn.execute(
            "UPDATE players SET active=0, withdrawn_round=?3 WHERE tournament_id=?1 AND id=?2",
            params![tid, pid, effective_round.map(|r| r as i64)],
        )?;
        Ok(())
    }

    /// Re-include a previously excluded player in future pairings. The first
    /// withdrawal round is retained as history: if the player missed rounds
    /// before rejoining, those missing rounds are still voluntary zero-point
    /// unplayed rounds for tie-break purposes.
    pub fn continue_player(&self, tid: i64, player: &str) -> Result<()> {
        let pid = self.player_id(tid, player)?;
        self.conn.execute(
            "UPDATE players SET active=1 WHERE tournament_id=?1 AND id=?2",
            params![tid, pid],
        )?;
        Ok(())
    }

    /// Record a played result for a pairing in `round`.
    /// Resolve the first player with a case-insensitive ASCII name match.
    /// This mirrors the historical in-memory `eq_ignore_ascii_case` search
    /// (players are ordered by id) without loading the complete participant
    /// list for every entered result — an important linear-to-constant
    /// improvement in thousand-player events.
    fn player_id_by_name(&self, tid: i64, name: &str) -> Result<Option<i64>> {
        use rusqlite::OptionalExtension;
        let mut statement = self.conn.prepare_cached(
            "SELECT id FROM players WHERE tournament_id=?1 AND lower(name)=lower(?2) ORDER BY id LIMIT 1",
        )?;
        Ok(statement
            .query_row(params![tid, name], |row| row.get(0))
            .optional()?)
    }

    /// score: 1 | 0.5 | 0 from White's perspective.
    pub fn record_result(
        &self,
        tid: i64,
        round: u32,
        white: &str,
        black: &str,
        score: f64,
    ) -> Result<()> {
        self.record_result_with_kind(tid, round, white, black, score, GameResultKind::Played)
    }

    /// Record a played or forfeit result. For forfeit kinds the score must be
    /// the corresponding score from White's perspective (1, 0, or 0 for a
    /// double forfeit).
    pub fn record_result_with_kind(
        &self,
        tid: i64,
        round: u32,
        white: &str,
        black: &str,
        score: f64,
        kind: GameResultKind,
    ) -> Result<()> {
        self.record_result_with_kind_and_moves(tid, round, white, black, score, kind, None)
    }

    /// Record a result plus optional SAN movetext used by PGN export.
    #[allow(clippy::too_many_arguments)]
    pub fn record_result_with_kind_and_moves(
        &self,
        tid: i64,
        round: u32,
        white: &str,
        black: &str,
        score: f64,
        kind: GameResultKind,
        moves: Option<&str>,
    ) -> Result<()> {
        self.record_result_with_kind_moves_and_points(
            tid, round, white, black, score, kind, moves, None,
        )
    }

    /// Record a result while optionally preserving exact aggregate side
    /// points. Team events scored by game points commonly need totals such as
    /// 4.5-3.5 which cannot be represented by the compact PGN/TRF result
    /// string alone; individual events normally omit this override.
    #[allow(clippy::too_many_arguments)]
    pub fn record_result_with_kind_moves_and_points(
        &self,
        tid: i64,
        round: u32,
        white: &str,
        black: &str,
        score: f64,
        kind: GameResultKind,
        moves: Option<&str>,
        explicit_points: Option<(f64, f64)>,
    ) -> Result<()> {
        self.record_result_with_kind_moves_points_and_boards(
            tid,
            round,
            white,
            black,
            score,
            kind,
            moves,
            explicit_points,
            None,
        )
    }

    /// Record a team result together with independent color-accurate board
    /// games. Board data is validated against both structured rosters, the
    /// configured board count/order policy, reciprocal individual results, and
    /// the aggregate team score before it is persisted.
    #[allow(clippy::too_many_arguments)]
    pub fn record_result_with_kind_moves_points_and_boards(
        &self,
        tid: i64,
        round: u32,
        white: &str,
        black: &str,
        score: f64,
        kind: GameResultKind,
        moves: Option<&str>,
        explicit_points: Option<(f64, f64)>,
        board_games: Option<&[TeamBoardGame]>,
    ) -> Result<()> {
        let (_, format, _, _) = self.tournament(tid)?;
        if decisive_only(format) && (score == 0.5 || kind == GameResultKind::DoubleForfeit) {
            bail!(
                "{} requires a winner — draws and double forfeits are not allowed",
                format.as_str()
            );
        }
        let expected = match kind {
            GameResultKind::WhiteForfeitWin => 1.0,
            GameResultKind::BlackForfeitWin | GameResultKind::DoubleForfeit => 0.0,
            GameResultKind::Played => score,
            GameResultKind::Pending => bail!("pending is not a recordable result kind"),
        };
        if (score - expected).abs() > f64::EPSILON {
            bail!("score does not match forfeit result kind");
        }
        let result = kind.stored_result(score);
        let meta = self.tournament_meta(tid)?;
        let wid = self.player_id_by_name(tid, white)?;
        let bid = self.player_id_by_name(tid, black)?;
        let (wid, bid) = match (wid, bid) {
            (Some(w), Some(b)) => (w, b),
            _ => bail!("player not found (white={:?} black={:?})", white, black),
        };
        if let Some(boards) = board_games {
            if !format.is_team() {
                bail!("board-level results are only valid for team tournaments");
            }
            if boards.is_empty() {
                bail!("an empty board-result array would erase existing board data; omit the boards input for an aggregate-only update");
            }
            let player_rows = self.players(tid)?;
            let first = player_rows
                .iter()
                .find(|player| player.id == wid)
                .ok_or_else(|| anyhow::anyhow!("white/first team row not found"))?;
            let second = player_rows
                .iter()
                .find(|player| player.id == bid)
                .ok_or_else(|| anyhow::anyhow!("black/second team row not found"))?;
            let problems = crate::team::validate_board_match(
                first,
                second,
                boards,
                meta.admin.board_count,
                meta.admin.check_board_order,
                explicit_points,
            );
            if !problems.is_empty() {
                bail!("invalid team board results: {}", problems.join("; "));
            }
            let totals = crate::team::team_board_totals(boards);
            let outcome_valid = if (totals.0 - totals.1).abs() < 0.001 {
                score == 0.5
            } else if totals.0 > totals.1 {
                score == 1.0
            } else {
                score == 0.0
            };
            if kind == GameResultKind::Played && !outcome_valid {
                bail!(
                    "board aggregate {:.1}-{:.1} does not match the entered team outcome",
                    totals.0,
                    totals.1
                );
            }
            for board in boards {
                if let Some(board_moves) = board.moves.as_deref().filter(|m| !m.trim().is_empty()) {
                    let expected = match (board.white_points, board.black_points) {
                        (1.0, 0.0) => Some("1-0"),
                        (0.0, 1.0) => Some("0-1"),
                        (0.5, 0.5) => Some("1/2-1/2"),
                        _ => None,
                    };
                    let validation =
                        crate::pgn::validate_movetext_for_result(board_moves, expected);
                    if validation.is_none_or(|game| {
                        game.diagnostics
                            .iter()
                            .any(|diagnostic| diagnostic.severity == crate::pgn::PgnSeverity::Error)
                    }) {
                        bail!("board {} movetext is not valid SAN", board.board);
                    }
                }
            }
        }
        let moves = moves.and_then(|m| {
            let normalized = crate::pgn::canonicalize_movetext(m);
            (!normalized.is_empty()).then_some(normalized)
        });
        if explicit_points.is_some() && kind != GameResultKind::Played {
            bail!("custom aggregate points are only valid for played results");
        }
        if let Some((white_points, black_points)) = explicit_points {
            if !white_points.is_finite()
                || !black_points.is_finite()
                || white_points < 0.0
                || black_points < 0.0
            {
                bail!("custom aggregate points must be finite non-negative numbers");
            }
        }
        // Standard win/draw/loss results remain symbolic in the `result`
        // column so the tournament's configured scoring scale is applied when
        // standings history is materialized. Exact aggregate points are stored
        // only for game-points team matches where the compact result token is
        // insufficient (for example 4.5-3.5).
        // An aggregate-only correction must not silently diverge from a board
        // sheet already stored on the pairing. Omitting `board_games` means
        // "keep the existing sheet", so validate the new aggregate against it;
        // callers must supply a corrected sheet when the board results change.
        let mut existing_board_totals = None;
        if board_games.is_none() {
            use rusqlite::OptionalExtension;
            let existing_json: Option<String> = self
                .conn
                .query_row(
                    "SELECT boards_json FROM games WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?4",
                    params![tid, round as i64, wid, bid],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            if let Some(existing_json) = existing_json {
                let existing_boards: Vec<TeamBoardGame> =
                    serde_json::from_str(&existing_json).unwrap_or_default();
                if !existing_boards.is_empty() {
                    let totals = crate::team::team_board_totals(&existing_boards);
                    existing_board_totals = Some(totals);
                    if let Some((expected_white, expected_black)) = explicit_points {
                        if (totals.0 - expected_white).abs() > 0.001
                            || (totals.1 - expected_black).abs() > 0.001
                        {
                            bail!(
                                "existing board aggregate {:.1}-{:.1} does not match the corrected team score {:.1}-{:.1}; supply corrected board results",
                                totals.0,
                                totals.1,
                                expected_white,
                                expected_black
                            );
                        }
                    } else if kind == GameResultKind::Played {
                        let outcome_valid = if (totals.0 - totals.1).abs() < 0.001 {
                            score == 0.5
                        } else if totals.0 > totals.1 {
                            score == 1.0
                        } else {
                            score == 0.0
                        };
                        if !outcome_valid {
                            bail!(
                                "existing board aggregate {:.1}-{:.1} does not match the corrected team outcome; supply corrected board results",
                                totals.0,
                                totals.1
                            );
                        }
                    }
                }
            }
        }
        // In game-points team tournaments a validated board sheet is the
        // authoritative exact aggregate. Persist those totals even when the
        // caller supplied only the compact outcome (1/0.5/0); otherwise the
        // stored result would later be inflated to the full-board win scale.
        let mut effective_explicit_points = if format.is_team() {
            if meta.admin.team_points == "gamepoints" {
                board_games
                    .map(crate::team::team_board_totals)
                    .or(explicit_points)
            } else {
                // Match-point team standings must remain 2/1/0 (or the
                // configured match scale). Exact board aggregates are still
                // validated and retained inside the board sheet, but they are
                // not tournament match points and must not replace them.
                None
            }
        } else {
            explicit_points
        };
        if effective_explicit_points.is_none()
            && board_games.is_none()
            && format.is_team()
            && meta.admin.team_points == "gamepoints"
        {
            // Keeping the existing board sheet also keeps the exact aggregate
            // represented by that sheet. Rewriting the same totals here avoids
            // erasing them with NULL when an arbiter corrects only the compact
            // outcome or movetext.
            effective_explicit_points = existing_board_totals;
        }
        let (white_points, black_points) = effective_explicit_points
            .map(|(white, black)| (Some(white), Some(black)))
            .unwrap_or((None, None));
        let boards_json = board_games
            .map(serde_json::to_string)
            .transpose()
            .context("serialize board-level team results")?;
        let mut update = self.conn.prepare_cached(
            "UPDATE games SET result=?4, moves=COALESCE(?6, moves), white_points=?7, black_points=?8, boards_json=COALESCE(?9, boards_json) WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?5",
        )?;
        let n = update.execute(params![
            tid,
            round as i64,
            wid,
            result,
            bid,
            moves,
            white_points,
            black_points,
            boards_json
        ])?;
        if n == 0 {
            bail!("no pairing for {} vs {} in round {}", white, black, round);
        }
        Ok(())
    }

    /// Record a played/forfeit result using the starting numbers shown in
    /// chess-results.com pairing tables rather than potentially ambiguous
    /// display names.
    pub fn record_result_by_seeds(
        &self,
        tid: i64,
        round: u32,
        white_seed: i64,
        black_seed: i64,
        score: f64,
        kind: GameResultKind,
    ) -> Result<()> {
        use rusqlite::OptionalExtension;
        let player_by_seed = |seed: i64| -> Result<Option<i64>> {
            Ok(self
                .conn
                .query_row(
                    "SELECT id FROM players WHERE tournament_id=?1 AND seed=?2 ORDER BY id LIMIT 1",
                    params![tid, seed],
                    |row| row.get(0),
                )
                .optional()?)
        };
        let white = player_by_seed(white_seed)?
            .ok_or_else(|| anyhow::anyhow!("no player with starting number {}", white_seed))?;
        let black = player_by_seed(black_seed)?
            .ok_or_else(|| anyhow::anyhow!("no player with starting number {}", black_seed))?;
        let result = kind.stored_result(score);
        let n = self.conn.execute(
            "UPDATE games SET result=?4 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?5",
            params![tid, round as i64, white, result, black],
        )?;
        if n == 0 {
            bail!(
                "no pairing for starting numbers {} vs {} in round {}",
                white_seed,
                black_seed,
                round
            );
        }
        Ok(())
    }

    /// Tournament players augmented with pending pairings as explicit
    /// zero-point `Pending` game records. This is intended for round print
    /// layouts only; use `tournament_players` for pairing, standings, TRF, and
    /// rating exports so unfinished games cannot masquerade as losses.
    pub fn tournament_players_with_pending(&self, tid: i64) -> Result<Vec<TournamentPlayer>> {
        let mut out = self.tournament_players(tid)?;
        let idx: std::collections::HashMap<i64, usize> = out
            .iter()
            .enumerate()
            .map(|(i, p)| (p.player.id, i))
            .collect();
        let names: std::collections::HashMap<i64, String> = out
            .iter()
            .map(|p| (p.player.id, p.player.name.clone()))
            .collect();
        let mut st = self.conn.prepare(
            "SELECT round, white_id, black_id, moves FROM games WHERE tournament_id=?1 AND black_id IS NOT NULL AND result IS NULL ORDER BY round, id",
        )?;
        let rows = st.query_map(params![tid], |r| {
            Ok((
                r.get::<_, i64>(0)? as u32,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        for row in rows {
            let (round, white, black, moves) = row?;
            if let Some(&wi) = idx.get(&white) {
                out[wi].games.push(GameRecord {
                    round,
                    opponent_id: black,
                    opponent_name: names.get(&black).cloned().unwrap_or_default(),
                    color: Color::White,
                    points: 0.0,
                    kind: GameResultKind::Pending,
                    bye_type: None,
                    moves: moves.clone(),
                    board_games: Vec::new(),
                });
            }
            if let Some(&bi) = idx.get(&black) {
                out[bi].games.push(GameRecord {
                    round,
                    opponent_id: white,
                    opponent_name: names.get(&white).cloned().unwrap_or_default(),
                    color: Color::Black,
                    points: 0.0,
                    kind: GameResultKind::Pending,
                    bye_type: None,
                    moves,
                    board_games: Vec::new(),
                });
            }
        }
        Ok(out)
    }

    /// Pairings of a round with names resolved.
    pub fn round_pairings(&self, tid: i64, round: u32) -> Result<Vec<RoundRow>> {
        let names: std::collections::HashMap<i64, String> = self
            .players(tid)?
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect();
        let mut st = self.conn.prepare(
            "SELECT white_id, black_id, result FROM games WHERE tournament_id=?1 AND round=?2 ORDER BY id",
        )?;
        let rows = st.query_map(params![tid, round as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (w, b, res) = row?;
            out.push((
                names.get(&w).cloned().unwrap_or_default(),
                b.and_then(|id| names.get(&id).cloned()),
                res,
            ));
        }
        Ok(out)
    }

    /// Full schedule plan for wasm/JSON consumers.
    pub fn schedule_json(&self, tid: i64) -> Result<serde_json::Value> {
        let (_, format, _, current) = self.tournament(tid)?;
        let players = self.tournament_players(tid)?;
        let o = self.opts(tid)?;
        let sopts = ScheduleOpts {
            rounds: self.tournament(tid)?.2,
            groups: o.groups,
            third_place: o.third_place,
            legs: o.legs,
            current_round: current,
            acceleration: o.acceleration,
        };
        Ok(serde_json::to_value(schedule::schedule(
            format, &players, &sopts,
        ))?)
    }

    pub fn standings(&self, tid: i64) -> Result<Vec<Standing>> {
        let players = self.tournament_players(tid)?;
        let meta = self.tournament_meta(tid)?;
        // `tournaments.current_round` is the latest paired round, which can be
        // ahead of the results actually included in the table (especially in
        // Swiss events after the next round has been published). Withdrawal
        // synthesis must stop at the latest entered/awarded result instead.
        let standings_round: Option<i64> = self.conn.query_row(
            "SELECT MAX(round) FROM games WHERE tournament_id=?1 AND result IS NOT NULL",
            params![tid],
            |row| row.get(0),
        )?;
        Ok(tiebreak::ordered_standings_with_context(
            &players,
            &meta.admin.tiebreaks,
            meta.tiebreak_context(standings_round.unwrap_or(0).max(0) as u32),
        ))
    }

    /// Store or replace SAN movetext for an existing pairing row.
    pub fn update_game_moves(
        &self,
        tid: i64,
        round: u32,
        white_id: i64,
        black_id: i64,
        moves: &str,
    ) -> Result<bool> {
        let rows = self.conn.execute(
            "UPDATE games SET moves=?5 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?4",
            params![tid, round as i64, white_id, black_id, moves],
        )?;
        Ok(rows > 0)
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_historical_game(
        &self,
        tid: i64,
        round: u32,
        white_id: i64,
        black_id: Option<i64>,
        result: Option<&str>,
        moves: Option<&str>,
        white_points: Option<f64>,
        black_points: Option<f64>,
        bye_type: Option<ByeType>,
        board_games: Option<&[TeamBoardGame]>,
    ) -> Result<()> {
        let boards_json = board_games
            .filter(|boards| !boards.is_empty())
            .map(serde_json::to_string)
            .transpose()
            .context("serialize historical board-level team results")?;
        self.conn.execute(
            "INSERT OR REPLACE INTO games(tournament_id,round,white_id,black_id,result,moves,white_points,black_points,bye_type,boards_json) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                tid,
                round as i64,
                white_id,
                black_id,
                result,
                moves,
                white_points,
                black_points,
                bye_type.map(ByeType::as_str),
                boards_json
            ],
        )?;
        Ok(())
    }

    /// Import an offline tournament-state package as a new tournament. Player
    /// ids are remapped; game histories are reconstructed from white-side
    /// records (including byes) without treating them as newly entered results.
    pub fn import_offline_package(
        &self,
        package: &crate::offline::OfflineTournamentPackage,
    ) -> Result<i64> {
        let meta = &package.tournament;
        let format = meta.format.unwrap_or(Format::Swiss);
        let tid = self.create_tournament_with_meta(
            meta,
            format,
            meta.rounds,
            package.groups.unwrap_or(4),
            package.third_place.unwrap_or(false),
            package.legs.unwrap_or(2),
        )?;
        let mut id_map = std::collections::HashMap::new();
        for player in &package.players {
            let new_id = self.add_player_record(tid, &player.player)?;
            id_map.insert(player.player.id, new_id);
            if !player.player.active {
                if let Some(round) = player.player.withdrawn_round {
                    self.conn.execute(
                        "UPDATE players SET active=0,withdrawn_round=?3 WHERE tournament_id=?1 AND id=?2",
                        params![tid, new_id, round as i64],
                    )?;
                }
            }
        }
        let mut inserted = std::collections::BTreeSet::new();
        for player in &package.players {
            let Some(&white_id) = id_map.get(&player.player.id) else {
                continue;
            };
            for game in &player.games {
                if game.color != Color::White {
                    continue;
                }
                let black_id = if game.opponent_id >= 0 {
                    id_map.get(&game.opponent_id).copied()
                } else {
                    None
                };
                let key = (game.round, white_id, black_id);
                if !inserted.insert(key) {
                    continue;
                }
                // Team game-point matches are not complements of one (for
                // example 2.5-1.5), so preserve the reciprocal serialized
                // score explicitly instead of reconstructing it from the
                // compact result token.
                let black_points = if game.opponent_id >= 0 {
                    package
                        .players
                        .iter()
                        .find(|opponent| opponent.player.id == game.opponent_id)
                        .and_then(|opponent| {
                            opponent
                                .games
                                .iter()
                                .find(|reciprocal| {
                                    reciprocal.round == game.round
                                        && reciprocal.opponent_id == player.player.id
                                })
                                .map(|reciprocal| reciprocal.points)
                        })
                } else {
                    None
                };
                let outcome_score = if game.kind == GameResultKind::Played {
                    if let Some(black_points) = black_points {
                        if (game.points - black_points).abs() < 0.001 {
                            0.5
                        } else if game.points > black_points {
                            1.0
                        } else {
                            0.0
                        }
                    } else {
                        game.points
                    }
                } else {
                    game.points
                };
                let result = match game.kind {
                    GameResultKind::Pending => None,
                    kind => Some(kind.stored_result(outcome_score)),
                };
                let completed = game.kind != GameResultKind::Pending;
                self.insert_historical_game(
                    tid,
                    game.round,
                    white_id,
                    black_id,
                    result,
                    game.moves.as_deref(),
                    completed.then_some(game.points),
                    black_points.filter(|_| completed),
                    game.bye_type,
                    completed.then_some(game.board_games.as_slice()),
                )?;
            }
        }
        let max_round = package
            .players
            .iter()
            .flat_map(|p| p.games.iter().map(|g| g.round))
            .max()
            .unwrap_or(0);
        self.set_round(tid, max_round)?;
        Ok(tid)
    }

    /// Create a locally managed rating-list version and insert its entries.
    /// Lists are immutable versions; importing a newer list creates a new id,
    /// matching the tournament-arbiter workflow of keeping the old list for
    /// already-started events.
    pub fn create_rating_list(
        &self,
        name: &str,
        source: Option<&str>,
        entries: &[RatingListEntry],
    ) -> Result<i64> {
        self.create_rating_list_iter(name, source, None, entries.iter().cloned())
    }

    /// Atomically create one immutable version from a fallible lazy entry
    /// iterator. An iterator error aborts the transaction before commit.
    pub fn create_rating_list_result_iter<I>(
        &self,
        name: &str,
        source: Option<&str>,
        provenance: Option<&RatingListProvenance>,
        entries: I,
    ) -> Result<i64>
    where
        I: IntoIterator<Item = Result<RatingListEntry>>,
    {
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let result = (|| {
            let provenance_json = provenance.map(serde_json::to_string).transpose()?;
            let source_key = provenance.and_then(|item| item.source_key.as_deref());
            self.conn.execute(
                "INSERT INTO rating_lists(name,source,source_key,provenance_json,active) VALUES(?1,?2,?3,?4,1)",
                params![name, source, source_key, provenance_json],
            )?;
            let list_id = self.conn.last_insert_rowid();
            let mut statement = self.conn.prepare(
                "INSERT INTO rating_entries(list_id,name,title,rating,fide_id,federation,sex,birth_date,club,national_id,chess_results_uid,admin_json) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            )?;
            let mut count = 0usize;
            for item in entries {
                let entry = item?;
                statement.execute(params![
                    list_id,
                    entry.name,
                    entry.title,
                    entry.rating,
                    entry.fide_id,
                    entry.federation,
                    entry.sex,
                    entry.birth_date,
                    entry.club,
                    entry.national_id,
                    entry.chess_results_uid,
                    serde_json::to_string(&entry.admin).ok()
                ])?;
                count += 1;
            }
            drop(statement);
            if count == 0 {
                anyhow::bail!("rating-list source did not contain any importable player rows");
            }
            if let Some(source_key) = source_key {
                self.conn.execute(
                    "UPDATE rating_lists SET active=0 WHERE source_key=?1 AND id<>?2",
                    params![source_key, list_id],
                )?;
            }
            self.conn.execute_batch("COMMIT")?;
            Ok(list_id)
        })();
        if result.is_err() {
            let _ = self.conn.execute_batch("ROLLBACK");
        }
        result
    }

    /// Atomically create one immutable version from a lazy entry iterator.
    /// The SQLite transaction is committed only after every row has been
    /// inserted, so parse/storage failure or process termination cannot expose
    /// a partial version. Managed-source versions atomically replace the active
    /// flag of older versions of the same source while retaining those versions
    /// for rollback and auditability.
    pub fn create_rating_list_iter<I>(
        &self,
        name: &str,
        source: Option<&str>,
        provenance: Option<&RatingListProvenance>,
        entries: I,
    ) -> Result<i64>
    where
        I: IntoIterator<Item = RatingListEntry>,
    {
        self.create_rating_list_result_iter(name, source, provenance, entries.into_iter().map(Ok))
    }

    /// Activate one retained immutable version. For managed sources this is a
    /// single atomic SQLite statement that simultaneously deactivates the other
    /// versions of that source. Independent manual lists remain active.
    pub fn activate_rating_list(&self, list_id: i64) -> Result<()> {
        let source_key: Option<String> = self
            .conn
            .query_row(
                "SELECT source_key FROM rating_lists WHERE id=?1",
                params![list_id],
                |row| row.get(0),
            )
            .with_context(|| format!("rating-list version {list_id} does not exist"))?;
        self.conn.execute(
            "UPDATE rating_lists
             SET active=CASE
               WHEN id=?1 THEN 1
               WHEN ?2 IS NOT NULL AND source_key=?2 THEN 0
               ELSE active
             END",
            params![list_id, source_key],
        )?;
        Ok(())
    }

    /// List installed rating-list versions as (id, name, source, entry count, imported_at).
    pub fn rating_lists(&self) -> Result<Vec<RatingListSummary>> {
        let mut st = self.conn.prepare(
            "SELECT l.id,l.name,l.source,COUNT(e.id),l.imported_at FROM rating_lists l LEFT JOIN rating_entries e ON e.list_id=l.id GROUP BY l.id ORDER BY l.id DESC",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get::<_, i64>(3)? as usize,
                r.get(4)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// List installed immutable versions with active/rollback and provenance metadata.
    pub fn rating_list_infos(&self) -> Result<Vec<RatingListInfo>> {
        let mut st = self.conn.prepare(
            "SELECT l.id,l.name,l.source,COUNT(e.id),l.imported_at,l.active,l.provenance_json
             FROM rating_lists l LEFT JOIN rating_entries e ON e.list_id=l.id
             GROUP BY l.id ORDER BY l.id DESC",
        )?;
        let rows = st.query_map([], |r| {
            let provenance_json: Option<String> = r.get(6)?;
            Ok(RatingListInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                source: r.get(2)?,
                entry_count: r.get::<_, i64>(3)? as usize,
                imported_at: r.get(4)?,
                active: r.get::<_, i64>(5)? != 0,
                provenance: provenance_json.and_then(|json| serde_json::from_str(&json).ok()),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn rating_entry_from_row(&self, r: &rusqlite::Row<'_>) -> rusqlite::Result<RatingListEntry> {
        Ok(RatingListEntry {
            id: r.get(0)?,
            name: r.get(1)?,
            title: r.get(2)?,
            rating: r.get(3)?,
            fide_id: r.get(4)?,
            federation: r.get(5)?,
            sex: r.get(6)?,
            birth_date: r.get(7)?,
            club: r.get(8)?,
            national_id: r.get(9)?,
            chess_results_uid: r.get(10)?,
            admin: r
                .get::<_, Option<String>>(11)?
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_default(),
        })
    }

    /// All entries in one locally installed rating-list version, including an
    /// inactive retained version when explicitly requested for audit/rollback.
    pub fn rating_list_entries(&self, list_id: i64) -> Result<Vec<RatingListEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id,name,title,rating,fide_id,federation,sex,birth_date,club,national_id,chess_results_uid,admin_json FROM rating_entries WHERE list_id=?1 ORDER BY name",
        )?;
        let rows = st.query_map(params![list_id], |r| self.rating_entry_from_row(r))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Search installed rating entries by partial name, exact FIDE id, exact
    /// national id, federation prefix, or a `f<id>` FIDE-id shorthand.
    pub fn search_rating_entries(
        &self,
        query: &str,
        list_id: Option<i64>,
        limit: usize,
    ) -> Result<Vec<RatingListEntry>> {
        self.search_rating_entries_filtered(query, list_id, None, None, limit)
    }

    /// Search installed rating entries with optional inclusive international
    /// rating bounds. Without an explicit version only active versions are
    /// searched; an explicit retained/inactive version remains inspectable.
    pub fn search_rating_entries_filtered(
        &self,
        query: &str,
        list_id: Option<i64>,
        min_rating: Option<i64>,
        max_rating: Option<i64>,
        limit: usize,
    ) -> Result<Vec<RatingListEntry>> {
        let q = query.trim();
        // Swiss-Manager operators commonly type F<id> for a FIDE-id lookup.
        // Treat that shorthand as the numeric id while retaining ordinary
        // text behaviour for every other query.
        let q = q
            .strip_prefix(['f', 'F'])
            .filter(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
            .unwrap_or(q);
        let sql = format!(
            "SELECT id,name,title,rating,fide_id,federation,sex,birth_date,club,national_id,chess_results_uid,admin_json              FROM rating_entries              WHERE (?1='' OR lower(name) LIKE '%'||lower(?1)||'%' OR CAST(COALESCE(fide_id,0) AS TEXT)=?1 OR COALESCE(national_id,'')=?1 OR lower(federation)=lower(?1))              AND (?2 IS NULL OR list_id=?2)              AND (?2 IS NOT NULL OR list_id IN (SELECT id FROM rating_lists WHERE active=1))              AND (?3 IS NULL OR (rating IS NOT NULL AND rating>=?3))              AND (?4 IS NULL OR (rating IS NOT NULL AND rating<=?4))              ORDER BY rating IS NULL, rating DESC, name LIMIT {}",
            limit.max(1)
        );
        let mut st = self.conn.prepare(&sql)?;
        let entries = st
            .query_map(params![q, list_id, min_rating, max_rating], |r| {
                self.rating_entry_from_row(r)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(entries)
    }

    /// Build a reviewable update report without mutating any tournament player.
    pub fn plan_rating_list_update(
        &self,
        tid: i64,
        list_id: i64,
        overwrite_identifiers: bool,
    ) -> Result<crate::rating_refresh::RatingRefreshReport> {
        let entries = self.rating_list_entries(list_id)?;
        let players = self
            .players(tid)?
            .into_iter()
            .map(|player| (player.id.to_string(), player))
            .collect::<Vec<_>>();
        Ok(crate::rating_refresh::plan_rating_refresh(
            &players,
            &entries,
            overwrite_identifiers,
        ))
    }

    /// Apply a previously reviewed refresh report. Rows without an updated
    /// player (ambiguous/unmatched) are deliberately skipped.
    pub fn apply_rating_refresh_report(
        &self,
        report: &crate::rating_refresh::RatingRefreshReport,
    ) -> Result<usize> {
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let result = (|| {
            let mut applied = 0usize;
            for row in &report.rows {
                if row.status != crate::rating_refresh::RatingRefreshStatus::Updated {
                    continue;
                }
                if let Some(player) = &row.updated_player {
                    self.update_player_record(player)?;
                    applied += 1;
                }
            }
            self.conn.execute_batch("COMMIT")?;
            Ok(applied)
        })();
        if result.is_err() {
            let _ = self.conn.execute_batch("ROLLBACK");
        }
        result
    }

    /// Refresh tournament player metadata conservatively. This compatibility
    /// path uses the same staged matcher and conflict-preserving rules as the
    /// explicit preview workflow; use plan_rating_list_update to review changes
    /// before applying them.
    pub fn update_players_from_rating_list(&self, tid: i64, list_id: i64) -> Result<usize> {
        let report = self.plan_rating_list_update(tid, list_id, false)?;
        self.apply_rating_refresh_report(&report)
    }

    pub fn export(&self, tid: i64) -> Result<serde_json::Value> {
        let (name, format, rounds, current) = self.tournament(tid)?;
        Ok(serde_json::json!({
            "tournament": {"id": tid, "name": name, "format": format.as_str(),
                           "rounds": rounds, "current_round": current,
                           "metadata": self.tournament_meta(tid).ok()},
            "players": self.players(tid)?,
            "standings": self.standings(tid)?,
            "schedule": self.schedule_json(tid).ok(),
            "games": self.round_pairings(tid, current).ok(),
        }))
    }
}
