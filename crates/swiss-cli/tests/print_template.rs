use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_swiss-manager")
}

fn temp_case_dir(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "openswissmanager-print-template-test-{}-{}-{nonce}",
        std::process::id(),
        name
    ));
    std::fs::create_dir(&dir).unwrap();
    dir
}

fn run(db: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(binary());
    command.arg("--db").arg(db).args(args);
    command.output().unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn report_applies_a_structured_print_template() {
    let dir = temp_case_dir("apply");
    let db = dir.join("tournament.db");
    assert_success(&run(
        &db,
        &[
            "new",
            "Template Open",
            "--format",
            "swiss",
            "--city",
            "Vienna",
        ],
    ));
    assert_success(&run(&db, &["add", "1", "Alice", "--rating", "2100"]));
    assert_success(&run(&db, &["add", "1", "Bob", "--rating", "2000"]));

    let template_path = dir.join("template.json");
    std::fs::write(
        &template_path,
        r#"{
          "schema_version": 1,
          "exported_at": "2026-01-01T00:00:00Z",
          "templates": [{
          "schema_version": 1,
          "id": "cli-portrait",
          "name": "CLI portrait",
          "description": "",
          "report_kinds": ["starting-rank"],
          "page": {
            "size": "a5",
            "orientation": "portrait",
            "margin_left_mm": 15,
            "repeat_table_headers": false,
            "avoid_row_breaks": true
          },
          "typography": {
            "font_family": "Arial, Helvetica, sans-serif",
            "font_size_pt": 10,
            "table_font_scale": 0.9
          },
          "header": {
            "enabled": true,
            "center": "{{tournament}} <script>alert(1)</script>",
            "include_report": true
          },
          "columns": {
            "order": ["Player", "Start rank"],
            "hidden": ["FIDE rating", "National rating"]
          }
          }],
          "assignments": {
            "default": "cli-portrait",
            "starting-rank": "cli-portrait"
          }
        }"#,
    )
    .unwrap();

    let output = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "start-rank",
            "--print-template",
            template_path.to_str().unwrap(),
        ],
    );
    assert_success(&output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("size:a5 portrait"));
    assert!(stdout.contains("margin-left:15mm"));
    assert!(stdout.contains("font-family:Arial, Helvetica, sans-serif"));
    assert!(stdout.contains("font-size:0.9em"));
    assert!(stdout.contains("Template Open &lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!stdout.contains("<script>alert(1)</script>"));
    assert!(!stdout.contains("<th>FIDE rating</th>"));
    assert!(!stdout.contains("<th>National rating</th>"));
    assert!(
        stdout.find("<th>Player</th>").unwrap() < stdout.find("<th>Start rank</th>").unwrap(),
        "player column should be reordered before start rank"
    );
    assert!(stdout.contains("thead{display:table-row-group}"));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn report_rejects_an_invalid_print_template_before_printing() {
    let dir = temp_case_dir("invalid");
    let db = dir.join("tournament.db");
    assert_success(&run(&db, &["new", "Template Open", "--format", "swiss"]));
    assert_success(&run(&db, &["add", "1", "Alice"]));

    let template_path = dir.join("invalid-template.json");
    std::fs::write(
        &template_path,
        r#"{"schema_version":1,"id":"bad","name":"","typography":{"font_size_pt":99}}"#,
    )
    .unwrap();
    let output = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "starting-rank",
            "--print-template",
            template_path.to_str().unwrap(),
        ],
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("template name"));
    assert!(stderr.contains("font_size_pt"));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn round_placeholders_are_only_rendered_for_round_dependent_reports() {
    let dir = temp_case_dir("round-context");
    let db = dir.join("tournament.db");
    assert_success(&run(&db, &["new", "Template Open", "--format", "swiss"]));
    assert_success(&run(&db, &["add", "1", "Alice"]));

    let template_path = dir.join("round-template.json");
    std::fs::write(
        &template_path,
        r#"{"schema_version":1,"id":"round-header","name":"Round header","header":{"enabled":true,"right":"","include_round":true}}"#,
    )
    .unwrap();

    let batch = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "batch",
            "--print-template",
            template_path.to_str().unwrap(),
        ],
    );
    assert_success(&batch);
    assert!(
        !String::from_utf8(batch.stdout)
            .unwrap()
            .contains("<span>Round 1</span>"),
        "batch templates do not describe one particular round"
    );

    let pairing_sheet = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "pairing-sheet",
            "--print-template",
            template_path.to_str().unwrap(),
        ],
    );
    assert_success(&pairing_sheet);
    assert!(String::from_utf8(pairing_sheet.stdout)
        .unwrap()
        .contains("<span>Round 1</span>"));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn batch_printing_applies_component_templates_before_the_batch_template() {
    let dir = temp_case_dir("batch");
    let db = dir.join("tournament.db");
    assert_success(&run(&db, &["new", "Template Open", "--format", "swiss"]));
    assert_success(&run(&db, &["add", "1", "Alice"]));

    let template_path = dir.join("batch-templates.json");
    std::fs::write(
        &template_path,
        r#"{
          "schema_version": 1,
          "templates": [
            {
              "schema_version": 1,
              "id": "starting-rank-shape",
              "name": "Starting rank shape",
              "report_kinds": ["starting-rank"],
              "header": {"enabled": true, "center": "COMPONENT HEADER MUST NOT PRINT"},
              "columns": {"hidden": ["Start rank"]}
            },
            {
              "schema_version": 1,
              "id": "batch-template",
              "name": "Batch template",
              "report_kinds": ["batch"],
              "header": {"enabled": true, "center": "Batch header"},
              "page_breaks": {"batch_reports": false}
            }
          ],
          "assignments": {"default": "batch-template", "batch": "batch-template"}
        }"#,
    )
    .unwrap();

    let output = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "batch",
            "--print-template",
            template_path.to_str().unwrap(),
        ],
    );
    assert_success(&output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let section_start = stdout.find("<h1>Starting-rank list</h1>").unwrap();
    let section_end = stdout.find("Standings cross table").unwrap();
    let starting_rank_section = &stdout[section_start..section_end];
    assert!(
        !starting_rank_section.contains("<th>Start rank</th>"),
        "the starting-rank component template should shape its table before batching"
    );
    assert!(!stdout.contains("COMPONENT HEADER MUST NOT PRINT"));
    assert!(stdout.contains("Batch header"));
    assert!(
        !stdout.contains(r#"<div class="pagebreak"></div>"#),
        "the batch template should control batch page-break markers"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn report_rejects_print_templates_for_non_html_exports() {
    let dir = temp_case_dir("non-html");
    let db = dir.join("tournament.db");
    assert_success(&run(&db, &["new", "Template Open", "--format", "swiss"]));
    assert_success(&run(&db, &["add", "1", "Alice"]));
    let template_path = dir.join("template.json");
    std::fs::write(
        &template_path,
        r#"{"schema_version":1,"id":"standard","name":"Standard print layout"}"#,
    )
    .unwrap();

    let output = run(
        &db,
        &[
            "report",
            "1",
            "--format",
            "text",
            "--print-template",
            template_path.to_str().unwrap(),
        ],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("can only be applied to generated HTML"));

    std::fs::remove_dir_all(&dir).unwrap();
}
