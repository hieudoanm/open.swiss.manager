use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::io::Write;
use std::process::{Command, Stdio};
use swiss_core::db::Store;
use swiss_core::import::parse_players;
use swiss_core::report::{self, TournamentMeta};
use swiss_core::types::{Acceleration, Format, GameResultKind};

#[derive(Parser)]
#[command(
    name = "swiss-manager",
    version,
    about = "OpenSwissManager — Swiss-system tournament manager"
)]
struct Cli {
    /// SQLite database path (default: swiss-manager.db in cwd)
    #[arg(long, global = true, default_value = "swiss-manager.db")]
    db: String,

    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a tournament
    New {
        name: String,
        /// swiss | team-swiss | round-robin | team-round-robin | single-elimination | double-elimination | group-stage | double-round-robin
        #[arg(long, default_value = "swiss")]
        format: String,
        /// Number of rounds (Swiss only; other formats derive it)
        #[arg(long, default_value_t = 7)]
        rounds: u32,
        /// Swiss acceleration method: none | baku
        #[arg(long, default_value = "none")]
        acceleration: String,
        /// Group-stage group count
        #[arg(long, default_value_t = 4)]
        groups: usize,
        /// Play a third-place match (elimination formats)
        #[arg(long)]
        third_place: bool,
        /// Double-round-robin legs
        #[arg(long, default_value_t = 2)]
        legs: u32,
        /// Tournament city for reports/TRF export
        #[arg(long)]
        city: Option<String>,
        /// Host federation code for reports/TRF export
        #[arg(long)]
        federation: Option<String>,
        /// Start date (YYYY/MM/DD)
        #[arg(long)]
        start_date: Option<String>,
        /// End date (YYYY/MM/DD)
        #[arg(long)]
        end_date: Option<String>,
        /// Chief arbiter name/title
        #[arg(long)]
        chief_arbiter: Option<String>,
        /// Deputy arbiter name/title
        #[arg(long)]
        deputy_arbiter: Option<String>,
        /// Time control description
        #[arg(long)]
        time_control: Option<String>,
    },
    /// List tournaments
    List,
    /// Show tournament info
    Show { id: i64 },
    /// Add a player: name [--title GM] [--rating 2500] [--fide-id 12345] [--seed 1] [--group A]
    Add {
        tournament: i64,
        name: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        rating: Option<i64>,
        #[arg(long)]
        fide_id: Option<i64>,
        #[arg(long)]
        seed: Option<i64>,
        #[arg(long)]
        group: Option<String>,
        #[arg(long)]
        federation: Option<String>,
        #[arg(long)]
        sex: Option<String>,
        #[arg(long)]
        birth_date: Option<String>,
        #[arg(long)]
        club: Option<String>,
        /// chess-results.com unique player id (Uid, not starting rank)
        #[arg(long)]
        chess_results_uid: Option<i64>,
    },
    /// Import players from CSV, FIDE-style XML, or TRF16 player records
    ImportPlayers { tournament: i64, path: String },
    /// Exclude/withdraw a player from future rounds (history is retained)
    Exclude {
        tournament: i64,
        player: String,
        #[arg(long)]
        round: Option<u32>,
    },
    /// Re-include a previously excluded player
    Continue { tournament: i64, player: String },
    /// Manually set a pairing before automatic pairing fills the round
    SetPairing {
        tournament: i64,
        round: u32,
        white: String,
        black: String,
    },
    /// Manually assign a bye: 1, 0.5, or 0 points
    AssignBye {
        tournament: i64,
        round: u32,
        player: String,
        points: f64,
    },
    /// Export tournament as FIDE TRF16 fixed-width text
    ExportTrf { tournament: i64 },
    /// Export completed games as result-only PGN
    ExportPgn { tournament: i64 },
    /// Export one round as chess-results.com result-upload XML
    ExportChessResultsXml {
        tournament: i64,
        round: u32,
        /// chess-results.com tournament/database number
        #[arg(long)]
        tournament_number: String,
        /// 32-character chess-results.com security id
        #[arg(long)]
        security_id: String,
        /// Replace angle brackets with braces for direct use as the POST body
        #[arg(long)]
        transport_encoded: bool,
    },
    /// Directly POST one round's results to chess-results.com (live server mutation)
    UploadChessResults {
        tournament: i64,
        round: u32,
        /// chess-results.com tournament/database number
        #[arg(long)]
        tournament_number: String,
        /// 32-character chess-results.com security id
        #[arg(long)]
        security_id: String,
    },
    /// Print a text, HTML, or Excel-compatible report to stdout
    Report {
        tournament: i64,
        #[arg(long, default_value = "text")]
        format: String,
    },
    /// Generate pairings for the next round and print them
    Pair { tournament: i64 },
    /// Show pairings of a round
    Games { tournament: i64, round: u32 },
    /// Record a result: swiss-manager result T R "White Name" "Black Name" 1|0.5|0|+|-|D
    Result {
        tournament: i64,
        round: u32,
        white: String,
        black: String,
        /// Score from White's perspective: 1, 0.5, 0, + (black forfeits), - (white forfeits), or D (double forfeit)
        score: String,
        /// Optional SAN movetext for PGN export, without or with the final result token
        #[arg(long)]
        moves: Option<String>,
    },
    /// Standings with Buchholz / SB / average tiebreaks
    Standings { tournament: i64 },
    /// Show the planned schedule (slots may be unresolved)
    Schedule { tournament: i64 },
    /// Export tournament as JSON
    Export { tournament: i64 },
}

fn post_with_curl(url: &str, body: &str) -> Result<String> {
    let mut child = Command::new("curl")
        .args(["-sS", "-f", "-X", "POST", "--data-binary", "@-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to start curl; install curl or use export-chess-results-xml --transport-encoded")?;
    child
        .stdin
        .as_mut()
        .context("failed to open curl stdin")?
        .write_all(body.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("chess-results.com upload failed: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn parse_format(s: &str) -> Result<Format> {
    Format::parse(s).ok_or_else(|| {
        anyhow::anyhow!(
            "unknown format '{}' (use swiss, team-swiss, round-robin, team-round-robin, single-elimination, double-elimination, group-stage, double-round-robin)",
            s
        )
    })
}

fn parse_result_score(input: &str) -> Result<(f64, GameResultKind)> {
    Ok(match input.to_ascii_lowercase().as_str() {
        "1" | "1-0" => (1.0, GameResultKind::Played),
        "0.5" | "1/2-1/2" | "draw" => (0.5, GameResultKind::Played),
        "0" | "0-1" => (0.0, GameResultKind::Played),
        "+" | "+:-" | "white-forfeit" => (1.0, GameResultKind::WhiteForfeitWin),
        "-" | "-:+" | "black-forfeit" => (0.0, GameResultKind::BlackForfeitWin),
        "d" | "-:-" | "double-forfeit" => (0.0, GameResultKind::DoubleForfeit),
        _ => anyhow::bail!("unknown result '{}' (use 1, 0.5, 0, +, -, or D)", input),
    })
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let store = Store::open(&cli.db)?;

    match cli.cmd {
        Commands::New {
            name,
            format,
            rounds,
            acceleration,
            groups,
            third_place,
            legs,
            city,
            federation,
            start_date,
            end_date,
            chief_arbiter,
            deputy_arbiter,
            time_control,
        } => {
            let fmt = parse_format(&format)?;
            let acceleration_method = Acceleration::parse(&acceleration).ok_or_else(|| {
                anyhow::anyhow!("unknown acceleration '{}' (use none or baku)", acceleration)
            })?;
            let meta = TournamentMeta {
                name: name.clone(),
                city,
                federation,
                start_date,
                end_date,
                chief_arbiter,
                deputy_arbiter,
                time_control,
                rounds,
                format: Some(fmt),
                acceleration: acceleration_method,
            };
            let id =
                store.create_tournament_with_meta(&meta, fmt, rounds, groups, third_place, legs)?;
            println!("created tournament {} ({})", id, name);
        }
        Commands::List => {
            for (id, name, fmt, rounds, current) in store.tournaments()? {
                println!(
                    "{}\t{}\t{}\t{}/{} rounds",
                    id,
                    name,
                    fmt_name(&fmt),
                    current,
                    rounds
                );
            }
        }
        Commands::Show { id } => {
            let (name, fmt, rounds, current) = store.tournament(id)?;
            let n = store.players(id)?.len();
            println!("{} ({})", name, fmt_name(&fmt));
            println!("  players: {}", n);
            println!("  round: {}/{}", current, rounds);
            if let Ok(meta) = store.tournament_meta(id) {
                println!("  acceleration: {}", meta.acceleration.as_str());
            }
        }
        Commands::Add {
            tournament,
            name,
            title,
            rating,
            fide_id,
            seed,
            group,
            federation,
            sex,
            birth_date,
            club,
            chess_results_uid,
        } => {
            let id = store.add_player_details(
                tournament,
                &name,
                title.as_deref(),
                rating,
                fide_id,
                seed,
                group.as_deref(),
                federation.as_deref(),
                sex.as_deref(),
                birth_date.as_deref(),
                club.as_deref(),
                chess_results_uid,
            )?;
            println!("added player {} ({})", id, name);
        }
        Commands::ImportPlayers { tournament, path } => {
            let text = std::fs::read_to_string(&path)?;
            let players = parse_players(&text);
            if players.is_empty() {
                anyhow::bail!("no players found in {}", path);
            }
            let existing = store.players(tournament)?.len() as i64;
            let mut imported = 0usize;
            let mut updated = 0usize;
            for (i, player) in players.iter().enumerate() {
                // chess-results.com alphabetic XML is often imported after the
                // initial start list. Merge by starting rank/name instead of
                // duplicating the player just to attach the upload Uid.
                if let Some(uid) = player.chess_results_uid {
                    if store.assign_chess_results_uid(tournament, player.seed, &player.name, uid)? {
                        updated += 1;
                        continue;
                    }
                }
                store.add_player_details(
                    tournament,
                    &player.name,
                    player.title.as_deref(),
                    player.rating,
                    player.fide_id,
                    player.seed.or(Some(existing + i as i64 + 1)),
                    player.group.as_deref(),
                    player.federation.as_deref(),
                    player.sex.as_deref(),
                    player.birth_date.as_deref(),
                    player.club.as_deref(),
                    player.chess_results_uid,
                )?;
                imported += 1;
            }
            println!(
                "imported {} players, updated {} existing",
                imported, updated
            );
        }
        Commands::Exclude {
            tournament,
            player,
            round,
        } => {
            store.exclude_player(tournament, &player, round)?;
            println!("excluded {} from future pairings", player);
        }
        Commands::Continue { tournament, player } => {
            store.continue_player(tournament, &player)?;
            println!("re-included {} in future pairings", player);
        }
        Commands::SetPairing {
            tournament,
            round,
            white,
            black,
        } => {
            store.set_pairing(tournament, round, &white, &black)?;
            println!("set pairing {} vs {} in round {}", white, black, round);
        }
        Commands::AssignBye {
            tournament,
            round,
            player,
            points,
        } => {
            store.assign_bye(tournament, round, &player, points)?;
            println!(
                "assigned {}-point bye to {} in round {}",
                points, player, round
            );
        }
        Commands::ExportTrf { tournament } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            let standings = store.standings(tournament)?;
            print!("{}", report::trf16(&meta, &players, &standings));
        }
        Commands::ExportPgn { tournament } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            print!("{}", report::pgn_export(&meta, &players));
        }
        Commands::ExportChessResultsXml {
            tournament,
            round,
            tournament_number,
            security_id,
            transport_encoded,
        } => {
            let players = store.tournament_players(tournament)?;
            let xml = report::chess_results_xml(&players, &tournament_number, &security_id, round);
            if transport_encoded {
                print!("{}", xml.replace('<', "{").replace('>', "}"));
            } else {
                print!("{}", xml);
            }
        }
        Commands::UploadChessResults {
            tournament,
            round,
            tournament_number,
            security_id,
        } => {
            let players = store.tournament_players(tournament)?;
            let xml = report::chess_results_xml(&players, &tournament_number, &security_id, round);
            let body = xml.replace('<', "{").replace('>', "}");
            let response =
                post_with_curl("https://chess-results.com/xml.aspx?key1=UpdResult", &body)?;
            println!(
                "uploaded round {} results for tournament {}",
                round, tournament_number
            );
            if !response.is_empty() {
                println!("{}", response);
            }
        }
        Commands::Report { tournament, format } => {
            let meta = store.tournament_meta(tournament)?;
            let players = store.tournament_players(tournament)?;
            let standings = store.standings(tournament)?;
            match format.as_str() {
                "text" | "txt" => print!("{}", report::text_report(&meta, &standings)),
                "html" | "excel" | "xls" => {
                    print!(
                        "{}",
                        report::html_report_detailed(&meta, &standings, &players)
                    )
                }
                other => anyhow::bail!("unknown report format '{}' (use text, html, excel)", other),
            }
        }
        Commands::Pair { tournament } => {
            let (_, _, _, current) = store.tournament(tournament)?;
            store.pair_round(tournament, current + 1)?;
            for (w, b, _) in store.round_pairings(tournament, current + 1)? {
                match b {
                    Some(bn) => println!("{} vs {}", w, bn),
                    None => println!("{} — BYE", w),
                }
            }
        }
        Commands::Games { tournament, round } => {
            for (w, b, res) in store.round_pairings(tournament, round)? {
                match b {
                    Some(bn) => println!("{} - {}: {}", w, bn, res.unwrap_or_else(|| "*".into())),
                    None => println!("{} — BYE", w),
                }
            }
        }
        Commands::Result {
            tournament,
            round,
            white,
            black,
            score,
            moves,
        } => {
            let (points, kind) = parse_result_score(&score)?;
            store.record_result_with_kind_and_moves(
                tournament,
                round,
                &white,
                &black,
                points,
                kind,
                moves.as_deref(),
            )?;
            println!(
                "recorded {} - {} = {} in round {}",
                white, black, score, round
            );
        }
        Commands::Standings { tournament } => {
            let standings = store.standings(tournament)?;
            println!(
                "{:>3}  {:<24} {:>4} {:>5} {:>4} {:>5} {:>7} {:>8} {:>7}",
                "#", "player", "W", "D", "L", "pts", "buchh.", "s-b", "avg"
            );
            for s in standings {
                println!(
                    "{:>3}  {:<24} {:>4} {:>5} {:>4} {:>5.1} {:>7.1} {:>8.1} {:>7.1}",
                    s.rank,
                    s.player.name,
                    s.won,
                    s.drawn,
                    s.lost,
                    s.points,
                    s.buchholz,
                    s.sonneborn_berger,
                    s.average
                );
            }
        }
        Commands::Schedule { tournament } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.schedule_json(tournament)?)?
            );
        }
        Commands::Export { tournament } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&store.export(tournament)?)?
            );
        }
    }
    Ok(())
}

fn fmt_name(f: &Format) -> &'static str {
    match f {
        Format::Swiss => "swiss",
        Format::RoundRobin => "round-robin",
        Format::TeamSwiss => "team-swiss",
        Format::TeamRoundRobin => "team-round-robin",
        Format::SingleElimination => "single-elimination",
        Format::DoubleElimination => "double-elimination",
        Format::GroupStage => "group-stage",
        Format::DoubleRoundRobin => "double-round-robin",
    }
}
