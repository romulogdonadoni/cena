//! Alert, Progress, Skeleton, Spinner, Separator, Kbd and Tooltip.

use egui::{
    Color32, Frame, Margin, RectAlign, Response, Sense, Stroke, StrokeKind, Tooltip, Ui, Widget,
    pos2, vec2,
};

use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley, text};
use crate::tokens::{Tokens, over};

// ---------------------------------------------------------------------------
// Alert — https://ui.shadcn.com/docs/components/alert
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertVariant {
    #[default]
    Default,
    Destructive,
    /// Tinted extensions.
    Success,
    Warning,
    Info,
}

/// Callout box with an icon, title and description.
///
/// ```ignore
/// Alert::new("Heads up").description("Your session expires in 5 minutes.").icon(Icon::Info).show(ui);
/// ```
#[must_use = "Call `.show(ui)`"]
pub struct Alert {
    title: String,
    description: Option<String>,
    icon: Option<Icon>,
    variant: AlertVariant,
}

impl Alert {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            variant: AlertVariant::Default,
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn destructive(self) -> Self {
        self.variant(AlertVariant::Destructive)
    }

    pub fn success(self) -> Self {
        self.variant(AlertVariant::Success)
    }

    pub fn warning(self) -> Self {
        self.variant(AlertVariant::Warning)
    }

    pub fn info(self) -> Self {
        self.variant(AlertVariant::Info)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let tint = match self.variant {
            AlertVariant::Default => None,
            AlertVariant::Destructive => Some(tk.destructive),
            AlertVariant::Success => Some(tk.success),
            AlertVariant::Warning => Some(tk.warning),
            AlertVariant::Info => Some(tk.info),
        };
        let (fill, title_color, desc_color, border) = match tint {
            None => (
                tk.card,
                tk.card_foreground,
                tk.muted_foreground,
                over(tk.background, tk.border),
            ),
            Some(c) if self.variant == AlertVariant::Destructive => (
                tk.card,
                c,
                c.gamma_multiply(0.9),
                over(tk.background, tk.border),
            ),
            Some(c) => (
                over(
                    tk.background,
                    c.gamma_multiply(if tk.dark { 0.12 } else { 0.07 }),
                ),
                tone_text(&tk, c),
                tone_text(&tk, c).gamma_multiply(0.85),
                over(tk.background, c.gamma_multiply(0.35)),
            ),
        };

        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(tk.radius_lg())
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    if let Some(icon) = self.icon {
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
                        paint_icon(ui.painter(), r.center(), icon, 16.0, title_color);
                        ui.add_space(4.0);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(text(&self.title, 14.0, Weight::Medium).color(title_color));
                        if let Some(d) = &self.description {
                            ui.label(text(d, 14.0, Weight::Regular).color(desc_color));
                        }
                    });
                });
            })
            .response
    }
}

/// Legible text color over a background lightly tinted by `c`.
pub(crate) fn tone_text(tk: &Tokens, c: Color32) -> Color32 {
    if tk.dark {
        crate::tokens::mix(c, Color32::WHITE, 0.3)
    } else {
        crate::tokens::mix(c, Color32::BLACK, 0.25)
    }
}

// ---------------------------------------------------------------------------
// Progress — https://ui.shadcn.com/docs/components/progress
// ---------------------------------------------------------------------------

/// Progress bar (`h-2 rounded-full bg-primary/20`).
#[must_use = "Use `ui.add(...)`"]
pub struct Progress {
    value: f32,
    color: Option<Color32>,
    height: f32,
    width: Option<f32>,
}

impl Progress {
    /// `value` in `0.0..=1.0`.
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            color: None,
            height: 8.0,
            width: None,
        }
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

impl Widget for Progress {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, response) = ui.allocate_exact_size(vec2(width, self.height), Sense::hover());
        if ui.is_rect_visible(rect) {
            let color = self.color.unwrap_or(tk.primary);
            let r = self.height / 2.0;
            ui.painter()
                .rect_filled(rect, r, over(tk.background, color.gamma_multiply(0.2)));
            let v = ui
                .ctx()
                .animate_value_with_time(response.id, self.value, 0.3);
            if v > 0.0 {
                let mut fill = rect;
                fill.set_width((rect.width() * v).max(self.height));
                ui.painter().rect_filled(fill, r, color);
            }
        }
        response
    }
}

// ---------------------------------------------------------------------------
// Skeleton, Spinner, Separator, Kbd
// ---------------------------------------------------------------------------

/// Pulsing loading placeholder block (`animate-pulse rounded-md bg-accent`).
pub fn skeleton(ui: &mut Ui, size: egui::Vec2, radius: f32) -> Response {
    let tk = t(ui);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let time = ui.input(|i| i.time);
        // animate-pulse: opacity 1 → 0.5 → 1 every 2 s.
        let pulse = 0.75 + 0.25 * (time * std::f64::consts::PI).cos() as f32;
        let base = if tk.dark {
            over(tk.background, tk.accent)
        } else {
            tk.accent
        };
        ui.painter()
            .rect_filled(rect, radius, tk.background.lerp_to_gamma(base, pulse));
        ui.ctx().request_repaint();
    }
    response
}

/// Loading indicator (`Loader2 animate-spin`).
pub fn spinner(ui: &mut Ui, size: f32) -> Response {
    let tk = t(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    egui::Spinner::new()
        .size(size)
        .color(tk.muted_foreground)
        .paint_at(ui, rect);
    response
}

/// 1px horizontal separator spanning the width (`Separator`).
pub fn separator(ui: &mut Ui) -> Response {
    let tk = t(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, over(tk.background, tk.border));
    response
}

/// Vertical separator with the given height (`orientation="vertical"`).
pub fn separator_vertical(ui: &mut Ui, height: f32) -> Response {
    let tk = t(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, over(tk.background, tk.border));
    response
}

/// Keyboard shortcut key (`Kbd`): `bg-muted text-muted-foreground h-5 rounded-sm px-1 font-mono text-xs`.
pub fn kbd(ui: &mut Ui, keys: &str) -> Response {
    let tk = t(ui);
    let g = galley(
        ui.painter(),
        keys,
        12.0,
        Weight::Medium,
        Color32::PLACEHOLDER,
    );
    let size = vec2((g.size().x + 8.0).max(20.0), 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            tk.radius_sm().max(3.0),
            over(tk.background, tk.muted),
            Stroke::new(1.0, over(tk.background, tk.border)),
            StrokeKind::Inside,
        );
        painter.galley(rect.center() - g.size() / 2.0, g, tk.muted_foreground);
    }
    response
}

// ---------------------------------------------------------------------------
// Tooltip — https://ui.shadcn.com/docs/components/tooltip
// ---------------------------------------------------------------------------

/// shadcn-style tooltips (`primary` background, `primary-foreground` text, `text-xs`).
pub trait TooltipExt: Sized {
    /// Tooltip above the widget.
    fn tooltip(self, text: impl Into<String>) -> Self;
    /// Tooltip at a specific position (e.g. `RectAlign::RIGHT` for sidebar items).
    fn tooltip_at(self, text: impl Into<String>, align: RectAlign) -> Self;
}

impl TooltipExt for Response {
    fn tooltip(self, text: impl Into<String>) -> Self {
        self.tooltip_at(text, RectAlign::TOP)
    }

    fn tooltip_at(self, content: impl Into<String>, align: RectAlign) -> Self {
        let tk = tokens_of(&self);
        let content = content.into();
        let mut tip = Tooltip::for_enabled(&self);
        tip.popup = tip.popup.align(align).gap(6.0).frame(
            Frame::new()
                .fill(tk.primary)
                .corner_radius(tk.radius_md())
                .inner_margin(Margin::symmetric(12, 6)),
        );
        tip.show(|ui| {
            ui.label(text(&content, 12.0, Weight::Medium).color(tk.primary_foreground));
        });
        self
    }
}

fn tokens_of(response: &Response) -> Tokens {
    crate::style::tokens(&response.ctx)
}

/// Draws a small label "pill" at a point (for charts and markers).
pub fn paint_pill(ui: &Ui, center: egui::Pos2, label: &str, fill: Color32, fg: Color32) {
    let g = galley(
        ui.painter(),
        label,
        11.0,
        Weight::Medium,
        Color32::PLACEHOLDER,
    );
    let rect = egui::Rect::from_center_size(center, vec2(g.size().x + 10.0, 18.0));
    ui.painter().rect_filled(rect, 9.0, fill);
    ui.painter().galley(
        pos2(rect.left() + 5.0, rect.center().y - g.size().y / 2.0),
        g,
        fg,
    );
}
