//! View toolbar — the thin bar at the top of a view, as in Unity's Scene view: compact icon buttons in groups,
//! toggles filled with the primary color while on, and a caret (▾) next to the buttons that have settings.
//!
//! ```ignore
//! kit::toolbar(ui, |ui| {
//!     let snap = ToolButton::new(Icon::Magnet).on(snap_on).split().open(snap_open).show(ui);
//!     if snap.button.tooltip("Snap").clicked() { snap_on = !snap_on; }
//!     if snap.caret.is_some_and(|c| c.tooltip("Ajustes do snap").clicked()) { snap_open = !snap_open; }
//!     Popover::new("snap", snap.rect).show(ui.ctx(), &mut snap_open, |ui| { /* settings */ });
//!     kit::toolbar_separator(ui);
//!     let map = ToolButton::new(Icon::Layers).label("Final").menu().show(ui);
//!     DropdownMenu::new(&map.button).show(|ui| { /* items */ });
//! });
//! ```

use egui::{
    Align, Color32, CornerRadius, InnerResponse, Layout, Popup, Rect, Response, Role, Sense,
    Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::{Tokens, mix};

/// Height of the bar, its bottom border included (the buttons sit 4 points from both edges).
pub const TOOLBAR_HEIGHT: f32 = 33.0;
/// Height of its buttons.
const BUTTON_H: f32 = 24.0;
/// Width of an icon-only button (or of its icon part).
const ICON_W: f32 = 26.0;
/// Width of the caret part of a split button.
const CARET_W: f32 = 15.0;
const ICON_SIZE: f32 = 14.0;
const CARET_SIZE: f32 = 12.0;

/// The bar: a strip the width of `ui` in the card color with a border below, its contents laid out from the left
/// and centered on its height. Put a group on the right with `ui.with_layout(Layout::right_to_left(…))`.
pub fn toolbar<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let tk = t(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), TOOLBAR_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, tk.card);
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, tk.border),
    );
    let inner = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top()),
        pos2(rect.right() - 6.0, rect.bottom() - 1.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing = vec2(4.0, 0.0);
    InnerResponse::new(add_contents(&mut child), response)
}

/// A thin divider between two groups of buttons.
pub fn toolbar_separator(ui: &mut Ui) {
    let tk = t(ui);
    ui.add_space(3.0);
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 16.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, tk.border);
    ui.add_space(3.0);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Caret {
    None,
    /// A part of its own, next to the icon: the icon toggles, the caret opens the settings.
    Split,
    /// The whole button opens a menu; the caret only shows that it does.
    Menu,
}

/// A button of the toolbar: an icon (and optional text), shown "on" while `on(true)`.
#[must_use = "Call `.show(ui)`"]
pub struct ToolButton {
    icon: Icon,
    label: Option<String>,
    on: bool,
    caret: Caret,
    open: bool,
}

/// What [`ToolButton::show`] returns.
pub struct ToolButtonResponse {
    /// The icon part (the whole button for one without a split caret).
    pub button: Response,
    /// The caret part of a split button.
    pub caret: Option<Response>,
    /// The whole button, to anchor its settings below it.
    pub rect: Rect,
}

impl ToolButton {
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            label: None,
            on: false,
            caret: Caret::None,
            open: false,
        }
    }

    /// Text after the icon (e.g. the current choice of a menu button).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A toggle's state: filled with the primary color while on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Adds a caret part that opens the button's settings ([`ToolButtonResponse::caret`]).
    pub fn split(mut self) -> Self {
        self.caret = Caret::Split;
        self
    }

    /// The whole button opens a menu (a caret shows it does): give `button` to a `DropdownMenu`.
    pub fn menu(mut self) -> Self {
        self.caret = Caret::Menu;
        self
    }

    /// The button's settings are showing (its caret part, or the whole menu button, looks pressed).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn show(self, ui: &mut Ui) -> ToolButtonResponse {
        let tk = t(ui);
        let label = self.label.as_ref().map(|l| {
            galley(ui.painter(), l.clone(), 13.0, Weight::Medium, Color32::PLACEHOLDER)
        });
        let mut main_w = match &label {
            // padding, icon, gap, text, padding
            Some(g) => 8.0 + ICON_SIZE + 6.0 + g.size().x + 8.0,
            None => ICON_W,
        };
        if self.caret == Caret::Menu {
            main_w += CARET_SIZE + if label.is_some() { 2.0 } else { 0.0 };
        }
        let caret_w = if self.caret == Caret::Split { CARET_W } else { 0.0 };
        let (rect, alloc) = ui.allocate_exact_size(vec2(main_w + caret_w, BUTTON_H), Sense::hover());
        let main_rect = Rect::from_min_size(rect.min, vec2(main_w, BUTTON_H));
        let caret_rect = Rect::from_min_max(pos2(main_rect.right(), rect.top()), rect.max);

        let button = ui.interact(main_rect, alloc.id.with("button"), Sense::click());
        let caret = (self.caret == Caret::Split)
            .then(|| ui.interact(caret_rect, alloc.id.with("caret"), Sense::click()));
        let enabled = ui.is_enabled();
        let text = self.label.clone().unwrap_or_default();
        let on = self.on;
        button.widget_info(|| match self.caret {
            Caret::Menu => WidgetInfo::labeled(Role::Button, enabled, &text),
            _ => WidgetInfo::selected(Role::Button, enabled, on, &text),
        });
        if let Some(c) = &caret {
            c.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, ""));
        }
        // a menu button shows pressed while its menu is open
        let menu_open = self.caret == Caret::Menu
            && Popup::is_id_open(ui.ctx(), Popup::default_response_id(&button));

        if ui.is_rect_visible(rect) {
            let radius = tk.radius_sm().min(BUTTON_H / 2.0);
            let r = radius.round() as u8;
            let painter = ui.painter();
            let main_corners = if caret.is_some() {
                CornerRadius { nw: r, sw: r, ne: 0, se: 0 }
            } else {
                CornerRadius::same(r)
            };
            let hover = |resp: &Response, pressed: bool| {
                let target = enabled && (resp.hovered() || pressed);
                ui.ctx().animate_bool_with_time(resp.id.with("hover"), target, 0.1)
            };
            let (bg, fg) = colors(&tk, self.on, hover(&button, menu_open || (self.open && caret.is_none())));
            painter.rect_filled(main_rect, main_corners, bg);
            let fg = if enabled { fg } else { fg.gamma_multiply(0.45) };
            let cy = main_rect.center().y;
            let mut x = main_rect.left();
            match &label {
                Some(g) => {
                    paint_icon(painter, pos2(x + 8.0 + ICON_SIZE / 2.0, cy), self.icon, ICON_SIZE, fg);
                    x += 8.0 + ICON_SIZE + 6.0;
                    painter.galley(pos2(x, cy - g.size().y / 2.0), g.clone(), fg);
                    x += g.size().x + 2.0;
                }
                None => {
                    let icon_x = if self.caret == Caret::Menu { x + ICON_W / 2.0 - 1.0 } else { main_rect.center().x };
                    paint_icon(painter, pos2(icon_x, cy), self.icon, ICON_SIZE, fg);
                    x += ICON_W - 4.0;
                }
            }
            if self.caret == Caret::Menu {
                paint_icon(painter, pos2(x + CARET_SIZE / 2.0, cy), Icon::ChevronDown, CARET_SIZE, caret_color(&tk, self.on, fg));
            }
            if let Some(c) = &caret {
                let (bg, fg) = colors(&tk, self.on, hover(c, self.open));
                let fg = if enabled { fg } else { fg.gamma_multiply(0.45) };
                painter.rect_filled(caret_rect, CornerRadius { nw: 0, sw: 0, ne: r, se: r }, bg);
                // the seam between the two parts
                painter.vline(caret_rect.left() + 0.5, caret_rect.y_range().shrink(4.0), Stroke::new(1.0, seam(&tk, self.on)));
                paint_icon(painter, caret_rect.center(), Icon::ChevronDown, CARET_SIZE, caret_color(&tk, self.on, fg));
            }
            for resp in std::iter::once(&button).chain(caret.as_ref()) {
                if resp.has_focus() {
                    paint_focus_ring(ui, resp.rect, radius, &tk);
                }
            }
        }
        ToolButtonResponse { button, caret, rect }
    }
}

/// Background and icon color of a part, by its state and its hover amount `h` ∈ [0, 1].
fn colors(tk: &Tokens, on: bool, h: f32) -> (Color32, Color32) {
    if on {
        let hover = mix(tk.primary, tk.background, 0.12);
        (mix(tk.primary, hover, h), tk.primary_foreground)
    } else {
        let base = mix(tk.card, tk.foreground, if tk.dark { 0.08 } else { 0.05 });
        let hover = mix(tk.card, tk.foreground, if tk.dark { 0.16 } else { 0.11 });
        (mix(base, hover, h), tk.foreground)
    }
}

/// The caret is quieter than the icon while off.
fn caret_color(tk: &Tokens, on: bool, fg: Color32) -> Color32 {
    if on { fg } else { mix(fg, tk.card, 0.35) }
}

/// The line between the icon part and the caret part.
fn seam(tk: &Tokens, on: bool) -> Color32 {
    if on {
        mix(tk.primary, tk.primary_foreground, 0.35)
    } else {
        mix(tk.card, tk.foreground, if tk.dark { 0.22 } else { 0.16 })
    }
}
