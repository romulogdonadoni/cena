//! shadcn/ui-style components.

pub mod badge;
pub mod button;
pub mod card;
pub mod data;
pub mod dialog;
pub mod feedback;
pub mod input;
pub mod lottie;
pub mod menu;
pub mod popover;
pub mod select;
pub mod sidebar;
pub mod slider;
pub mod tabs;
pub mod toast;
pub mod toggle;
pub mod toolbar;
pub mod tree;
pub mod window;

use egui::{Rect, Stroke, StrokeKind, Ui};

use crate::tokens::Tokens;

/// shadcn's focus ring (`focus-visible:ring-[3px] ring-ring/50`), drawn outside the `rect`.
pub(crate) fn paint_focus_ring(ui: &Ui, rect: Rect, radius: f32, tk: &Tokens) {
    ui.painter().rect_stroke(
        rect.expand(1.5),
        radius + 1.5,
        Stroke::new(3.0, tk.focus_ring()),
        StrokeKind::Middle,
    );
}

/// Error ring (`aria-invalid:ring-destructive/20`).
pub(crate) fn paint_error_ring(ui: &Ui, rect: Rect, radius: f32, tk: &Tokens) {
    ui.painter().rect_stroke(
        rect.expand(1.5),
        radius + 1.5,
        Stroke::new(
            3.0,
            tk.destructive
                .gamma_multiply(if tk.dark { 0.4 } else { 0.2 }),
        ),
        StrokeKind::Middle,
    );
}
