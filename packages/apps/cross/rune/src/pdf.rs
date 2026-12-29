//! Minimal dependency-free PDF writer for fixed-width text sheets.
//!
//! Swiss-Manager printouts are plain monospaced tables, so a single base-14
//! Courier font with WinAnsi encoding covers the arbiter print workflow
//! without embedding or shaping. Latin-1 text is written raw; characters
//! outside it degrade to `?` rather than breaking the document.

/// A4 portrait in points.
const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 48.0;
const FONT_SIZE: f32 = 9.0;
const LINE_H: f32 = 11.5;
/// Courier advance width is 0.6 em — the fixed-width invariant the sheet
/// layout relies on.
pub const CHAR_W: f32 = FONT_SIZE * 0.6;

pub const fn max_chars() -> usize {
    ((PAGE_W - 2.0 * MARGIN) / CHAR_W) as usize
}

const fn lines_per_page() -> usize {
    ((PAGE_H - 2.0 * MARGIN) / LINE_H) as usize
}

fn pdf_escape(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let byte = if (ch as u32) < 256 { ch as u8 } else { b'?' };
        match byte {
            b'(' | b')' | b'\\' => {
                out.push(b'\\');
                out.push(byte);
            }
            _ => out.push(byte),
        }
    }
    out
}

/// Render monospaced text lines into a paginated PDF document. Lines longer
/// than the page width are hard-wrapped so nothing is silently clipped.
pub fn text_pdf(lines: &[String]) -> Vec<u8> {
    let width = max_chars();
    let mut wrapped: Vec<&str> = Vec::new();
    for line in lines {
        if line.chars().count() <= width {
            wrapped.push(line);
        } else {
            let mut rest = line.as_str();
            while rest.chars().count() > width {
                let cut = rest
                    .char_indices()
                    .nth(width)
                    .map_or(rest.len(), |(i, _)| i);
                wrapped.push(&rest[..cut]);
                rest = &rest[cut..];
            }
            wrapped.push(rest);
        }
    }

    let per_page = lines_per_page();
    let pages: Vec<&[&str]> = wrapped.chunks(per_page.max(1)).collect();

    // Object numbering: 1 catalog, 2 pages tree, 3 font, then per page a
    // page object followed by its content stream.
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let page_count = pages.len().max(1);
    let page_kids: Vec<String> = (0..page_count)
        .map(|i| format!("{} 0 R", 4 + i * 2))
        .collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            page_kids.join(" "),
            page_count
        )
        .into_bytes(),
    );
    objects.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec(),
    );

    for (index, page) in pages.iter().enumerate() {
        if page.is_empty() && page_count > 1 {
            continue;
        }
        let content_id = 4 + index * 2 + 1;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );

        let mut stream = Vec::new();
        stream.extend_from_slice(format!("BT /F1 {FONT_SIZE} Tf\n").as_bytes());
        let mut y = PAGE_H - MARGIN - FONT_SIZE;
        for line in page.iter() {
            stream.extend_from_slice(format!("1 0 0 1 {MARGIN} {y:.1} Tm (").as_bytes());
            stream.extend_from_slice(&pdf_escape(line));
            stream.extend_from_slice(b") Tj\n");
            y -= LINE_H;
        }
        stream.extend_from_slice(b"ET");
        let mut content = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        content.extend_from_slice(&stream);
        content.extend_from_slice(b"\nendstream");
        objects.push(content);
    }

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(object);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

/// Pad or clip a cell to an exact display width — the fixed-width invariant.
pub fn cell(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count >= width {
        text.chars().take(width).collect()
    } else {
        format!("{}{}", text, " ".repeat(width - count))
    }
}

/// Right-aligned fixed-width cell for numeric columns.
pub fn rcell(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count >= width {
        text.chars().take(width).collect()
    } else {
        format!("{}{}", " ".repeat(width - count), text)
    }
}
