//! Public rating-list source registry and source-specific parsers.
//!
//! The registry only contains sources whose maintainers publicly document a
//! stable machine-readable download. Importing remains attribution-preserving:
//! provenance is stored next to every immutable list version and shown in the
//! CLI/desktop update workflow.

use crate::import::{
    parse_players, parse_players_xml, split_csv_line, split_csv_records, ImportedPlayer,
};
use crate::types::PlayerAdmin;
use serde::{Deserialize, Serialize};

/// Wire/parser format of a managed rating-list payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingSourceFormat {
    /// FIDE fixed-width text inside the official monthly ZIP.
    FideText,
    /// FIDE player-list XML (`playerslist/player`).
    FideXml,
    /// ECF complete CSV using the revised standard column.
    EcfStandardCsv,
    /// ECF complete CSV using the revised rapid column.
    EcfRapidCsv,
    /// ECF complete CSV using the revised blitz column.
    EcfBlitzCsv,
    /// German DWZ `spieler.csv` export.
    DsbCsv,
    /// Dutch KNSB semicolon CSV export.
    KnsbCsv,
    /// Header-based generic CSV understood by the ordinary player importer.
    GenericCsv,
    /// Simple player/row XML understood by the ordinary player importer.
    GenericXml,
}

impl RatingSourceFormat {
    pub fn parse(input: &str) -> Option<Self> {
        Some(
            match input
                .trim()
                .to_ascii_lowercase()
                .replace(['-', ' '], "_")
                .as_str()
            {
                "fide_text" | "fide_txt" | "fide" => Self::FideText,
                "fide_xml" => Self::FideXml,
                "ecf_standard_csv" | "ecf_csv" | "ecf" => Self::EcfStandardCsv,
                "ecf_rapid_csv" | "ecf_rapid" => Self::EcfRapidCsv,
                "ecf_blitz_csv" | "ecf_blitz" => Self::EcfBlitzCsv,
                "dsb_csv" | "dwz_csv" | "dsb" | "dwz" => Self::DsbCsv,
                "knsb_csv" | "knsb" => Self::KnsbCsv,
                "generic_csv" | "csv" => Self::GenericCsv,
                "generic_xml" | "xml" => Self::GenericXml,
                _ => return None,
            },
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::FideText => "fide_text",
            Self::FideXml => "fide_xml",
            Self::EcfStandardCsv => "ecf_standard_csv",
            Self::EcfRapidCsv => "ecf_rapid_csv",
            Self::EcfBlitzCsv => "ecf_blitz_csv",
            Self::DsbCsv => "dsb_csv",
            Self::KnsbCsv => "knsb_csv",
            Self::GenericCsv => "generic_csv",
            Self::GenericXml => "generic_xml",
        }
    }

    pub fn is_csv(self) -> bool {
        matches!(
            self,
            Self::EcfStandardCsv
                | Self::EcfRapidCsv
                | Self::EcfBlitzCsv
                | Self::DsbCsv
                | Self::KnsbCsv
                | Self::GenericCsv
        )
    }

    pub fn is_xml(self) -> bool {
        matches!(self, Self::FideXml | Self::GenericXml)
    }

    /// Source encodings documented by their publishers. ECF/FIDE/KNSB use
    /// UTF-8-compatible CSV/text in practice; DSB documents ANSI/Windows-1252.
    pub fn encoding(self) -> &'static str {
        match self {
            Self::DsbCsv => "windows-1252",
            _ => "utf-8",
        }
    }
}

/// Compression of the remote payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingSourceCompression {
    None,
    Zip,
}

impl RatingSourceCompression {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Zip => "zip",
        }
    }
}

/// Publicly documented managed rating-list source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingSource {
    pub id: String,
    pub name: String,
    pub federation: Option<String>,
    pub url: String,
    pub homepage: String,
    pub format: RatingSourceFormat,
    pub compression: RatingSourceCompression,
    /// Required archive member for multi-file ZIPs. Single-member archives may
    /// leave this empty and are selected by payload extension.
    pub member: Option<String>,
    /// Whether lightweight probe metadata is insufficient and the small
    /// documented payload must be fingerprinted to detect revisions.
    #[serde(default)]
    pub fingerprint_probe: bool,
    pub update_cadence: String,
    pub license: String,
    pub attribution: String,
    pub notes: String,
}

#[allow(clippy::too_many_arguments)]
fn source(
    id: &str,
    name: &str,
    federation: Option<&str>,
    url: &str,
    homepage: &str,
    format: RatingSourceFormat,
    compression: RatingSourceCompression,
    member: Option<&str>,
    update_cadence: &str,
    license: &str,
    attribution: &str,
    notes: &str,
) -> RatingSource {
    RatingSource {
        id: id.to_string(),
        name: name.to_string(),
        federation: federation.map(ToString::to_string),
        url: url.to_string(),
        homepage: homepage.to_string(),
        format,
        compression,
        member: member.map(ToString::to_string),
        fingerprint_probe: false,
        update_cadence: update_cadence.to_string(),
        license: license.to_string(),
        attribution: attribution.to_string(),
        notes: notes.to_string(),
    }
}

/// Registry of stable publicly documented downloads. URLs are fixed endpoints
/// whose contents are replaced by the publisher; update detection therefore
/// uses Last-Modified/ETag/size provenance rather than a mutable redirect.
pub fn rating_sources() -> Vec<RatingSource> {
    let mut sources = vec![
        source(
            "fide-standard",
            "FIDE standard rating list",
            None,
            "https://ratings.fide.com/download/standard_rating_list.zip",
            "https://ratings.fide.com/download_lists.phtml",
            RatingSourceFormat::FideText,
            RatingSourceCompression::Zip,
            None,
            "monthly",
            "Official FIDE data; redistribution and reuse are subject to FIDE terms. Preserve the FIDE attribution and verify permission before republishing.",
            "Source: Fédération Internationale des Échecs (FIDE), ratings.fide.com",
            "Fixed-width TXT archive. The current publication month is represented by the changing rating-column heading.",
        ),
        source(
            "fide-rapid",
            "FIDE rapid rating list",
            None,
            "https://ratings.fide.com/download/rapid_rating_list.zip",
            "https://ratings.fide.com/download_lists.phtml",
            RatingSourceFormat::FideText,
            RatingSourceCompression::Zip,
            None,
            "monthly",
            "Official FIDE data; redistribution and reuse are subject to FIDE terms. Preserve the FIDE attribution and verify permission before republishing.",
            "Source: Fédération Internationale des Échecs (FIDE), ratings.fide.com",
            "Fixed-width TXT archive containing rapid ratings.",
        ),
        source(
            "fide-blitz",
            "FIDE blitz rating list",
            None,
            "https://ratings.fide.com/download/blitz_rating_list.zip",
            "https://ratings.fide.com/download_lists.phtml",
            RatingSourceFormat::FideText,
            RatingSourceCompression::Zip,
            None,
            "monthly",
            "Official FIDE data; redistribution and reuse are subject to FIDE terms. Preserve the FIDE attribution and verify permission before republishing.",
            "Source: Fédération Internationale des Échecs (FIDE), ratings.fide.com",
            "Fixed-width TXT archive containing blitz ratings.",
        ),
        source(
            "ecf-standard",
            "ECF standard rating list",
            Some("ENG"),
            "https://rating.englishchess.org.uk/api/rating-list/sm",
            "https://rating.englishchess.org.uk/help/api",
            RatingSourceFormat::EcfStandardCsv,
            RatingSourceCompression::None,
            None,
            "nightly (revised ratings; original ratings monthly)",
            "Public ECF rating API. Use is subject to the ECF service limits and terms documented on the API page.",
            "Source: English Chess Federation rating system",
            "Swiss-Manager-oriented CSV API export; revised standard ratings are used when present, with original ratings as fallback.",
        ),
        source(
            "ecf-rapid",
            "ECF rapid rating list",
            Some("ENG"),
            "https://rating.englishchess.org.uk/api/rating-list/sm",
            "https://rating.englishchess.org.uk/help/api",
            RatingSourceFormat::EcfRapidCsv,
            RatingSourceCompression::None,
            None,
            "nightly (revised ratings; original ratings monthly)",
            "Public ECF rating API. Use is subject to the ECF service limits and terms documented on the API page.",
            "Source: English Chess Federation rating system",
            "Swiss-Manager-oriented CSV API export; revised rapid ratings are used when present, with original ratings as fallback.",
        ),
        source(
            "ecf-blitz",
            "ECF blitz rating list",
            Some("ENG"),
            "https://rating.englishchess.org.uk/api/rating-list/csv",
            "https://rating.englishchess.org.uk/help/api",
            RatingSourceFormat::EcfBlitzCsv,
            RatingSourceCompression::None,
            None,
            "nightly (revised ratings; original ratings monthly)",
            "Public ECF rating API. Use is subject to the ECF service limits and terms documented on the API page.",
            "Source: English Chess Federation rating system",
            "Complete CSV API export because the reduced Swiss-Manager variant does not publish blitz columns; revised blitz ratings are used when present, with original ratings as fallback.",
        ),
        source(
            "dsb-dwz",
            "DSB DWZ player list",
            Some("GER"),
            "https://www.schachbund.de/download-dwz-daten.html?file=files/wertungsportal/downloads/export/csv/LV-0-csv.zip",
            "https://www.schachbund.de/download-dwz-daten.html",
            RatingSourceFormat::DsbCsv,
            RatingSourceCompression::Zip,
            Some("spieler.csv"),
            "daily",
            "Official Deutscher Schachbund DWZ export. Reuse is subject to the DSB terms; preserve attribution and do not present derived data as an official live database.",
            "Source: Deutscher Schachbund Wertungsportal",
            "ZIP archive containing spieler.csv, vereine.csv, verbaende.csv, and README.txt; only the documented player CSV is imported.",
        ),
        source(
            "knsb-classical",
            "KNSB classical rating list",
            Some("NED"),
            "https://www.schaakbond.nl/files/KLASSIEK.zip",
            "https://schaakbond.nl/rating/downloadlijsten/",
            RatingSourceFormat::KnsbCsv,
            RatingSourceCompression::Zip,
            None,
            "monthly",
            "Official KNSB rating-list download. Reuse is subject to KNSB terms; preserve attribution and check publication conditions before redistribution.",
            "Source: Koninklijke Nederlandse Schaakbond (KNSB)",
            "Stable current-classical ZIP endpoint documented for automated retrieval by software.",
        ),
        source(
            "knsb-rapid",
            "KNSB rapid rating list",
            Some("NED"),
            "https://www.schaakbond.nl/files/RAPID.zip",
            "https://schaakbond.nl/rating/downloadlijsten/",
            RatingSourceFormat::KnsbCsv,
            RatingSourceCompression::Zip,
            None,
            "monthly",
            "Official KNSB rating-list download. Reuse is subject to KNSB terms; preserve attribution and check publication conditions before redistribution.",
            "Source: Koninklijke Nederlandse Schaakbond (KNSB)",
            "Stable current-rapid ZIP endpoint documented for automated retrieval by software.",
        ),
        source(
            "knsb-blitz",
            "KNSB blitz rating list",
            Some("NED"),
            "https://www.schaakbond.nl/files/SNEL.zip",
            "https://schaakbond.nl/rating/downloadlijsten/",
            RatingSourceFormat::KnsbCsv,
            RatingSourceCompression::Zip,
            None,
            "monthly",
            "Official KNSB rating-list download. Reuse is subject to KNSB terms; preserve attribution and check publication conditions before redistribution.",
            "Source: Koninklijke Nederlandse Schaakbond (KNSB)",
            "Stable current-blitz ZIP endpoint documented for automated retrieval by software.",
        ),
    ];
    for source in &mut sources {
        if source.id.starts_with("ecf-") {
            source.fingerprint_probe = true;
        }
    }
    sources
}

pub fn rating_source(id: &str) -> Option<RatingSource> {
    let wanted = id.trim().to_ascii_lowercase();
    rating_sources().into_iter().find(|source| {
        source.id.eq_ignore_ascii_case(&wanted) || source.name.eq_ignore_ascii_case(&wanted)
    })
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

fn nonzero_year(input: String) -> Option<String> {
    let trimmed = input.trim();
    (!trimmed.is_empty() && trimmed != "0").then(|| trimmed.to_string())
}

/// Parse one fixed-width FIDE TXT row. Positions follow the official header:
/// id 0..15, name 15..76, federation 76..80, sex 80..84, title 84..89,
/// women's title 89..94, other title 94..109, FOA 109..113, rating 113..117,
/// games 119..122, K 123..126, birth year 126..131, flag 132..136.
pub fn parse_fide_rating_line(line: &str) -> Option<ImportedPlayer> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.trim().is_empty() || line.starts_with("ID Number") {
        return None;
    }
    if line.chars().count() < 117 {
        return None;
    }
    let fide_id = fixed(line, 0, 15).parse::<i64>().ok()?;
    let name = fixed(line, 15, 76);
    if name.is_empty() {
        return None;
    }
    let title = fixed(line, 84, 89);
    let women_title = fixed(line, 89, 94);
    let birth = fixed(line, 126, 131);
    let sex = fixed(line, 80, 84);
    let federation = fixed(line, 76, 80);
    let rating = fixed(line, 113, 117).parse::<i64>().ok();
    let k_factor = fixed(line, 123, 126).parse::<i64>().ok();
    Some(ImportedPlayer {
        name,
        title: (!title.is_empty())
            .then_some(title)
            .or((!women_title.is_empty()).then_some(women_title)),
        rating,
        fide_id: Some(fide_id),
        federation: (!federation.is_empty()).then_some(federation),
        sex: (!sex.is_empty()).then_some(sex),
        birth_date: nonzero_year(birth),
        admin: PlayerAdmin {
            k_factor,
            ..Default::default()
        },
        ..Default::default()
    })
}

pub fn parse_fide_rating_text(input: &str) -> Vec<ImportedPlayer> {
    input.lines().filter_map(parse_fide_rating_line).collect()
}

fn normalize_header(input: &str) -> String {
    input
        .trim()
        .trim_start_matches('\u{feff}')
        .to_ascii_lowercase()
        .replace([' ', '-'], "_")
}

fn csv_rows(input: &str) -> Vec<(Vec<String>, Vec<Vec<String>>)> {
    let records = split_csv_records(input)
        .into_iter()
        .filter(|record| !record.trim().is_empty())
        .collect::<Vec<_>>();
    let Some(header_record) = records.first() else {
        return Vec::new();
    };
    let delimiter = if header_record.matches(';').count() > header_record.matches(',').count() {
        ';'
    } else {
        ','
    };
    let header = split_csv_line(header_record, delimiter)
        .iter()
        .map(|cell| normalize_header(cell))
        .collect::<Vec<_>>();
    let rows = records
        .iter()
        .skip(1)
        .map(|record| split_csv_line(record, delimiter))
        .collect::<Vec<_>>();
    vec![(header, rows)]
}

fn column<'a>(header: &[String], row: &'a [String], names: &[&str]) -> Option<&'a str> {
    header
        .iter()
        .position(|name| names.iter().any(|wanted| name == wanted))
        .and_then(|index| row.get(index))
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

fn number(input: Option<&str>) -> Option<i64> {
    input.and_then(|value| value.parse::<i64>().ok())
}

fn text(input: Option<&str>) -> Option<String> {
    input
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
}

fn comma_name(input: Option<&str>) -> Option<String> {
    let value = text(input)?;
    if let Some((family, given)) = value.split_once(',') {
        let given = given.trim();
        let family = family.trim();
        if !given.is_empty() {
            return Some(format!("{given} {family}"));
        }
        return Some(family.to_string());
    }
    Some(value)
}

fn parse_ecf_csv(input: &str, kind: RatingSourceFormat) -> Vec<ImportedPlayer> {
    let mut out = Vec::new();
    for (header, rows) in csv_rows(input) {
        for row in rows {
            let (revised, original) = match kind {
                RatingSourceFormat::EcfRapidCsv => (
                    column(&header, &row, &["revised_rapid"]),
                    column(&header, &row, &["original_rapid"]),
                ),
                RatingSourceFormat::EcfBlitzCsv => (
                    column(&header, &row, &["revised_blitz"]),
                    column(&header, &row, &["original_blitz"]),
                ),
                _ => (
                    column(&header, &row, &["revised_standard"]),
                    column(&header, &row, &["original_standard"]),
                ),
            };
            let name = comma_name(column(&header, &row, &["full_name", "name"]));
            let Some(name) = name else { continue };
            let family = column(&header, &row, &["full_name", "name"]).and_then(|value| {
                value
                    .split_once(',')
                    .map(|(family, _)| family.trim().to_string())
            });
            let given = column(&header, &row, &["full_name", "name"]).and_then(|value| {
                value
                    .split_once(',')
                    .map(|(_, given)| given.trim().to_string())
            });
            out.push(ImportedPlayer {
                name,
                title: text(column(&header, &row, &["title"])),
                rating: None,
                fide_id: number(column(&header, &row, &["fide_no", "fide_id"])),
                federation: text(column(&header, &row, &["nation", "federation"])),
                sex: text(column(&header, &row, &["gender", "sex"])),
                club: text(column(&header, &row, &["club_name"])),
                national_id: text(column(&header, &row, &["ecf_code", "member_no"])),
                admin: PlayerAdmin {
                    family_name: family.filter(|value| !value.is_empty()),
                    given_name: given.filter(|value| !value.is_empty()),
                    national_rating: number(revised).or_else(|| number(original)),
                    club_number: text(column(&header, &row, &["club_code"])),
                    club_name: text(column(&header, &row, &["club_name"])),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
    }
    out
}

fn parse_dsb_csv(input: &str) -> Vec<ImportedPlayer> {
    let mut out = Vec::new();
    for (header, rows) in csv_rows(input) {
        for row in rows {
            let given = text(column(&header, &row, &["vorname"]));
            let family = text(column(&header, &row, &["nachname"]));
            let name = match (given.clone(), family.clone()) {
                (Some(given), Some(family)) => Some(format!("{given} {family}")),
                (None, Some(family)) => Some(family),
                _ => comma_name(column(&header, &row, &["name,vorname", "name"])),
            };
            let Some(name) = name else { continue };
            let sex = text(column(&header, &row, &["geschlecht"]));
            out.push(ImportedPlayer {
                name,
                title: text(column(&header, &row, &["fide_titel", "title"])),
                rating: number(column(
                    &header,
                    &row,
                    &["fide_elozahl", "fide_elo", "rating"],
                )),
                fide_id: number(column(&header, &row, &["fide_id"])),
                federation: text(column(&header, &row, &["fide_land", "federation"]))
                    .or_else(|| Some("GER".to_string())),
                sex,
                birth_date: nonzero_year(
                    text(column(&header, &row, &["geburtsjahr"])).unwrap_or_default(),
                ),
                national_id: text(column(&header, &row, &["id"])),
                admin: PlayerAdmin {
                    family_name: family,
                    given_name: given,
                    national_rating: number(column(&header, &row, &["dwz"])),
                    club_number: text(column(&header, &row, &["zps"])),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
    }
    out
}

fn parse_knsb_csv(input: &str) -> Vec<ImportedPlayer> {
    let mut out = Vec::new();
    for (header, rows) in csv_rows(input) {
        for row in rows {
            let raw_name = column(&header, &row, &["naam", "name"]);
            let Some(name) = comma_name(raw_name) else {
                continue;
            };
            let (family, given) = raw_name
                .and_then(|value| value.split_once(','))
                .map(|(family, given)| (family.trim().to_string(), given.trim().to_string()))
                .unzip();
            out.push(ImportedPlayer {
                name,
                title: text(column(&header, &row, &["titel", "title"])),
                rating: None,
                federation: text(column(&header, &row, &["fed", "federation"])),
                sex: text(column(&header, &row, &["s", "sex", "geslacht"])),
                birth_date: nonzero_year(
                    text(column(&header, &row, &["geboren", "birth"])).unwrap_or_default(),
                ),
                national_id: text(column(&header, &row, &["relatienummer", "national_id"])),
                admin: PlayerAdmin {
                    family_name: family.filter(|value| !value.is_empty()),
                    given_name: given.filter(|value| !value.is_empty()),
                    national_rating: number(column(&header, &row, &["rating"])),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
    }
    out
}

/// Parse a complete payload or a complete batch in an explicitly documented
/// source format. Streaming callers must keep CSV/XML record boundaries intact;
/// they can safely concatenate the CSV header before every batch.
pub fn parse_rating_source(format: RatingSourceFormat, input: &str) -> Vec<ImportedPlayer> {
    match format {
        RatingSourceFormat::FideText => parse_fide_rating_text(input),
        RatingSourceFormat::FideXml => parse_players_xml(input),
        RatingSourceFormat::EcfStandardCsv
        | RatingSourceFormat::EcfRapidCsv
        | RatingSourceFormat::EcfBlitzCsv => parse_ecf_csv(input, format),
        RatingSourceFormat::DsbCsv => parse_dsb_csv(input),
        RatingSourceFormat::KnsbCsv => parse_knsb_csv(input),
        RatingSourceFormat::GenericCsv | RatingSourceFormat::GenericXml => parse_players(input),
    }
}

/// Decode a payload as UTF-8 when valid, otherwise as single-byte Windows/
/// Latin text. This is sufficient for the documented DSB ANSI export because
/// the letters used in Western European names occupy the same code points in
/// CP1252 and Latin-1; control-punctuation differences are not significant in
/// player fields.
pub fn decode_rating_payload(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_string(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}

/// Incremental source-format parser used by download workflows. It preserves
/// CSV records containing quoted newlines, fixed-width newline records, and
/// XML element boundaries while delegating field interpretation to the same
/// parser used by complete-file imports.
#[derive(Debug)]
pub struct RatingSourceStreamParser {
    format: RatingSourceFormat,
    rest: String,
    csv_header: String,
    pending_csv_records: Vec<String>,
    saw_input: bool,
}

impl RatingSourceStreamParser {
    pub fn new(format: RatingSourceFormat) -> Self {
        Self {
            format,
            rest: String::new(),
            csv_header: String::new(),
            pending_csv_records: Vec::new(),
            saw_input: false,
        }
    }

    fn split_csv(&mut self, flush: bool) -> Vec<String> {
        let mut records = Vec::new();
        let mut start = 0usize;
        // `rest` always starts at the beginning of the first incomplete CSV
        // record. Quote state must therefore be recomputed on every scan:
        // retaining it across pushes would reinterpret the opening quote of a
        // chunk-split record as a closing quote on the next scan.
        let mut in_quotes = false;
        let mut indices = self.rest.char_indices().peekable();
        while let Some((index, ch)) = indices.next() {
            if ch == '"' {
                if in_quotes && indices.peek().is_some_and(|(_, next)| *next == '"') {
                    indices.next();
                } else {
                    in_quotes = !in_quotes;
                }
            } else if ch == '\n' && !in_quotes {
                records.push(self.rest[start..index].trim_end_matches('\r').to_string());
                start = index + 1;
            }
        }
        let remainder = self.rest[start..].to_string();
        self.rest = remainder;
        if flush && !self.rest.trim().is_empty() {
            records.push(self.rest.trim_end_matches('\r').to_string());
            self.rest.clear();
        }
        records
    }

    fn parse_csv_batch(&self, records: &[String]) -> Vec<ImportedPlayer> {
        if records.is_empty() || self.csv_header.is_empty() {
            return Vec::new();
        }
        parse_rating_source(
            self.format,
            &format!("{}\n{}", self.csv_header, records.join("\n")),
        )
    }

    fn push_csv(&mut self, flush: bool) -> Vec<ImportedPlayer> {
        let records = self.split_csv(flush);
        let mut batch = Vec::new();
        let mut out = Vec::new();
        for record in records {
            if record.trim().is_empty() {
                continue;
            }
            if self.csv_header.is_empty() {
                self.csv_header = record;
                continue;
            }
            batch.push(record);
        }
        self.pending_csv_records.extend(batch);
        while self.pending_csv_records.len() >= 500 {
            let chunk = self.pending_csv_records.drain(..500).collect::<Vec<_>>();
            out.extend(self.parse_csv_batch(&chunk));
        }
        if flush && !self.pending_csv_records.is_empty() {
            let chunk = std::mem::take(&mut self.pending_csv_records);
            out.extend(self.parse_csv_batch(&chunk));
        }
        out
    }

    fn push_lines(&mut self, flush: bool) -> Vec<ImportedPlayer> {
        let mut lines = self
            .rest
            .split('\n')
            .map(str::to_string)
            .collect::<Vec<_>>();
        if flush {
            self.rest.clear();
        } else {
            self.rest = lines.pop().unwrap_or_default();
        }
        parse_rating_source(self.format, &lines.join("\n"))
    }

    fn xml_blocks(&mut self) -> Vec<String> {
        let lower = self.rest.to_ascii_lowercase();
        let mut blocks = Vec::new();
        let mut consumed = 0usize;
        let mut offset = 0usize;
        while let Some(start_rel) = lower[offset..].find("<player") {
            let start = offset + start_rel;
            let Some(end_rel) = lower[start..].find("</player>") else {
                break;
            };
            let end = start + end_rel + "</player>".len();
            blocks.push(self.rest[start..end].to_string());
            consumed = end;
            offset = end;
        }
        if consumed > 0 {
            self.rest = self.rest[consumed..].to_string();
        }
        // Bound malformed input while retaining enough trailing text for a
        // split opening tag.
        if self.rest.len() > 1024 * 1024 {
            self.rest = self.rest[self.rest.len() - 1024..].to_string();
        }
        blocks
    }

    /// Push one decoded text chunk. When `flush` is false, incomplete trailing
    /// records are retained; when true they are parsed as final records.
    pub fn push(&mut self, chunk: &str, flush: bool) -> Vec<ImportedPlayer> {
        self.saw_input |= !chunk.is_empty();
        self.rest.push_str(chunk);
        if self.format.is_csv() {
            self.push_csv(flush)
        } else if self.format == RatingSourceFormat::FideText {
            self.push_lines(flush)
        } else if self.format.is_xml() {
            let blocks = self.xml_blocks();
            if blocks.is_empty() {
                Vec::new()
            } else {
                parse_rating_source(self.format, &blocks.join("\n"))
            }
        } else {
            Vec::new()
        }
    }

    pub fn finish(mut self) -> Vec<ImportedPlayer> {
        self.push("", true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_documented_fide_and_national_sources() {
        let sources = rating_sources();
        for id in [
            "fide-standard",
            "fide-rapid",
            "fide-blitz",
            "ecf-standard",
            "dsb-dwz",
            "knsb-classical",
        ] {
            assert!(sources.iter().any(|source| source.id == id), "missing {id}");
        }
        assert!(sources
            .iter()
            .all(|source| source.url.starts_with("https://")));
        assert!(sources
            .iter()
            .all(|source| !source.attribution.is_empty() && !source.license.is_empty()));
    }

    #[test]
    fn parses_fixed_width_fide_rows() {
        let row = "1503014        Carlsen, Magnus                                              NOR M   GM                           2831  0   20 1990      ";
        let player = parse_fide_rating_line(row).unwrap();
        assert_eq!(player.fide_id, Some(1503014));
        assert_eq!(player.name, "Carlsen, Magnus");
        assert_eq!(player.rating, Some(2831));
        assert_eq!(player.title.as_deref(), Some("GM"));
        assert_eq!(player.birth_date.as_deref(), Some("1990"));
    }

    #[test]
    fn parses_source_csv_shapes() {
        let ecf = parse_rating_source(
            RatingSourceFormat::EcfStandardCsv,
            "ECF_code,full_name,member_no,FIDE_no,gender,nation,revised_standard,original_standard,club_code,club_name,title\n100057D,\"Kennaugh, Charles W\",24424,400815,M,ENG,2129,2120,7ATT,Atticus,FM\n",
        );
        assert_eq!(ecf[0].name, "Charles W Kennaugh");
        assert_eq!(ecf[0].admin.national_rating, Some(2129));
        assert_eq!(ecf[0].national_id.as_deref(), Some("100057D"));

        let dsb = parse_rating_source(
            RatingSourceFormat::DsbCsv,
            "ID,ZPS,Mitgliedsnummer,Status,\"Name,Vorname\",Geschlecht,Geburtsjahr,DWZ,FIDE-Elozahl,FIDE-Titel,FIDE-ID,FIDE-Land,Vorname,Nachname\nNU4073762,10614,1081,P,\"Carlsen,Magnus\",M,1990,2841,2804,GM,1503014,NOR,Magnus,Carlsen\n",
        );
        assert_eq!(dsb[0].name, "Magnus Carlsen");
        assert_eq!(dsb[0].rating, Some(2804));
        assert_eq!(dsb[0].admin.national_rating, Some(2841));
        assert_eq!(dsb[0].admin.club_number.as_deref(), Some("10614"));

        let knsb = parse_rating_source(
            RatingSourceFormat::KnsbCsv,
            "Relatienummer;Naam;Titel;FED;Rating;Nv;Geboren;S\n8112918;'t Hart, Johan;;NED;1903;100;1953;\n",
        );
        assert_eq!(knsb[0].name, "Johan 't Hart");
        assert_eq!(knsb[0].admin.national_rating, Some(1903));
        assert_eq!(knsb[0].national_id.as_deref(), Some("8112918"));
    }

    #[test]
    fn stream_parser_handles_split_csv_records() {
        let input = "ECF_code,full_name,FIDE_no,gender,nation,revised_standard\n100057D,\"Kennaugh, Charles W\",400815,M,ENG,2129\n";
        let mut parser = RatingSourceStreamParser::new(RatingSourceFormat::EcfStandardCsv);
        assert!(parser.push(&input[..43], false).is_empty());
        let parsed = parser.push(&input[43..], true);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].fide_id, Some(400815));
    }
    #[test]
    fn stream_csv_quote_state_is_recomputed_for_chunk_split_records() {
        let input = "ECF_code,full_name,FIDE_no,revised_standard\n100057D,\"Kennaugh, Charles W\",400815,2129\n";
        let split = input.find("Charles").unwrap();
        let mut parser = RatingSourceStreamParser::new(RatingSourceFormat::EcfStandardCsv);
        assert!(parser.push(&input[..split], false).is_empty());
        let parsed = parser.push(&input[split..], true);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Charles W Kennaugh");
        assert_eq!(parsed[0].fide_id, Some(400815));
    }

    #[test]
    fn stream_parser_preserves_csv_newlines_inside_quotes() {
        let input = "ECF_code,full_name,club_name,revised_standard\n100057D,\"Kennaugh,\nCharles W\",Atticus,2129\n";
        let mut parser = RatingSourceStreamParser::new(RatingSourceFormat::EcfStandardCsv);
        let parsed = parser.push(input, true);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Charles W Kennaugh");
    }

    #[test]
    fn stream_parser_handles_split_fixed_width_lines_and_xml_blocks() {
        let row = "1503014        Carlsen, Magnus                                              NOR M   GM                           2831  0   20 1990      ";
        let mut fixed = RatingSourceStreamParser::new(RatingSourceFormat::FideText);
        assert!(fixed.push(&row[..40], false).is_empty());
        let parsed = fixed.push(&row[40..], true);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].rating, Some(2831));

        let xml = "<playerslist><player><fideid>1503014</fideid><name>Carlsen, Magnus</name><rating>2831</rating></player></playerslist>";
        let split = xml.find("<rating>").unwrap();
        let mut xml_parser = RatingSourceStreamParser::new(RatingSourceFormat::FideXml);
        assert!(xml_parser.push(&xml[..split], false).is_empty());
        let parsed = xml_parser.push(&xml[split..], true);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].fide_id, Some(1503014));
    }
}
