//! Tabs (TabsList + TabsTrigger) — https://ui.shadcn.com/docs/components/tabs

use egui::{
    Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, pos2, vec2,
};

use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::over;

/// Tab list with the active indicator sliding between tabs.
///
/// ```ignore
/// ui.add(Tabs::new(&mut self.tab).tab(Section::Account, "Account").tab(Section::Password, "Password"));
/// ```
#[must_use = "Use `ui.add(...)`"]
pub struct Tabs<'a, T> {
    value: &'a mut T,
    tabs: Vec<Tab<T>>,
    full_width: bool,
    compact: bool,
}

struct Tab<T> {
    value: T,
    label: String,
    icon: Option<Icon>,
    count: Option<String>,
}

impl<'a, T: PartialEq + Clone> Tabs<'a, T> {
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            tabs: Vec::new(),
            full_width: false,
            compact: false,
        }
    }

    pub fn tab(mut self, value: T, label: impl Into<String>) -> Self {
        self.tabs.push(Tab {
            value,
            label: label.into(),
            icon: None,
            count: None,
        });
        self
    }

    pub fn tab_icon(mut self, value: T, icon: Icon, label: impl Into<String>) -> Self {
        self.tabs.push(Tab {
            value,
            label: label.into(),
            icon: Some(icon),
            count: None,
        });
        self
    }

    /// Tab with a muted counter after the label ("All 78").
    pub fn tab_count(mut self, value: T, label: impl Into<String>, count: impl ToString) -> Self {
        self.tabs.push(Tab {
            value,
            label: label.into(),
            icon: None,
            count: Some(count.to_string()),
        });
        self
    }

    /// Dense version: height 30 and 13pt text (for filter bars).
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Equal-width tabs spanning the full row.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }
}

impl<T: PartialEq + Clone> Widget for Tabs<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let pad = 3.0;
        let (height, font, pad_x) = if self.compact {
            (30.0, 13.0, 10.0)
        } else {
            (36.0, 14.0, 12.0)
        };
        let icon_w = 16.0 + 6.0;
        let count_gap = 6.0;

        let galleys: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| {
                galley(
                    ui.painter(),
                    tab.label.clone(),
                    font,
                    Weight::Medium,
                    Color32::PLACEHOLDER,
                )
            })
            .collect();
        let counts: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| {
                tab.count.as_ref().map(|c| {
                    galley(
                        ui.painter(),
                        c.clone(),
                        font - 1.0,
                        Weight::Regular,
                        Color32::PLACEHOLDER,
                    )
                })
            })
            .collect();
        let content_w: Vec<f32> = galleys
            .iter()
            .zip(&counts)
            .zip(&self.tabs)
            .map(|((g, c), tab)| {
                g.size().x
                    + if tab.icon.is_some() { icon_w } else { 0.0 }
                    + c.as_ref().map_or(0.0, |c| count_gap + c.size().x)
            })
            .collect();
        let natural: Vec<f32> = content_w.iter().map(|w| w + pad_x * 2.0).collect();
        let natural_total: f32 = natural.iter().sum::<f32>() + pad * 2.0;
        let width = if self.full_width {
            ui.available_width()
        } else {
            natural_total
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());

        // Trigger rects.
        let inner = rect.shrink(pad);
        let mut triggers = Vec::with_capacity(self.tabs.len());
        let mut x = inner.left();
        let n = self.tabs.len().max(1) as f32;
        for w in &natural {
            let w = if self.full_width {
                inner.width() / n
            } else {
                *w
            };
            triggers.push(Rect::from_min_size(
                pos2(x, inner.top()),
                vec2(w, inner.height()),
            ));
            x += w;
        }

        let active = self.tabs.iter().position(|tab| tab.value == *self.value);
        let mut clicked = None;
        let mut focused_rect = None;
        for (i, r) in triggers.iter().enumerate() {
            let resp = ui.interact(*r, response.id.with(i), Sense::click());
            resp.widget_info(|| {
                WidgetInfo::selected(
                    Role::Tab,
                    ui.is_enabled(),
                    Some(i) == active,
                    &self.tabs[i].label,
                )
            });
            if resp.clicked() && Some(i) != active {
                clicked = Some(i);
            }
            if resp.has_focus() {
                focused_rect = Some(*r);
            }
        }
        let active = clicked.or(active);
        if let Some(i) = clicked {
            *self.value = self.tabs[i].value.clone();
            response.mark_changed();
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(rect, tk.radius_lg(), tk.muted);

            if let Some(i) = active {
                // Animated indicator.
                let target = triggers[i];
                let ax =
                    ui.ctx()
                        .animate_value_with_time(response.id.with("x"), target.left(), 0.15);
                let aw =
                    ui.ctx()
                        .animate_value_with_time(response.id.with("w"), target.width(), 0.15);
                let pill = Rect::from_min_size(pos2(ax, target.top()), vec2(aw, target.height()));
                let fill = if tk.dark {
                    over(tk.muted, tk.input.gamma_multiply(0.3))
                } else {
                    tk.background
                };
                let stroke = if tk.dark {
                    Stroke::new(1.0, over(tk.muted, tk.input))
                } else {
                    Stroke::NONE
                };
                painter.add(tk.shadow_sm().as_shape(pill, tk.radius_md()));
                painter.rect(pill, tk.radius_md(), fill, stroke, StrokeKind::Inside);
            }

            let count_color = over(tk.muted, tk.muted_foreground.gamma_multiply(0.7));
            for (i, (((g, c), r), tab)) in galleys
                .into_iter()
                .zip(counts)
                .zip(&triggers)
                .zip(&self.tabs)
                .enumerate()
            {
                let color = if Some(i) == active {
                    tk.foreground
                } else {
                    tk.muted_foreground
                };
                let mut cx = r.center().x - content_w[i] / 2.0;
                if let Some(icon) = tab.icon {
                    paint_icon(painter, pos2(cx + 8.0, r.center().y), icon, 16.0, color);
                    cx += icon_w;
                }
                let label_w = g.size().x;
                painter.galley(pos2(cx, r.center().y - g.size().y / 2.0), g, color);
                if let Some(c) = c {
                    cx += label_w + count_gap;
                    painter.galley(pos2(cx, r.center().y - c.size().y / 2.0), c, count_color);
                }
            }
            if let Some(r) = focused_rect {
                paint_focus_ring(ui, r, tk.radius_md(), &tk);
            }
        }
        response
    }
}
