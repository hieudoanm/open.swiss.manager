use crate::db::Store;
use crate::import::ImportedPlayer;
use crate::rating_sources::{RatingSource, RatingSourceCompression, RatingSourceStreamParser};
use crate::types::{RatingListEntry, RatingListProvenance};
use anyhow::{Context, Result};
use std::io::Read;
use std::path::PathBuf;
use std::process::Command;

const RATING_USER_AGENT: &str =
    "OpenSwissManager/1.0 (+https://github.com/hieudoanm/open.swiss.manager)";
const MAX_RATING_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;
const MAX_RATING_PAYLOAD_BYTES: u64 = 768 * 1024 * 1024;

fn rating_entry_from_imported(player: &ImportedPlayer) -> RatingListEntry {
    RatingListEntry {
        name: player.name.clone(),
        title: player.title.clone(),
        rating: player.rating,
        fide_id: player.fide_id,
        federation: player.federation.clone(),
        sex: player.sex.clone(),
        birth_date: player.birth_date.clone(),
        club: player.club.clone(),
        national_id: player.national_id.clone(),
        chess_results_uid: player.chess_results_uid,
        admin: player.admin.clone(),
        ..Default::default()
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRatingMetadata {
    pub content_length: Option<i64>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub content_disposition: Option<String>,
    /// SHA-256 of an uncompressed payload when the source has no lightweight
    /// revision validators and is explicitly marked small enough to fingerprint.
    pub content_sha256: Option<String>,
    pub source_date: Option<String>,
}

fn validate_https_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") {
        anyhow::bail!("managed rating-list downloads require an HTTPS source URL");
    }
    Ok(())
}

fn iso_date_in(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    for start in 0..bytes.len().saturating_sub(9) {
        let slice = &bytes[start..start + 10];
        if slice[4] == b'-'
            && slice[7] == b'-'
            && slice
                .iter()
                .enumerate()
                .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
        {
            return Some(String::from_utf8_lossy(slice).into_owned());
        }
    }
    None
}

fn parse_header_metadata(headers: &str) -> RemoteRatingMetadata {
    let mut metadata = RemoteRatingMetadata::default();
    // Redirect responses produce multiple header blocks. Iterating over every
    // block deliberately leaves the final block's values in place.
    for line in headers.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim().to_string();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => metadata.content_length = value.parse::<i64>().ok(),
            "last-modified" => metadata.last_modified = Some(value),
            "etag" => metadata.etag = Some(value.trim_matches('"').to_string()),
            "content-disposition" => metadata.content_disposition = Some(value),
            _ => {}
        }
    }
    metadata.source_date = metadata
        .content_disposition
        .as_deref()
        .and_then(iso_date_in)
        .or_else(|| metadata.last_modified.clone());
    metadata
}

fn fingerprint_remote_payload(url: &str) -> Result<(u64, String)> {
    validate_https_url(url)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "openswissmanager-rating-probe-{}-{nanos}",
        std::process::id()
    ));
    let result = (|| {
        let output = Command::new("curl")
            .args([
                "-sS",
                "-f",
                "-L",
                "--connect-timeout",
                "20",
                "--max-time",
                "120",
                "-A",
                RATING_USER_AGENT,
                "-o",
            ])
            .arg(&path)
            .arg(url)
            .output()
            .context("failed to start curl; install curl to fingerprint rating-list sources")?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("rating-list source fingerprint failed: {}", stderr.trim());
        }
        let bytes = std::fs::read(&path)?;
        if bytes.is_empty() {
            anyhow::bail!("rating-list source fingerprint payload is empty");
        }
        if bytes.len() as u64 > 64 * 1024 * 1024 {
            anyhow::bail!("rating-list source fingerprint payload exceeds the 64 MiB probe limit");
        }
        Ok((bytes.len() as u64, crate::hash::sha256_hex(&bytes)))
    })();
    let _ = std::fs::remove_file(&path);
    result
}

pub fn probe_remote_metadata(url: &str) -> Result<RemoteRatingMetadata> {
    validate_https_url(url)?;
    let head = Command::new("curl")
        .args([
            "-sS",
            "-f",
            "-L",
            "-I",
            "--max-time",
            "30",
            "-A",
            RATING_USER_AGENT,
            url,
        ])
        .output()
        .context("failed to start curl; install curl to probe rating-list sources")?;
    if head.status.success() {
        let headers = String::from_utf8_lossy(&head.stdout);
        return Ok(parse_header_metadata(&headers));
    }

    // A small number of otherwise valid endpoints do not implement HEAD. A
    // one-byte ranged GET still avoids downloading the complete payload while
    // exposing the same validation metadata.
    let get = Command::new("curl")
        .args([
            "-sS",
            "-f",
            "-L",
            "--range",
            "0-0",
            "--max-time",
            "30",
            "-D",
            "-",
            "-o",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
            "-A",
            RATING_USER_AGENT,
            url,
        ])
        .output()
        .context("failed to start curl; install curl to probe rating-list sources")?;
    if !get.status.success() {
        let stderr = String::from_utf8_lossy(&get.stderr);
        anyhow::bail!("rating-list source probe failed: {}", stderr.trim());
    }
    let headers = String::from_utf8_lossy(&get.stdout);
    Ok(parse_header_metadata(&headers))
}

/// Probe one registered source. Most publishers expose Last-Modified/ETag or
/// a dated content disposition. Sources explicitly marked `fingerprint_probe`
/// do not expose reliable lightweight revision metadata; for those small CSV
/// endpoints the probe downloads the payload once and compares its content
/// hash rather than incorrectly treating an unchanged publication date as a
/// strong nightly-revision validator.
pub fn probe_rating_source_remote(source: &RatingSource) -> Result<RemoteRatingMetadata> {
    let mut metadata = probe_remote_metadata(&source.url)?;
    if source.fingerprint_probe {
        let (size, sha256) = fingerprint_remote_payload(&source.url)?;
        metadata.content_length = Some(size as i64);
        metadata.content_sha256 = Some(sha256);
    }
    Ok(metadata)
}

fn unix_days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let adjusted_year = year - i64::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let yoe = adjusted_year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * shifted_month + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn parse_timestamp(input: &str) -> Option<i64> {
    let input = input.trim();
    if input.len() >= 19 && input.as_bytes().get(4) == Some(&b'-') {
        let (date, time) = (input.get(..10)?, input.get(11..19)?);
        let year = date.get(..4)?.parse::<i64>().ok()?;
        let month = date.get(5..7)?.parse::<i64>().ok()?;
        let day = date.get(8..10)?.parse::<i64>().ok()?;
        let hour = time.get(..2)?.parse::<i64>().ok()?;
        let minute = time.get(3..5)?.parse::<i64>().ok()?;
        let second = time.get(6..8)?.parse::<i64>().ok()?;
        return Some(
            unix_days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second,
        );
    }

    let parts = input.split_whitespace().collect::<Vec<_>>();
    if parts.len() >= 5 {
        let day = parts[1].parse::<i64>().ok()?;
        let month = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .iter()
        .position(|name| parts[2].starts_with(name))
        .map(|index| index as i64 + 1)?;
        let year = parts[3].parse::<i64>().ok()?;
        let time = parts[4];
        let hour = time.get(..2)?.parse::<i64>().ok()?;
        let minute = time.get(3..5)?.parse::<i64>().ok()?;
        let second = time.get(6..8)?.parse::<i64>().ok()?;
        return Some(
            unix_days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second,
        );
    }
    None
}

fn age_days(timestamp: Option<&str>) -> Option<i64> {
    let timestamp = parse_timestamp(timestamp?)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    Some((now - timestamp).max(0) / 86_400)
}

fn powershell_quote(input: &str) -> String {
    format!("'{}'", input.replace('\'', "''"))
}

fn extract_zip_archive(archive: &PathBuf, destination: &PathBuf) -> Result<()> {
    std::fs::create_dir_all(destination)?;
    let unzip = Command::new("unzip")
        .arg("-oqq")
        .arg(archive)
        .arg("-d")
        .arg(destination)
        .output();
    if let Ok(output) = unzip {
        if output.status.success() {
            return Ok(());
        }
    }

    let tar = Command::new("tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(destination)
        .output();
    if let Ok(output) = tar {
        if output.status.success() {
            return Ok(());
        }
    }

    if cfg!(windows) {
        let command = format!(
            "Expand-Archive -LiteralPath {} -DestinationPath {} -Force",
            powershell_quote(&archive.display().to_string()),
            powershell_quote(&destination.display().to_string())
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &command])
            .output()
            .context("failed to start PowerShell ZIP extraction")?;
        if output.status.success() {
            return Ok(());
        }
    }
    anyhow::bail!(
        "could not extract rating-list ZIP archive; install unzip or a ZIP-capable tar implementation"
    )
}

fn collect_files(directory: &PathBuf, output: &mut Vec<PathBuf>) -> Result<()> {
    for item in std::fs::read_dir(directory)? {
        let path = item?.path();
        if path.is_dir() {
            collect_files(&path, output)?;
        } else if path.is_file() {
            output.push(path);
        }
    }
    Ok(())
}

fn validate_payload_file(path: PathBuf) -> Result<PathBuf> {
    let size = path.metadata()?.len();
    if size == 0 {
        anyhow::bail!("rating-list payload is empty");
    }
    if size > MAX_RATING_PAYLOAD_BYTES {
        anyhow::bail!(
            "rating-list payload is {} bytes, exceeding the {} byte safety limit",
            size,
            MAX_RATING_PAYLOAD_BYTES
        );
    }
    Ok(path)
}

fn select_rating_payload(extracted: &PathBuf, member: Option<&str>) -> Result<PathBuf> {
    let mut files = Vec::new();
    collect_files(extracted, &mut files)?;
    let member = member.map(|member| member.replace('\\', "/").to_ascii_lowercase());
    if let Some(member) = member {
        for file in &files {
            let normalized = file
                .display()
                .to_string()
                .replace('\\', "/")
                .to_ascii_lowercase();
            if normalized.ends_with(&member)
                || file
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().to_ascii_lowercase() == member)
            {
                return validate_payload_file(file.clone());
            }
        }
        anyhow::bail!("rating-list ZIP does not contain documented member {member}");
    }
    let mut payloads = files
        .into_iter()
        .filter(|file| {
            matches!(
                file.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.to_ascii_lowercase()),
                Some(ext) if matches!(ext.as_str(), "txt" | "csv" | "xml")
            )
        })
        .collect::<Vec<_>>();
    payloads.sort();
    if payloads.len() != 1 {
        anyhow::bail!(
            "rating-list ZIP contains {} candidate payload files; registry metadata must name one",
            payloads.len()
        );
    }
    validate_payload_file(payloads.remove(0))
}

struct RatingTempDir(PathBuf);

impl RatingTempDir {
    fn new() -> Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "openswissmanager-rating-download-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for RatingTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn download_remote_file_cancellable(
    url: &str,
    destination: &PathBuf,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<()> {
    validate_https_url(url)?;
    let mut child = Command::new("curl")
        .args([
            "-sS",
            "-f",
            "-L",
            "--retry",
            "2",
            "--connect-timeout",
            "20",
            "--max-time",
            "1800",
            "-A",
            RATING_USER_AGENT,
            "-o",
        ])
        .arg(destination)
        .arg(url)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .context("failed to start curl; install curl to download rating-list sources")?;
    let status = loop {
        if cancel.is_some_and(|should_cancel| should_cancel()) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("rating-list download cancelled");
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        use std::io::Read as _;
        let _ = pipe.read_to_string(&mut stderr);
    }
    if !status.success() {
        anyhow::bail!("rating-list download failed: {}", stderr.trim());
    }
    let size = destination.metadata()?.len();
    if size == 0 {
        anyhow::bail!("rating-list download produced an empty file");
    }
    if size > MAX_RATING_DOWNLOAD_BYTES {
        anyhow::bail!(
            "rating-list download is {} bytes, exceeding the {} byte safety limit",
            size,
            MAX_RATING_DOWNLOAD_BYTES
        );
    }
    Ok(())
}

fn utf8_complete_len(bytes: &[u8], eof: bool) -> usize {
    if eof {
        return bytes.len();
    }
    let start = bytes.len().saturating_sub(3);
    for index in start..bytes.len() {
        let byte = bytes[index];
        let needed = if byte < 0x80 {
            1
        } else if (0xc2..0xe0).contains(&byte) {
            2
        } else if (0xe0..0xf0).contains(&byte) {
            3
        } else if (0xf0..0xf5).contains(&byte) {
            4
        } else {
            1
        };
        if needed > 1 && index + needed > bytes.len() {
            return index;
        }
    }
    bytes.len()
}

struct RatingPayloadDecoder {
    utf8: bool,
    pending: Vec<u8>,
}

impl RatingPayloadDecoder {
    fn new(encoding: &str) -> Self {
        Self {
            utf8: !encoding.eq_ignore_ascii_case("windows-1252"),
            pending: Vec::new(),
        }
    }

    fn push(&mut self, chunk: &[u8], eof: bool) -> String {
        if !self.utf8 {
            // Windows-1252 is byte oriented, so no cross-chunk state is needed.
            // Bytes C1 differ from ISO-8859-1 and carry printable punctuation
            // used in federation names/club names.
            const CP1252_C1: [char; 32] = [
                '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}',
                'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›',
                'œ', '\u{9d}', 'ž', 'Ÿ',
            ];
            return chunk
                .iter()
                .map(|byte| {
                    if (0x80..=0x9f).contains(byte) {
                        CP1252_C1[usize::from(*byte - 0x80)]
                    } else {
                        char::from(*byte)
                    }
                })
                .collect();
        }
        self.pending.extend_from_slice(chunk);
        let complete = utf8_complete_len(&self.pending, eof);
        let bytes = std::mem::take(&mut self.pending);
        let (complete_bytes, rest) = bytes.split_at(complete);
        self.pending = rest.to_vec();
        String::from_utf8_lossy(complete_bytes).into_owned()
    }
}

/// One completely downloaded, validated, and extracted managed payload. The
/// temporary directory is owned by this value and removed when it is dropped.
pub struct PreparedRatingDownload {
    pub source: RatingSource,
    pub provenance: RatingListProvenance,
    pub remote: RemoteRatingMetadata,
    payload_path: PathBuf,
    _temp: RatingTempDir,
}

impl PreparedRatingDownload {
    /// Lazily decode and parse payload rows in bounded-size chunks. Iteration
    /// is fallible so callers can commit downstream storage only after the
    /// final row has been consumed successfully.
    pub fn entries(&self) -> Result<Box<dyn Iterator<Item = Result<ImportedPlayer>> + '_>> {
        let file = std::fs::File::open(&self.payload_path).with_context(|| {
            format!(
                "could not open extracted rating payload {}",
                self.payload_path.display()
            )
        })?;
        let mut reader = std::io::BufReader::with_capacity(256 * 1024, file);
        let mut decoder = RatingPayloadDecoder::new(self.source.format.encoding());
        let mut parser = RatingSourceStreamParser::new(self.source.format);
        let mut pending = std::collections::VecDeque::new();
        let mut eof = false;
        Ok(Box::new(std::iter::from_fn(
            move || -> Option<Result<ImportedPlayer>> {
                loop {
                    if let Some(imported) = pending.pop_front() {
                        return Some(Ok(imported));
                    }
                    if eof {
                        return None;
                    }
                    let mut buffer = [0u8; 256 * 1024];
                    let read = match reader.read(&mut buffer) {
                        Ok(read) => read,
                        Err(error) => {
                            return Some(Err(anyhow::anyhow!(
                                "could not read rating-list payload stream: {error}"
                            )));
                        }
                    };
                    eof = read == 0;
                    let text = decoder.push(&buffer[..read], eof);
                    for player in parser.push(&text, eof) {
                        pending.push_back(player);
                    }
                }
            },
        )))
    }
}

fn find_rating_source(source_id: &str) -> Result<RatingSource> {
    crate::rating_sources::rating_source(source_id).ok_or_else(|| {
        let ids = crate::rating_sources::rating_sources()
            .iter()
            .map(|source| source.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        anyhow::anyhow!("unknown rating-list source '{source_id}' (use one of: {ids})")
    })
}

/// Download and validate the current payload for a documented source. No
/// rating-list database version is created here; callers stream `entries()` and
/// decide how to commit them atomically in their own storage layer.
pub fn prepare_rating_source_download_with_cancel(
    source_id: &str,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<PreparedRatingDownload> {
    let source = find_rating_source(source_id)?;
    let remote = probe_rating_source_remote(&source)?;
    let temp = RatingTempDir::new()?;
    let archive = temp.0.join("download.bin");
    if cancel.is_some_and(|should_cancel| should_cancel()) {
        anyhow::bail!("rating-list download cancelled");
    }
    download_remote_file_cancellable(&source.url, &archive, cancel)?;
    let archive_size = archive.metadata()?.len() as i64;
    if let Some(expected) = remote.content_length {
        if expected != archive_size {
            anyhow::bail!(
                "rating-list download size mismatch: remote metadata announced {expected} bytes but {archive_size} bytes were downloaded; retry cleanly"
            );
        }
    }
    let sha256 = crate::hash::sha256_hex(&std::fs::read(&archive)?);
    let payload = if source.compression == RatingSourceCompression::Zip {
        let signature = std::fs::read(&archive)?;
        if !signature.starts_with(b"PK") {
            anyhow::bail!(
                "rating-list source did not return a ZIP archive despite its documented format"
            );
        }
        let extracted = temp.0.join("extracted");
        extract_zip_archive(&archive, &extracted)?;
        let mut files = Vec::new();
        collect_files(&extracted, &mut files)?;
        let extracted_size = files
            .iter()
            .map(|path| path.metadata().map(|metadata| metadata.len()))
            .sum::<std::io::Result<u64>>()?;
        if extracted_size > MAX_RATING_PAYLOAD_BYTES + 64 * 1024 * 1024 {
            anyhow::bail!(
                "rating-list archive expands to {} bytes, exceeding the extraction safety limit",
                extracted_size
            );
        }
        select_rating_payload(&extracted, source.member.as_deref())?
    } else {
        validate_payload_file(archive.clone())?
    };

    if cancel.is_some_and(|should_cancel| should_cancel()) {
        anyhow::bail!("rating-list download cancelled");
    }
    let provenance = RatingListProvenance {
        source_key: Some(source.id.clone()),
        format: Some(source.format.as_str().to_string()),
        download_url: Some(source.url.clone()),
        homepage: Some(source.homepage.clone()),
        update_cadence: Some(source.update_cadence.clone()),
        license: Some(source.license.clone()),
        attribution: Some(source.attribution.clone()),
        source_date: remote.source_date.clone(),
        remote_last_modified: remote.last_modified.clone(),
        remote_etag: remote.etag.clone(),
        remote_size: Some(archive_size),
        sha256: Some(sha256),
    };
    Ok(PreparedRatingDownload {
        source,
        provenance,
        remote,
        payload_path: payload,
        _temp: temp,
    })
}

pub fn prepare_rating_source_download(source_id: &str) -> Result<PreparedRatingDownload> {
    prepare_rating_source_download_with_cancel(source_id, None)
}

/// Download a documented source and atomically install it as one immutable
/// core-store version. Temporary payload files are removed regardless of the
/// outcome; parse/read failure rolls back the SQLite transaction and no partial
/// version becomes visible.
pub fn download_and_install_rating_source(
    store: &Store,
    source_id: &str,
) -> Result<serde_json::Value> {
    let prepared = prepare_rating_source_download(source_id)?;
    let count = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let count_for_iterator = count.clone();
    let source_id = prepared.source.id.clone();
    let entries = prepared.entries()?.map(|item| {
        item.map(|imported| {
            let mut entry = rating_entry_from_imported(&imported);
            if entry.admin.source.is_none() {
                entry.admin.source = Some(source_id.clone());
            }
            count_for_iterator.set(count_for_iterator.get() + 1);
            entry
        })
    });
    let list_id = store.create_rating_list_result_iter(
        &prepared.source.name,
        Some(&prepared.source.attribution),
        Some(&prepared.provenance),
        entries,
    )?;
    Ok(serde_json::json!({
        "listId": list_id,
        "entries": count.get(),
        "source": prepared.source,
        "provenance": prepared.provenance,
        "retry": "Downloads are clean retries: interrupted/corrupt temporary payloads are discarded and no partial immutable version is exposed.",
    }))
}

fn remote_json(remote: &RemoteRatingMetadata) -> serde_json::Value {
    serde_json::json!({
        "contentLength": remote.content_length,
        "lastModified": remote.last_modified,
        "etag": remote.etag,
        "contentDisposition": remote.content_disposition,
        "contentSha256": remote.content_sha256,
        "sourceDate": remote.source_date,
    })
}

fn source_version_matches(
    provenance: &RatingListProvenance,
    remote: &RemoteRatingMetadata,
) -> bool {
    if provenance.sha256.is_some() && remote.content_sha256.is_some() {
        return provenance.sha256 == remote.content_sha256;
    }
    if provenance.remote_etag.is_some() && remote.etag.is_some() {
        return provenance.remote_etag == remote.etag;
    }
    if provenance.remote_last_modified.is_some() && remote.last_modified.is_some() {
        return provenance.remote_last_modified == remote.last_modified;
    }
    if provenance.source_date.is_some() && remote.source_date.is_some() {
        return provenance.source_date == remote.source_date;
    }
    provenance.remote_size.is_some()
        && remote.content_length.is_some()
        && provenance.remote_size == remote.content_length
        && provenance.remote_last_modified.is_none()
        && remote.last_modified.is_none()
        && provenance.source_date.is_none()
        && remote.source_date.is_none()
}

pub fn probe_rating_source(store: &Store, source_id: &str) -> Result<serde_json::Value> {
    let source = crate::rating_sources::rating_source(source_id)
        .ok_or_else(|| anyhow::anyhow!("unknown rating-list source '{source_id}'"))?;
    let remote = probe_rating_source_remote(&source)?;
    let installed = store
        .rating_list_infos()?
        .into_iter()
        .filter(|info| {
            info.provenance
                .as_ref()
                .and_then(|provenance| provenance.source_key.as_deref())
                == Some(source.id.as_str())
        })
        .map(|info| {
            let update_available = info
                .provenance
                .as_ref()
                .is_some_and(|provenance| !source_version_matches(provenance, &remote));
            serde_json::json!({
                "id": info.id,
                "name": info.name,
                "entries": info.entry_count,
                "importedAt": info.imported_at,
                "importedAgeDays": age_days(Some(&info.imported_at)),
                "active": info.active,
                "provenance": info.provenance,
                "updateAvailable": update_available,
            })
        })
        .collect::<Vec<_>>();
    Ok(serde_json::json!({
        "source": source,
        "remote": remote_json(&remote),
        "installedVersions": installed,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_redirected_header_metadata_and_source_date() {
        let metadata = parse_header_metadata(
            "HTTP/1.1 302 Found\r\nContent-Length: 1\r\n\r\nHTTP/2 200\r\nContent-Length: 123\r\nLast-Modified: Thu, 17 Dec 2026 22:04:36 GMT\r\nETag: \"abc\"\r\nContent-Disposition: attachment; filename=rating_list_2026-12-01.csv\r\n",
        );
        assert_eq!(metadata.content_length, Some(123));
        assert_eq!(metadata.etag.as_deref(), Some("abc"));
        assert_eq!(metadata.source_date.as_deref(), Some("2026-12-01"));
    }

    #[test]
    fn rejects_non_https_managed_urls() {
        assert!(validate_https_url("http://ratings.example/list.csv").is_err());
        assert!(validate_https_url("https://ratings.example/list.csv").is_ok());
    }

    #[test]
    fn utf8_decoder_preserves_split_multibyte_characters() {
        let bytes = "ča".as_bytes();
        let mut decoder = RatingPayloadDecoder::new("utf-8");
        assert_eq!(decoder.push(&bytes[..1], false), "");
        assert_eq!(decoder.push(&bytes[1..], true), "ča");
    }

    #[test]
    fn windows_1252_decoder_maps_printable_c1_characters() {
        let mut decoder = RatingPayloadDecoder::new("windows-1252");
        assert_eq!(decoder.push(&[0x93, 0x84, 0x94, 0xe4], true), "“„”ä");
    }

    #[test]
    fn parses_http_and_sql_timestamps_for_age_detection() {
        assert!(parse_timestamp("Thu, 17 Dec 2026 22:04:36 GMT").is_some());
        assert!(parse_timestamp("2026-12-17 22:04:36").is_some());
    }
    #[test]
    fn source_version_matches_content_disposition_publication_dates() {
        let provenance = RatingListProvenance {
            source_date: Some("2026-12-01".to_string()),
            ..Default::default()
        };
        let current = RemoteRatingMetadata {
            source_date: Some("2026-12-01".to_string()),
            ..Default::default()
        };
        let newer = RemoteRatingMetadata {
            source_date: Some("2027-01-01".to_string()),
            ..Default::default()
        };
        assert!(source_version_matches(&provenance, &current));
        assert!(!source_version_matches(&provenance, &newer));
    }
}
