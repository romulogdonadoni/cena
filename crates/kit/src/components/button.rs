//! Button — https://ui.shadcn.com/docs/components/button

use egui::{
    Color32, CursorIcon, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, pos2,
    vec2,
};

use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::{Tokens, over};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Default,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    /// h-7, 13pt text — for dense interfaces and actions inside lists.
    Xs,
    /// h-8
    Sm,
    /// h-9
    #[default]
    Default,
    /// h-10
    Lg,
    /// 36×36 square, icon only.
    Icon,
    /// 32×32 square, icon only.
    IconSm,
    /// 28×28 square, icon only.
    IconXs,
}

impl ButtonSize {
    /// (height, horizontal padding, gap between icon and text)
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            ButtonSize::Xs => (28.0, 10.0, 6.0),
            ButtonSize::Sm => (32.0, 12.0, 6.0),
            ButtonSize::Default => (36.0, 16.0, 8.0),
            ButtonSize::Lg => (40.0, 24.0, 8.0),
            ButtonSize::Icon => (36.0, 0.0, 0.0),
            ButtonSize::IconSm => (32.0, 0.0, 0.0),
            ButtonSize::IconXs => (28.0, 0.0, 0.0),
        }
    }

    fn is_icon(self) -> bool {
        matches!(
            self,
            ButtonSize::Icon | ButtonSize::IconSm | ButtonSize::IconXs
        )
    }

    fn font_size(self) -> f32 {
        if self == ButtonSize::Xs { 13.0 } else { 14.0 }
    }
}

/// Button with shadcn's variants and sizes.
///
/// ```ignore
/// if ui.add(Button::new("Save").icon(Icon::Save)).clicked() { … }
/// ui.add(Button::new("Cancel").outline());
/// ui.add(Button::icon_only(Icon::Trash2).ghost().size(ButtonSize::IconSm));
/// ```
#[must_use = "Use `ui.add(...)`"]
pub struct Button {
    label: Option<String>,
    icon: Option<Icon>,
    icon_right: Option<Icon>,
    variant: ButtonVariant,
    size: ButtonSize,
    loading: bool,
    full_width: bool,
    min_width: f32,
    selected: bool,
    text_color: Option<Color32>,
    media: bool,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            icon: None,
            icon_right: None,
            variant: ButtonVariant::Default,
            size: ButtonSize::Default,
            loading: false,
            full_width: false,
            min_width: 0.0,
            selected: false,
            text_color: None,
            media: false,
        }
    }

    /// Square icon-only button (size `Icon`, variant `Ghost` by default).
    pub fn icon_only(icon: Icon) -> Self {
        Self {
            label: None,
            icon: Some(icon),
            variant: ButtonVariant::Ghost,
            size: ButtonSize::Icon,
            ..Self::new("")
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_right(mut self, icon: Icon) -> Self {
        self.icon_right = Some(icon);
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Shows a spinner in place of the icon and ignores clicks.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Takes up the full available width (`w-full`).
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// "Active" state (e.g. a toggle button): applies the hover background.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Overrides the text and icon color (e.g. `tk.success` on an "Approved" status button).
    pub fn text_color(mut self, color: Color32) -> Self {
        self.text_color = Some(color);
        self
    }

    pub fn destructive(self) -> Self {
        self.variant(ButtonVariant::Destructive)
    }

    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    pub fn secondary(self) -> Self {
        self.variant(ButtonVariant::Secondary)
    }

    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    pub fn link(self) -> Self {
        self.variant(ButtonVariant::Link)
    }

    pub fn sm(self) -> Self {
        let size = if self.size.is_icon() {
            ButtonSize::IconSm
        } else {
            ButtonSize::Sm
        };
        self.size(size)
    }

    pub fn xs(self) -> Self {
        let size = if self.size.is_icon() {
            ButtonSize::IconXs
        } else {
            ButtonSize::Xs
        };
        self.size(size)
    }

    pub fn lg(self) -> Self {
        self.size(ButtonSize::Lg)
    }

    /// Colors for a control drawn over video or photos: the theme's dark set in both
    /// color modes (see [`crate::media_tokens`]). Pairs well with `ghost` and `secondary`.
    pub fn on_media(mut self) -> Self {
        self.media = true;
        self
    }
}

/// A variant's colors (background, text, border), interpolated by the hover amount `h` ∈ [0, 1].
fn colors(variant: ButtonVariant, tk: &Tokens, h: f32) -> (Color32, Color32, Option<Color32>) {
    let lerp = |a: Color32, b: Color32| crate::tokens::mix(a, b, h);
    match variant {
        ButtonVariant::Default => {
            let bg = tk.primary;
            (
                lerp(bg, over(tk.background, bg.gamma_multiply(0.9))),
                tk.primary_foreground,
                None,
            )
        }
        ButtonVariant::Destructive => {
            let base = if tk.dark {
                over(tk.background, tk.destructive.gamma_multiply(0.6))
            } else {
                tk.destructive
            };
            (
                lerp(base, over(tk.background, base.gamma_multiply(0.9))),
                Color32::WHITE,
                None,
            )
        }
        ButtonVariant::Outline => {
            let base = tk.input_background();
            let hover = over(
                tk.background,
                if tk.dark {
                    tk.input.gamma_multiply(0.5)
                } else {
                    tk.accent
                },
            );
            let border = over(tk.background, if tk.dark { tk.input } else { tk.border });
            (
                lerp(base, hover),
                lerp(tk.foreground, tk.accent_foreground),
                Some(border),
            )
        }
        ButtonVariant::Secondary => {
            let hover = over(tk.background, tk.secondary.gamma_multiply(0.8));
            (lerp(tk.secondary, hover), tk.secondary_foreground, None)
        }
        ButtonVariant::Ghost => {
            let hover = over(
                tk.background,
                if tk.dark {
                    tk.accent.gamma_multiply(0.5)
                } else {
                    tk.accent
                },
            );
            (
                Color32::TRANSPARENT.lerp_to_gamma(hover, h),
                lerp(tk.foreground, tk.accent_foreground),
                None,
            )
        }
        ButtonVariant::Link => (Color32::TRANSPARENT, tk.primary, None),
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = if self.media {
            crate::style::media_tokens(ui.ctx())
        } else {
            t(ui)
        };
        let (height, pad_x, gap) = self.size.metrics();
        let icon_size = if self.size == ButtonSize::Xs {
            14.0
        } else {
            16.0
        };
        let radius = tk.radius_md();

        let label_galley = self.label.as_ref().filter(|l| !l.is_empty()).map(|l| {
            galley(
                ui.painter(),
                l.clone(),
                self.size.font_size(),
                Weight::Medium,
                Color32::PLACEHOLDER,
            )
        });

        let leading = self.loading || self.icon.is_some();
        let mut content_w = 0.0;
        if leading {
            content_w += icon_size;
        }
        if let Some(g) = &label_galley {
            if leading {
                content_w += gap;
            }
            content_w += g.size().x;
        }
        if self.icon_right.is_some() {
            content_w += gap + icon_size;
        }

        let mut width = if self.size.is_icon() {
            height
        } else {
            content_w + pad_x * 2.0
        };
        if self.full_width {
            width = width.max(ui.available_width());
        }
        width = width.max(self.min_width);

        let sense = if self.loading {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let label_text = self.label.clone().unwrap_or_default();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label_text));

        if ui.is_rect_visible(rect) {
            let hovered = (response.hovered() && !self.loading) || self.selected;
            let h = ui
                .ctx()
                .animate_bool_with_time(response.id.with("hover"), hovered, 0.1);
            let (bg, fg, border) = colors(self.variant, &tk, h);
            let fg = self.text_color.unwrap_or(fg);
            let painter = ui.painter();

            if matches!(
                self.variant,
                ButtonVariant::Default | ButtonVariant::Destructive | ButtonVariant::Outline
            ) {
                painter.add(tk.shadow_xs().as_shape(rect, radius));
            }
            painter.rect(
                rect,
                radius,
                bg,
                border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c)),
                StrokeKind::Inside,
            );
            if response.has_focus() {
                paint_focus_ring(ui, rect, radius, &tk);
            }

            // Centered content.
            let mut x = rect.center().x - content_w / 2.0;
            let cy = rect.center().y;
            if self.loading {
                egui::Spinner::new().size(icon_size).color(fg).paint_at(
                    ui,
                    egui::Rect::from_center_size(
                        pos2(x + icon_size / 2.0, cy),
                        vec2(icon_size, icon_size),
                    ),
                );
                x += icon_size + gap;
            } else if let Some(icon) = self.icon {
                paint_icon(painter, pos2(x + icon_size / 2.0, cy), icon, icon_size, fg);
                x += icon_size + gap;
            }
            if let Some(g) = label_galley {
                let size = g.size();
                let pos = pos2(x, cy - size.y / 2.0);
                if self.variant == ButtonVariant::Link && response.hovered() {
                    painter.hline(
                        pos.x..=pos.x + size.x,
                        pos.y + size.y - 1.0,
                        Stroke::new(1.0, fg),
                    );
                }
                painter.galley(pos, g, fg);
                x += size.x + gap;
            }
            if let Some(icon) = self.icon_right {
                paint_icon(painter, pos2(x + icon_size / 2.0, cy), icon, icon_size, fg);
            }
        }

        if self.variant == ButtonVariant::Link {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}
