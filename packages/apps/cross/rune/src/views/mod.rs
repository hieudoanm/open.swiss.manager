//! View dispatch and the shared dense-grid primitives. The original
//! Swiss-Manager is a dense, keyboard-centric Windows application: narrow
//! rows, continuous row rules, right-aligned numerics, muted column labels.
//! These helpers keep every screen on that grid.

use rune::{col, el, row, text, Align, Color, El, ScrollSpec};
use rune_kit::Kit;

use crate::state::{Screen, State};

pub mod list;
pub mod pairings;
pub mod players;
pub mod projector;
pub mod reports;
pub mod standings;
pub mod workspace;

pub fn view(s: &State, k: &Kit) -> El {
    if s.projector && s.screen == Screen::Workspace {
        let scaled_kit;
        let k = if (k.text_scale() - crate::PROJECTOR_SCALE).abs() > f32::EPSILON {
            scaled_kit = k.with_text_scale(crate::PROJECTOR_SCALE);
            &scaled_kit
        } else {
            k
        };
        return projector::view(s, k);
    }
    if !s.fatal.is_empty() {
        return col()
            .w_full()
            .h_full()
            .center()
            .fill(k.c.page)
            .child(text(&s.fatal).font(k.ty.small).color(k.c.danger.fg));
    }
    let content = match s.screen {
        Screen::List => list::view(s, k),
        Screen::Workspace => workspace::view(s, k),
    };
    col()
        .w_full()
        .h_full()
        .fill(k.c.page)
        // Clears the macOS traffic lights; harmless on other platforms.
        .child(el().h(30.0))
        .child(content)
}

/// Row height of the dense data grid, in points.
pub const ROW_H: f32 = 23.0;
/// Header row height.
pub const HEAD_H: f32 = 21.0;

/// Grid metrics follow the kit's text scale so projector mode — the same
/// views rendered through `Kit::with_text_scale` — keeps rows proportional
/// to the larger type.
fn scaled(base: f32, k: &Kit) -> f32 {
    base * k.text_scale()
}

/// Width of a grid cell: fixed points or a flex share of what is left.
#[derive(Clone, Copy)]
pub enum W {
    Fixed(f32),
    Flex(f32),
}

pub fn cell_text(content: impl Into<String>, width: W, align: Align, k: &Kit) -> El {
    cell_text_color(content, width, align, k.c.text_base, k)
}

pub fn cell_text_color(
    content: impl Into<String>,
    width: W,
    align: Align,
    color: Color,
    k: &Kit,
) -> El {
    let t = text(content.into())
        .font(k.ty.small)
        .color(color)
        .truncate();
    let t = match align {
        Align::End => t.align(Align::End),
        Align::Center => t.align(Align::Center),
        _ => t,
    };
    let base = el().h_full().items_center().child(t);
    let base = match align {
        Align::End => base.justify_end(),
        Align::Center => base.justify_center(),
        _ => base,
    };
    match width {
        W::Fixed(w) => base.w(w),
        W::Flex(weight) => base.grow(weight).flex_basis(0.0).min_w(0.0),
    }
}

/// Numeric cell: monospace, right-aligned — ratings, scores, board numbers.
pub fn cell_num(content: impl Into<String>, width: W, k: &Kit) -> El {
    let t = text(content.into())
        .font(k.ty.mono)
        .color(k.c.text_base)
        .truncate()
        .align(Align::End);
    let base = el().h_full().items_center().justify_end().child(t);
    match width {
        W::Fixed(w) => base.w(w),
        W::Flex(weight) => base.grow(weight).flex_basis(0.0).min_w(0.0),
    }
}

pub fn cell_el(width: W, child: El) -> El {
    let base = el().h_full().items_center().child(child);
    match width {
        W::Fixed(w) => base.w(w),
        W::Flex(weight) => base.grow(weight).flex_basis(0.0).min_w(0.0),
    }
}

/// The muted uppercase column-label row of a grid.
pub fn head_row(labels: &[(W, &str, Align)], k: &Kit) -> El {
    let mut r = row()
        .w_full()
        .h(scaled(HEAD_H, k))
        .px(8.0)
        .gap(6.0)
        .fill(k.c.layer_02)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted);
    let mut cells = Vec::new();
    for (width, label, align) in labels {
        let t = text(label.to_uppercase())
            .font(k.ty.caption())
            .color(k.c.text_faint)
            .truncate();
        let t = match align {
            Align::End => t.align(Align::End),
            Align::Center => t.align(Align::Center),
            _ => t,
        };
        let base = el().h_full().items_center().child(t);
        let base = match align {
            Align::End => base.justify_end(),
            Align::Center => base.justify_center(),
            _ => base,
        };
        cells.push(match width {
            W::Fixed(w) => base.w(*w),
            W::Flex(weight) => base.grow(*weight).flex_basis(0.0).min_w(0.0),
        });
    }
    r = r.children(cells);
    r
}

/// One dense body row with a bottom hairline; alternating paper tint and an
/// optional accent strip for the keyboard-cursor row.
pub fn body_row(cells: Vec<El>, index: usize, active: bool, k: &Kit) -> El {
    let tinted = index % 2 == 1;
    let mut r = row()
        .w_full()
        .h(scaled(ROW_H, k))
        .px(8.0)
        .gap(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted);
    if active {
        r = r.fill(crate::theme::with_alpha(crate::theme::accent(), 0.12));
    } else if tinted {
        r = r.fill(crate::theme::with_alpha(k.c.text_base, 0.025));
    }
    r.children(cells)
}

/// Wrap grid rows in a bordered sheet. Scrolling happens at the page level:
/// nested grow chains do not distribute height to inner scroll viewports.
pub fn sheet(head: El, rows: Vec<El>, k: &Kit) -> El {
    col()
        .w_full()
        .border(1.0, k.c.border_muted)
        .radius(6.0)
        .clip_rounded(6.0)
        .child(head)
        .child(col().w_full().children(rows))
}

/// Scrolling page: one grow hop below the height-bounded root, so the
/// scroll viewport always has a definite height. The fill lives here.
pub fn page(k: &Kit, children: Vec<El>) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(k.c.page)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .px(14.0)
                .py(12.0)
                .gap(10.0)
                .children(children),
        )
}

pub fn notice_line(notice: &str, k: &Kit) -> El {
    if notice.trim().is_empty() {
        return el().h(0.0);
    }
    row()
        .w_full()
        .px(8.0)
        .py(5.0)
        .radius(5.0)
        .fill(crate::theme::with_alpha(crate::theme::warning(), 0.12))
        .child(
            text(notice)
                .font(k.ty.caption())
                .color(k.c.text_base)
                .truncate(),
        )
}

pub fn empty_hint(copy: &str, k: &Kit) -> El {
    col()
        .w_full()
        .py(20.0)
        .center()
        .child(text(copy).font(k.ty.small).color(k.c.text_faint))
}
