//! Typography: Geist weights (variable font) and shadcn's type scale.

use std::sync::Arc;

use egui::{
    Color32, FontFamily, FontId, Galley, Painter, Response, RichText, Ui,
    epaint::text::VariationCoords,
    text::{LayoutJob, TextFormat},
};

use crate::style::t;

/// Font weight (Geist's `wght` axis).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weight {
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
    Extrabold,
}

impl Weight {
    pub fn value(self) -> f32 {
        match self {
            Weight::Regular => 400.0,
            Weight::Medium => 500.0,
            Weight::Semibold => 600.0,
            Weight::Bold => 700.0,
            Weight::Extrabold => 800.0,
        }
    }
}

/// Shorthand for `RichText` with size and weight: `kit::text("Hello", 14.0, Weight::Medium)`.
pub fn text(content: impl Into<String>, size: f32, weight: Weight) -> RichText {
    RichText::new(content)
        .size(size)
        .variation("wght", weight.value())
}

/// Extension to apply a weight to any `RichText`.
pub trait RichTextExt {
    fn weight(self, weight: Weight) -> RichText;
}

impl RichTextExt for RichText {
    fn weight(self, weight: Weight) -> RichText {
        self.variation("wght", weight.value())
    }
}

/// Lays out non-wrapping text with a weight, for manual painting.
pub fn galley(
    painter: &Painter,
    content: impl Into<String>,
    size: f32,
    weight: Weight,
    color: Color32,
) -> Arc<Galley> {
    galley_wrapped(painter, content, size, weight, color, f32::INFINITY)
}

/// Like [`galley`], wrapping lines at `max_width`.
pub fn galley_wrapped(
    painter: &Painter,
    content: impl Into<String>,
    size: f32,
    weight: Weight,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        content.into(),
        TextFormat {
            font_id: FontId::new(size, FontFamily::Proportional),
            color,
            coords: VariationCoords::new([("wght", weight.value())]),
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width;
    painter.layout_job(job)
}

/// Like [`galley`], cut to one line of at most `max_width` with an ellipsis ("…").
pub fn galley_truncated(
    painter: &Painter,
    content: impl Into<String>,
    size: f32,
    weight: Weight,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        content.into(),
        TextFormat {
            font_id: FontId::new(size, FontFamily::Proportional),
            color,
            coords: VariationCoords::new([("wght", weight.value())]),
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    painter.layout_job(job)
}

/// Text with `backtick-quoted` spans in Geist Mono (IDs, times, channel names),
/// like `INV-21004` in the middle of a sentence. `code_color` colors only the code spans.
pub fn inline_job(
    content: &str,
    size: f32,
    weight: Weight,
    color: Color32,
    code_color: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    append_inline(&mut job, content, size, weight, color, code_color);
    job
}

/// Appends text with inline code to a `LayoutJob` (to build two-line titles
/// with different sizes in a single label).
pub fn append_inline(
    job: &mut LayoutJob,
    content: &str,
    size: f32,
    weight: Weight,
    color: Color32,
    code_color: Color32,
) {
    let prop = TextFormat {
        font_id: FontId::new(size, FontFamily::Proportional),
        color,
        coords: VariationCoords::new([("wght", weight.value())]),
        ..Default::default()
    };
    // Geist Mono looks larger than Geist at the same size; shrink it a bit to match.
    let mono = TextFormat {
        font_id: FontId::new((size * 0.93).round(), FontFamily::Monospace),
        color: code_color,
        valign: egui::Align::Center,
        ..Default::default()
    };
    for (i, part) in content.split('`').enumerate() {
        if !part.is_empty() {
            let format = if i % 2 == 1 { &mono } else { &prop };
            job.append(part, 0.0, format.clone());
        }
    }
}

/// Label with inline code: `kit::inline(ui, "Approve `INV-21004`", 14.0, Weight::Regular, color)`.
/// Wraps to the available width.
pub fn inline(ui: &mut Ui, content: &str, size: f32, weight: Weight, color: Color32) -> Response {
    let mut job = inline_job(content, size, weight, color, color);
    job.wrap.max_width = ui.available_width();
    ui.label(job)
}

// ---------------------------------------------------------------------------
// Type scale (https://ui.shadcn.com/docs/components/typography)
// ---------------------------------------------------------------------------

pub fn h1(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 36.0, Weight::Extrabold).color(c))
}

pub fn h2(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 30.0, Weight::Semibold).color(c))
}

pub fn h3(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 24.0, Weight::Semibold).color(c))
}

pub fn h4(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 20.0, Weight::Semibold).color(c))
}

/// Paragraph (`leading-7`).
pub fn p(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 16.0, Weight::Regular).color(c))
}

/// Lead text: larger and muted.
pub fn lead(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).muted_foreground;
    ui.label(text(content, 20.0, Weight::Regular).color(c))
}

pub fn large(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 18.0, Weight::Semibold).color(c))
}

pub fn small(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 14.0, Weight::Medium).color(c))
}

/// `text-sm text-muted-foreground`.
pub fn muted(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).muted_foreground;
    ui.label(text(content, 14.0, Weight::Regular).color(c))
}

/// Inline code (`bg-muted font-mono`).
pub fn code(ui: &mut Ui, content: impl Into<String>) -> Response {
    let tk = t(ui);
    ui.label(
        RichText::new(content)
            .monospace()
            .size(13.0)
            .color(tk.foreground)
            .background_color(tk.muted),
    )
}
