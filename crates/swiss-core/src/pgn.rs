//! PGN parsing, normalization and tournament-metadata adjustment.

use crate::report::TournamentMeta;
use crate::types::TournamentPlayer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PgnGame {
    pub tags: BTreeMap<String, String>,
    /// SAN movetext without comments, variations, NAGs, or terminal result.
    pub movetext: String,
    pub result: String,
}

fn normalize_name(input: &str) -> String {
    let mut words: Vec<String> = input
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    words.sort();
    words.join(" ")
}

fn strip_comments_and_variations(input: &str) -> String {
    let mut out = String::new();
    let mut brace = 0usize;
    let mut paren = 0usize;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' if paren == 0 => brace += 1,
            '}' if brace > 0 => brace -= 1,
            '(' if brace == 0 => paren += 1,
            ')' if paren > 0 => paren -= 1,
            ';' if brace == 0 && paren == 0 => {
                // Rest-of-line comment.
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
                out.push(' ');
            }
            _ if brace == 0 && paren == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

pub fn normalize_movetext(input: &str) -> (String, String) {
    let stripped = strip_comments_and_variations(input);
    let mut tokens = Vec::new();
    let mut result = "*".to_string();
    let mut skip_nag = false;
    for raw in stripped.split_whitespace() {
        if skip_nag {
            skip_nag = false;
            continue;
        }
        if raw.starts_with('$') {
            continue;
        }
        // Tokenize period-only separators defensively while preserving normal
        // SAN tokens such as `1.`/`...` prefixes through a later cleanup.
        match raw {
            "1-0" | "0-1" | "1/2-1/2" | "*" => {
                result = raw.to_string();
                continue;
            }
            _ => {}
        }
        if raw == "." || raw == "..." {
            continue;
        }
        tokens.push(raw);
    }
    let mut compact = tokens.join(" ");
    // Normalize common spacing around move numbers without trying to validate SAN.
    compact = compact
        .replace(" . ", ". ")
        .replace(".. .", "... ")
        .replace("… ", "…");
    (compact.trim().to_string(), result)
}

/// Parse a PGN database containing one or more games. Tag names and values
/// are preserved; movetext is normalized but SAN semantics are not validated.
pub fn parse_pgn(input: &str) -> Vec<PgnGame> {
    let mut games = Vec::new();
    let mut tags = BTreeMap::new();
    let mut moves = String::new();
    let mut in_game = false;
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_game && !moves.trim().is_empty() && trimmed.starts_with("[Event") {
                let (movetext, result) = normalize_movetext(&moves);
                games.push(PgnGame {
                    tags: std::mem::take(&mut tags),
                    movetext,
                    result,
                });
                moves.clear();
            }
            let inner = &trimmed[1..trimmed.len() - 1];
            if let Some((name, value)) = inner.split_once(' ') {
                let value = value.trim().trim_matches('"').replace("\\\"", "\"");
                tags.insert(name.trim().to_string(), value);
            }
            in_game = true;
        } else if in_game {
            if trimmed.is_empty() {
                if !moves.trim().is_empty() {
                    let (movetext, result) = normalize_movetext(&moves);
                    games.push(PgnGame {
                        tags: std::mem::take(&mut tags),
                        movetext,
                        result,
                    });
                    moves.clear();
                    in_game = false;
                }
            } else {
                moves.push_str(trimmed);
                moves.push(' ');
            }
        }
    }
    if in_game && (!tags.is_empty() || !moves.trim().is_empty()) {
        let (movetext, result) = normalize_movetext(&moves);
        games.push(PgnGame {
            tags,
            movetext,
            result,
        });
    }
    games
}

fn tag<'a>(game: &'a PgnGame, name: &str) -> Option<&'a str> {
    game.tags.get(name).map(String::as_str)
}

fn iso_date(input: &str) -> String {
    input.trim().replace('/', ".")
}

fn result_from_fraction(fraction: f64) -> &'static str {
    if fraction == 0.5 {
        "1/2-1/2"
    } else if fraction == 1.0 {
        "1-0"
    } else {
        "0-1"
    }
}

fn write_pgn_game(game: &PgnGame, out: &mut String) {
    for (key, value) in &game.tags {
        let _ = writeln!(out, "[{} \"{}\"]", key, value.replace('"', "\\\""));
    }
    let movetext = if game.movetext.is_empty() {
        game.result.clone()
    } else {
        format!("{} {}", game.movetext, game.result)
    };
    // PGN lines are conventionally wrapped below 80 characters.
    let mut col = 0usize;
    for token in movetext.split_whitespace() {
        if col + token.len() + 1 > 78 {
            out.push('\n');
            col = 0;
        } else if col > 0 {
            out.push(' ');
            col += 1;
        }
        out.push_str(token);
        col += token.len();
    }
    out.push_str("\n\n");
}

/// Adjust PGN games to tournament metadata. Matching uses normalized white
/// and black names and, when present, the PGN round. Unmatched games are kept
/// but still receive tournament Event/Site/EventDate defaults when absent.
pub fn adjust_pgn(
    meta: &TournamentMeta,
    players: &[TournamentPlayer],
    input: &str,
    ignore_round: bool,
) -> String {
    let games = parse_pgn(input);
    let mut out = String::new();
    for mut game in games {
        let white_key = tag(&game, "White").map(normalize_name).unwrap_or_default();
        let black_key = tag(&game, "Black").map(normalize_name).unwrap_or_default();
        let round = tag(&game, "Round").and_then(|v| v.parse::<u32>().ok());
        let mut matched: Option<(
            u32,
            &TournamentPlayer,
            &TournamentPlayer,
            &crate::types::GameRecord,
        )> = None;
        for white in players {
            if normalize_name(&white.player.name) != white_key {
                continue;
            }
            for black in players {
                if normalize_name(&black.player.name) != black_key {
                    continue;
                }
                for record in white
                    .games
                    .iter()
                    .filter(|g| g.opponent_id == black.player.id)
                {
                    if ignore_round || round.is_none_or(|r| r == record.round) {
                        matched = Some((record.round, white, black, record));
                        break;
                    }
                }
            }
        }
        if let Some((round, white, black, record)) = matched {
            game.tags.insert("Round".into(), round.to_string());
            game.tags.insert("White".into(), white.player.name.clone());
            game.tags.insert("Black".into(), black.player.name.clone());
            if let Some(elo) = white.player.rating {
                game.tags.insert("WhiteElo".into(), elo.to_string());
            }
            if let Some(elo) = black.player.rating {
                game.tags.insert("BlackElo".into(), elo.to_string());
            }
            game.result =
                result_from_fraction(crate::tiebreak::result_fraction(white, record, players))
                    .to_string();
            game.tags.insert("Result".into(), game.result.clone());
        }
        game.tags
            .entry("Event".into())
            .or_insert_with(|| meta.name.clone());
        if let Some(city) = meta.city.as_deref() {
            game.tags
                .entry("Site".into())
                .or_insert_with(|| city.to_string());
        }
        if let Some(date) = meta.start_date.as_deref() {
            let iso = iso_date(date);
            game.tags
                .entry("Date".into())
                .or_insert_with(|| iso.clone());
            game.tags.entry("EventDate".into()).or_insert(iso);
        }
        write_pgn_game(&game, &mut out);
    }
    out
}

/// Identity/key used when importing movetext into an existing pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgnGameKey {
    pub round: Option<u32>,
    pub white: String,
    pub black: String,
}

pub fn game_keys(games: &[PgnGame]) -> Vec<(PgnGameKey, String)> {
    games
        .iter()
        .filter_map(|game| {
            let white = tag(game, "White")?.to_string();
            let black = tag(game, "Black")?.to_string();
            Some((
                PgnGameKey {
                    round: tag(game, "Round").and_then(|v| v.parse::<u32>().ok()),
                    white,
                    black,
                },
                game.movetext.clone(),
            ))
        })
        .collect()
}

pub fn names_match(a: &str, b: &str) -> bool {
    normalize_name(a) == normalize_name(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_normalizes_pgn() {
        let input = "[Event \"Test\"]\n[White \"A\"]\n[Black \"B\"]\n[Round \"1\"]\n\n1. e4 {comment} e5 (1... c5) 2. Nf3 Nc6 1-0\n\n";
        let games = parse_pgn(input);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].result, "1-0");
        assert!(games[0].movetext.contains("2. Nf3 Nc6"));
        assert!(!games[0].movetext.contains("comment"));
        assert!(!games[0].movetext.contains("c5"));
    }
}
