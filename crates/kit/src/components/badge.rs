//! Badge — https://ui.shadcn.com/docs/components/badge

use egui::{Color32, Response, Sense, Stroke, StrokeKind, Ui, Widget, pos2, vec2};

use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::over;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
    /// Extensions with a soft tinted background.
    Success,
    Warning,
    Info,
}

#[must_use = "Use `ui.add(...)`"]
pub struct Badge {
    label: String,
    variant: BadgeVariant,
    icon: Option<Icon>,
    custom: Option<Color32>,
}

impl Badge {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Default,
            icon: None,
            custom: None,
        }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn secondary(self) -> Self {
        self.variant(BadgeVariant::Secondary)
    }

    pub fn destructive(self) -> Self {
        self.variant(BadgeVariant::Destructive)
    }

    pub fn outline(self) -> Self {
        self.variant(BadgeVariant::Outline)
    }

    pub fn success(self) -> Self {
        self.variant(BadgeVariant::Success)
    }

    pub fn warning(self) -> Self {
        self.variant(BadgeVariant::Warning)
    }

    pub fn info(self) -> Self {
        self.variant(BadgeVariant::Info)
    }

    /// Soft badge with an arbitrary color (e.g. categories).
    pub fn tinted(mut self, color: Color32) -> Self {
        self.custom = Some(color);
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl Widget for Badge {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let soft = |c: Color32| {
            let bg = over(
                tk.background,
                c.gamma_multiply(if tk.dark { 0.2 } else { 0.12 }),
            );
            let fg = if tk.dark {
                crate::tokens::mix(c, Color32::WHITE, 0.25)
            } else {
                crate::tokens::mix(c, Color32::BLACK, 0.12)
            };
            (bg, fg, None)
        };
        let (bg, fg, border) = match (self.custom, self.variant) {
            (Some(c), _) => soft(c),
            (None, BadgeVariant::Default) => (tk.primary, tk.primary_foreground, None),
            (None, BadgeVariant::Secondary) => (tk.secondary, tk.secondary_foreground, None),
            (None, BadgeVariant::Destructive) => (
                if tk.dark {
                    over(tk.background, tk.destructive.gamma_multiply(0.6))
                } else {
                    tk.destructive
                },
                Color32::WHITE,
                None,
            ),
            (None, BadgeVariant::Outline) => (
                Color32::TRANSPARENT,
                tk.foreground,
                Some(over(tk.background, tk.border)),
            ),
            (None, BadgeVariant::Success) => soft(tk.success),
            (None, BadgeVariant::Warning) => soft(tk.warning),
            (None, BadgeVariant::Info) => soft(tk.info),
        };

        // px-2 py-0.5 text-xs font-medium rounded-md
        let text = galley(
            ui.painter(),
            self.label.clone(),
            12.0,
            Weight::Medium,
            Color32::PLACEHOLDER,
        );
        let icon_w = if self.icon.is_some() { 12.0 + 4.0 } else { 0.0 };
        let size = vec2(text.size().x + icon_w + 16.0, 22.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect(
                rect,
                tk.radius_md(),
                bg,
                border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c)),
                StrokeKind::Inside,
            );
            let mut x = rect.left() + 8.0;
            if let Some(icon) = self.icon {
                paint_icon(painter, pos2(x + 6.0, rect.center().y), icon, 12.0, fg);
                x += icon_w;
            }
            painter.galley(pos2(x, rect.center().y - text.size().y / 2.0), text, fg);
        }
        response
    }
}
