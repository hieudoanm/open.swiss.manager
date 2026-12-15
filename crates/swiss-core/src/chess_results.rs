use crate::types::GameResultKind;
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadedResult {
    pub round: u32,
    pub white_seed: i64,
    pub black_seed: i64,
    pub score: f64,
    pub kind: GameResultKind,
}

fn decode_entities(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            rest = "";
            break;
        };
        let entity = &tail[..=end];
        if let Some(number) = entity
            .strip_prefix("&#")
            .and_then(|value| value.strip_suffix(';'))
            .and_then(|value| value.parse::<u32>().ok())
            .and_then(char::from_u32)
        {
            out.push(number);
        } else {
            out.push_str(match entity {
                "&nbsp;" => " ",
                "&frac12;" => "½",
                "&amp;" => "&",
                "&lt;" => "<",
                "&gt;" => ">",
                "&quot;" => "\"",
                "&#39;" | "&apos;" => "'",
                _ => "",
            });
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn strip_tags(input: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn row_cells(row: &str) -> Vec<String> {
    let lower = row.to_ascii_lowercase();
    let mut cells = Vec::new();
    let mut offset = 0usize;
    while let Some(relative) = lower[offset..].find("<td") {
        let start = offset + relative;
        let Some(open_end_relative) = lower[start..].find('>') else {
            break;
        };
        let content_start = start + open_end_relative + 1;
        let Some(close_relative) = lower[content_start..].find("</td>") else {
            break;
        };
        let content_end = content_start + close_relative;
        cells.push(strip_tags(&row[content_start..content_end]));
        offset = content_end + 5;
    }
    cells
}

fn parse_result_text(text: &str) -> Option<(f64, GameResultKind)> {
    let compact = text
        .replace('½', "1/2")
        .replace(' ', "")
        .replace(':', "-")
        .to_ascii_lowercase();
    Some(match compact.as_str() {
        "1-0" | "1-0f" => (1.0, GameResultKind::Played),
        "0-1" | "0-1f" => (0.0, GameResultKind::Played),
        "1/2-1/2" | "1/2-1/2f" => (0.5, GameResultKind::Played),
        "+-" | "+--" => (1.0, GameResultKind::WhiteForfeitWin),
        "-+" | "--+" => (0.0, GameResultKind::BlackForfeitWin),
        "--" | "---" | "d" => (0.0, GameResultKind::DoubleForfeit),
        _ => return None,
    })
}

/// Parse the public chess-results.com pairing/result table (`art=2`) for one
/// round. The table carries starting numbers in the first white column and
/// last black column, so synchronization does not depend on exact name order
/// or spelling.
pub fn parse_pairing_results_html(html: &str, round: u32) -> Result<Vec<DownloadedResult>> {
    let lower = html.to_ascii_lowercase();
    let table_start = lower
        .find("<table class=\"crs1\"")
        .ok_or_else(|| anyhow::anyhow!("chess-results pairing table not found"))?;
    let table_end = lower[table_start..]
        .find("</table>")
        .map(|pos| table_start + pos)
        .unwrap_or(html.len());
    let table = &html[table_start..table_end];
    let table_lower = table.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut offset = 0usize;
    while let Some(relative) = table_lower[offset..].find("<tr") {
        let row_start = offset + relative;
        let Some(row_end_relative) = table_lower[row_start..].find("</tr>") else {
            break;
        };
        let row_end = row_start + row_end_relative + 5;
        let cells = row_cells(&table[row_start..row_end]);
        offset = row_end;
        if cells.len() < 8 {
            continue;
        }
        let Ok(white_seed) = cells[1].parse::<i64>() else {
            continue;
        };
        let Some(Ok(black_seed)) = cells.last().map(|cell| cell.parse::<i64>()) else {
            continue;
        };
        let Some((score, kind)) = cells.iter().find_map(|cell| parse_result_text(cell)) else {
            continue;
        };
        out.push(DownloadedResult {
            round,
            white_seed,
            black_seed,
            score,
            kind,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_public_pairing_result_rows_by_starting_number() {
        let html = r##"<table class="CRs1"><tr><th>h</th></tr>
          <tr><td class="CRc">1</td><td class="CRc">7</td><td></td><td></td><td>White</td><td>AUT</td><td>2400</td><td>0</td><td class="CRc">&frac12; - &frac12;</td><td>0</td><td></td><td>Black</td><td>GER</td><td>2300</td><td></td><td class="CRc">12</td></tr>
          <tr><td class="CRc">2</td><td class="CRc">8</td><td></td><td></td><td>White</td><td>AUT</td><td>2400</td><td>0</td><td class="CRc">1 - 0</td><td>0</td><td></td><td>Black</td><td>GER</td><td>2300</td><td></td><td class="CRc">13</td></tr>
        </table>"##;
        let rows = parse_pairing_results_html(html, 4).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].white_seed, 7);
        assert_eq!(rows[0].black_seed, 12);
        assert_eq!(rows[0].score, 0.5);
        assert_eq!(rows[1].score, 1.0);
        assert_eq!(rows[1].round, 4);
    }

    #[test]
    fn parses_compact_public_pairing_rows_by_scanning_result_cell() {
        let html = r#"<table class="CRs1">
          <tr><td>1</td><td>1</td><td></td><td>White Name</td><td>1801</td><td>0</td><td>1 - 0</td><td>0</td><td></td><td>Black Name</td><td>1700</td><td>24</td></tr>
        </table>"#;
        let rows = parse_pairing_results_html(html, 2).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].white_seed, 1);
        assert_eq!(rows[0].black_seed, 24);
        assert_eq!(rows[0].score, 1.0);
    }
}
