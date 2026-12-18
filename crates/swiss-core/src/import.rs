use crate::types::PlayerAdmin;
use serde::{Deserialize, Serialize};

/// Player data parsed from a rating list or tournament interchange file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportedPlayer {
    pub name: String,
    pub title: Option<String>,
    pub rating: Option<i64>,
    pub fide_id: Option<i64>,
    pub seed: Option<i64>,
    pub group: Option<String>,
    pub federation: Option<String>,
    pub sex: Option<String>,
    pub birth_date: Option<String>,
    pub club: Option<String>,
    /// Federation-specific national rating/member identifier.
    pub national_id: Option<String>,
    /// chess-results.com unique player id (`Uid` in its XML export).
    pub chess_results_uid: Option<i64>,
    /// Extended administrative metadata. Flattened so CSV/XML/JSON consumers
    /// can use the same top-level names as tournament player records.
    #[serde(default, flatten)]
    pub admin: PlayerAdmin,
}

pub(crate) fn split_csv_line(line: &str, delimiter: char) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' && chars.peek() == Some(&'"') {
                current.push('"');
                chars.next();
            } else if c == '"' {
                quoted = false;
            } else {
                current.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == delimiter {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(c);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

/// Split CSV text into logical records. Newlines inside quoted fields are
/// part of the record; doubled quotes neither end the field nor the record.
pub(crate) fn split_csv_records(input: &str) -> Vec<String> {
    let mut records = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                current.push(c);
                if quoted && chars.peek() == Some(&'"') {
                    current.push(chars.next().expect("peeked quote"));
                } else {
                    quoted = !quoted;
                }
            }
            '\n' if !quoted => {
                records.push(current.trim_end_matches('\r').to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        records.push(current.trim_end_matches('\r').to_string());
    }
    records
}

fn number(input: Option<&String>) -> Option<i64> {
    input.and_then(|s| s.trim().parse::<i64>().ok())
}

fn text(input: Option<&String>) -> Option<String> {
    input
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// Parse a header-based CSV/semicolon player list. Recognized headers include
/// name/player, title, rating/elo, fide_id/fideid, seed, group/team,
/// federation/country, sex/gender, birth_date/birth, and club.
pub fn parse_players_csv(input: &str) -> Vec<ImportedPlayer> {
    let mut lines = split_csv_records(input).into_iter().filter_map(|line| {
        let line = line.trim().trim_start_matches('\u{feff}');
        (!line.is_empty() && !line.starts_with('#')).then(|| line.to_string())
    });
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let delimiter = if header_line.matches(';').count() > header_line.matches(',').count() {
        ';'
    } else {
        ','
    };
    let header: Vec<String> = split_csv_line(&header_line, delimiter)
        .iter()
        .map(|h| h.trim().to_ascii_lowercase().replace([' ', '-'], "_"))
        .collect();
    let col = |names: &[&str]| header.iter().position(|h| names.iter().any(|n| h == n));
    let name_i = col(&["name", "player", "participant"]);
    let Some(name_i) = name_i else {
        return Vec::new();
    };
    let title_i = col(&["title"]);
    let rating_i = col(&["rating", "elo", "fide_rating"]);
    let fide_i = col(&["fide_id", "fideid", "fide_number", "id"]);
    let seed_i = col(&["seed", "start_no", "starting_rank"]);
    let group_i = col(&["group", "team"]);
    let federation_i = col(&["federation", "country", "fed"]);
    let sex_i = col(&["sex", "gender"]);
    let birth_i = col(&["birth_date", "birthdate", "birth", "birthday", "year"]);
    let club_i = col(&["club"]);
    let national_i = col(&[
        "national_id",
        "nationalid",
        "ident_number",
        "identnumber",
        "id_no",
        "member_id",
        "rating_id",
        "ecf_code",
    ]);
    let chess_results_uid_i = col(&["chess_results_uid", "uid", "cr_uid"]);
    let family_i = col(&["family_name", "lastname", "last_name", "surname"]);
    let given_i = col(&["given_name", "firstname", "first_name"]);
    let short_i = col(&["short_name", "shortname"]);
    let national_rating_i = col(&["national_rating", "nat_rating", "national_elo"]);
    let kfactor_i = col(&["k_factor", "kfactor", "k"]);
    let type_i = col(&["player_type", "type", "category"]);
    let club_number_i = col(&["club_number", "club_no", "clubnumber"]);
    let club_name_i = col(&["club_name", "clubname"]);
    let region_i = col(&["region", "state", "province"]);
    let board_i = col(&["board_number", "board", "bno"]);
    let team_number_i = col(&["team_number", "team_no", "tno"]);
    let rankcorr_i = col(&["rank_correction", "rankcorr"]);
    let additional_i = col(&["additional_points", "points_added", "ptsadd"]);
    let pairing_order_i = col(&["pairing_order", "bnopair"]);
    let status_i = col(&["status"]);
    let source_i = col(&["source"]);

    lines
        .filter_map(|line| {
            let row = split_csv_line(&line, delimiter);
            let get = |i: Option<usize>| i.and_then(|x| row.get(x));
            let family = text(get(family_i));
            let given = text(get(given_i));
            let raw_name = get(Some(name_i)).map(|v| v.trim().to_string());
            let name = raw_name.filter(|v| !v.is_empty()).or_else(|| {
                match (given.clone(), family.clone()) {
                    (Some(g), Some(f)) => Some(format!("{g} {f}")),
                    (None, Some(f)) => Some(f),
                    (Some(g), None) => Some(g),
                    _ => None,
                }
            })?;
            Some(ImportedPlayer {
                name,
                title: text(get(title_i)),
                rating: number(get(rating_i)),
                fide_id: number(get(fide_i)),
                seed: number(get(seed_i)),
                group: text(get(group_i)),
                federation: text(get(federation_i)),
                sex: text(get(sex_i)),
                birth_date: text(get(birth_i)),
                club: text(get(club_i)),
                national_id: text(get(national_i)),
                chess_results_uid: number(get(chess_results_uid_i)),
                admin: PlayerAdmin {
                    family_name: family,
                    given_name: given,
                    short_name: text(get(short_i)),
                    national_rating: number(get(national_rating_i)),
                    k_factor: number(get(kfactor_i)),
                    player_type: text(get(type_i)),
                    club_number: text(get(club_number_i)),
                    club_name: text(get(club_name_i)),
                    region: text(get(region_i)),
                    board_number: number(get(board_i)).and_then(|v| u32::try_from(v).ok()),
                    team_number: number(get(team_number_i)).and_then(|v| u32::try_from(v).ok()),
                    rank_correction: number(get(rankcorr_i)),
                    additional_points: get(additional_i).and_then(|v| v.parse::<f64>().ok()),
                    pairing_order: number(get(pairing_order_i)),
                    status: text(get(status_i)),
                    source: text(get(source_i)),
                    roster: Vec::new(),
                },
            })
        })
        .collect()
}

fn xml_tag(block: &str, names: &[&str]) -> Option<String> {
    let lower = block.to_ascii_lowercase();
    for name in names {
        let needle = format!("<{name}");
        let mut search_from = 0;
        while let Some(pos) = lower[search_from..].find(&needle).map(|p| p + search_from) {
            let Some(open_end_rel) = lower[pos..].find('>') else {
                break;
            };
            let open_end = pos + open_end_rel;
            let close = format!("</{name}>");
            if let Some(close_pos) = lower[open_end..].find(&close).map(|p| p + open_end) {
                let value = block[open_end + 1..close_pos].trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
            search_from = open_end + 1;
        }
    }
    None
}

fn xml_blocks(input: &str, tag: &str) -> Vec<String> {
    let lower = input.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(start_rel) = lower[offset..].find(&open) {
        let start = offset + start_rel;
        let Some(end_rel) = lower[start..].find(&close) else {
            break;
        };
        let end = start + end_rel + close.len();
        out.push(input[start..end].to_string());
        offset = end;
    }
    out
}

fn xml_number(block: &str, names: &[&str]) -> Option<i64> {
    xml_tag(block, names).and_then(|v| v.parse::<i64>().ok())
}

/// Parse simple XML player lists, including the shape used by FIDE rating-list
/// XML files (`<player><fideid>…</fideid><name>…</name>…</player>`).
pub fn parse_players_xml(input: &str) -> Vec<ImportedPlayer> {
    let blocks = if input.to_ascii_lowercase().contains("<player") {
        xml_blocks(input, "player")
    } else {
        xml_blocks(input, "row")
    };
    blocks
        .iter()
        .filter_map(|block| {
            let name = xml_tag(block, &["name", "player"])?;
            Some(ImportedPlayer {
                name,
                title: xml_tag(block, &["title"]),
                rating: xml_number(block, &["rating", "elo", "fide_rating"]),
                fide_id: xml_number(block, &["fideid", "fide_id", "fide_number"]),
                seed: xml_number(block, &["seed", "start_no", "starting_rank"]),
                group: xml_tag(block, &["group", "team"]),
                federation: xml_tag(block, &["federation", "country", "fed"]),
                sex: xml_tag(block, &["sex", "gender"]),
                birth_date: xml_tag(
                    block,
                    &["birth_date", "birthdate", "birth", "birthday", "year"],
                ),
                club: xml_tag(block, &["club"]),
                national_id: xml_tag(
                    block,
                    &["national_id", "ident_number", "id_no", "member_id"],
                ),
                chess_results_uid: xml_number(block, &["uid", "chess_results_uid"]),
                admin: PlayerAdmin {
                    family_name: xml_tag(
                        block,
                        &["family_name", "lastname", "last_name", "surname"],
                    ),
                    given_name: xml_tag(block, &["given_name", "firstname", "first_name"]),
                    short_name: xml_tag(block, &["short_name", "shortname"]),
                    national_rating: xml_number(block, &["national_rating", "nat_rating"]),
                    k_factor: xml_number(block, &["k_factor", "kfactor", "k"]),
                    player_type: xml_tag(block, &["player_type", "type", "category"]),
                    club_number: xml_tag(block, &["club_number", "club_no"]),
                    club_name: xml_tag(block, &["club_name", "clubname"]),
                    region: xml_tag(block, &["region", "state", "province"]),
                    board_number: xml_number(block, &["board_number", "board", "bno"])
                        .and_then(|v| u32::try_from(v).ok()),
                    team_number: xml_number(block, &["team_number", "team_no", "tno"])
                        .and_then(|v| u32::try_from(v).ok()),
                    rank_correction: xml_number(block, &["rank_correction", "rankcorr"]),
                    additional_points: xml_tag(block, &["additional_points", "ptsadd"])
                        .and_then(|v| v.parse::<f64>().ok()),
                    pairing_order: xml_number(block, &["pairing_order", "bnopair"]),
                    status: xml_tag(block, &["status"]),
                    source: xml_tag(block, &["source"]),
                    roster: Vec::new(),
                },
            })
        })
        .collect()
}

fn fixed(input: &str, start: usize, end: usize) -> String {
    input
        .chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Parse player metadata from fixed-width TRF16 `001` lines. Round results are
/// intentionally ignored here; this is a player/rating-list import path.
pub fn parse_players_trf(input: &str) -> Vec<ImportedPlayer> {
    input
        .lines()
        .filter(|line| line.starts_with("001") && line.chars().count() >= 84)
        .map(|line| {
            let seed = fixed(line, 4, 8).parse::<i64>().ok();
            let sex = fixed(line, 9, 10);
            let title = fixed(line, 10, 13);
            let name = fixed(line, 14, 47);
            let rating = fixed(line, 48, 52).parse::<i64>().ok();
            let federation = fixed(line, 53, 56);
            let fide_id = fixed(line, 57, 68).parse::<i64>().ok();
            let birth_date = fixed(line, 69, 79);
            ImportedPlayer {
                name,
                title: (!title.is_empty()).then_some(title),
                rating,
                fide_id,
                seed,
                group: None,
                federation: (!federation.is_empty()).then_some(federation),
                sex: (!sex.is_empty()).then_some(sex),
                birth_date: (!birth_date.is_empty()).then_some(birth_date),
                club: None,
                national_id: None,
                chess_results_uid: None,
                admin: PlayerAdmin::default(),
            }
        })
        .filter(|p| !p.name.is_empty())
        .collect()
}

fn xml_attr(block: &str, name: &str) -> Option<String> {
    let lower = block.to_ascii_lowercase();
    let needle = format!("{}=\"", name.to_ascii_lowercase());
    let start = lower.find(&needle)? + needle.len();
    let end = lower[start..].find('"')? + start;
    let value = block[start..end].trim();
    (!value.is_empty()).then_some(value.to_string())
}

fn xml_self_closing_blocks(input: &str, tag: &str) -> Vec<String> {
    let lower = input.to_ascii_lowercase();
    let needle = format!("<{tag}");
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(pos) = lower[offset..].find(&needle).map(|p| p + offset) {
        let Some(end_rel) = lower[pos..].find("/>") else {
            break;
        };
        let end = pos + end_rel + 2;
        out.push(input[pos..end].to_string());
        offset = end;
    }
    out
}

/// Parse chess-results.com alphabetic XML exports (`<Daten ... Uid="..."/>`).
/// These provide the `Uid` required by the public result-upload interface;
/// it is deliberately not inferred from the starting rank because the values
/// can differ after late entries.
pub fn parse_chess_results_xml(input: &str) -> Vec<ImportedPlayer> {
    xml_self_closing_blocks(input, "daten")
        .iter()
        .filter_map(|block| {
            let last = xml_attr(block, "Lastname")?;
            let first = xml_attr(block, "Firstname").unwrap_or_default();
            let name = if first.is_empty() {
                last
            } else {
                format!("{first} {last}")
            };
            let fide_id = xml_attr(block, "FIDE_ID").and_then(|v| v.parse::<i64>().ok());
            Some(ImportedPlayer {
                name,
                title: None,
                rating: None,
                fide_id: fide_id.filter(|id| *id != 0),
                seed: xml_attr(block, "Startrank").and_then(|v| v.parse::<i64>().ok()),
                group: None,
                federation: xml_attr(block, "Fed"),
                sex: None,
                birth_date: None,
                club: None,
                national_id: xml_attr(block, "Ident")
                    .or_else(|| xml_attr(block, "ID_No"))
                    .or_else(|| xml_attr(block, "NationalId")),
                chess_results_uid: xml_attr(block, "Uid").and_then(|v| v.parse::<i64>().ok()),
                admin: PlayerAdmin {
                    family_name: xml_attr(block, "Lastname"),
                    given_name: xml_attr(block, "Firstname"),
                    ..Default::default()
                },
            })
        })
        .collect()
}

/// Auto-detect XML, TRF16, or header-based CSV input.
pub fn parse_players(input: &str) -> Vec<ImportedPlayer> {
    let trimmed = input.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('<') {
        if trimmed.to_ascii_lowercase().contains("<daten ") {
            parse_chess_results_xml(input)
        } else {
            parse_players_xml(input)
        }
    } else if input.lines().any(|l| l.starts_with("001")) {
        parse_players_trf(input)
    } else {
        parse_players_csv(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_csv_player_metadata() {
        let players = parse_players_csv(
            "name,title,rating,fide_id,national_id,federation,sex,birth_date,team\nCarlsen Magnus,GM,2831,1503014,123456A,NOR,m,1990/11/30,Norway\n",
        );
        assert_eq!(players.len(), 1);
        assert_eq!(players[0].rating, Some(2831));
        assert_eq!(players[0].national_id.as_deref(), Some("123456A"));
        assert_eq!(players[0].federation.as_deref(), Some("NOR"));
    }

    #[test]
    fn parses_multiline_quoted_csv_records() {
        let players = parse_players_csv(
            "\u{feff}name,rating,club\nAlice,2100,\"North\nClub\"\nBeta,2050,South\n",
        );
        assert_eq!(players.len(), 2);
        assert_eq!(players[0].name, "Alice");
        assert_eq!(players[0].club.as_deref(), Some("North\nClub"));
        assert_eq!(players[1].name, "Beta");
    }

    #[test]
    fn parses_fide_xml_shape() {
        let players = parse_players_xml(
            "<playerslist><player><fideid>1503014</fideid><name>Carlsen, Magnus</name><country>NOR</country><sex>m</sex><title>GM</title><rating>2831</rating><birth>1990</birth></player></playerslist>",
        );
        assert_eq!(players.len(), 1);
        assert_eq!(players[0].fide_id, Some(1503014));
        assert_eq!(players[0].name, "Carlsen, Magnus");
    }

    #[test]
    fn parses_chess_results_alphabetic_xml_with_uid() {
        let players = parse_players(
            r#"<?xml version="1.0"?><Alphabetic><Daten Tournament="27289" Lastname="Ceschia" Firstname="Ivano" Fed="REF" Uid="2" Startrank="2" ID_No="101600" FIDE_ID="800260"/></Alphabetic>"#,
        );
        assert_eq!(players.len(), 1);
        assert_eq!(players[0].name, "Ivano Ceschia");
        assert_eq!(players[0].chess_results_uid, Some(2));
        assert_eq!(players[0].fide_id, Some(800260));
        assert_eq!(players[0].national_id.as_deref(), Some("101600"));
    }
}
