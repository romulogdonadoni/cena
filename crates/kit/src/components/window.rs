//! Custom window chrome (custom title bar) for windows without the system decorations.
//!
//! ```ignore
//! // main.rs: remove the system frame (egui keeps the Windows shadow and snapping)
//! ViewportBuilder::default().with_decorations(false)
//!
//! // top of the screen: the whole bar drags the window; widgets on top of it stay clickable
//! let bar = ui.interact(bar_rect, egui::Id::unique("titlebar"), Sense::click_and_drag());
//! kit::window_drag_area(ui, &bar);
//! /* … bar contents … */
//! kit::window_controls(ui); // minimize · maximize · close, at the end of the bar
//!
//! // at the end of the frame
//! kit::window_resize_handles(ctx);
//! ```

use egui::{
    Area, Color32, Context, CursorIcon, Id, Order, PointerButton, Rect, Response, Role, Sense, Ui,
    ViewportCommand, WidgetInfo, pos2, vec2, viewport::ResizeDirection,
};

use crate::icons::{Icon, paint_icon};
use crate::style::t;

/// Side length of each window button (square, like a `ghost` icon button).
const BUTTON: f32 = 28.0;
/// Gap between the buttons.
const BUTTON_GAP: f32 = 2.0;
/// Width taken up by the window buttons.
pub const WINDOW_CONTROLS_WIDTH: f32 = BUTTON * 3.0 + BUTTON_GAP * 2.0;

/// Thickness of the resize strip along the edges.
const EDGE: f32 = 5.0;
/// Size of the corner area (resizes on both axes).
const CORNER: f32 = 14.0;

/// Is the window maximized?
pub fn is_maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn toggle_maximized(ctx: &Context) {
    let maximized = is_maximized(ctx);
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
}

/// Turns `response` into a window drag area: dragging moves, double-click maximizes/restores.
///
/// Register the area (`ui.interact(…, Sense::click_and_drag())`) **before** the widgets that sit
/// on top of it: in egui, the widget registered later gets click priority.
pub fn window_drag_area(ui: &Ui, response: &Response) {
    if response.double_clicked() {
        toggle_maximized(ui.ctx());
    } else if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Caption {
    Minimize,
    Maximize,
    Close,
}

/// Minimize, maximize/restore and close buttons, for the end (right side) of the title bar.
/// Plain: gray icons with no background; on hover they get the `accent` background
/// (close turns red). Takes up [`WINDOW_CONTROLS_WIDTH`] × 28 pt.
pub fn window_controls(ui: &mut Ui) -> Response {
    let tk = t(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(WINDOW_CONTROLS_WIDTH, BUTTON), Sense::hover());
    let ctx = ui.ctx().clone();
    let maximized = is_maximized(&ctx);
    let buttons = [
        (Caption::Minimize, Icon::Minus, "Minimizar"),
        if maximized {
            (Caption::Maximize, Icon::Copy, "Restaurar")
        } else {
            (Caption::Maximize, Icon::Square, "Maximizar")
        },
        (Caption::Close, Icon::X, "Fechar"),
    ];
    for (i, (kind, icon, label)) in buttons.into_iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(rect.left() + i as f32 * (BUTTON + BUTTON_GAP), rect.top()),
            vec2(BUTTON, BUTTON),
        );
        let resp = ui.interact(r, response.id.with(i), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let active = resp.hovered() || resp.is_pointer_button_down_on();
        let (bg, fg) = match (kind, active) {
            (Caption::Close, true) => (tk.destructive.gamma_multiply(0.14), tk.destructive),
            (_, true) => (tk.accent, tk.accent_foreground),
            (_, false) => (Color32::TRANSPARENT, tk.muted_foreground),
        };
        let painter = ui.painter();
        painter.rect_filled(r, tk.radius_md(), bg);
        // The maximize square is drawn smaller, to match the visual weight of the dash and the X.
        let size = if kind == Caption::Maximize {
            13.0
        } else {
            16.0
        };
        paint_icon(painter, r.center(), icon, size, fg);
        if resp.clicked() {
            let cmd = match kind {
                Caption::Minimize => ViewportCommand::Minimized(true),
                Caption::Maximize => ViewportCommand::Maximized(!maximized),
                Caption::Close => ViewportCommand::Close,
            };
            ctx.send_viewport_cmd(cmd);
        }
    }
    response
}

/// At startup, fixes a window that opened smaller than `min` by resetting it to `default`.
///
/// eframe saves the window size even while minimized and, without the system frame, a
/// minimized window on Windows measures 160×28: the app would reopen tiny. Call it every frame;
/// it only acts during the first frames, so it doesn't fight the user afterwards.
pub fn window_fix_restored_size(ctx: &Context, min: egui::Vec2, default: egui::Vec2) {
    if ctx.cumulative_pass_nr() > 10 {
        return;
    }
    let (minimized, inner) = ctx.input(|i| {
        let v = i.viewport();
        (v.minimized.unwrap_or(false), v.inner_rect)
    });
    if minimized {
        return;
    }
    if let Some(inner) = inner
        && (inner.width() + 1.0 < min.x || inner.height() + 1.0 < min.y)
    {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(default.max(min)));
    }
}

/// Resize strips along the edges and corners of an undecorated window.
/// Call once per frame, after the rest of the UI. Does nothing while the window is
/// maximized or fullscreen.
pub fn window_resize_handles(ctx: &Context) {
    let (maximized, fullscreen) = ctx.input(|i| {
        let v = i.viewport();
        (v.maximized.unwrap_or(false), v.fullscreen.unwrap_or(false))
    });
    if maximized || fullscreen {
        return;
    }
    let screen = ctx.content_rect();
    let (l, r, t, b) = (screen.left(), screen.right(), screen.top(), screen.bottom());
    let zones = [
        (
            Rect::from_min_max(pos2(l, t), pos2(l + CORNER, t + EDGE)),
            ResizeDirection::NorthWest,
        ),
        (
            Rect::from_min_max(pos2(l, t), pos2(l + EDGE, t + CORNER)),
            ResizeDirection::NorthWest,
        ),
        (
            Rect::from_min_max(pos2(r - CORNER, t), pos2(r, t + EDGE)),
            ResizeDirection::NorthEast,
        ),
        (
            Rect::from_min_max(pos2(r - EDGE, t), pos2(r, t + CORNER)),
            ResizeDirection::NorthEast,
        ),
        (
            Rect::from_min_max(pos2(l, b - EDGE), pos2(l + CORNER, b)),
            ResizeDirection::SouthWest,
        ),
        (
            Rect::from_min_max(pos2(l, b - CORNER), pos2(l + EDGE, b)),
            ResizeDirection::SouthWest,
        ),
        (
            Rect::from_min_max(pos2(r - CORNER, b - EDGE), pos2(r, b)),
            ResizeDirection::SouthEast,
        ),
        (
            Rect::from_min_max(pos2(r - EDGE, b - CORNER), pos2(r, b)),
            ResizeDirection::SouthEast,
        ),
        (
            Rect::from_min_max(pos2(l + CORNER, t), pos2(r - CORNER, t + EDGE)),
            ResizeDirection::North,
        ),
        (
            Rect::from_min_max(pos2(l + CORNER, b - EDGE), pos2(r - CORNER, b)),
            ResizeDirection::South,
        ),
        (
            Rect::from_min_max(pos2(l, t + CORNER), pos2(l + EDGE, b - CORNER)),
            ResizeDirection::West,
        ),
        (
            Rect::from_min_max(pos2(r - EDGE, t + CORNER), pos2(r, b - CORNER)),
            ResizeDirection::East,
        ),
    ];
    // Layer above everything (dialogs included), so the edge wins the click.
    Area::new(Id::unique("kit::window_resize"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            for (i, (rect, dir)) in zones.into_iter().enumerate() {
                let resp = ui
                    .interact(rect, Id::unique(("kit::window_resize", i)), Sense::drag())
                    .on_hover_cursor(cursor(dir));
                if resp.drag_started_by(PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            }
        });
}

fn cursor(dir: ResizeDirection) -> CursorIcon {
    match dir {
        ResizeDirection::North => CursorIcon::ResizeNorth,
        ResizeDirection::South => CursorIcon::ResizeSouth,
        ResizeDirection::East => CursorIcon::ResizeEast,
        ResizeDirection::West => CursorIcon::ResizeWest,
        ResizeDirection::NorthEast => CursorIcon::ResizeNorthEast,
        ResizeDirection::SouthEast => CursorIcon::ResizeSouthEast,
        ResizeDirection::NorthWest => CursorIcon::ResizeNorthWest,
        ResizeDirection::SouthWest => CursorIcon::ResizeSouthWest,
    }
}
