use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PAIRING_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_OUTPUT_BYTES: u64 = 16 * 1024 * 1024;
// Pairing-list output is written to a size-checked file, but engines can also
// write diagnostics to stdout/stderr. Keep those captures useful without
// letting a malfunctioning executable exhaust desktop memory before the
// process timeout fires.
const MAX_CAPTURE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairingProbeRequest {
    bbp_path: Option<String>,
    javafo_jar_path: Option<String>,
    java_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairingExecuteRequest {
    engine: String,
    trfx: String,
    bbp_path: Option<String>,
    javafo_jar_path: Option<String>,
    java_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineProbe {
    available: bool,
    path: Option<String>,
    detail: String,
    source: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct JavafoProbe {
    available: bool,
    jar_path: Option<String>,
    java_path: Option<String>,
    detail: String,
    source: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairingProbeResponse {
    bbp: EngineProbe,
    javafo: JavafoProbe,
    auto_engine: Option<String>,
    auto_detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairingExecuteResponse {
    output: String,
    stdout: String,
    stderr: String,
    engine: String,
    path: String,
    source: String,
}

#[derive(Debug)]
enum EngineResolution {
    Bbp {
        path: PathBuf,
        source: &'static str,
    },
    Javafo {
        jar: PathBuf,
        java: PathBuf,
        source: &'static str,
    },
}

fn clean_path(input: Option<&str>) -> Option<PathBuf> {
    input
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn executable_file(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn validate_file(path: PathBuf, executable: bool) -> Result<PathBuf, String> {
    let metadata = fs::metadata(&path).map_err(|_| format!("{} does not exist", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    if executable && !executable_file(&path) {
        return Err(format!("{} is not executable", path.display()));
    }
    Ok(path)
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&paths) {
        for name in names {
            let candidate = directory.join(name);
            if executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn managed_bbp_path() -> Option<PathBuf> {
    managed_bbp_root()
        .ok()
        .map(|root| root.join("bbpPairings.exe"))
}

fn invalid_probe(path: Option<PathBuf>, detail: String) -> EngineProbe {
    EngineProbe {
        available: false,
        path: path.map(|path| path.display().to_string()),
        detail,
        source: None,
    }
}

fn resolve_bbp(configured: Option<&str>) -> Result<(PathBuf, &'static str), EngineProbe> {
    if let Some(path) = clean_path(configured) {
        return validate_file(path.clone(), true)
            .map(|path| (path, "configured"))
            .map_err(|detail| invalid_probe(Some(path), detail));
    }
    for key in ["BBP_PAIRINGS", "BBP_PAIRINGS_EXE"] {
        if let Some(path) = clean_path(std::env::var(key).ok().as_deref()) {
            return validate_file(path.clone(), true)
                .map(|path| (path, "environment"))
                .map_err(|detail| invalid_probe(Some(path), detail));
        }
    }
    if let Some(path) = managed_bbp_path().filter(|path| executable_file(path)) {
        return Ok((path, "managed"));
    }
    if let Some(path) = find_on_path(&["bbpPairings", "bbpPairings.exe"]) {
        return Ok((path, "path"));
    }
    Err(invalid_probe(
        None,
        "bbpPairings was not found; run scripts/install-bbp-pairings.sh, install it on PATH, or configure its executable path".to_string(),
    ))
}

fn probe_bbp(configured: Option<&str>) -> EngineProbe {
    match resolve_bbp(configured) {
        Ok((path, source)) => EngineProbe {
            available: true,
            path: Some(path.display().to_string()),
            detail: "bbpPairings is available".to_string(),
            source: Some(source.to_string()),
        },
        Err(probe) => probe,
    }
}

fn resolve_java(configured: Option<&str>) -> Result<(PathBuf, &'static str), String> {
    if let Some(path) = clean_path(configured) {
        return validate_file(path, true).map(|path| (path, "configured"));
    }
    if let Some(path) = clean_path(std::env::var("JAVAFO_JAVA").ok().as_deref()) {
        return validate_file(path, true).map(|path| (path, "environment"));
    }
    if let Some(java_home) = clean_path(std::env::var("JAVA_HOME").ok().as_deref()) {
        let executable = if cfg!(windows) { "java.exe" } else { "java" };
        let candidate = java_home.join("bin").join(executable);
        if executable_file(&candidate) {
            return Ok((candidate, "environment"));
        }
    }
    find_on_path(&["java", "java.exe"])
        .map(|path| (path, "path"))
        .ok_or_else(|| {
            "Java was not found; install a Java runtime or configure its path".to_string()
        })
}

fn resolve_javafo(
    configured_jar: Option<&str>,
    configured_java: Option<&str>,
) -> Result<(PathBuf, PathBuf, &'static str), JavafoProbe> {
    let jar_result = if let Some(path) = clean_path(configured_jar) {
        validate_file(path, false).map(|path| (path, "configured"))
    } else if let Some(path) = clean_path(std::env::var("JAVAFO_JAR").ok().as_deref()) {
        validate_file(path, false).map(|path| (path, "environment"))
    } else {
        Err(
            "javafo.jar was not found; download it from rrweb.org/javafo or configure its path"
                .to_string(),
        )
    };

    let java_result = resolve_java(configured_java);
    match (jar_result, java_result) {
        (Ok((jar, source)), Ok((java, _))) => Ok((jar, java, source)),
        (jar_result, java_result) => {
            let mut details = Vec::new();
            if let Err(detail) = jar_result {
                details.push(detail);
            }
            if let Err(detail) = java_result {
                details.push(detail);
            }
            Err(JavafoProbe {
                available: false,
                jar_path: clean_path(configured_jar)
                    .or_else(|| clean_path(std::env::var("JAVAFO_JAR").ok().as_deref()))
                    .map(|path| path.display().to_string()),
                java_path: clean_path(configured_java)
                    .or_else(|| clean_path(std::env::var("JAVAFO_JAVA").ok().as_deref()))
                    .map(|path| path.display().to_string()),
                detail: details.join("; "),
                source: None,
            })
        }
    }
}

fn probe_javafo(configured_jar: Option<&str>, configured_java: Option<&str>) -> JavafoProbe {
    match resolve_javafo(configured_jar, configured_java) {
        Ok((jar, java, source)) => JavafoProbe {
            available: true,
            jar_path: Some(jar.display().to_string()),
            java_path: Some(java.display().to_string()),
            detail: "JaVaFo is available".to_string(),
            source: Some(source.to_string()),
        },
        Err(probe) => probe,
    }
}

fn probe_pairing(request: PairingProbeRequest) -> PairingProbeResponse {
    let bbp = probe_bbp(request.bbp_path.as_deref());
    let javafo = probe_javafo(
        request.javafo_jar_path.as_deref(),
        request.java_path.as_deref(),
    );
    let (auto_engine, auto_detail) = if bbp.available {
        (
            Some("bbp".to_string()),
            "bbpPairings will be used for exact FIDE Dutch pairing".to_string(),
        )
    } else if javafo.available {
        (
            Some("javafo".to_string()),
            "JaVaFo will be used for exact FIDE Dutch pairing".to_string(),
        )
    } else {
        (
            None,
            "No exact external pairing engine was detected; the built-in Dutch-style approximation will be used".to_string(),
        )
    };
    PairingProbeResponse {
        bbp,
        javafo,
        auto_engine,
        auto_detail,
    }
}

fn resolve_engine(request: &PairingExecuteRequest) -> Result<EngineResolution, String> {
    let normalized = request.engine.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "bbp" | "bbppairings" | "bbp-pairings" => resolve_bbp(request.bbp_path.as_deref())
            .map(|(path, source)| EngineResolution::Bbp { path, source })
            .map_err(|probe| probe.detail),
        "javafo" | "javafo-jar" => resolve_javafo(
            request.javafo_jar_path.as_deref(),
            request.java_path.as_deref(),
        )
        .map(|(jar, java, source)| EngineResolution::Javafo { jar, java, source })
        .map_err(|probe| probe.detail),
        "auto" => {
            if let Ok((path, source)) = resolve_bbp(request.bbp_path.as_deref()) {
                Ok(EngineResolution::Bbp { path, source })
            } else {
                resolve_javafo(
                    request.javafo_jar_path.as_deref(),
                    request.java_path.as_deref(),
                )
                .map(|(jar, java, source)| EngineResolution::Javafo { jar, java, source })
                .map_err(|probe| probe.detail)
            }
        }
        _ => Err(format!(
            "unknown external pairing engine '{}' (use bbp or javafo)",
            request.engine
        )),
    }
}

struct PairingWorkDir(PathBuf);

impl Drop for PairingWorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pairing_work_dir() -> Result<PairingWorkDir, String> {
    for _ in 0..100 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "openswissmanager-desktop-pairing-{}-{nanos}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut permissions = fs::metadata(&path)
                        .map_err(|error| {
                            format!(
                                "read pairing workspace permissions {}: {error}",
                                path.display()
                            )
                        })?
                        .permissions();
                    permissions.set_mode(0o700);
                    fs::set_permissions(&path, permissions).map_err(|error| {
                        format!("secure pairing workspace {}: {error}", path.display())
                    })?;
                }
                return Ok(PairingWorkDir(path));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "create pairing workspace {}: {error}",
                    path.display()
                ));
            }
        }
    }
    Err("could not allocate a unique temporary pairing workspace".to_string())
}

fn write_input(work_dir: &Path, trfx: &str) -> Result<PathBuf, String> {
    if trfx.trim().is_empty() {
        return Err("external pairing input is empty".to_string());
    }
    if trfx.len() > MAX_INPUT_BYTES {
        return Err("external pairing input exceeds the 64 MiB safety limit".to_string());
    }
    let path = work_dir.join("input.trfx");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| format!("create pairing input {}: {error}", path.display()))?;
    use std::io::Write;
    file.write_all(trfx.as_bytes())
        .map_err(|error| format!("write pairing input {}: {error}", path.display()))?;
    Ok(path)
}

struct CommandResult {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

struct CapturedPipe {
    bytes: Vec<u8>,
    truncated: bool,
}

fn read_pipe(
    mut pipe: impl Read + Send + 'static,
) -> thread::JoinHandle<std::io::Result<CapturedPipe>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut truncated = false;
        let mut buffer = [0_u8; 8192];
        loop {
            let count = pipe.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            let capacity = MAX_CAPTURE_BYTES.saturating_sub(bytes.len());
            let kept = count.min(capacity);
            bytes.extend_from_slice(&buffer[..kept]);
            if count > capacity {
                truncated = true;
            }
        }
        Ok(CapturedPipe { bytes, truncated })
    })
}

fn captured_text(captured: CapturedPipe) -> String {
    let mut text = String::from_utf8_lossy(&captured.bytes).to_string();
    if captured.truncated {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("[capture truncated after 1 MiB]");
    }
    text
}

fn run_command_with_timeout(
    mut command: Command,
    timeout: Duration,
    subject: &str,
) -> Result<CommandResult, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("failed to start {subject}: {error}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| format!("failed to capture {subject} stdout"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| format!("failed to capture {subject} stderr"))?;
    let stdout_reader = read_pipe(stdout);
    let stderr_reader = read_pipe(stderr);

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(format!(
                    "{subject} timed out after {} seconds",
                    timeout.as_secs()
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
            Err(error) => {
                let _ = child.kill();
                return Err(format!("failed waiting for {subject}: {error}"));
            }
        }
    };

    let stdout = stdout_reader
        .join()
        .map_err(|_| format!("{subject} stdout reader panicked"))?
        .map_err(|error| format!("read {subject} stdout: {error}"))?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| format!("{subject} stderr reader panicked"))?
        .map_err(|error| format!("read {subject} stderr: {error}"))?;
    Ok(CommandResult {
        status,
        stdout: captured_text(stdout),
        stderr: captured_text(stderr),
    })
}

fn run_with_timeout(command: Command, timeout: Duration) -> Result<CommandResult, String> {
    run_command_with_timeout(command, timeout, "external pairing engine")
}

fn execute_pairing(request: PairingExecuteRequest) -> Result<PairingExecuteResponse, String> {
    let resolution = resolve_engine(&request)?;
    let work_dir = pairing_work_dir()?;
    let input = write_input(&work_dir.0, &request.trfx)?;
    let output = work_dir.0.join("output.txt");

    let (engine_name, engine_path, engine_source) = match &resolution {
        EngineResolution::Bbp { path, source } => ("bbp", path.clone(), *source),
        EngineResolution::Javafo { jar, source, .. } => ("javafo", jar.clone(), *source),
    };
    let mut command = match &resolution {
        EngineResolution::Bbp { path, .. } => {
            let mut command = Command::new(path);
            command.arg("--dutch");
            command
        }
        EngineResolution::Javafo { java, jar, .. } => {
            let mut command = Command::new(java);
            command.arg("-ea").arg("-jar").arg(jar);
            command
        }
    };
    command.arg(&input).arg("-p").arg(&output);

    let result = run_with_timeout(command, PAIRING_TIMEOUT)?;
    if !result.status.success() {
        let detail = if !result.stderr.trim().is_empty() {
            result.stderr.trim().to_string()
        } else if !result.stdout.trim().is_empty() {
            result.stdout.trim().to_string()
        } else {
            format!("exit status {}", result.status)
        };
        return Err(format!("external pairing engine failed: {detail}"));
    }

    let metadata = match fs::metadata(&output) {
        Ok(metadata) => metadata,
        Err(_) => {
            return Err(
                "external pairing engine did not create the expected pairing output file"
                    .to_string(),
            );
        }
    };
    if metadata.len() > MAX_OUTPUT_BYTES {
        return Err("external pairing output exceeds the 16 MiB safety limit".to_string());
    }
    let bytes = fs::read(&output)
        .map_err(|error| format!("read pairing output {}: {error}", output.display()))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| "external pairing output is not valid UTF-8".to_string());
    let response = text.map(|output_text| PairingExecuteResponse {
        output: output_text,
        stdout: result.stdout,
        stderr: result.stderr,
        engine: engine_name.to_string(),
        path: engine_path.display().to_string(),
        source: engine_source.to_string(),
    });
    response
}

const BBP_VERSION: &str = "v6.0.0";
// Commit referenced by the annotated upstream v6.0.0 tag. Source builds verify
// the checkout rather than trusting a mutable tag name or branch.
const BBP_COMMIT: &str = "16a000f9811de322b0e835d5643198226165b5a9";
const INSTALL_COMMAND_TIMEOUT: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArchiveKind {
    TarGz,
    Zip,
}

#[derive(Debug, Clone, Copy)]
struct ReleaseAsset {
    file_name: &'static str,
    sha256: &'static str,
    kind: ArchiveKind,
}

impl ReleaseAsset {
    fn url(self) -> String {
        format!(
            "https://github.com/BieremaBoyzProgramming/bbpPairings/releases/download/{BBP_VERSION}/{}",
            self.file_name
        )
    }
}

fn release_asset(os: &str, arch: &str) -> Option<ReleaseAsset> {
    match (os, arch) {
        ("linux", "x86_64") => Some(ReleaseAsset {
            file_name: "bbpPairings-v6.0.0-x86_64-pc-linux.tar.gz",
            sha256: "bffd2d5a4dc9d86eb3d9886339e8ca446d88683f77559f0889ea0d2040e7d827",
            kind: ArchiveKind::TarGz,
        }),
        ("linux", "x86") => Some(ReleaseAsset {
            file_name: "bbpPairings-v6.0.0-i386-pc-linux.tar.gz",
            sha256: "a1bb9b8813bffaf67a82a915d5841ff7a24bf98acf7c883f2022f12e8532a6f2",
            kind: ArchiveKind::TarGz,
        }),
        ("windows", "x86_64") => Some(ReleaseAsset {
            file_name: "bbpPairings-v6.0.0-x86_64-pc-windows.zip",
            sha256: "d2bfc61cbd291a5458f18adccb43b19b6f1be40a9c0cc86a5142b605298dc0d7",
            kind: ArchiveKind::Zip,
        }),
        ("windows", "x86") => Some(ReleaseAsset {
            file_name: "bbpPairings-v6.0.0-i686-pc-windows.zip",
            sha256: "52f73f733259b28612ea669e663f8cac5c80bfd3f0560cdfeff537d477a697c3",
            kind: ArchiveKind::Zip,
        }),
        _ => None,
    }
}

fn managed_bbp_root() -> Result<PathBuf, String> {
    let root = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
            std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("AppData/Roaming"))
        })
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
    }
    .ok_or_else(|| {
        "could not determine a per-user data directory for the managed bbpPairings installation"
            .to_string()
    })?;
    Ok(root.join("openswissmanager/bbpPairings"))
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| {
        format!(
            "read downloaded bbpPairings archive {}: {error}",
            path.display()
        )
    })?;
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    // digest 0.11 returns hybrid_array::Array, which has no LowerHex impl.
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn powershell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn run_install_command(command: Command, description: &str) -> Result<(), String> {
    let result = run_command_with_timeout(command, INSTALL_COMMAND_TIMEOUT, description)?;
    if result.status.success() {
        return Ok(());
    }
    let detail = if !result.stderr.trim().is_empty() {
        result.stderr.trim().to_string()
    } else if !result.stdout.trim().is_empty() {
        result.stdout.trim().to_string()
    } else {
        format!("exit status {}", result.status)
    };
    Err(format!("{description} failed: {detail}"))
}

fn download_file(url: &str, destination: &Path) -> Result<(), String> {
    if cfg!(windows) {
        let command_text = format!(
            "Invoke-WebRequest -Uri {} -OutFile {}",
            powershell_quote(url),
            powershell_quote(&destination.display().to_string())
        );
        for shell in ["powershell", "powershell.exe", "pwsh", "pwsh.exe"] {
            if let Some(program) = find_on_path(&[shell]) {
                let mut command = Command::new(program);
                command
                    .arg("-NoProfile")
                    .arg("-NonInteractive")
                    .arg("-Command")
                    .arg(&command_text);
                return run_install_command(command, "download bbpPairings");
            }
        }
        return Err(
            "PowerShell was not found; cannot download the managed bbpPairings release".to_string(),
        );
    }

    let mut errors = Vec::new();
    if let Some(curl) = find_on_path(&["curl", "curl.exe"]) {
        let mut command = Command::new(curl);
        command
            .arg("--fail")
            .arg("--location")
            .arg("--silent")
            .arg("--show-error")
            .arg("--output")
            .arg(destination)
            .arg(url);
        match run_install_command(command, "download bbpPairings with curl") {
            Ok(()) => return Ok(()),
            Err(error) => errors.push(error),
        }
    }
    if let Some(wget) = find_on_path(&["wget", "wget.exe"]) {
        let mut command = Command::new(wget);
        command.arg("-q").arg("-O").arg(destination).arg(url);
        match run_install_command(command, "download bbpPairings with wget") {
            Ok(()) => return Ok(()),
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Err(
            "neither curl nor wget was found; cannot download the managed bbpPairings release"
                .to_string(),
        )
    } else {
        Err(errors.join("; "))
    }
}

fn extract_release(asset: ReleaseAsset, archive: &Path, root: &Path) -> Result<(), String> {
    match asset.kind {
        ArchiveKind::TarGz => {
            let tar = find_on_path(&["tar", "tar.exe"])
                .ok_or_else(|| "tar was not found; cannot unpack bbpPairings".to_string())?;
            let mut command = Command::new(tar);
            command.arg("-xzf").arg(archive).arg("-C").arg(root);
            run_install_command(command, "unpack bbpPairings")
        }
        ArchiveKind::Zip => {
            let command_text = format!(
                "Expand-Archive -LiteralPath {} -DestinationPath {} -Force",
                powershell_quote(&archive.display().to_string()),
                powershell_quote(&root.display().to_string())
            );
            for shell in ["powershell", "powershell.exe", "pwsh", "pwsh.exe"] {
                if let Some(program) = find_on_path(&[shell]) {
                    let mut command = Command::new(program);
                    command
                        .arg("-NoProfile")
                        .arg("-NonInteractive")
                        .arg("-Command")
                        .arg(&command_text);
                    return run_install_command(command, "unpack bbpPairings");
                }
            }
            Err("PowerShell was not found; cannot unpack bbpPairings".to_string())
        }
    }
}

fn install_prebuilt_bbp(root: &Path, canonical: &Path) -> Result<Option<&'static str>, String> {
    let Some(asset) = release_asset(std::env::consts::OS, std::env::consts::ARCH) else {
        return Ok(None);
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let archive = root.join(format!(
        "download-{}-{nanos}-{}",
        std::process::id(),
        asset.file_name
    ));
    let result = (|| {
        download_file(&asset.url(), &archive)?;
        let actual_hash = sha256_hex(&archive)?;
        if actual_hash != asset.sha256 {
            return Err(format!(
                "bbpPairings release checksum mismatch: expected {}, got {actual_hash}",
                asset.sha256
            ));
        }
        extract_release(asset, &archive, root)?;
        let extracted = root
            .join(format!("bbpPairings-{BBP_VERSION}"))
            .join("bbpPairings.exe");
        fs::copy(&extracted, canonical).map_err(|error| {
            format!(
                "copy bbpPairings from {} to {}: {error}",
                extracted.display(),
                canonical.display()
            )
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(canonical)
                .map_err(|error| format!("read installed bbpPairings permissions: {error}"))?
                .permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(canonical, permissions)
                .map_err(|error| format!("mark installed bbpPairings executable: {error}"))?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(&archive);
    result.map(|()| Some("the official checked release archive"))
}

fn compiler_command() -> Result<PathBuf, String> {
    for candidate in [
        "g++-16", "g++-15", "g++-14", "g++-13", "g++", "clang++", "c++",
    ] {
        if let Some(path) = find_on_path(&[candidate]) {
            return Ok(path);
        }
    }
    Err(
        "no C++20 compiler was found; install GCC 13+ or Clang and retry the managed source build"
            .to_string(),
    )
}

fn git_rev_parse(git: &Path, source: &Path, revision: &str) -> Result<String, String> {
    let mut command = Command::new(git);
    command.arg("-C").arg(source).arg("rev-parse").arg(revision);
    let result = run_command_with_timeout(
        command,
        Duration::from_secs(30),
        "inspect the bbpPairings source checkout",
    )?;
    if !result.status.success() {
        return Err(format!(
            "could not inspect the bbpPairings source checkout: {}",
            result.stderr.trim()
        ));
    }
    Ok(result.stdout.trim().to_string())
}

fn verify_bbp_source_commit(git: &Path, source: &Path, revision: &str) -> Result<(), String> {
    let commit = git_rev_parse(git, source, revision)?;
    if commit != BBP_COMMIT {
        return Err(format!(
            "bbpPairings source commit mismatch: expected {BBP_COMMIT} for {BBP_VERSION}, got {commit}"
        ));
    }
    Ok(())
}

fn install_bbp_from_source(root: &Path, canonical: &Path) -> Result<&'static str, String> {
    let git = find_on_path(&["git"])
        .ok_or_else(|| "git was not found; cannot build bbpPairings from source".to_string())?;
    let make = find_on_path(&["make", "gmake"])
        .ok_or_else(|| "make was not found; cannot build bbpPairings from source".to_string())?;
    let compiler = compiler_command()?;
    let source = root.join("src");
    if source.join(".git").is_dir() {
        let mut fetch = Command::new(&git);
        fetch
            .arg("-C")
            .arg(&source)
            .arg("fetch")
            .arg("--depth")
            .arg("1")
            .arg("origin")
            .arg(format!("refs/tags/{BBP_VERSION}"));
        run_install_command(fetch, "fetch the bbpPairings source tag")?;
        verify_bbp_source_commit(&git, &source, "FETCH_HEAD^{commit}")?;
        let mut checkout = Command::new(&git);
        checkout
            .arg("-C")
            .arg(&source)
            .arg("checkout")
            .arg("-q")
            .arg("FETCH_HEAD");
        run_install_command(checkout, "check out the bbpPairings source tag")?;
    } else if source.exists() {
        return Err(format!(
            "managed source directory {} exists but is not a bbpPairings git checkout; move it aside and retry",
            source.display()
        ));
    } else {
        let mut clone = Command::new(&git);
        clone
            .arg("clone")
            .arg("--depth")
            .arg("1")
            .arg("--branch")
            .arg(BBP_VERSION)
            .arg("https://github.com/BieremaBoyzProgramming/bbpPairings")
            .arg(&source);
        run_install_command(clone, "clone the bbpPairings source")?;
        verify_bbp_source_commit(&git, &source, "HEAD^{commit}")?;
    }

    let mut clean = Command::new(&make);
    clean.arg("-C").arg(&source).arg("clean");
    let _ = run_command_with_timeout(clean, Duration::from_secs(60), "clean bbpPairings");

    let mut build = Command::new(&make);
    build
        .arg("-C")
        .arg(&source)
        .arg("-j")
        .arg("4")
        .arg(format!("CXX={}", compiler.display()))
        .arg("optional_cxxflags=-std=c++20 -O3 -DNDEBUG -DVERSION_INFO=\\\"v6.0.0\\\"");
    run_install_command(build, "compile bbpPairings")?;

    let built = source.join("bbpPairings.exe");
    fs::copy(&built, canonical).map_err(|error| {
        format!(
            "copy bbpPairings from {} to {}: {error}",
            built.display(),
            canonical.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(canonical)
            .map_err(|error| format!("read installed bbpPairings permissions: {error}"))?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(canonical, permissions)
            .map_err(|error| format!("mark installed bbpPairings executable: {error}"))?;
    }
    Ok("a managed source build")
}

fn install_bbp() -> Result<EngineProbe, String> {
    let root = managed_bbp_root()?;
    let canonical = root.join("bbpPairings.exe");
    if executable_file(&canonical) {
        let mut probe = probe_bbp(None);
        if probe.available {
            probe.detail = format!(
                "bbpPairings {BBP_VERSION} is already installed for {}/{}",
                std::env::consts::OS,
                std::env::consts::ARCH
            );
        }
        return Ok(probe);
    }
    fs::create_dir_all(&root).map_err(|error| {
        format!(
            "create managed bbpPairings directory {}: {error}",
            root.display()
        )
    })?;

    let method = match install_prebuilt_bbp(&root, &canonical) {
        Ok(Some(method)) => method,
        Ok(None) => install_bbp_from_source(&root, &canonical).map_err(|error| {
            format!(
                "no checked prebuilt bbpPairings archive exists for {}/{}, and the source build failed: {error}",
                std::env::consts::OS,
                std::env::consts::ARCH
            )
        })?,
        Err(prebuilt_error) => match install_bbp_from_source(&root, &canonical) {
            Ok(method) => method,
            Err(source_error) => {
                return Err(format!(
                    "could not install bbpPairings for {}/{}: {prebuilt_error}. Source-build fallback failed: {source_error}",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ));
            }
        },
    };

    if !executable_file(&canonical) {
        return Err(format!(
            "managed installation completed but {} is not executable",
            canonical.display()
        ));
    }
    let mut probe = probe_bbp(None);
    if probe.available {
        probe.detail = format!(
            "bbpPairings {BBP_VERSION} installed for {}/{} using {method}",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
    }
    Ok(probe)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RatingDownloadPrepareRequest {
    source_id: String,
    session_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RatingDownloadCancelRequest {
    session_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RatingDownloadReadRequest {
    path: String,
    offset: u64,
    max_bytes: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RatingDownloadCleanupRequest {
    path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RatingSourceProbeShellResponse {
    source: serde_json::Value,
    remote: swiss_core::rating_download::RemoteRatingMetadata,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RatingDownloadPrepareResponse {
    session_id: String,
    entries_path: String,
    entry_count: usize,
    source: serde_json::Value,
    provenance: serde_json::Value,
    remote: swiss_core::rating_download::RemoteRatingMetadata,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RatingDownloadReadResponse {
    text: String,
    next_offset: u64,
    done: bool,
}

static RATING_DOWNLOAD_CANCELLATIONS: OnceLock<Mutex<std::collections::HashSet<String>>> =
    OnceLock::new();

fn rating_download_cancellations() -> &'static Mutex<std::collections::HashSet<String>> {
    RATING_DOWNLOAD_CANCELLATIONS.get_or_init(|| Mutex::new(std::collections::HashSet::new()))
}

fn rating_download_cancelled(session_id: &str) -> bool {
    rating_download_cancellations()
        .lock()
        .map(|sessions| sessions.contains(session_id))
        .unwrap_or(false)
}

fn clear_rating_download_cancellation(session_id: &str) {
    if let Ok(mut sessions) = rating_download_cancellations().lock() {
        sessions.remove(session_id);
    }
}

fn rating_session_root() -> PathBuf {
    std::env::temp_dir()
}

fn validate_rating_entries_file(path: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("rating-list entries file does not exist: {error}"))?;
    if canonical.file_name().and_then(|name| name.to_str()) != Some("entries.jsonl") {
        return Err("invalid rating-list entries file".to_string());
    }
    let Some(parent) = canonical.parent() else {
        return Err("invalid rating-list session directory".to_string());
    };
    if !parent
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("openswissmanager-rating-session-"))
    {
        return Err("invalid rating-list session directory".to_string());
    }
    let temp = fs::canonicalize(rating_session_root())
        .map_err(|error| format!("could not inspect temporary directory: {error}"))?;
    if !parent.starts_with(&temp) {
        return Err(
            "rating-list session file is outside the managed temporary directory".to_string(),
        );
    }
    Ok(canonical)
}

fn prepare_rating_download(
    request: RatingDownloadPrepareRequest,
) -> Result<RatingDownloadPrepareResponse, String> {
    if request.session_id.trim().is_empty() {
        return Err("rating-list download session id is empty".to_string());
    }
    if rating_download_cancelled(&request.session_id) {
        clear_rating_download_cancellation(&request.session_id);
        return Err("rating-list download cancelled".to_string());
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let session_dir = rating_session_root().join(format!(
        "openswissmanager-rating-session-{}-{nanos}",
        std::process::id()
    ));
    let result = (|| {
        fs::create_dir_all(&session_dir)
            .map_err(|error| format!("create rating-list download session: {error}"))?;
        let cancellation_session = request.session_id.clone();
        let prepared = swiss_core::rating_download::prepare_rating_source_download_with_cancel(
            &request.source_id,
            Some(&|| rating_download_cancelled(&cancellation_session)),
        )
        .map_err(|error| error.to_string())?;
        let temporary_entries = session_dir.join("entries.jsonl.tmp");
        let entries_path = session_dir.join("entries.jsonl");
        let mut count = 0usize;
        {
            let file = fs::File::create(&temporary_entries)
                .map_err(|error| format!("create parsed rating-list stream: {error}"))?;
            let mut writer = std::io::BufWriter::with_capacity(256 * 1024, file);
            let entries = prepared
                .entries()
                .map_err(|error| format!("read rating-list payload: {error}"))?;
            for item in entries {
                if count.is_multiple_of(256) && rating_download_cancelled(&request.session_id) {
                    return Err("rating-list download cancelled".to_string());
                }
                let player = item.map_err(|error| error.to_string())?;
                let line = serde_json::to_string(&player)
                    .map_err(|error| format!("serialize parsed rating-list player: {error}"))?;
                writer
                    .write_all(line.as_bytes())
                    .and_then(|_| writer.write_all(b"\n"))
                    .map_err(|error| format!("write parsed rating-list stream: {error}"))?;
                count += 1;
            }
            writer
                .flush()
                .map_err(|error| format!("flush parsed rating-list stream: {error}"))?;
        }
        if count == 0 {
            return Err(
                "rating-list source did not contain any importable player rows".to_string(),
            );
        }
        fs::rename(&temporary_entries, &entries_path)
            .map_err(|error| format!("publish parsed rating-list stream: {error}"))?;
        Ok(RatingDownloadPrepareResponse {
            session_id: request.session_id.clone(),
            entries_path: entries_path.display().to_string(),
            entry_count: count,
            source: serde_json::to_value(&prepared.source)
                .map_err(|error| format!("serialize rating-list source metadata: {error}"))?,
            provenance: serde_json::to_value(&prepared.provenance)
                .map_err(|error| format!("serialize rating-list provenance: {error}"))?,
            remote: prepared.remote.clone(),
        })
    })();
    clear_rating_download_cancellation(&request.session_id);
    if result.is_err() {
        let _ = fs::remove_dir_all(&session_dir);
    }
    result
}

#[tauri::command]
async fn rating_source_registry() -> Result<serde_json::Value, String> {
    serde_json::to_value(swiss_core::rating_sources::rating_sources())
        .map_err(|error| format!("serialize rating-list source registry: {error}"))
}

#[tauri::command]
async fn rating_source_probe_remote(
    source_id: String,
) -> Result<RatingSourceProbeShellResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let source = swiss_core::rating_sources::rating_source(&source_id)
            .ok_or_else(|| format!("unknown rating-list source '{source_id}'"))?;
        let remote = swiss_core::rating_download::probe_rating_source_remote(&source)
            .map_err(|error| error.to_string())?;
        Ok(RatingSourceProbeShellResponse {
            source: serde_json::to_value(&source)
                .map_err(|error| format!("serialize rating-list source: {error}"))?,
            remote,
        })
    })
    .await
    .map_err(|error| format!("rating-list source probe task failed: {error}"))?
}

#[tauri::command]
async fn rating_download_prepare(
    request: RatingDownloadPrepareRequest,
) -> Result<RatingDownloadPrepareResponse, String> {
    tauri::async_runtime::spawn_blocking(move || prepare_rating_download(request))
        .await
        .map_err(|error| format!("rating-list download task failed: {error}"))?
}

#[tauri::command]
async fn rating_download_cancel(request: RatingDownloadCancelRequest) -> Result<(), String> {
    if let Ok(mut sessions) = rating_download_cancellations().lock() {
        sessions.insert(request.session_id);
    }
    Ok(())
}

#[tauri::command]
async fn rating_download_read(
    request: RatingDownloadReadRequest,
) -> Result<RatingDownloadReadResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = validate_rating_entries_file(Path::new(&request.path))?;
        let max_bytes = request.max_bytes.unwrap_or(1024 * 1024).clamp(16 * 1024, 4 * 1024 * 1024);
        let mut file = fs::File::open(&path)
            .map_err(|error| format!("open parsed rating-list stream: {error}"))?;
        file.seek(SeekFrom::Start(request.offset))
            .map_err(|error| format!("seek parsed rating-list stream: {error}"))?;
        let mut buffer = vec![0u8; max_bytes + 1];
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("read parsed rating-list stream: {error}"))?;
        if read == 0 {
            return Ok(RatingDownloadReadResponse {
                text: String::new(),
                next_offset: request.offset,
                done: true,
            });
        }
        let (end, done) = if read <= max_bytes {
            (read, true)
        } else {
            let newline = buffer[..max_bytes]
                .iter()
                .rposition(|byte| *byte == b'\n')
                .ok_or_else(|| {
                    "parsed rating-list row exceeded the maximum read chunk; temporary data is malformed"
                        .to_string()
                })?;
            (newline + 1, false)
        };
        let text = String::from_utf8(buffer[..end].to_vec())
            .map_err(|error| format!("parsed rating-list stream is not valid UTF-8: {error}"))?;
        Ok(RatingDownloadReadResponse {
            text,
            next_offset: request.offset + end as u64,
            done,
        })
    })
    .await
    .map_err(|error| format!("rating-list stream read task failed: {error}"))?
}

#[tauri::command]
async fn rating_download_cleanup(request: RatingDownloadCleanupRequest) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = validate_rating_entries_file(Path::new(&request.path))?;
        let parent = path
            .parent()
            .ok_or_else(|| "invalid rating-list session directory".to_string())?;
        fs::remove_dir_all(parent)
            .map_err(|error| format!("remove rating-list temporary session: {error}"))
    })
    .await
    .map_err(|error| format!("rating-list cleanup task failed: {error}"))?
}

#[tauri::command]
async fn external_pairing_probe(
    request: Option<PairingProbeRequest>,
) -> Result<PairingProbeResponse, String> {
    Ok(probe_pairing(request.unwrap_or_default()))
}

#[tauri::command]
async fn external_pairing_install_bbp() -> Result<EngineProbe, String> {
    tauri::async_runtime::spawn_blocking(install_bbp)
        .await
        .map_err(|error| format!("bbpPairings installation task failed: {error}"))?
}

#[tauri::command]
async fn external_pairing_execute(
    request: PairingExecuteRequest,
) -> Result<PairingExecuteResponse, String> {
    tauri::async_runtime::spawn_blocking(move || execute_pairing(request))
        .await
        .map_err(|error| format!("external pairing task failed: {error}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_sql::Builder::default().build())
        .invoke_handler(tauri::generate_handler![
            external_pairing_probe,
            external_pairing_execute,
            external_pairing_install_bbp,
            rating_source_registry,
            rating_source_probe_remote,
            rating_download_prepare,
            rating_download_cancel,
            rating_download_read,
            rating_download_cleanup
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_bbp_has_actionable_diagnostic() {
        let probe = probe_bbp(Some("/definitely/missing/bbpPairings.exe"));
        assert!(!probe.available);
        assert!(probe.detail.contains("does not exist"));
    }

    #[cfg(unix)]
    #[test]
    fn executes_engine_without_shell_and_reads_output_file() {
        use std::os::unix::fs::PermissionsExt;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let script = std::env::temp_dir().join(format!(
            "openswissmanager-tauri-fake-engine-{}-{nanos}.sh",
            std::process::id()
        ));
        fs::write(
            &script,
            "#!/bin/sh\nout=''\nwhile [ $# -gt 0 ]; do if [ \"$1\" = '-p' ]; then shift; out=$1; fi; shift; done\nprintf '1\\n1 2\\n' > \"$out\"\n",
        )
        .unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();

        let response = execute_pairing(PairingExecuteRequest {
            engine: "bbp".to_string(),
            trfx: "012 Test\r\n".to_string(),
            bbp_path: Some(script.display().to_string()),
            javafo_jar_path: None,
            java_path: None,
        })
        .unwrap();
        let _ = fs::remove_file(script);
        assert_eq!(response.output, "1\n1 2\n");
    }

    #[cfg(unix)]
    #[test]
    fn engine_stdout_capture_is_bounded() {
        use std::os::unix::fs::PermissionsExt;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let script = std::env::temp_dir().join(format!(
            "openswissmanager-tauri-verbose-engine-{}-{nanos}.sh",
            std::process::id()
        ));
        fs::write(
            &script,
            "#!/bin/sh\nout=''\nwhile [ $# -gt 0 ]; do if [ \"$1\" = '-p' ]; then shift; out=$1; fi; shift; done\nprintf '1\\n1 2\\n' > \"$out\"\nyes x | head -c 2097152\n",
        )
        .unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();

        let response = execute_pairing(PairingExecuteRequest {
            engine: "bbp".to_string(),
            trfx: "012 Test\r\n".to_string(),
            bbp_path: Some(script.display().to_string()),
            javafo_jar_path: None,
            java_path: None,
        })
        .unwrap();
        let _ = fs::remove_file(script);
        assert!(response.stdout.len() < MAX_CAPTURE_BYTES + 128);
        assert!(response.stdout.contains("[capture truncated after 1 MiB]"));
    }

    #[test]
    fn release_assets_match_supported_platforms() {
        assert_eq!(
            release_asset("linux", "x86_64").map(|asset| asset.kind),
            Some(ArchiveKind::TarGz)
        );
        assert_eq!(
            release_asset("windows", "x86_64").map(|asset| asset.kind),
            Some(ArchiveKind::Zip)
        );
        assert!(release_asset("macos", "aarch64").is_none());
        assert!(release_asset("linux", "aarch64").is_none());
        assert_eq!(BBP_COMMIT.len(), 40);
        assert!(BBP_COMMIT.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn powershell_quoting_escapes_embedded_quotes() {
        assert_eq!(powershell_quote("a'b"), "'a''b'");
    }
}
