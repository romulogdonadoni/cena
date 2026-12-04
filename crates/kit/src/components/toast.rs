//! Sonner-style toasts — https://ui.shadcn.com/docs/components/sonner
//!
//! ```ignore
//! kit::toast(ctx, Toast::success("Task created").description("Review contract"));
//! // once per frame, at the end of the app's `ui`:
//! kit::show_toasts(ctx);
//! ```

use egui::{Align2, Context, Frame, Id, Margin, Order, Sense, Stroke, pos2, vec2};

use crate::components::button::Button;
use crate::components::data::IconTile;
use crate::icons::{Icon, paint_icon};
use crate::style::tokens;
use crate::text::{Weight, inline_job, text};
use crate::tokens::over;

/// Toast width (Sonner uses 356px; a bit more so the title and action fit in pt-BR).
const WIDTH: f32 = 400.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Default,
    Success,
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug)]
pub struct Toast {
    title: String,
    description: Option<String>,
    kind: ToastKind,
    duration: f64,
    born: Option<f64>,
    id: u64,
    /// (button label, key reported by [`toast_action`]).
    action: Option<(String, String)>,
    /// Replaces the kind's icon; tinted with `primary` on default toasts.
    icon: Option<Icon>,
}

impl Toast {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            kind: ToastKind::Default,
            duration: 4.0,
            born: None,
            id: 0,
            action: None,
            icon: None,
        }
    }

    pub fn success(title: impl Into<String>) -> Self {
        Self::new(title).kind(ToastKind::Success)
    }

    pub fn error(title: impl Into<String>) -> Self {
        Self::new(title).kind(ToastKind::Error)
    }

    pub fn warning(title: impl Into<String>) -> Self {
        Self::new(title).kind(ToastKind::Warning)
    }

    pub fn info(title: impl Into<String>) -> Self {
        Self::new(title).kind(ToastKind::Info)
    }

    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }

    /// Secondary text; `backtick-quoted` spans are rendered in the mono font.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Action button on the right (e.g. "Undo"). Clicking it closes the toast and
    /// makes the click available through [`toast_action`] with the given `key`.
    pub fn action(mut self, label: impl Into<String>, key: impl Into<String>) -> Self {
        self.action = Some((label.into(), key.into()));
        self
    }

    /// Icon on the left (e.g. a message for a chat notification). Default toasts get it
    /// tinted with `primary`; the other kinds keep their color.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Duration in seconds (default 4).
    pub fn duration(mut self, seconds: f64) -> Self {
        self.duration = seconds;
        self
    }
}

#[derive(Clone, Default)]
struct ToastState {
    items: Vec<Toast>,
    next_id: u64,
    enabled: bool,
    initialized: bool,
    /// Clicked actions not yet consumed by [`toast_action`].
    clicked: Vec<String>,
}

fn state_id() -> Id {
    Id::unique("kit::toasts")
}

fn with_state<R>(ctx: &Context, f: impl FnOnce(&mut ToastState) -> R) -> R {
    ctx.data_mut(|d| {
        let s = d.get_temp_mut_or_default::<ToastState>(state_id());
        if !s.initialized {
            s.initialized = true;
            s.enabled = true;
        }
        f(s)
    })
}

/// Queues a notification.
pub fn toast(ctx: &Context, mut toast: Toast) {
    with_state(ctx, |s| {
        if !s.enabled {
            return;
        }
        toast.id = s.next_id;
        s.next_id += 1;
        s.items.push(toast);
        if s.items.len() > 4 {
            s.items.remove(0);
        }
    });
    ctx.request_repaint();
}

/// `true` (once) if the action button with this `key` was clicked.
///
/// ```ignore
/// kit::toast(ctx, Toast::success("Approved").action("Undo", "undo-approval"));
/// if kit::toast_action(ctx, "undo-approval") { /* undo */ }
/// ```
pub fn toast_action(ctx: &Context, key: &str) -> bool {
    with_state(ctx, |s| {
        let before = s.clicked.len();
        s.clicked.retain(|k| k != key);
        s.clicked.len() != before
    })
}

/// Takes the clicked action keys accepted by `filter`, for actions whose keys carry
/// data (e.g. which channel to open).
pub fn take_toast_actions(ctx: &Context, filter: impl Fn(&str) -> bool) -> Vec<String> {
    with_state(ctx, |s| {
        let (taken, kept) = std::mem::take(&mut s.clicked)
            .into_iter()
            .partition(|k| filter(k));
        s.clicked = kept;
        taken
    })
}

/// Turns notifications on/off (turning them off discards the pending ones).
pub fn set_toasts_enabled(ctx: &Context, enabled: bool) {
    with_state(ctx, |s| {
        s.enabled = enabled;
        if !enabled {
            s.items.clear();
        }
    });
}

/// Draws the notifications in the bottom-right corner. Call once per frame.
pub fn show_toasts(ctx: &Context) {
    const FADE: f64 = 0.2;
    let now = ctx.input(|i| i.time);
    let mut items = with_state(ctx, |s| {
        for t in &mut s.items {
            t.born.get_or_insert(now);
        }
        s.items.retain(|t| now - t.born.unwrap_or(now) < t.duration);
        s.items.clone()
    });
    if items.is_empty() {
        return;
    }
    ctx.request_repaint();

    let tk = tokens(ctx);
    let mut dismissed = Vec::new();
    let mut actions = Vec::new();
    egui::Area::new(state_id().with("area"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, vec2(-24.0, -24.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            // Newest at the bottom.
            for toast in items.drain(..) {
                let age = now - toast.born.unwrap_or(now);
                let a_in = (age / FADE).min(1.0) as f32;
                let a_out = ((toast.duration - age) / FADE).min(1.0) as f32;
                let opacity = a_in.min(a_out).clamp(0.0, 1.0);
                let accent = match toast.kind {
                    ToastKind::Default => toast.icon.map(|icon| (icon, tk.primary)),
                    ToastKind::Success => Some((Icon::CircleCheck, tk.success)),
                    ToastKind::Error => Some((Icon::CircleAlert, tk.destructive)),
                    ToastKind::Warning => Some((Icon::TriangleAlert, tk.warning)),
                    ToastKind::Info => Some((Icon::Info, tk.info)),
                }
                .map(|(icon, color)| (toast.icon.unwrap_or(icon), color));
                ui.scope(|ui| {
                    ui.set_opacity(opacity);
                    // Entrance sliding up from below (translate-y).
                    ui.add_space((1.0 - a_in) * 12.0);
                    let r = Frame::new()
                        .fill(tk.popover)
                        .stroke(Stroke::new(1.0, over(tk.popover, tk.border)))
                        .corner_radius(tk.radius_lg())
                        .shadow(tk.shadow_lg())
                        .inner_margin(Margin {
                            left: 14,
                            right: 32,
                            top: 14,
                            bottom: 14,
                        })
                        .show(ui, |ui| {
                            ui.set_width(WIDTH - 46.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                if let Some((icon, color)) = accent {
                                    ui.add(IconTile::new(icon).tint(color).size(28.0));
                                }
                                let action_w = toast.action.as_ref().map_or(0.0, |(label, _)| {
                                    crate::text::galley(
                                        ui.painter(),
                                        label.clone(),
                                        13.0,
                                        Weight::Medium,
                                        egui::Color32::PLACEHOLDER,
                                    )
                                    .size()
                                    .x + 20.0
                                        + 4.0
                                });
                                ui.vertical(|ui| {
                                    ui.set_width((ui.available_width() - action_w).max(80.0));
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        text(&toast.title, 14.0, Weight::Medium)
                                            .color(tk.popover_foreground),
                                    );
                                    if let Some(d) = &toast.description {
                                        let mut job = inline_job(
                                            d,
                                            13.0,
                                            Weight::Regular,
                                            tk.muted_foreground,
                                            tk.muted_foreground,
                                        );
                                        job.wrap.max_width = ui.available_width();
                                        ui.label(job);
                                    }
                                });
                                if let Some((label, key)) = &toast.action
                                    && ui.add(Button::new(label.clone()).link().xs()).clicked()
                                {
                                    actions.push(key.clone());
                                    dismissed.push(toast.id);
                                }
                            });
                        })
                        .response;
                    // Close button in the top-right corner.
                    let close = egui::Rect::from_center_size(
                        pos2(r.rect.right() - 16.0, r.rect.top() + 16.0),
                        vec2(20.0, 20.0),
                    );
                    let resp = ui.interact(close, state_id().with(toast.id), Sense::click());
                    let c = if resp.hovered() {
                        tk.foreground
                    } else {
                        tk.muted_foreground.gamma_multiply(0.8)
                    };
                    paint_icon(ui.painter(), close.center(), Icon::X, 14.0, c);
                    if resp.clicked() {
                        dismissed.push(toast.id);
                    }
                });
            }
        });
    if !dismissed.is_empty() || !actions.is_empty() {
        with_state(ctx, |s| {
            s.items.retain(|t| !dismissed.contains(&t.id));
            s.clicked.extend(actions);
        });
    }
}
