//! Select — https://ui.shadcn.com/docs/components/select

use egui::{
    Color32, Popup, RectAlign, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo,
    pos2, vec2,
};

use crate::components::menu::{MenuItem, menu_item};
use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::over;

/// Select with an input-style trigger and a popover list with a check mark.
///
/// ```ignore
/// ui.add(Select::new("theme", &mut self.theme).option(Theme::Light, "Light").option(Theme::Dark, "Dark"));
/// ```
#[must_use = "Use `ui.add(...)`"]
pub struct Select<'a, T> {
    id_salt: String,
    value: &'a mut T,
    options: Vec<(T, String)>,
    width: Option<f32>,
    placeholder: String,
    icon: Option<Icon>,
    height: f32,
}

impl<'a, T: PartialEq + Clone> Select<'a, T> {
    pub fn new(id_salt: impl Into<String>, value: &'a mut T) -> Self {
        Self {
            id_salt: id_salt.into(),
            value,
            options: Vec::new(),
            width: None,
            placeholder: "Selecione…".to_owned(),
            icon: None,
            height: 36.0,
        }
    }

    /// Compact version (`h-8`).
    pub fn sm(mut self) -> Self {
        self.height = 32.0;
        self
    }

    pub fn option(mut self, value: T, label: impl Into<String>) -> Self {
        self.options.push((value, label.into()));
        self
    }

    pub fn options(mut self, options: impl IntoIterator<Item = (T, String)>) -> Self {
        self.options.extend(options);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Icon to the left of the value in the trigger.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl<T: PartialEq + Clone> Widget for Select<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let selected_label = self
            .options
            .iter()
            .find(|(v, _)| v == self.value)
            .map(|(_, l)| l.clone());
        let has_value = selected_label.is_some();
        let shown = selected_label.unwrap_or_else(|| self.placeholder.clone());

        let icon_w = if self.icon.is_some() { 24.0 } else { 0.0 };
        let widest = self
            .options
            .iter()
            .map(|(_, l)| {
                galley(
                    ui.painter(),
                    l.clone(),
                    14.0,
                    Weight::Regular,
                    Color32::PLACEHOLDER,
                )
                .size()
                .x
            })
            .fold(0.0, f32::max);
        let width = self
            .width
            .unwrap_or(12.0 + icon_w + widest + 8.0 + 16.0 + 12.0);

        let id = ui.make_persistent_id(&self.id_salt);
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, self.height), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), &shown));

        let popup_id = id.with("popup");
        let open = Popup::is_id_open(ui.ctx(), popup_id);

        if ui.is_rect_visible(rect) {
            let radius = tk.radius_md();
            let painter = ui.painter();
            painter.add(tk.shadow_xs().as_shape(rect, radius));
            let border = if open {
                tk.ring
            } else {
                over(tk.background, tk.input)
            };
            painter.rect(
                rect,
                radius,
                tk.input_background(),
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            let mut x = rect.left() + 12.0;
            if let Some(icon) = self.icon {
                paint_icon(
                    painter,
                    pos2(x + 8.0, rect.center().y),
                    icon,
                    16.0,
                    tk.muted_foreground,
                );
                x += icon_w;
            }
            let g = galley(painter, shown, 14.0, Weight::Regular, Color32::PLACEHOLDER);
            let color = if has_value {
                tk.foreground
            } else {
                tk.muted_foreground
            };
            painter.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color);
            paint_icon(
                painter,
                pos2(rect.right() - 20.0, rect.center().y),
                Icon::ChevronDown,
                16.0,
                tk.muted_foreground.gamma_multiply(0.8),
            );
            if open || response.has_focus() {
                paint_focus_ring(ui, rect, radius, &tk);
            }
        }

        let mut chosen = None;
        Popup::from_toggle_button_response(&response)
            .id(popup_id)
            .width(width)
            .gap(4.0)
            .align(RectAlign::BOTTOM_START)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.set_min_width(width - 8.0);
                for (i, (value, label)) in self.options.iter().enumerate() {
                    let item = MenuItem::new(label.clone()).checked(value == self.value);
                    if menu_item(ui, item).clicked() {
                        chosen = Some(i);
                    }
                }
            });

        if let Some(i) = chosen
            && self.options[i].0 != *self.value
        {
            *self.value = self.options[i].0.clone();
            response.mark_changed();
        }
        response
    }
}
