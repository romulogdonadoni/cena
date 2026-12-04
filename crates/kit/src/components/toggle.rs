//! Checkbox, Switch and Radio — https://ui.shadcn.com/docs/components/checkbox

use egui::{
    Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, pos2, vec2,
};

use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley_wrapped};
use crate::tokens::{Tokens, over};

/// Control (box/track) + optional label and description on the right.
/// Returns the control's rect and the response for the whole (clickable) area.
fn labeled_control(
    ui: &mut Ui,
    control: egui::Vec2,
    label: Option<&str>,
    description: Option<&str>,
) -> (Rect, Response) {
    let tk = t(ui);
    let gap = 8.0;
    // Wrap at the width left after the control, so a long description never widens
    // its container (a Sheet would otherwise grow past its width).
    let wrap = (ui.available_width() - control.x - gap).max(80.0);
    let text = |s: &str, size, weight| {
        galley_wrapped(ui.painter(), s, size, weight, Color32::PLACEHOLDER, wrap)
    };
    let label_g = label.map(|l| text(l, 14.0, Weight::Medium));
    let desc_g = description.map(|d| text(d, 13.0, Weight::Regular));

    let text_w = label_g
        .as_ref()
        .map_or(0.0, |g| g.size().x)
        .max(desc_g.as_ref().map_or(0.0, |g| g.size().x));
    let text_h = label_g.as_ref().map_or(0.0, |g| g.size().y)
        + desc_g.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let width = control.x + if text_w > 0.0 { gap + text_w } else { 0.0 };
    let height = control.y.max(text_h);

    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let first_line_h = label_g.as_ref().map_or(control.y, |g| g.size().y);
    let control_rect = Rect::from_min_size(
        pos2(
            rect.left(),
            rect.top() + (first_line_h - control.y).max(0.0) / 2.0,
        ),
        control,
    );

    if ui.is_rect_visible(rect) {
        let x = control_rect.right() + gap;
        let mut y = rect.top();
        if let Some(g) = label_g {
            let h = g.size().y;
            ui.painter().galley(pos2(x, y), g, tk.foreground);
            y += h + 2.0;
        }
        if let Some(g) = desc_g {
            ui.painter().galley(pos2(x, y), g, tk.muted_foreground);
        }
    }
    (control_rect, response)
}

/// 16×16 checkbox with `rounded-[4px]`.
#[must_use = "Use `ui.add(...)`"]
pub struct Checkbox<'a> {
    checked: &'a mut bool,
    label: Option<String>,
    description: Option<String>,
}

impl<'a> Checkbox<'a> {
    pub fn new(checked: &'a mut bool) -> Self {
        Self {
            checked,
            label: None,
            description: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let (rect, mut response) = labeled_control(
            ui,
            vec2(16.0, 16.0),
            self.label.as_deref(),
            self.description.as_deref(),
        );
        if response.clicked() {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        let checked = *self.checked;
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::CheckBox,
                ui.is_enabled(),
                checked,
                self.label.as_deref().unwrap_or(""),
            )
        });

        if ui.is_rect_visible(rect) {
            let radius = 4.0;
            let painter = ui.painter();
            painter.add(tk.shadow_xs().as_shape(rect, radius));
            if checked {
                painter.rect(
                    rect,
                    radius,
                    tk.primary,
                    Stroke::new(1.0, tk.primary),
                    StrokeKind::Inside,
                );
                paint_icon(
                    painter,
                    rect.center(),
                    Icon::Check,
                    14.0,
                    tk.primary_foreground,
                );
            } else {
                painter.rect(
                    rect,
                    radius,
                    tk.input_background(),
                    Stroke::new(1.0, over(tk.background, tk.input)),
                    StrokeKind::Inside,
                );
            }
            if response.has_focus() {
                paint_focus_ring(ui, rect, radius, &tk);
            }
        }
        response
    }
}

/// Switch 32×18 (`h-[1.15rem] w-8`).
#[must_use = "Use `ui.add(...)`"]
pub struct Switch<'a> {
    on: &'a mut bool,
    label: Option<String>,
    description: Option<String>,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool) -> Self {
        Self {
            on,
            label: None,
            description: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

fn switch_colors(tk: &Tokens, on: f32) -> (Color32, Color32) {
    let off_track = over(
        tk.background,
        if tk.dark {
            tk.input.gamma_multiply(0.8)
        } else {
            tk.input
        },
    );
    let track = crate::tokens::mix(off_track, tk.primary, on);
    let thumb_off = if tk.dark {
        tk.foreground
    } else {
        tk.background
    };
    let thumb_on = if tk.dark {
        tk.primary_foreground
    } else {
        tk.background
    };
    (track, crate::tokens::mix(thumb_off, thumb_on, on))
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let (rect, mut response) = labeled_control(
            ui,
            vec2(32.0, 18.0),
            self.label.as_deref(),
            self.description.as_deref(),
        );
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let on = *self.on;
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::Switch,
                ui.is_enabled(),
                on,
                self.label.as_deref().unwrap_or(""),
            )
        });

        if ui.is_rect_visible(rect) {
            let a = ui.ctx().animate_bool_responsive(response.id, on);
            let (track, thumb) = switch_colors(&tk, a);
            let radius = rect.height() / 2.0;
            let painter = ui.painter();
            painter.add(tk.shadow_xs().as_shape(rect, radius));
            painter.rect_filled(rect, radius, track);
            let x = egui::lerp((rect.left() + 9.0)..=(rect.right() - 9.0), a);
            painter.circle_filled(pos2(x, rect.center().y), 8.0, thumb);
            if response.has_focus() {
                paint_focus_ring(ui, rect, radius, &tk);
            }
        }
        response
    }
}

/// An item in a radio group. Returns the response; `changed()` when it became the selected one.
pub fn radio<T: PartialEq + Clone>(
    ui: &mut Ui,
    current: &mut T,
    value: T,
    label: &str,
) -> Response {
    let tk = t(ui);
    let (rect, mut response) = labeled_control(ui, vec2(16.0, 16.0), Some(label), None);
    let selected = *current == value;
    if response.clicked() && !selected {
        *current = value;
        response.mark_changed();
    }
    let selected = response.changed() || selected;
    response
        .widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, label));

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let c = rect.center();
        painter.add(tk.shadow_xs().as_shape(rect, 8.0));
        painter.circle(
            c,
            7.5,
            tk.input_background(),
            Stroke::new(
                1.0,
                if selected {
                    tk.primary
                } else {
                    over(tk.background, tk.input)
                },
            ),
        );
        if selected {
            painter.circle_filled(c, 4.0, tk.primary);
        }
        if response.has_focus() {
            paint_focus_ring(ui, rect, 8.0, &tk);
        }
    }
    response
}

/// Radio group laid out in a column. Returns `true` if the selection changed.
pub fn radio_group<T: PartialEq + Clone>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        for (value, label) in options {
            changed |= radio(ui, current, value.clone(), label).changed();
        }
    });
    changed
}
