//! Annotation-preserving PGN parsing, chess-rules validation, and tournament
//! metadata/import utilities.

use crate::chess::{
    required_san_disambiguation, resolve_san, suffix_after_move, CheckSuffix, ParsedSan, Position,
    SanResolutionError,
};
use crate::report::TournamentMeta;
use crate::tiebreak::result_fraction;
use crate::types::{GameResultKind, TournamentPlayer};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PgnSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PgnDiagnostic {
    pub severity: PgnSeverity,
    pub message: String,
    pub line: u32,
    pub column: u32,
    pub context: Option<String>,
}

impl PgnDiagnostic {
    fn error(message: impl Into<String>, line: u32, column: u32, context: Option<String>) -> Self {
        Self {
            severity: PgnSeverity::Error,
            message: message.into(),
            line,
            column,
            context,
        }
    }

    fn warning(
        message: impl Into<String>,
        line: u32,
        column: u32,
        context: Option<String>,
    ) -> Self {
        Self {
            severity: PgnSeverity::Warning,
            message: message.into(),
            line,
            column,
            context,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PgnNode {
    Move {
        san: String,
        #[serde(skip)]
        line: u32,
        #[serde(skip)]
        column: u32,
    },
    MoveNumber {
        text: String,
        #[serde(skip)]
        line: u32,
        #[serde(skip)]
        column: u32,
    },
    Comment {
        text: String,
        rest_of_line: bool,
    },
    Nag {
        value: String,
        #[serde(skip)]
        line: u32,
        #[serde(skip)]
        column: u32,
    },
    Variation {
        nodes: Vec<PgnNode>,
    },
    Result {
        text: String,
        #[serde(skip)]
        line: u32,
        #[serde(skip)]
        column: u32,
    },
    Symbol {
        text: String,
        #[serde(skip)]
        line: u32,
        #[serde(skip)]
        column: u32,
    },
}

fn node_position(node: &PgnNode) -> (u32, u32) {
    match node {
        PgnNode::Move { line, column, .. }
        | PgnNode::MoveNumber { line, column, .. }
        | PgnNode::Nag { line, column, .. }
        | PgnNode::Result { line, column, .. }
        | PgnNode::Symbol { line, column, .. } => (*line, *column),
        PgnNode::Comment { .. } | PgnNode::Variation { .. } => (1, 1),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PgnGame {
    pub tags: BTreeMap<String, String>,
    /// Canonical movetext preserving comments, variations, NAGs, and move
    /// suffix annotations. The terminal result token is stored separately in
    /// `result` rather than duplicated here.
    pub movetext: String,
    pub result: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<PgnNode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<PgnDiagnostic>,
    #[serde(default)]
    pub valid: bool,
    #[serde(skip)]
    pub tag_positions: BTreeMap<String, (u32, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
enum LexKind {
    Tag {
        name: String,
        value: String,
    },
    Symbol(String),
    Comment {
        text: String,
        rest_of_line: bool,
    },
    Nag(String),
    OpenVariation,
    CloseVariation,
    Diagnostic {
        severity: PgnSeverity,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct LexToken {
    kind: LexKind,
    line: u32,
    column: u32,
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: u32,
    column: u32,
    overlong_lines: Vec<bool>,
}

impl Lexer {
    fn new(input: &str) -> Self {
        let normalized = input
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let chars: Vec<char> = normalized.chars().collect();
        let mut overlong_lines = vec![false];
        let mut line_length = 0usize;
        for ch in &chars {
            if *ch == '\n' {
                if line_length + 1 > 255 {
                    if let Some(overlong) = overlong_lines.last_mut() {
                        *overlong = true;
                    }
                }
                overlong_lines.push(false);
                line_length = 0;
            } else {
                line_length += 1;
            }
        }
        if line_length > 255 {
            if let Some(overlong) = overlong_lines.last_mut() {
                *overlong = true;
            }
        }
        Self {
            chars,
            pos: 0,
            line: 1,
            column: 1,
            overlong_lines,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }

    fn token(&self, kind: LexKind, line: u32, column: u32) -> LexToken {
        LexToken { kind, line, column }
    }

    fn diagnostic(
        &self,
        tokens: &mut Vec<LexToken>,
        severity: PgnSeverity,
        message: impl Into<String>,
        line: u32,
        column: u32,
    ) {
        tokens.push(self.token(
            LexKind::Diagnostic {
                severity,
                message: message.into(),
            },
            line,
            column,
        ));
    }

    fn parse_tag(&mut self, tokens: &mut Vec<LexToken>, line: u32, column: u32) {
        self.advance(); // [
        let mut raw = String::new();
        let mut in_string = false;
        let mut escaped = false;
        let mut closed = false;
        while let Some(ch) = self.peek() {
            if ch == '\n' {
                self.diagnostic(
                    tokens,
                    PgnSeverity::Error,
                    "unterminated PGN tag before end of line",
                    line,
                    column,
                );
                return;
            }
            if ch == ']' && !in_string {
                self.advance();
                closed = true;
                break;
            }
            raw.push(ch);
            self.advance();
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
            } else if ch == '"' {
                in_string = true;
            }
        }
        if !closed {
            self.diagnostic(
                tokens,
                PgnSeverity::Error,
                "unterminated PGN tag",
                line,
                column,
            );
            return;
        }
        match parse_tag_inner(&raw) {
            Ok((name, value, warnings)) => {
                // Keep the tag token before its warnings. Game splitting
                // treats a tag after movetext as the start of the next game;
                // lexer diagnostics are not movetext and must not make a
                // well-formed tag look like a new game boundary.
                tokens.push(self.token(LexKind::Tag { name, value }, line, column));
                for warning in warnings {
                    let severity = if warning.starts_with("unexpected text after quoted value") {
                        PgnSeverity::Error
                    } else {
                        PgnSeverity::Warning
                    };
                    self.diagnostic(tokens, severity, warning, line, column);
                }
            }
            Err(message) => self.diagnostic(tokens, PgnSeverity::Error, message, line, column),
        }
    }

    fn parse_brace_comment(&mut self, tokens: &mut Vec<LexToken>, line: u32, column: u32) {
        self.advance(); // {
        let mut text = String::new();
        let mut closed = false;
        while let Some(ch) = self.peek() {
            if ch == '}' {
                self.advance();
                closed = true;
                break;
            }
            text.push(ch);
            self.advance();
        }
        if !closed {
            self.diagnostic(
                tokens,
                PgnSeverity::Error,
                "unterminated brace comment",
                line,
                column,
            );
        }
        tokens.push(self.token(
            LexKind::Comment {
                text,
                rest_of_line: false,
            },
            line,
            column,
        ));
    }

    fn lex(mut self) -> Vec<LexToken> {
        let mut tokens = Vec::new();
        let mut reported_overlong_lines = vec![false; self.overlong_lines.len()];
        while let Some(ch) = self.peek() {
            let line_index = self.line.saturating_sub(1) as usize;
            if self
                .overlong_lines
                .get(line_index)
                .copied()
                .unwrap_or(false)
                && !reported_overlong_lines[line_index]
            {
                reported_overlong_lines[line_index] = true;
                tokens.push(LexToken {
                    kind: LexKind::Diagnostic {
                        severity: PgnSeverity::Warning,
                        message: "PGN line exceeds the 255-character import limit".into(),
                    },
                    line: self.line,
                    column: 255,
                });
            }
            if ch.is_whitespace() {
                self.advance();
                continue;
            }
            let line = self.line;
            let column = self.column;
            // PGN export format escape lines: a percent sign in the first
            // column makes the remainder of that line non-game data.
            if ch == '%' && column == 1 {
                while let Some(next) = self.peek() {
                    self.advance();
                    if next == '\n' {
                        break;
                    }
                }
                continue;
            }
            match ch {
                '[' => self.parse_tag(&mut tokens, line, column),
                '{' => self.parse_brace_comment(&mut tokens, line, column),
                ';' => {
                    self.advance();
                    let mut text = String::new();
                    while let Some(next) = self.peek() {
                        if next == '\n' {
                            break;
                        }
                        text.push(next);
                        self.advance();
                    }
                    tokens.push(self.token(
                        LexKind::Comment {
                            text,
                            rest_of_line: true,
                        },
                        line,
                        column,
                    ));
                }
                '(' => {
                    self.advance();
                    tokens.push(self.token(LexKind::OpenVariation, line, column));
                }
                ')' => {
                    self.advance();
                    tokens.push(self.token(LexKind::CloseVariation, line, column));
                }
                '$' => {
                    self.advance();
                    let mut digits = String::new();
                    while self.peek().is_some_and(|next| next.is_ascii_digit()) {
                        digits.push(self.advance().expect("peeked character exists"));
                    }
                    if digits.is_empty() {
                        self.diagnostic(
                            &mut tokens,
                            PgnSeverity::Error,
                            "NAG marker '$' is not followed by digits",
                            line,
                            column,
                        );
                    } else {
                        tokens.push(self.token(LexKind::Nag(digits), line, column));
                    }
                }
                '.' => {
                    // A period is a self-delimiting PGN token. Keeping it
                    // separate allows import-format move numbers such as
                    // `1 e4` and `1 . e4` in addition to the export-format
                    // `1.` spelling.
                    self.advance();
                    tokens.push(self.token(LexKind::Symbol(".".into()), line, column));
                }
                '…' => {
                    self.advance();
                    tokens.push(self.token(LexKind::Symbol("…".into()), line, column));
                }
                '*' => {
                    // The unknown-result marker is a self-terminating token.
                    self.advance();
                    tokens.push(self.token(LexKind::Symbol("*".into()), line, column));
                }
                _ => {
                    let mut raw = String::new();
                    while let Some(next) = self.peek() {
                        if next.is_whitespace()
                            || matches!(next, '[' | '{' | ';' | '(' | ')' | '$' | '.' | '…' | '*')
                        {
                            break;
                        }
                        raw.push(next);
                        self.advance();
                    }
                    tokens.push(self.token(LexKind::Symbol(raw), line, column));
                }
            }
        }
        tokens
    }
}

fn parse_tag_inner(raw: &str) -> Result<(String, String, Vec<String>), String> {
    let trimmed = raw.trim();
    let Some(split) = trimmed.find(char::is_whitespace) else {
        return Err("PGN tag is missing a quoted value".into());
    };
    let name = trimmed[..split].trim().to_string();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!("invalid PGN tag name '{}'", name));
    }
    let value_text = trimmed[split..].trim_start();
    if !value_text.starts_with('"') {
        return Err(format!("PGN tag '{}' value is not quoted", name));
    }
    let mut value = String::new();
    let mut escaped = false;
    let mut closed = false;
    let mut trailing = false;
    let mut warnings = Vec::new();
    for ch in value_text[1..].chars() {
        if closed {
            if !ch.is_whitespace() {
                trailing = true;
            }
            continue;
        }
        if escaped {
            if ch == '"' || ch == '\\' {
                value.push(ch);
            } else {
                // PGN only defines escapes for quotation marks and
                // backslashes. Preserve nonstandard escapes literally rather
                // than silently deleting a character from metadata.
                value.push('\\');
                value.push(ch);
                warnings.push(format!(
                    "nonstandard escape '\\{}' in PGN tag '{}'",
                    ch, name
                ));
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            closed = true;
        } else {
            value.push(ch);
        }
    }
    if escaped {
        value.push('\\');
        warnings.push(format!("PGN tag '{}' ends with an unfinished escape", name));
    }
    if !closed {
        return Err(format!("unterminated quoted value in PGN tag '{}'", name));
    }
    if trailing {
        warnings.push(format!(
            "unexpected text after quoted value in PGN tag '{}'",
            name
        ));
    }
    Ok((name, value, warnings))
}

struct RawGame {
    tags: Vec<(String, String, u32, u32)>,
    tokens: Vec<LexToken>,
}

fn split_games(tokens: Vec<LexToken>) -> Vec<RawGame> {
    let mut games = Vec::new();
    let mut current = RawGame {
        tags: Vec::new(),
        tokens: Vec::new(),
    };
    for token in tokens {
        // Lexer diagnostics are annotations about nearby input, not movetext.
        // In particular, a warning belonging to a tag must not make the next
        // tag look like the start of a new game.
        let has_movetext = current
            .tokens
            .iter()
            .any(|existing| !matches!(existing.kind, LexKind::Diagnostic { .. }));
        if matches!(token.kind, LexKind::Tag { .. }) && has_movetext {
            games.push(std::mem::replace(
                &mut current,
                RawGame {
                    tags: Vec::new(),
                    tokens: Vec::new(),
                },
            ));
        }
        match token.kind.clone() {
            LexKind::Tag { name, value } => {
                current.tags.push((name, value, token.line, token.column))
            }
            _ => current.tokens.push(token),
        }
    }
    if !current.tags.is_empty() || !current.tokens.is_empty() {
        games.push(current);
    }
    games
}

fn is_result_token(token: &str) -> bool {
    matches!(token, "1-0" | "0-1" | "1/2-1/2" | "*")
}

fn move_number_parts(token: &str) -> Option<(u32, Option<crate::chess::Side>)> {
    if token == "..." || token == "…" {
        return None;
    }
    let digits = token.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let dots = &token[digits..];
    let side = match dots {
        // Import-format move numbers may have zero periods. More unusual
        // period counts are accepted as move-number indications but do not
        // carry the export format's white/black side meaning.
        "" => None,
        "." => Some(crate::chess::Side::White),
        "..." | "…" => Some(crate::chess::Side::Black),
        _ if dots.chars().all(|ch| ch == '.' || ch == '…') && !dots.is_empty() => None,
        _ => return None,
    };
    let number = token[..digits].parse::<u32>().ok()?;
    Some((number, side))
}

fn is_annotation_symbol(token: &str) -> bool {
    matches!(
        token,
        "=" | "+="
            | "=+"
            | "+/="
            | "=/+"
            | "-/="
            | "+/-"
            | "-/+"
            | "+-"
            | "-+"
            | "±"
            | "∓"
            | "+--"
            | "--+"
            | "+−"
            | "−+"
            | "+−−"
            | "−−+"
            | "∞"
            | "~"
            | "inf"
            | "⩲"
            | "⩱"
            | "□"
            | "☒"
            | "⨀"
            | "⊙"
            | "⟳"
            | "↑"
            | "↑↑"
            | "↻"
            | "→"
            | "⯹"
            | "⇆"
            | "⇄"
            | "⨁"
            | "⊕"
            | "∆"
            | "∇"
            | "⌓"
            | "≤"
            | "○"
    )
}

fn build_nodes(
    tokens: &[LexToken],
    pos: &mut usize,
    depth: usize,
    diagnostics: &mut Vec<PgnDiagnostic>,
) -> Vec<PgnNode> {
    let mut nodes = Vec::new();
    while *pos < tokens.len() {
        let token = &tokens[*pos];
        *pos += 1;
        match &token.kind {
            LexKind::OpenVariation => {
                if depth >= 64 {
                    diagnostics.push(PgnDiagnostic::error(
                        "PGN variation nesting exceeds the supported depth of 64",
                        token.line,
                        token.column,
                        None,
                    ));
                    skip_variation(tokens, pos);
                } else {
                    let children = build_nodes(tokens, pos, depth + 1, diagnostics);
                    nodes.push(PgnNode::Variation { nodes: children });
                }
            }
            LexKind::CloseVariation => {
                if depth == 0 {
                    diagnostics.push(PgnDiagnostic::error(
                        "closing parenthesis without a matching opening parenthesis",
                        token.line,
                        token.column,
                        None,
                    ));
                    continue;
                }
                return nodes;
            }
            LexKind::Comment { text, rest_of_line } => nodes.push(PgnNode::Comment {
                text: text.clone(),
                rest_of_line: *rest_of_line,
            }),
            LexKind::Nag(value) => nodes.push(PgnNode::Nag {
                value: value.clone(),
                line: token.line,
                column: token.column,
            }),
            LexKind::Symbol(text) => {
                if is_result_token(text) {
                    nodes.push(PgnNode::Result {
                        text: text.clone(),
                        line: token.line,
                        column: token.column,
                    });
                } else if text.chars().all(|ch| ch.is_ascii_digit()) {
                    // Import format permits move numbers with zero periods
                    // and permits whitespace between the integer and its
                    // period tokens. Reassemble the indication into the same
                    // compact canonical representation used for `1.` input.
                    let mut combined = text.clone();
                    while let Some(next) = tokens.get(*pos) {
                        let LexKind::Symbol(period) = &next.kind else {
                            break;
                        };
                        if period != "." && period != "…" {
                            break;
                        }
                        combined.push_str(period);
                        *pos += 1;
                    }
                    nodes.push(PgnNode::MoveNumber {
                        text: combined,
                        line: token.line,
                        column: token.column,
                    });
                } else if text == "." || text == "…" {
                    // Bare ellipses are a common continuation convention even
                    // though the standard indication includes an integer.
                    // Preserve them as move-number annotation rather than
                    // mistaking them for chess moves.
                    let mut combined = text.clone();
                    while let Some(next) = tokens.get(*pos) {
                        let LexKind::Symbol(period) = &next.kind else {
                            break;
                        };
                        if period != "." && period != "…" {
                            break;
                        }
                        combined.push_str(period);
                        *pos += 1;
                    }
                    diagnostics.push(PgnDiagnostic::warning(
                        "move number continuation marker has no integer move number",
                        token.line,
                        token.column,
                        None,
                    ));
                    nodes.push(PgnNode::MoveNumber {
                        text: combined,
                        line: token.line,
                        column: token.column,
                    });
                } else if is_annotation_symbol(text) {
                    nodes.push(PgnNode::Symbol {
                        text: text.clone(),
                        line: token.line,
                        column: token.column,
                    });
                } else {
                    nodes.push(PgnNode::Move {
                        san: text.clone(),
                        line: token.line,
                        column: token.column,
                    });
                }
            }
            LexKind::Diagnostic { severity, message } => diagnostics.push(PgnDiagnostic {
                severity: *severity,
                message: message.clone(),
                line: token.line,
                column: token.column,
                context: None,
            }),
            LexKind::Tag { .. } => diagnostics.push(PgnDiagnostic::error(
                "PGN tag appeared inside movetext",
                token.line,
                token.column,
                None,
            )),
        }
    }
    if depth > 0 {
        let line = tokens.last().map(|t| t.line).unwrap_or(1);
        let column = tokens.last().map(|t| t.column).unwrap_or(1);
        diagnostics.push(PgnDiagnostic::error(
            "unterminated recursive annotation variation",
            line,
            column,
            None,
        ));
    }
    nodes
}

fn skip_variation(tokens: &[LexToken], pos: &mut usize) {
    let mut depth = 1usize;
    while *pos < tokens.len() && depth > 0 {
        match tokens[*pos].kind {
            LexKind::OpenVariation => depth += 1,
            LexKind::CloseVariation => depth -= 1,
            _ => {}
        }
        *pos += 1;
    }
}

fn push_piece(out: &mut String, text: &str) {
    if !out.is_empty() && !out.ends_with(char::is_whitespace) {
        out.push(' ');
    }
    out.push_str(text);
}

fn serialize_nodes(nodes: &[PgnNode], skip_terminal_result: bool) -> String {
    let mut out = String::new();
    for node in nodes.iter() {
        if skip_terminal_result && matches!(node, PgnNode::Result { .. }) {
            // Top-level result tokens are represented in PgnGame::result.
            // Strip all of them from stored movetext, including redundant
            // earlier tokens in malformed multi-result input; variation
            // contents are serialized with skip_terminal_result=false.
            continue;
        }
        match node {
            PgnNode::Move { san, .. } => push_piece(&mut out, san),
            PgnNode::MoveNumber { text, .. } => push_piece(&mut out, text),
            PgnNode::Comment { text, rest_of_line } => {
                if *rest_of_line {
                    push_piece(&mut out, &format!(";{}", text));
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                } else {
                    push_piece(&mut out, &format!("{{{}}}", text));
                }
            }
            PgnNode::Nag { value, .. } => push_piece(&mut out, &format!("${}", value)),
            PgnNode::Variation { nodes } => {
                push_piece(&mut out, "(");
                let inner = serialize_nodes(nodes, false);
                if !inner.is_empty() {
                    if !out.ends_with(char::is_whitespace) {
                        out.push(' ');
                    }
                    out.push_str(&inner);
                }
                push_piece(&mut out, ")");
            }
            PgnNode::Result { text, .. } => push_piece(&mut out, text),
            PgnNode::Symbol { text, .. } => push_piece(&mut out, text),
        }
    }
    // Preserve a trailing newline after a rest-of-line comment: without it,
    // an appended terminal result would become part of that comment.
    out.trim_start().to_string()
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

fn result_and_movetext(
    nodes: &[PgnNode],
    diagnostics: &mut Vec<PgnDiagnostic>,
) -> (String, String) {
    let result_positions: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| matches!(node, PgnNode::Result { .. }).then_some(index))
        .collect();
    if let Some(last_result) = result_positions.last().copied() {
        let trailing_move = nodes
            .iter()
            .skip(last_result + 1)
            .any(|node| matches!(node, PgnNode::Move { .. } | PgnNode::Variation { .. }));
        if trailing_move {
            let (line, column) = match nodes.get(last_result) {
                Some(PgnNode::Result { line, column, .. }) => (*line, *column),
                _ => (1, 1),
            };
            diagnostics.push(PgnDiagnostic::error(
                "PGN result token is followed by additional movetext",
                line,
                column,
                None,
            ));
        }
    }
    if result_positions.len() > 1 {
        let (line, column) = result_positions
            .last()
            .and_then(|index| match nodes.get(*index) {
                Some(PgnNode::Result { line, column, .. }) => Some((*line, *column)),
                _ => None,
            })
            .unwrap_or((1, 1));
        diagnostics.push(PgnDiagnostic::warning(
            "multiple top-level PGN result tokens; the final token is used",
            line,
            column,
            None,
        ));
    }
    let result = result_positions
        .last()
        .and_then(|index| match nodes.get(*index) {
            Some(PgnNode::Result { text, .. }) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| {
            diagnostics.push(PgnDiagnostic::warning(
                "PGN game has no terminal result token; '*' is assumed",
                1,
                1,
                None,
            ));
            "*".to_string()
        });
    (result, serialize_nodes(nodes, true))
}

/// Canonicalize a movetext fragment and remove its terminal result token.
/// This is used when tournament games store movetext separately from the
/// authoritative tournament result. The transformation is annotation-aware:
/// comments, variations, NAGs, and move suffixes are preserved rather than
/// tokenized away.
pub fn canonicalize_movetext(input: &str) -> String {
    if input.trim().is_empty() {
        return String::new();
    }
    let games = parse_pgn_internal(input, false);
    if games.len() == 1 {
        games[0].movetext.clone()
    } else {
        // A fragment API must not silently discard additional complete games.
        // Preserve the original text for callers/error paths to diagnose.
        input.trim().to_string()
    }
}

/// Validate a standalone movetext fragment. Unlike complete database PGN, a
/// fragment is not required to carry a Result tag or terminal result token;
/// legal move validation and annotation-structure diagnostics are retained.
pub fn validate_movetext(input: &str) -> Option<PgnGame> {
    validate_movetext_for_result(input, None)
}

fn explicit_terminal_result(game: &PgnGame) -> Option<(String, u32, u32)> {
    game.nodes.iter().rev().find_map(|node| match node {
        PgnNode::Result {
            text, line, column, ..
        } => Some((text.clone(), *line, *column)),
        _ => None,
    })
}

/// Validate standalone movetext against an externally supplied tournament
/// result (`1-0`, `0-1`, `1/2-1/2`, or `*`). A movetext fragment normally does
/// not carry the tournament result; when supplied, that authoritative result is
/// appended temporarily so terminal checkmate/stalemate consistency is checked
/// without requiring a PGN Result tag in the editor. If the fragment already
/// contains a terminal result, it is preserved and a mismatch with the external
/// result is reported instead of being silently rewritten.
pub fn validate_movetext_for_result(input: &str, expected_result: Option<&str>) -> Option<PgnGame> {
    let expected = expected_result.filter(|result| is_result_token(result));
    let probes = parse_pgn_internal(input, false);
    let probe = probes.first()?.clone();
    let multiple_games = probes.len() > 1;
    let explicit = explicit_terminal_result(&probe);
    let parsed_input;
    let input_to_parse = if !multiple_games && explicit.is_none() {
        if let Some(result) = expected {
            let canonical = canonicalize_movetext(input);
            parsed_input = if canonical.is_empty() {
                result.to_string()
            } else {
                format!("{} {}", canonical, result)
            };
            parsed_input.as_str()
        } else {
            input
        }
    } else {
        input
    };
    let parsed_games = parse_pgn(input_to_parse);
    let second_game_position = parsed_games
        .get(1)
        .and_then(|game| game.tag_positions.values().copied().min())
        .unwrap_or((1, 1));
    let mut game = parsed_games.into_iter().next()?;
    if multiple_games {
        game.diagnostics.push(PgnDiagnostic::error(
            "standalone movetext contains more than one PGN game",
            second_game_position.0,
            second_game_position.1,
            None,
        ));
    }
    if !probe.tags.is_empty() {
        let (line, column) = probe
            .tag_positions
            .values()
            .copied()
            .min()
            .unwrap_or((1, 1));
        game.diagnostics.push(PgnDiagnostic::warning(
            "PGN tag pairs are not part of standalone movetext and will be omitted from the stored moves",
            line,
            column,
            None,
        ));
    }
    if let (Some((entered, line, column)), Some(expected_result)) = (explicit, expected) {
        if entered != expected_result {
            game.diagnostics.push(PgnDiagnostic::error(
                format!(
                    "movetext result '{}' differs from the tournament result '{}'",
                    entered, expected_result
                ),
                line,
                column,
                None,
            ));
        }
    }
    game.diagnostics.retain(|diagnostic| {
        diagnostic.message != "PGN game is missing the required Result tag"
            && diagnostic.message != "PGN game has no terminal result token; '*' is assumed"
            && (expected.is_some()
                || explicit_terminal_result(&probe).is_some()
                || (!diagnostic
                    .message
                    .starts_with("final position is checkmate")
                    && !diagnostic
                        .message
                        .starts_with("final position is stalemate")))
    });
    game.valid = !game
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == PgnSeverity::Error);
    Some(game)
}

/// Parse and validate a PGN database containing one or more games. Parsing is
/// non-destructive: comments, NAGs, annotation suffixes, and recursive
/// variations are preserved in the canonical movetext and structured nodes.
pub fn parse_pgn(input: &str) -> Vec<PgnGame> {
    parse_pgn_internal(input, true)
}

fn parse_pgn_internal(input: &str, validate: bool) -> Vec<PgnGame> {
    let tokens = Lexer::new(input).lex();
    let raw_games = split_games(tokens);
    let mut games = Vec::new();
    for raw in raw_games {
        let mut diagnostics = Vec::new();
        let mut tags = BTreeMap::new();
        let mut tag_positions = BTreeMap::new();
        for (name, value, line, column) in raw.tags {
            tag_positions.insert(name.clone(), (line, column));
            if tags.insert(name.clone(), value).is_some() {
                diagnostics.push(PgnDiagnostic::warning(
                    format!("duplicate PGN tag '{}'; the final value is used", name),
                    line,
                    column,
                    None,
                ));
            }
        }
        let mut pos = 0usize;
        let nodes = build_nodes(&raw.tokens, &mut pos, 0, &mut diagnostics);
        let (result, movetext) = result_and_movetext(&nodes, &mut diagnostics);
        let mut game = PgnGame {
            tags,
            movetext,
            result,
            nodes,
            diagnostics,
            valid: false,
            tag_positions,
        };
        if validate {
            validate_game(&mut game);
        } else {
            game.valid = game
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != PgnSeverity::Error);
        }
        games.push(game);
    }
    games
}

fn tag_position(game: &PgnGame, name: &str) -> (u32, u32) {
    game.tag_positions.get(name).copied().unwrap_or((1, 1))
}

fn initial_position(game: &PgnGame, diagnostics: &mut Vec<PgnDiagnostic>) -> Option<Position> {
    let setup = game.tags.get("SetUp").map(String::as_str);
    let fen = game.tags.get("FEN").map(String::as_str);
    match (setup, fen) {
        (Some("0"), Some(_)) => {
            let (line, column) = tag_position(game, "SetUp");
            diagnostics.push(PgnDiagnostic::warning(
                "FEN tag is ignored because SetUp is \"0\"",
                line,
                column,
                None,
            ));
            Some(Position::initial())
        }
        (_, Some(fen_text)) => {
            if setup != Some("1") {
                let (line, column) = tag_position(game, "FEN");
                diagnostics.push(PgnDiagnostic::warning(
                    "FEN tag is present without SetUp \"1\"; the FEN position is still used",
                    line,
                    column,
                    None,
                ));
            }
            match Position::from_fen(fen_text) {
                Ok(position) => Some(position),
                Err(message) => {
                    let (line, column) = tag_position(game, "FEN");
                    diagnostics.push(PgnDiagnostic::error(
                        format!("impossible or malformed FEN position: {}", message),
                        line,
                        column,
                        None,
                    ));
                    None
                }
            }
        }
        (Some("1"), None) => {
            let (line, column) = tag_position(game, "SetUp");
            diagnostics.push(PgnDiagnostic::error(
                "SetUp \"1\" requires a FEN tag",
                line,
                column,
                None,
            ));
            None
        }
        (Some(value), None) if value != "0" => {
            let (line, column) = tag_position(game, "SetUp");
            diagnostics.push(PgnDiagnostic::warning(
                format!(
                    "unrecognized SetUp value '{}'; the standard initial position is used",
                    value
                ),
                line,
                column,
                None,
            ));
            Some(Position::initial())
        }
        _ => Some(Position::initial()),
    }
}

fn first_move_in_nodes(nodes: &[PgnNode]) -> Option<&str> {
    nodes.iter().find_map(|node| match node {
        PgnNode::Move { san, .. } => Some(san.as_str()),
        PgnNode::MoveNumber { .. } | PgnNode::Comment { .. } | PgnNode::Nag { .. } => None,
        _ => None,
    })
}

fn variation_move_hint(nodes: &[PgnNode]) -> Option<crate::chess::Side> {
    for node in nodes {
        match node {
            PgnNode::MoveNumber { text, .. } => {
                if let Some((_, Some(side))) = move_number_parts(text) {
                    return Some(side);
                }
            }
            PgnNode::Comment { .. } | PgnNode::Nag { .. } => {}
            _ => return None,
        }
    }
    None
}

fn variation_base<'a>(
    current: &'a Position,
    before_last_move: Option<&'a Position>,
    children: &[PgnNode],
) -> &'a Position {
    // A recursive annotation variation normally contains an alternative to
    // the move immediately before it. Explicit move numbers can nevertheless
    // identify a continuation (for example `(2. Nf3)` after black's first
    // move), so use that side hint before falling back to legality.
    if let Some(side) = variation_move_hint(children) {
        if side == current.turn {
            return current;
        }
        if let Some(before) = before_last_move {
            if side == before.turn {
                return before;
            }
        }
    }
    let Some(first) = first_move_in_nodes(children) else {
        return current;
    };
    let Ok(parsed) = ParsedSan::parse(first) else {
        return current;
    };
    if let Some(before) = before_last_move {
        if resolve_san(before, &parsed).is_ok() {
            return before;
        }
    }
    if resolve_san(current, &parsed).is_ok() {
        return current;
    }
    current
}

fn validate_nodes(
    nodes: &[PgnNode],
    start: &Position,
    depth: usize,
    diagnostics: &mut Vec<PgnDiagnostic>,
) -> Position {
    let mut position = start.clone();
    let mut before_last_move: Option<Position> = None;
    for node in nodes {
        match node {
            PgnNode::Move { san, line, column } => {
                let context = Some(if depth == 0 {
                    "mainline".to_string()
                } else {
                    format!("variation depth {}", depth)
                });
                let parsed = match ParsedSan::parse(san) {
                    Ok(parsed) => parsed,
                    Err(message) => {
                        diagnostics.push(PgnDiagnostic::error(
                            format!("malformed SAN '{}': {}", san, message),
                            *line,
                            *column,
                            context,
                        ));
                        return position;
                    }
                };
                if !parsed.annotation_valid() {
                    diagnostics.push(PgnDiagnostic::warning(
                        format!("nonstandard move annotation suffix in '{}'", san),
                        *line,
                        *column,
                        context.clone(),
                    ));
                }
                if parsed.zero_castle {
                    diagnostics.push(PgnDiagnostic::warning(
                        "castling uses zero characters rather than uppercase letter O",
                        *line,
                        *column,
                        context.clone(),
                    ));
                }
                let mv = match resolve_san(&position, &parsed) {
                    Ok(mv) => mv,
                    Err(SanResolutionError::NoLegalMove) => {
                        diagnostics.push(PgnDiagnostic::error(
                            format!("illegal SAN move '{}' in this position", san),
                            *line,
                            *column,
                            context,
                        ));
                        return position;
                    }
                    Err(SanResolutionError::Ambiguous) => {
                        diagnostics.push(PgnDiagnostic::error(
                            format!(
                                "ambiguous SAN move '{}'; file/rank disambiguation is required",
                                san
                            ),
                            *line,
                            *column,
                            context,
                        ));
                        return position;
                    }
                };
                let (required_file, required_rank) = required_san_disambiguation(&position, mv);
                if parsed.kind != crate::chess::PieceKind::Pawn {
                    if parsed.source_file.is_some() && !required_file {
                        diagnostics.push(PgnDiagnostic::warning(
                            format!("move '{}' uses unnecessary SAN file disambiguation", san),
                            *line,
                            *column,
                            context.clone(),
                        ));
                    }
                    if parsed.source_rank.is_some() && !required_rank {
                        diagnostics.push(PgnDiagnostic::warning(
                            format!("move '{}' uses unnecessary SAN rank disambiguation", san),
                            *line,
                            *column,
                            context.clone(),
                        ));
                    }
                }
                let before = position.clone();
                let (next, actual_suffix) = suffix_after_move(&position, mv);
                match (parsed.suffix, actual_suffix) {
                    (Some(CheckSuffix::Check), Some(CheckSuffix::Check))
                    | (Some(CheckSuffix::Mate), Some(CheckSuffix::Mate))
                    | (None, None) => {}
                    (Some(CheckSuffix::Check), Some(CheckSuffix::Mate)) => {
                        diagnostics.push(PgnDiagnostic::error(
                            format!(
                                "move '{}' is checkmate and must use '#' rather than '+'",
                                san
                            ),
                            *line,
                            *column,
                            context.clone(),
                        ))
                    }
                    (Some(CheckSuffix::Check), _) => diagnostics.push(PgnDiagnostic::error(
                        format!(
                            "move '{}' is annotated as check but does not give check",
                            san
                        ),
                        *line,
                        *column,
                        context.clone(),
                    )),
                    (Some(CheckSuffix::Mate), _) => diagnostics.push(PgnDiagnostic::error(
                        format!(
                            "move '{}' is annotated as checkmate but is not checkmate",
                            san
                        ),
                        *line,
                        *column,
                        context.clone(),
                    )),
                    (None, Some(CheckSuffix::Check)) => diagnostics.push(PgnDiagnostic::warning(
                        format!("move '{}' gives check but omits the '+' suffix", san),
                        *line,
                        *column,
                        context.clone(),
                    )),
                    (None, Some(CheckSuffix::Mate)) => diagnostics.push(PgnDiagnostic::warning(
                        format!("move '{}' is checkmate but omits the '#' suffix", san),
                        *line,
                        *column,
                        context.clone(),
                    )),
                }
                position = next;
                before_last_move = Some(before);
            }
            PgnNode::Variation { nodes: children } => {
                let base = variation_base(&position, before_last_move.as_ref(), children);
                validate_nodes(children, base, depth + 1, diagnostics);
            }
            PgnNode::Nag {
                value,
                line,
                column,
                ..
            } => match value.parse::<u64>() {
                Ok(0) => diagnostics.push(PgnDiagnostic::warning(
                    "NAG $0 is a placeholder and should not appear in PGN data",
                    *line,
                    *column,
                    None,
                )),
                Ok(1..=255) => {}
                Ok(_) | Err(_) => diagnostics.push(PgnDiagnostic::error(
                    format!("NAG ${} is outside the valid 0-255 range", value),
                    *line,
                    *column,
                    None,
                )),
            },
            PgnNode::Symbol { .. } => {}
            PgnNode::MoveNumber {
                text, line, column, ..
            } => {
                if text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
                    && move_number_parts(text).is_none()
                {
                    diagnostics.push(PgnDiagnostic::error(
                        format!("move number '{}' is too large or malformed", text),
                        *line,
                        *column,
                        None,
                    ));
                } else if let Some((number, side)) = move_number_parts(text) {
                    if number == 0 {
                        diagnostics.push(PgnDiagnostic::error(
                            format!("move number '{}' is zero; move numbers start at 1", text),
                            *line,
                            *column,
                            None,
                        ));
                    } else if number != position.fullmove
                        || side.is_some_and(|side| side != position.turn)
                    {
                        diagnostics.push(PgnDiagnostic::warning(
                            format!(
                                "move number '{}' does not match the validated position (expected move {} for {})",
                                text,
                                position.fullmove,
                                if position.turn == crate::chess::Side::White { "white" } else { "black" }
                            ),
                            *line,
                            *column,
                            None,
                        ));
                    }
                }
            }
            PgnNode::Comment { .. } | PgnNode::Result { .. } => {}
        }
    }
    position
}

fn terminal_result_position(nodes: &[PgnNode]) -> Option<(u32, u32)> {
    nodes.iter().rev().find_map(|node| match node {
        PgnNode::Result { line, column, .. } => Some((*line, *column)),
        _ => None,
    })
}

fn valid_pgn_date(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() != 10 || chars[4] != '.' || chars[7] != '.' {
        return false;
    }
    let field = |range: std::ops::Range<usize>| -> String { chars[range].iter().collect() };
    if !chars.iter().enumerate().all(|(index, ch)| {
        if index == 4 || index == 7 {
            *ch == '.'
        } else {
            ch.is_ascii_digit() || *ch == '?'
        }
    }) {
        return false;
    }
    let numeric_field_valid = |range: std::ops::Range<usize>, minimum: u32, maximum: u32| {
        let text = field(range.clone());
        let width = range.len();
        (minimum..=maximum).any(|value| {
            let digits = format!("{:0width$}", value, width = width);
            digits
                .chars()
                .zip(text.chars())
                .all(|(digit, pattern)| pattern == '?' || pattern == digit)
        })
    };
    if !(numeric_field_valid(0..4, 0, 9999)
        && numeric_field_valid(5..7, 1, 12)
        && numeric_field_valid(8..10, 1, 31))
    {
        return false;
    }
    let (year_text, month_text, day_text) = (field(0..4), field(5..7), field(8..10));
    if year_text.chars().all(|ch| ch.is_ascii_digit())
        && month_text.chars().all(|ch| ch.is_ascii_digit())
        && day_text.chars().all(|ch| ch.is_ascii_digit())
    {
        let year = year_text.parse::<u32>().unwrap_or(0);
        let month = month_text.parse::<u32>().unwrap_or(0);
        let day = day_text.parse::<u32>().unwrap_or(0);
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => 0,
        };
        if day > days {
            return false;
        }
    }
    true
}

fn valid_pgn_round(value: &str) -> bool {
    if value == "?" || value == "-" {
        return true;
    }
    value
        .split('.')
        .all(|part| !part.is_empty() && part.parse::<u32>().ok().is_some_and(|round| round > 0))
}

fn validate_game(game: &mut PgnGame) {
    let mut diagnostics = std::mem::take(&mut game.diagnostics);
    if let Some(date) = game.tags.get("Date") {
        if !valid_pgn_date(date) {
            let (line, column) = tag_position(game, "Date");
            diagnostics.push(PgnDiagnostic::error(
                format!(
                    "Date tag '{}' is malformed; expected yyyy.mm.dd with optional '?' digits",
                    date
                ),
                line,
                column,
                None,
            ));
        }
    }
    if let Some(round) = game.tags.get("Round") {
        if !valid_pgn_round(round) {
            let (line, column) = tag_position(game, "Round");
            diagnostics.push(PgnDiagnostic::error(
                format!(
                    "Round tag '{}' is malformed; expected positive round integers separated by periods, '-', or '?'",
                    round
                ),
                line,
                column,
                None,
            ));
        }
    }
    if let Some(event_date) = game.tags.get("EventDate") {
        if !valid_pgn_date(event_date) {
            let (line, column) = tag_position(game, "EventDate");
            diagnostics.push(PgnDiagnostic::error(
                format!(
                    "EventDate tag '{}' is malformed; expected yyyy.mm.dd with optional '?' digits",
                    event_date
                ),
                line,
                column,
                None,
            ));
        }
    }
    for elo_tag in ["WhiteElo", "BlackElo"] {
        if let Some(elo) = game.tags.get(elo_tag) {
            if elo != "-" && !elo.chars().all(|ch| ch.is_ascii_digit()) {
                let (line, column) = tag_position(game, elo_tag);
                diagnostics.push(PgnDiagnostic::error(
                    format!(
                        "{} tag '{}' is malformed; expected an integer rating or '-' for unrated",
                        elo_tag, elo
                    ),
                    line,
                    column,
                    None,
                ));
            }
        }
    }
    if let Some(tag_result) = game.tags.get("Result") {
        let valid_result = is_result_token(tag_result);
        if !valid_result {
            let (line, column) = tag_position(game, "Result");
            diagnostics.push(PgnDiagnostic::error(
                format!(
                    "Result tag '{}' is not a valid PGN result token",
                    tag_result
                ),
                line,
                column,
                None,
            ));
        } else if tag_result != &game.result {
            let (line, column) = tag_position(game, "Result");
            diagnostics.push(PgnDiagnostic::error(
                format!(
                    "Result tag '{}' does not match movetext result '{}'",
                    tag_result, game.result
                ),
                line,
                column,
                None,
            ));
        }
    } else {
        diagnostics.push(PgnDiagnostic::warning(
            "PGN game is missing the required Result tag",
            1,
            1,
            None,
        ));
    }
    if let Some(initial) = initial_position(game, &mut diagnostics) {
        let final_position = validate_nodes(&game.nodes, &initial, 0, &mut diagnostics);
        let result_position = terminal_result_position(&game.nodes).unwrap_or((1, 1));
        if final_position.terminal_suffix() == Some(CheckSuffix::Mate) {
            let expected = if final_position.turn == crate::chess::Side::White {
                "0-1"
            } else {
                "1-0"
            };
            if game.result != expected {
                diagnostics.push(PgnDiagnostic::error(
                    format!(
                        "final position is checkmate but PGN result is '{}' rather than '{}'",
                        game.result, expected
                    ),
                    result_position.0,
                    result_position.1,
                    None,
                ));
            }
        } else if final_position.is_stalemate() && game.result != "1/2-1/2" {
            diagnostics.push(PgnDiagnostic::error(
                format!(
                    "final position is stalemate but PGN result is '{}' rather than '1/2-1/2'",
                    game.result
                ),
                result_position.0,
                result_position.1,
                None,
            ));
        }
    }
    game.valid = !diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == PgnSeverity::Error);
    game.diagnostics = diagnostics;
}

fn tag<'a>(game: &'a PgnGame, name: &str) -> Option<&'a str> {
    game.tags.get(name).map(String::as_str)
}

fn primary_round_number(game: &PgnGame) -> Option<u32> {
    tag(game, "Round")?
        .split('.')
        .next()?
        .parse::<u32>()
        .ok()
        .filter(|round| *round > 0)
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

pub(crate) fn escape_tag_value(value: &str) -> String {
    // PGN export cannot represent control characters inside quoted tag
    // values. ASCII import data occasionally contains tabs in names or event
    // metadata, so replace controls with ordinary spaces before applying the
    // two standard quote/backslash escapes.
    let sanitized: String = value
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    sanitized.replace('\\', "\\\\").replace('"', "\\\"")
}

#[derive(Debug, PartialEq, Eq)]
enum MovetextExportPiece {
    Token(String),
    HardBreak,
}

fn movetext_export_pieces(input: &str) -> Vec<MovetextExportPiece> {
    let mut pieces = Vec::new();
    let mut pos = 0usize;
    while pos < input.len() {
        let ch = input[pos..].chars().next().expect("in-bounds char");
        if ch.is_whitespace() {
            if ch == '\n' {
                pieces.push(MovetextExportPiece::HardBreak);
            }
            pos += ch.len_utf8();
            continue;
        }
        let end = if ch == '{' {
            // Brace comments are atomic export tokens even when their text
            // contains spaces or newlines. Splitting them at 80 columns would
            // alter annotation text rather than mere layout.
            let mut cursor = pos + ch.len_utf8();
            while cursor < input.len() {
                let inner = input[cursor..].chars().next().expect("in-bounds char");
                cursor += inner.len_utf8();
                if inner == '}' {
                    break;
                }
            }
            cursor
        } else if ch == ';' {
            // Rest-of-line comments are newline-sensitive. Keep the complete
            // comment atomic; the following newline remains a hard break.
            let mut cursor = pos + ch.len_utf8();
            while cursor < input.len() {
                let inner = input[cursor..].chars().next().expect("in-bounds char");
                if inner == '\n' {
                    break;
                }
                cursor += inner.len_utf8();
            }
            cursor
        } else {
            let mut cursor = pos;
            while cursor < input.len() {
                let inner = input[cursor..].chars().next().expect("in-bounds char");
                if inner.is_whitespace() || inner == '{' || inner == ';' {
                    break;
                }
                cursor += inner.len_utf8();
            }
            cursor
        };
        pieces.push(MovetextExportPiece::Token(input[pos..end].to_string()));
        pos = end;
    }
    pieces
}

/// Wrap generated movetext at token boundaries for PGN export. This is not a
/// lossy whitespace normalization of stored annotations: brace comments stay
/// atomic, rest-of-line comments retain their mandatory newline, and tokens
/// longer than 80 columns are emitted whole rather than split.
pub(crate) fn wrap_pgn_movetext(input: &str) -> String {
    const EXPORT_COLUMNS: usize = 80;
    let mut out = String::new();
    let mut column = 0usize;
    let mut hard_break = false;
    for piece in movetext_export_pieces(input) {
        match piece {
            MovetextExportPiece::HardBreak => hard_break = true,
            MovetextExportPiece::Token(token) => {
                if hard_break {
                    if !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    column = 0;
                    hard_break = false;
                }
                let token_columns = token.chars().count();
                if column > 0 {
                    if column + 1 + token_columns > EXPORT_COLUMNS {
                        out.push('\n');
                        column = 0;
                    } else {
                        out.push(' ');
                        column += 1;
                    }
                }
                out.push_str(&token);
                if let Some(newline) = token.rfind('\n') {
                    column = token[newline + 1..].chars().count();
                } else {
                    column += token_columns;
                }
            }
        }
    }
    out
}

fn write_pgn_game(game: &PgnGame, out: &mut String) {
    // Export-format PGN uses the Seven Tag Roster first in its standard
    // order. Supplemental tags follow deterministically in lexical order.
    const SEVEN_TAG_ROSTER: [&str; 7] =
        ["Event", "Site", "Date", "Round", "White", "Black", "Result"];
    for key in SEVEN_TAG_ROSTER {
        if let Some(value) = game.tags.get(key) {
            let _ = writeln!(out, "[{} \"{}\"]", key, escape_tag_value(value));
        }
    }
    for (key, value) in &game.tags {
        if SEVEN_TAG_ROSTER.contains(&key.as_str()) {
            continue;
        }
        let _ = writeln!(out, "[{} \"{}\"]", key, escape_tag_value(value));
    }
    out.push('\n');
    let movetext = if game.movetext.is_empty() {
        game.result.clone()
    } else if game.movetext.ends_with(char::is_whitespace) {
        format!("{}{}", game.movetext, game.result)
    } else {
        format!("{} {}", game.movetext, game.result)
    };
    out.push_str(&wrap_pgn_movetext(&movetext));
    out.push_str("\n\n");
}

/// Serialize parsed games as canonical annotation-preserving PGN. Tags are
/// emitted in deterministic key order; annotation structure and movetext
/// content are preserved semantically rather than flattened.
pub fn serialize_pgn(games: &[PgnGame]) -> String {
    let mut out = String::new();
    for game in games {
        write_pgn_game(game, &mut out);
    }
    out
}

/// Adjust PGN games to tournament metadata. Matching uses normalized white
/// and black names and, when present, the PGN round. Unmatched games are kept
/// but still receive tournament Event/Site/EventDate defaults when absent.
/// Movetext annotations are preserved byte-for-byte semantically rather than
/// being stripped during correction.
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
        let round = primary_round_number(&game);
        let mut matched: Option<(
            u32,
            &TournamentPlayer,
            &TournamentPlayer,
            &crate::types::GameRecord,
        )> = None;
        // Never guess when a roster contains duplicate normalized names. A
        // metadata corrector must be deterministic and conservative: exact
        // unique player matches only, then the oriented game record.
        let white_matches = matching_players(players, &white_key);
        let black_matches = matching_players(players, &black_key);
        if white_matches.len() == 1 && black_matches.len() == 1 {
            let white = white_matches[0];
            let black = black_matches[0];
            let oriented: Vec<_> = white
                .games
                .iter()
                .filter(|g| {
                    g.opponent_id == black.player.id && g.color == crate::types::Color::White
                })
                .collect();
            let selected = if ignore_round {
                oriented.first().copied()
            } else if let Some(round_number) = round {
                oriented
                    .iter()
                    .copied()
                    .find(|record| record.round == round_number)
            } else if oriented.len() == 1 {
                oriented.first().copied()
            } else {
                None
            };
            if let Some(record) = selected {
                matched = Some((record.round, white, black, record));
            }
        }
        let matched_pairing = matched.is_some();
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
            if record.kind != GameResultKind::Pending {
                game.result =
                    result_from_fraction(result_fraction(white, record, players)).to_string();
                game.tags.insert("Result".into(), game.result.clone());
            }
        }
        // Once a game has been matched to this tournament, tournament
        // metadata is authoritative even when the source file contains stale
        // values. Unmatched games are retained and only receive missing
        // defaults, since they may belong to another event. The Result tag is
        // structural rather than optional metadata: if it was absent, mirror
        // the parsed movetext termination so the adjusted output remains a
        // complete PGN game.
        game.tags
            .entry("Result".into())
            .or_insert_with(|| game.result.clone());
        if matched_pairing {
            game.tags.insert("Event".into(), meta.name.clone());
            if let Some(city) = meta.city.as_deref() {
                game.tags.insert("Site".into(), city.to_string());
            }
            if let Some(date) = meta.start_date.as_deref() {
                let iso = iso_date(date);
                game.tags.insert("Date".into(), iso.clone());
                game.tags.insert("EventDate".into(), iso);
            }
        } else {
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
        }
        write_pgn_game(&game, &mut out);
    }
    out
}

/// Identity/key used when importing movetext into an existing pairing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
                    round: primary_round_number(game),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PgnImportMode {
    Strict,
    Lenient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PgnImportStatus {
    Ready,
    RejectedInvalid,
    RejectedMismatch,
    Duplicate,
    UnmatchedPlayers,
    UnmatchedPairing,
    AmbiguousPairing,
    NoMovetext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PgnImportPlanItem {
    pub game_index: usize,
    pub white: String,
    pub black: String,
    pub round: Option<u32>,
    pub white_id: Option<i64>,
    pub black_id: Option<i64>,
    pub target_round: Option<u32>,
    pub movetext: String,
    pub result: String,
    pub status: PgnImportStatus,
    pub reason: Option<String>,
    pub overwrite_existing: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub diagnostics: Vec<PgnDiagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PgnImportPlan {
    pub total_games: usize,
    pub ready: usize,
    pub rejected_invalid: usize,
    pub rejected_mismatch: usize,
    pub duplicates: usize,
    pub unmatched_players: usize,
    pub unmatched_pairings: usize,
    pub ambiguous_pairings: usize,
    pub no_movetext: usize,
    pub items: Vec<PgnImportPlanItem>,
}

fn matching_players<'a>(players: &'a [TournamentPlayer], name: &str) -> Vec<&'a TournamentPlayer> {
    let key = normalize_name(name);
    players
        .iter()
        .filter(|player| normalize_name(&player.player.name) == key)
        .collect()
}

fn diagnostic_counts(diagnostics: &[PgnDiagnostic]) -> (usize, usize) {
    (
        diagnostics
            .iter()
            .filter(|d| d.severity == PgnSeverity::Error)
            .count(),
        diagnostics
            .iter()
            .filter(|d| d.severity == PgnSeverity::Warning)
            .count(),
    )
}

/// Build a deterministic, non-mutating import plan for PGN games. Tournament
/// matching is performed against complete game histories, including pending
/// pairings when those records are supplied by the caller.
pub fn plan_pgn_import(
    players: &[TournamentPlayer],
    games: &[PgnGame],
    mode: PgnImportMode,
) -> PgnImportPlan {
    let mut items = Vec::new();
    let mut seen_keys = BTreeSet::new();
    let mut seen_pairings = BTreeSet::new();
    for (game_index, game) in games.iter().enumerate() {
        let white = tag(game, "White").unwrap_or("").to_string();
        let black = tag(game, "Black").unwrap_or("").to_string();
        let round = primary_round_number(game);
        let (error_count, _warning_count) = diagnostic_counts(&game.diagnostics);
        let mut diagnostics = game.diagnostics.clone();
        let mut status = PgnImportStatus::Ready;
        let mut reason = None;
        let mut white_id = None;
        let mut black_id = None;
        let mut target_round = None;
        let mut target_pairing_key = None;
        let mut overwrite_existing = false;

        let key = (round, normalize_name(&white), normalize_name(&black));
        let duplicate_input_key = seen_keys.contains(&key);
        if white.is_empty() || black.is_empty() {
            status = PgnImportStatus::UnmatchedPlayers;
            reason = Some("PGN game is missing a White or Black player tag".into());
        } else {
            let white_matches = matching_players(players, &white);
            let black_matches = matching_players(players, &black);
            if white_matches.len() != 1 || black_matches.len() != 1 {
                status = PgnImportStatus::UnmatchedPlayers;
                reason = Some(if white_matches.len() > 1 || black_matches.len() > 1 {
                    "player name is ambiguous in the tournament roster".into()
                } else {
                    "player name does not match the tournament roster".into()
                });
            } else {
                let white_tp = white_matches[0];
                let black_tp = black_matches[0];
                white_id = Some(white_tp.player.id);
                black_id = Some(black_tp.player.id);
                let oriented: Vec<_> = white_tp
                    .games
                    .iter()
                    .filter(|record| {
                        record.opponent_id == black_tp.player.id
                            && record.color == crate::types::Color::White
                    })
                    .collect();
                let reverse_oriented: Vec<_> = white_tp
                    .games
                    .iter()
                    .filter(|record| {
                        record.opponent_id == black_tp.player.id
                            && record.color == crate::types::Color::Black
                    })
                    .collect();
                if !reverse_oriented.is_empty() && oriented.is_empty() {
                    status = PgnImportStatus::RejectedMismatch;
                    reason = Some(
                        "players match, but the PGN colors are reversed relative to the pairing"
                            .into(),
                    );
                } else {
                    let round_filtered: Vec<_> = oriented
                        .iter()
                        .copied()
                        .filter(|record| round.is_none_or(|r| r == record.round))
                        .collect();
                    if round_filtered.len() > 1 {
                        status = PgnImportStatus::AmbiguousPairing;
                        reason = Some(
                            "multiple games between these players; a correct Round tag is required"
                                .into(),
                        );
                    } else if let Some(record) = round_filtered.first().copied() {
                        target_round = Some(record.round);
                        target_pairing_key =
                            Some((white_tp.player.id, black_tp.player.id, record.round));
                        overwrite_existing = record
                            .moves
                            .as_deref()
                            .is_some_and(|existing| !existing.trim().is_empty());
                        if overwrite_existing && !game.movetext.trim().is_empty() {
                            let (line, column) =
                                game.nodes.first().map(node_position).unwrap_or((1, 1));
                            diagnostics.push(PgnDiagnostic::warning(
                                "import would overwrite existing movetext for this tournament game",
                                line,
                                column,
                                None,
                            ));
                        }
                        if record.kind != GameResultKind::Pending && game.result != "*" {
                            let expected =
                                result_from_fraction(result_fraction(white_tp, record, players));
                            if expected != game.result {
                                let (line, column) = tag_position(game, "Result");
                                diagnostics.push(PgnDiagnostic::warning(
                                    format!(
                                        "PGN result '{}' differs from the recorded tournament result '{}'",
                                        game.result, expected
                                    ),
                                    line,
                                    column,
                                    None,
                                ));
                                if mode == PgnImportMode::Strict {
                                    status = PgnImportStatus::RejectedMismatch;
                                    reason = Some(
                                        "PGN result differs from the recorded tournament result"
                                            .into(),
                                    );
                                }
                            }
                        }
                    } else if !oriented.is_empty() && round.is_some() {
                        status = PgnImportStatus::RejectedMismatch;
                        reason = Some(
                            if reverse_oriented
                                .iter()
                                .any(|record| round.is_some_and(|r| r == record.round))
                            {
                                "players match, but the PGN colors are reversed relative to the pairing in this round"
                                .into()
                            } else {
                                "Round tag does not match the round of this pairing".into()
                            },
                        );
                    } else {
                        status = PgnImportStatus::UnmatchedPairing;
                        reason = Some(
                            "no tournament pairing exists for these players in the requested round"
                                .into(),
                        );
                    }
                }
            }
        }

        if status == PgnImportStatus::Ready && error_count > 0 && mode == PgnImportMode::Strict {
            status = PgnImportStatus::RejectedInvalid;
            reason = Some("game contains PGN or SAN validation errors".into());
        }
        if status == PgnImportStatus::Ready && game.movetext.trim().is_empty() {
            status = PgnImportStatus::NoMovetext;
            reason = Some("game contains no movetext to import".into());
        }
        // Only games that can actually be imported reserve their pairing.
        // In particular, a strictly rejected malformed first copy must not
        // cause a later corrected copy of the same game to be discarded as a
        // duplicate.
        if status == PgnImportStatus::Ready {
            if duplicate_input_key {
                status = PgnImportStatus::Duplicate;
                reason = Some(
                    "duplicate game for the same round and player pairing in the PGN input".into(),
                );
            } else if target_pairing_key
                .as_ref()
                .is_some_and(|pairing| seen_pairings.contains(pairing))
            {
                status = PgnImportStatus::Duplicate;
                reason =
                    Some("duplicate game for the same tournament pairing in the PGN input".into());
            } else {
                seen_keys.insert(key);
                if let Some(pairing) = target_pairing_key {
                    seen_pairings.insert(pairing);
                }
            }
        }

        let (error_count, warning_count) = diagnostic_counts(&diagnostics);
        items.push(PgnImportPlanItem {
            game_index,
            white,
            black,
            round,
            white_id,
            black_id,
            target_round,
            movetext: game.movetext.clone(),
            result: game.result.clone(),
            status,
            reason,
            overwrite_existing,
            error_count,
            warning_count,
            diagnostics,
        });
    }
    let count = |wanted| items.iter().filter(|item| item.status == wanted).count();
    PgnImportPlan {
        total_games: games.len(),
        ready: count(PgnImportStatus::Ready),
        rejected_invalid: count(PgnImportStatus::RejectedInvalid),
        rejected_mismatch: count(PgnImportStatus::RejectedMismatch),
        duplicates: count(PgnImportStatus::Duplicate),
        unmatched_players: count(PgnImportStatus::UnmatchedPlayers),
        unmatched_pairings: count(PgnImportStatus::UnmatchedPairing),
        ambiguous_pairings: count(PgnImportStatus::AmbiguousPairing),
        no_movetext: count(PgnImportStatus::NoMovetext),
        items,
    }
}

pub fn parse_and_plan_pgn_import(
    players: &[TournamentPlayer],
    input: &str,
    mode: PgnImportMode,
) -> PgnImportPlan {
    let games = parse_pgn(input);
    plan_pgn_import(players, &games, mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Color, GameRecord, Player};

    #[test]
    fn parses_and_preserves_annotations_and_variations() {
        let input = "[Event \"Test\"]\n[White \"A\"]\n[Black \"B\"]\n[Round \"1\"]\n[Result \"1-0\"]\n\n1. e4! {comment} e5 (1... c5 $1 {sharp}) 2. Nf3 Nc6 1-0\n\n";
        let games = parse_pgn(input);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].result, "1-0");
        assert!(games[0].movetext.contains("e4!"));
        assert!(games[0].movetext.contains("{comment}"));
        assert!(games[0].movetext.contains("c5 $1"));
        assert!(games[0].valid, "{:?}", games[0].diagnostics);
    }

    #[test]
    fn rejects_illegal_san_with_location() {
        let games = parse_pgn("[Result \"*\"]\n\n1. e4 e5 2. Ke3 *\n");
        assert!(!games[0].valid);
        let diagnostic = games[0]
            .diagnostics
            .iter()
            .find(|d| d.severity == PgnSeverity::Error)
            .unwrap();
        assert!(diagnostic.message.contains("illegal SAN"));
        assert!(diagnostic.line >= 3);
    }

    #[test]
    fn rejects_ambiguous_san_and_bad_checkmate_marker() {
        let ambiguous = parse_pgn(
            "[SetUp \"1\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/5N2/PPP1PPPP/RNBQKB1R w KQkq - 0 1\"]\n[Result \"*\"]\n\n1. Nd2 *\n",
        );
        assert!(ambiguous[0]
            .diagnostics
            .iter()
            .any(|d| d.message.contains("ambiguous SAN")));

        let mate = parse_pgn("[Result \"0-1\"]\n\n1. f3 e5 2. g4 Qh4+ 0-1\n");
        assert!(mate[0]
            .diagnostics
            .iter()
            .any(|d| d.message.contains("checkmate")));
    }

    #[test]
    fn round_trips_annotation_structure() {
        let input = "[Event \"T\"]\n[Result \"1/2-1/2\"]\n\n1. d4 d5 {closed} (1... Nf6 $1) 2. c4 e6 1/2-1/2\n";
        let game = &parse_pgn(input)[0];
        let mut out = String::new();
        write_pgn_game(game, &mut out);
        let reparsed = parse_pgn(&out);
        assert_eq!(reparsed[0].movetext, game.movetext);
        assert!(reparsed[0].valid, "{:?}", reparsed[0].diagnostics);
    }

    fn tp(id: i64, name: &str) -> TournamentPlayer {
        TournamentPlayer {
            player: Player {
                id,
                name: name.into(),
                active: true,
                ..Default::default()
            },
            points: 0.0,
            games: vec![],
        }
    }

    #[test]
    fn import_plan_detects_ready_duplicate_and_mismatch() {
        let mut white = tp(1, "Alice");
        let mut black = tp(2, "Bob");
        white.games.push(GameRecord {
            round: 1,
            opponent_id: 2,
            opponent_name: "Bob".into(),
            color: Color::White,
            points: 0.0,
            kind: GameResultKind::Pending,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        black.games.push(GameRecord {
            round: 1,
            opponent_id: 1,
            opponent_name: "Alice".into(),
            color: Color::Black,
            points: 0.0,
            kind: GameResultKind::Pending,
            bye_type: None,
            moves: None,
            board_games: Vec::new(),
        });
        let players = vec![white, black];
        let input = "[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. e4 e5 *\n\n[White \"Alice\"]\n[Black \"Bob\"]\n[Round \"1\"]\n[Result \"*\"]\n\n1. d4 d5 *\n";
        let plan = parse_and_plan_pgn_import(&players, input, PgnImportMode::Strict);
        assert_eq!(plan.ready, 1);
        assert_eq!(plan.duplicates, 1);
        assert_eq!(plan.items[0].target_round, Some(1));
    }
}
