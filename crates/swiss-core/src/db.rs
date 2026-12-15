use crate::external_pairing::ExternalPairingEngine;
use crate::pairing;
use crate::report::TournamentMeta;
use crate::schedule::{self, Ctx, ScheduleOpts};
use crate::tiebreak;
use crate::types::{
    Acceleration, Color, Format, GameRecord, GameResultKind, Pairing, Player, Standing,
    TournamentPlayer,
};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};

pub struct Store {
    conn: Connection,
}

/// (id, name, format, rounds, current_round)
pub type TournamentInfo = (i64, String, Format, u32, u32);

/// (white name, black name or None for bye, result or None if pending)
pub type RoundRow = (String, Option<String>, Option<String>);

type StoredGameRow = (u32, i64, Option<i64>, Option<String>, Option<String>);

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
               bracket TEXT, grp TEXT,
               UNIQUE(tournament_id, round, white_id));",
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
        ensure_column(&conn, "games", "moves", "moves TEXT")?;
        ensure_column(&conn, "games", "bracket", "bracket TEXT")?;
        ensure_column(&conn, "games", "grp", "grp TEXT")?;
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
        self.conn.execute(
            "INSERT INTO tournaments(name, format, rounds, acceleration, groups_n, third_place, legs, city, federation, start_date, end_date, chief_arbiter, deputy_arbiter, time_control) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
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
                meta.time_control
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
    pub fn tournament_meta(&self, tid: i64) -> Result<TournamentMeta> {
        self.conn
            .query_row(
                "SELECT name, city, federation, start_date, end_date, chief_arbiter, deputy_arbiter, time_control, rounds, format, acceleration FROM tournaments WHERE id=?1",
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
                    })
                },
            )
            .with_context(|| format!("tournament {} not found", tid))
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
        self.conn.execute(
            "INSERT INTO players(tournament_id, name, title, rating, fide_id, seed, grp, federation, sex, birth_date, club, national_id, chess_results_uid) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![tid, name, title, rating, fide_id, seed, group, federation, sex, birth_date, club, national_id, chess_results_uid],
        )?;
        Ok(self.conn.last_insert_rowid())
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
            "SELECT id, name, title, rating, fide_id, seed, grp, active, withdrawn_round, federation, sex, birth_date, club, national_id, chess_results_uid FROM players WHERE tournament_id=?1 ORDER BY id",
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
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Players with points and per-player game history.
    pub fn tournament_players(&self, tid: i64) -> Result<Vec<TournamentPlayer>> {
        let players = self.players(tid)?;
        // (round, white_id, black_id, result, moves)
        let mut st = self.conn.prepare(
            "SELECT round, white_id, black_id, result, moves FROM games WHERE tournament_id=?1 ORDER BY round, id",
        )?;
        let rows: Vec<StoredGameRow> = st
            .query_map(params![tid], |r| {
                Ok((
                    r.get::<_, i64>(0)? as u32,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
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

        for (round, w, b, result, moves) in rows {
            if let Some(&wi) = idx.get(&w) {
                let tp = &mut out[wi];
                match b {
                    // bye: 1 point, phantom opponent -1
                    None => {
                        // Pairing-allocated byes default to one point. Manually
                        // assigned byes reuse the stored result string to carry
                        // full (1-0), half (1/2-1/2), or zero (0-1) points.
                        let pts = points_for(&result, true).unwrap_or(1.0);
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
                            moves: moves.clone(),
                        });
                    }
                    Some(bid) => {
                        if let Some(res) = points_for(&result, true) {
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
                                moves: moves.clone(),
                            });
                        }
                    }
                }
            }
            if let Some(bid) = b {
                if let Some(&bi) = idx.get(&bid) {
                    let tp = &mut out[bi];
                    if let Some(res) = points_for(&result, false) {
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
                            moves: moves.clone(),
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
        // games.white_id is NOT NULL in v1 schema; byes use white_id with
        // black NULL. For TBD slots (shouldn't happen post-resolution)
        // skip the row.
        let Some(w) = white else { return Ok(()) };
        self.conn.execute(
            "INSERT INTO games(tournament_id, round, white_id, black_id, result, bracket, grp) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![tid, round as i64, w, black, result, bracket, grp],
        )?;
        Ok(())
    }

    /// Generate and store pairings for `round`, then advance current_round.
    pub fn pair_round(&self, tid: i64, round: u32) -> Result<Vec<Pairing>> {
        self.pair_round_maybe_external(tid, round, None)
    }

    /// Generate pairings with a specialist external Dutch-system engine.
    /// This is available for individual Swiss tournaments; team Swiss uses a
    /// different FIDE pairing system and therefore keeps the built-in path.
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
            let unavailable: std::collections::HashSet<i64> = players
                .iter()
                .filter(|p| !p.player.active || assigned.contains(&p.player.id))
                .map(|p| p.player.id)
                .collect();
            crate::external_pairing::pair_with_external_engine(
                engine,
                &self.tournament_meta(tid)?,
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
                    win_points: if format.is_team() { 2.0 } else { 1.0 },
                    ..Default::default()
                },
            )
        };
        // Keep output stable for arbiters: real games first, bye last.
        pairs.sort_by_key(|p| p.bye);
        for p in &pairs {
            let result = if p.bye { Some("1-0") } else { None };
            self.insert_game(tid, round, p.white_id, p.black_id, result, None, None)?;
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
                    self.insert_game(
                        tid,
                        round,
                        Some(wid),
                        None,
                        Some("1-0"),
                        None,
                        pair.group.as_deref(),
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
        if ![0.0, 0.5, 1.0].contains(&points) {
            bail!("bye points must be 0, 0.5, or 1");
        }
        let pid = self.player_id(tid, player)?;
        if self.pairing_count_for(tid, round, pid)? > 0 {
            bail!("player already has a pairing in round {}", round);
        }
        let result = match points {
            1.0 => "1-0",
            0.5 => "1/2-1/2",
            _ => "0-1",
        };
        self.insert_game(tid, round, Some(pid), None, Some(result), None, None)
    }

    /// Exclude/withdraw a player from future pairings while preserving their
    /// results for tiebreaks and reports.
    pub fn exclude_player(&self, tid: i64, player: &str, round: Option<u32>) -> Result<()> {
        let pid = self.player_id(tid, player)?;
        self.conn.execute(
            "UPDATE players SET active=0, withdrawn_round=?3 WHERE tournament_id=?1 AND id=?2",
            params![tid, pid, round.map(|r| r as i64)],
        )?;
        Ok(())
    }

    /// Re-include a previously excluded player in future pairings.
    pub fn continue_player(&self, tid: i64, player: &str) -> Result<()> {
        let pid = self.player_id(tid, player)?;
        self.conn.execute(
            "UPDATE players SET active=1, withdrawn_round=NULL WHERE tournament_id=?1 AND id=?2",
            params![tid, pid],
        )?;
        Ok(())
    }

    /// Record a played result for a pairing in `round`.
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
        let names: Vec<(i64, String)> = self
            .players(tid)?
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect();
        let wid = names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(white))
            .map(|(i, _)| *i);
        let bid = names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(black))
            .map(|(i, _)| *i);
        let (wid, bid) = match (wid, bid) {
            (Some(w), Some(b)) => (w, b),
            _ => bail!("player not found (white={:?} black={:?})", white, black),
        };
        let moves = moves.and_then(|m| {
            let normalized = m.split_whitespace().collect::<Vec<_>>().join(" ");
            (!normalized.is_empty()).then_some(normalized)
        });
        let n = self.conn.execute(
            "UPDATE games SET result=?4, moves=?6 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?5",
            params![tid, round as i64, wid, result, bid, moves],
        )?;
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
        let players = self.players(tid)?;
        let white = players
            .iter()
            .find(|p| p.seed == Some(white_seed))
            .ok_or_else(|| anyhow::anyhow!("no player with starting number {}", white_seed))?;
        let black = players
            .iter()
            .find(|p| p.seed == Some(black_seed))
            .ok_or_else(|| anyhow::anyhow!("no player with starting number {}", black_seed))?;
        let result = kind.stored_result(score);
        let n = self.conn.execute(
            "UPDATE games SET result=?4 WHERE tournament_id=?1 AND round=?2 AND white_id=?3 AND black_id=?5",
            params![tid, round as i64, white.id, result, black.id],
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
            "SELECT round, white_id, black_id FROM games WHERE tournament_id=?1 AND black_id IS NOT NULL AND result IS NULL ORDER BY round, id",
        )?;
        let rows = st.query_map(params![tid], |r| {
            Ok((
                r.get::<_, i64>(0)? as u32,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (round, white, black) = row?;
            if let Some(&wi) = idx.get(&white) {
                out[wi].games.push(GameRecord {
                    round,
                    opponent_id: black,
                    opponent_name: names.get(&black).cloned().unwrap_or_default(),
                    color: Color::White,
                    points: 0.0,
                    kind: GameResultKind::Pending,
                    moves: None,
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
                    moves: None,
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
        let out: Vec<Standing> = players
            .iter()
            .map(|p| Standing {
                player: p.player.clone(),
                points: p.points,
                buchholz: tiebreak::buchholz(p, &players),
                sonneborn_berger: tiebreak::sonneborn_berger(p, &players),
                average: tiebreak::average(p, &players),
                progress: tiebreak::progress(p),
                played: p.games.len(),
                won: p.won(),
                drawn: p.drawn(),
                lost: p.lost(),
                rank: 0,
            })
            .collect();
        // sort: points, buchholz, SB, average, progress, rating
        let keys: Vec<_> = out
            .iter()
            .map(|s| {
                (
                    s.points,
                    s.buchholz,
                    s.sonneborn_berger,
                    s.average,
                    s.progress,
                    s.player.rating.unwrap_or(0),
                )
            })
            .collect();
        let mut idx: Vec<usize> = (0..out.len()).collect();
        idx.sort_by(|&a, &b| {
            keys[b]
                .partial_cmp(&keys[a])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let sorted: Vec<Standing> = idx
            .iter()
            .enumerate()
            .map(|(rank, &i)| {
                let mut s = out[i].clone();
                s.rank = rank + 1;
                s
            })
            .collect();
        Ok(sorted)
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
