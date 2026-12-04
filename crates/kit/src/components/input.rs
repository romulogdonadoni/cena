//! Input, Textarea, Label and Field — https://ui.shadcn.com/docs/components/input

use egui::{
    Color32, FontId, Frame, Margin, Response, RichText, Shape, Stroke, StrokeKind, TextEdit, Ui,
    Widget, epaint::RectShape, pos2, vec2,
};

use crate::components::{paint_error_ring, paint_focus_ring};
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, text};
use crate::tokens::{Tokens, over};

/// Paints the field frame (background, border, shadow, ring) into the reserved slot.
fn paint_field_frame(
    ui: &Ui,
    slot: egui::layers::ShapeIdx,
    rect: egui::Rect,
    focused: bool,
    invalid: bool,
    tk: &Tokens,
) {
    let radius = tk.radius_md();
    let border = if invalid {
        tk.destructive
    } else if focused {
        tk.ring
    } else {
        over(tk.background, tk.input)
    };
    let shadow = tk.shadow_xs().as_shape(rect, radius);
    let body = RectShape::new(
        rect,
        radius,
        tk.input_background(),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter().set(
        slot,
        Shape::Vec(vec![Shape::Rect(shadow), Shape::Rect(body)]),
    );
    if invalid {
        paint_error_ring(ui, rect, radius, tk);
    } else if focused {
        paint_focus_ring(ui, rect, radius, tk);
    }
}

/// Single-line text field (`h-9`, `input` border, focus ring).
///
/// ```ignore
/// ui.add(Input::new(&mut self.email).placeholder("you@example.com").icon(Icon::Mail));
/// ```
#[must_use = "Use `ui.add(...)`"]
pub struct Input<'a> {
    text: &'a mut String,
    placeholder: String,
    icon: Option<Icon>,
    password: bool,
    width: Option<f32>,
    height: f32,
    invalid: bool,
    id_salt: Option<egui::Id>,
}

impl<'a> Input<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            placeholder: String::new(),
            icon: None,
            password: false,
            width: None,
            height: 36.0,
            invalid: false,
            id_salt: None,
        }
    }

    /// Compact version (`h-8`), for top bars and filters.
    pub fn sm(mut self) -> Self {
        self.height = 32.0;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Icon on the left (e.g. `Icon::Search`).
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Fixed width; by default it takes the available width (`w-full`).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Error state (`aria-invalid`).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(egui::Id::unique(("kit::input", salt)));
        self
    }
}

impl Widget for Input<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let left = if self.icon.is_some() { 36 } else { 12 };
        let pad_y = ((self.height - 20.0) / 2.0).max(2.0) as i8;
        let slot = ui.painter().add(Shape::Noop);

        let mut edit = TextEdit::singleline(self.text)
            .hint_text(RichText::new(self.placeholder).color(tk.muted_foreground))
            // With a custom frame, TextEdit ignores `.margin()`: the margin goes on the frame.
            .frame(Frame::NONE.inner_margin(Margin {
                left,
                right: 12,
                top: pad_y,
                bottom: pad_y,
            }))
            .font(FontId::proportional(14.0))
            .text_color(tk.foreground)
            .desired_width(width)
            .min_size(vec2(width, self.height))
            .align(egui::Align2::LEFT_CENTER)
            .password(self.password);
        if let Some(salt) = self.id_salt {
            edit = edit.id_salt(salt);
        }
        // The theme enforces `interact_size.y` as the TextEdit's minimum height; adjust it for
        // the compact version.
        let previous = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = self.height;
        let response = edit.show(ui).response.response;
        ui.spacing_mut().interact_size.y = previous;

        paint_field_frame(
            ui,
            slot,
            response.rect,
            response.has_focus(),
            self.invalid,
            &tk,
        );
        if let Some(icon) = self.icon {
            paint_icon(
                ui.painter(),
                pos2(response.rect.left() + 20.0, response.rect.center().y),
                icon,
                16.0,
                tk.muted_foreground,
            );
        }
        response
    }
}

/// Multi-line text area (`min-h-16`).
#[must_use = "Use `ui.add(...)`"]
pub struct Textarea<'a> {
    text: &'a mut String,
    placeholder: String,
    rows: usize,
    invalid: bool,
}

impl<'a> Textarea<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            placeholder: String::new(),
            rows: 3,
            invalid: false,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl Widget for Textarea<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let slot = ui.painter().add(Shape::Noop);
        let response = TextEdit::multiline(self.text)
            .hint_text(RichText::new(self.placeholder).color(tk.muted_foreground))
            .frame(Frame::NONE.inner_margin(Margin::symmetric(12, 8)))
            .font(FontId::proportional(14.0))
            .text_color(tk.foreground)
            .desired_width(ui.available_width())
            .desired_rows(self.rows)
            .show(ui)
            .response
            .response;
        paint_field_frame(
            ui,
            slot,
            response.rect,
            response.has_focus(),
            self.invalid,
            &tk,
        );
        response
    }
}

/// `Label`: `text-sm font-medium leading-none`.
pub fn label(ui: &mut Ui, content: impl Into<String>) -> Response {
    let c = t(ui).foreground;
    ui.label(text(content, 14.0, Weight::Medium).color(c))
}

/// Form field: label, control, description and error message.
///
/// ```ignore
/// kit::field(ui, "Email", Some("Used to sign in"), error.as_deref(), |ui| {
///     ui.add(Input::new(&mut email).invalid(error.is_some()));
/// });
/// ```
pub fn field<R>(
    ui: &mut Ui,
    label_text: &str,
    description: Option<&str>,
    error: Option<&str>,
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    let tk = t(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let color = if error.is_some() {
            tk.destructive
        } else {
            tk.foreground
        };
        ui.label(text(label_text, 14.0, Weight::Medium).color(color));
        let inner = control(ui);
        if let Some(error) = error {
            ui.label(text(error, 13.0, Weight::Regular).color(tk.destructive));
        } else if let Some(description) = description {
            ui.label(text(description, 13.0, Weight::Regular).color(tk.muted_foreground));
        }
        inner
    })
    .inner
}

/// Placeholder color (useful for custom widgets).
pub fn placeholder_color(ui: &Ui) -> Color32 {
    t(ui).muted_foreground
}
