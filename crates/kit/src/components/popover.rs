//! Popover — https://ui.shadcn.com/docs/components/popover

use egui::{
    Context, Frame, Id, LayerId, Margin, Popup, PopupCloseBehavior, Rect, RectAlign, Stroke, Ui,
    vec2,
};

use crate::style::tokens;
use crate::tokens::over;

/// Floating panel anchored to a rect, opened and closed by the app (`open` flag), styled
/// like the menus: popover background, border and shadow. Closes on Esc or a click
/// outside; it never takes the keyboard focus, so it can hang off a text field.
///
/// ```ignore
/// Popover::new("emoji", button.rect)
///     .align(RectAlign::TOP_END)
///     .show(ctx, &mut self.picking, |ui| { /* content */ });
/// ```
#[must_use = "Call `.show(ctx, &mut open, …)`"]
pub struct Popover {
    id: Id,
    anchor: Rect,
    align: RectAlign,
    gap: f32,
    width: Option<f32>,
    padding: i8,
    close_on_click_outside: bool,
}

impl Popover {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, anchor: Rect) -> Self {
        Self {
            id: Id::unique(("kit::popover", id_salt)),
            anchor,
            align: RectAlign::BOTTOM_START,
            gap: 4.0,
            width: None,
            padding: 4,
            close_on_click_outside: true,
        }
    }

    /// Position relative to the anchor (e.g. `RectAlign::TOP_START` to open above it).
    /// When it does not fit there, the opposite side is tried.
    pub fn align(mut self, align: RectAlign) -> Self {
        self.align = align;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Inner margin (default 4, like a menu).
    pub fn padding(mut self, padding: i8) -> Self {
        self.padding = padding;
        self
    }

    /// Keep it open on clicks outside (it still closes on Esc).
    pub fn keep_on_click_outside(mut self) -> Self {
        self.close_on_click_outside = false;
        self
    }

    /// Shows the popover while `*open`; sets it to `false` when it closes by itself.
    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        if !*open {
            return None;
        }
        let tk = tokens(ctx);
        let frame = Frame::new()
            .fill(tk.popover)
            .stroke(Stroke::new(1.0, over(tk.popover, tk.border)))
            .corner_radius(tk.radius_md())
            .shadow(tk.shadow_md())
            .inner_margin(Margin::same(self.padding));
        let alternatives = [self.align, self.align.flipped_y(), self.align.flipped_x()];
        let mut popup = Popup::new(self.id, ctx.clone(), self.anchor, LayerId::background())
            .open_bool(open)
            .align(self.align)
            .align_alternatives(&alternatives)
            .gap(self.gap)
            .frame(frame)
            .close_behavior(if self.close_on_click_outside {
                PopupCloseBehavior::CloseOnClickOutside
            } else {
                PopupCloseBehavior::IgnoreClicks
            });
        if let Some(width) = self.width {
            popup = popup.width(width);
        }
        popup
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                if let Some(width) = self.width {
                    ui.set_width(width - 2.0 * f32::from(self.padding));
                }
                add_contents(ui)
            })
            .map(|r| r.inner)
    }
}
