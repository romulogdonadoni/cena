//! Slider — https://ui.shadcn.com/docs/components/slider

use std::ops::RangeInclusive;

use egui::{Key, Response, Sense, Stroke, Ui, Widget, WidgetInfo, pos2, vec2};

use crate::components::paint_focus_ring;
use crate::style::t;
use crate::tokens::over;

/// `h-1.5 bg-muted` track, `bg-primary` range, and a `size-4` thumb with a `primary` border.
///
/// ```ignore
/// ui.add(Slider::new(&mut self.volume, 0.0..=100.0).step(1.0));
/// ```
#[must_use = "Use `ui.add(...)`"]
pub struct Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    width: Option<f32>,
    media: bool,
}

impl<'a> Slider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>) -> Self {
        Self {
            value,
            range,
            step: None,
            width: None,
            media: false,
        }
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = Some(step);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Colors for a slider drawn over video or photos: the theme's dark set in both color
    /// modes (see [`crate::media_tokens`]).
    pub fn on_media(mut self) -> Self {
        self.media = true;
        self
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = if self.media {
            crate::style::media_tokens(ui.ctx())
        } else {
            t(ui)
        };
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, mut response) =
            ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
        let (min, max) = (*self.range.start(), *self.range.end());
        let span = (max - min).max(f32::EPSILON);
        let thumb_r = 8.0;
        let track = egui::Rect::from_min_max(
            pos2(rect.left() + thumb_r, rect.center().y - 3.0),
            pos2(rect.right() - thumb_r, rect.center().y + 3.0),
        );

        let snap = |v: f32| {
            let v = v.clamp(min, max);
            match self.step {
                Some(s) if s > 0.0 => (min + ((v - min) / s).round() * s).clamp(min, max),
                _ => v,
            }
        };

        let old = *self.value;
        if let Some(p) = response.interact_pointer_pos() {
            let f = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            *self.value = snap(min + f * span);
        }
        if response.has_focus() {
            let step = self.step.unwrap_or(span / 100.0);
            let delta = ui.input(|i| {
                let mut d = 0.0;
                if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp) {
                    d += step;
                }
                if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown) {
                    d -= step;
                }
                d
            });
            if delta != 0.0 {
                *self.value = snap(*self.value + delta);
            }
        }
        if *self.value != old {
            response.mark_changed();
        }
        let value = *self.value;
        response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), value as f64, ""));

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let f = (value - min) / span;
            let x = track.left() + track.width() * f;
            painter.rect_filled(track, 3.0, over(tk.background, tk.muted));
            let mut range = track;
            range.set_right(x);
            painter.rect_filled(range, 3.0, tk.primary);

            let c = pos2(x, rect.center().y);
            let hovered = response.hovered() || response.dragged() || response.has_focus();
            if hovered {
                // hover:ring-4 ring-ring/50
                painter.circle_filled(c, thumb_r + 4.0, tk.focus_ring());
            }
            painter.add(egui::Shape::circle_filled(
                c + vec2(0.0, 1.0),
                thumb_r,
                egui::Color32::from_black_alpha(25),
            ));
            painter.circle(c, thumb_r, tk.background, Stroke::new(1.0, tk.primary));
            if response.has_focus() && !hovered {
                paint_focus_ring(
                    ui,
                    egui::Rect::from_center_size(c, vec2(16.0, 16.0)),
                    8.0,
                    &tk,
                );
            }
        }
        response
    }
}
