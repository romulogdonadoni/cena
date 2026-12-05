//! Tree row — one row of a tree view (Unity's Hierarchy and Project windows, a file explorer): indented by its depth,
//! a chevron that opens and closes what is inside, an icon, the name and a quiet note on the right.
//!
//! ```ignore
//! let row = TreeRow::new("Paredes").icon(Icon::Folder).depth(1).open(Some(open)).selected(sel).show(ui);
//! if row.chevron.is_some_and(|c| c.clicked()) { open = !open; }
//! if row.row.clicked() { /* select */ }
//! ```

use egui::{Color32, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley, galley_truncated};

/// Height of a row.
pub const TREE_ROW_HEIGHT: f32 = 24.0;
/// How far each level is indented.
pub const TREE_INDENT: f32 = 14.0;

#[must_use = "Call `.show(ui)`"]
pub struct TreeRow {
    label: String,
    icon: Option<Icon>,
    icon_color: Option<Color32>,
    depth: usize,
    open: Option<bool>,
    selected: bool,
    tinted: bool,
    muted: bool,
    note: Option<String>,
    lead: f32,
    height: f32,
    sense: Sense,
    id_salt: Option<egui::IdSalt>,
}

/// What [`TreeRow::show`] returns.
pub struct TreeRowResponse {
    /// The whole row: click, double-click, drag and its context menu.
    pub row: Response,
    /// The chevron of a row with something inside (clicking it opens or closes the row).
    pub chevron: Option<Response>,
    pub rect: Rect,
    /// Where the name is drawn (an inline rename field goes there).
    pub label_rect: Rect,
}

impl TreeRow {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            icon_color: None,
            depth: 0,
            open: None,
            selected: false,
            tinted: false,
            muted: false,
            note: None,
            lead: 0.0,
            height: TREE_ROW_HEIGHT,
            sense: Sense::click(),
            id_salt: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The icon in a color of its own (a light's color, say) instead of the muted one.
    pub fn icon_color(mut self, color: Color32) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// The level in the tree (0 = the top).
    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// `Some(open)` for a row with something inside: shows the chevron, pointing down while open. `None` for a leaf
    /// (its chevron space stays empty, so names line up).
    pub fn open(mut self, open: Option<bool>) -> Self {
        self.open = open;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// A softer tint than `selected`: a row inside a selected group, or the group a drag would drop into.
    pub fn tinted(mut self, tinted: bool) -> Self {
        self.tinted = tinted;
        self
    }

    /// Greyed out (a hidden object).
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// Quiet text on the right (a count, "90°").
    pub fn note(mut self, note: impl Into<String>) -> Self {
        let note = note.into();
        self.note = (!note.is_empty()).then_some(note);
        self
    }

    /// Space kept free on the left, before the indent (for a visibility toggle, say).
    pub fn lead(mut self, lead: f32) -> Self {
        self.lead = lead;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// The row can also be dragged (to reorder it, or to drop it somewhere).
    pub fn draggable(mut self) -> Self {
        self.sense = Sense::click_and_drag();
        self
    }

    /// Keeps the row's id when rows above it come and go (a drag or a double-click must stay on the same row).
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    pub fn show(self, ui: &mut Ui) -> TreeRowResponse {
        let tk = t(ui);
        let (rect, alloc) =
            ui.allocate_exact_size(vec2(ui.available_width(), self.height), Sense::hover());
        let id = self
            .id_salt
            .map_or(alloc.id, |s| ui.scope_id().with_salt(s));
        let row = ui.interact(rect, id, self.sense);
        let x0 = rect.left() + self.lead + self.depth as f32 * TREE_INDENT;
        let chevron_rect =
            Rect::from_center_size(pos2(x0 + 8.0, rect.center().y), vec2(16.0, 16.0));
        let chevron = self
            .open
            .map(|_| ui.interact(chevron_rect, id.with("chevron"), Sense::click()));
        let label = self.label.clone();
        let selected = self.selected;
        row.widget_info(|| WidgetInfo::selected(Role::TreeItem, ui.is_enabled(), selected, &label));

        let mut x = x0 + 18.0;
        if self.icon.is_some() {
            x += 20.0;
        }
        let note = self.note.as_ref().map(|n| {
            galley(
                ui.painter(),
                n.clone(),
                11.0,
                Weight::Regular,
                Color32::PLACEHOLDER,
            )
        });
        let note_w = note.as_ref().map_or(0.0, |g| g.size().x + 10.0);
        let label_rect = Rect::from_min_max(
            pos2(x, rect.top()),
            pos2((rect.right() - 6.0 - note_w).max(x), rect.bottom()),
        );

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let hovered = row.hovered() || row.dragged();
            let bg = if self.selected {
                tk.primary.gamma_multiply(0.18)
            } else if self.tinted {
                tk.primary.gamma_multiply(0.08)
            } else if hovered {
                tk.accent
            } else {
                Color32::TRANSPARENT
            };
            painter.rect_filled(rect, tk.radius_sm(), bg);
            let fg = if self.muted {
                tk.muted_foreground.gamma_multiply(0.8)
            } else if self.selected {
                tk.foreground
            } else {
                tk.foreground.gamma_multiply(0.92)
            };
            let quiet = if self.muted {
                tk.muted_foreground.gamma_multiply(0.6)
            } else {
                tk.muted_foreground
            };
            if let (Some(open), Some(c)) = (self.open, &chevron) {
                let color = if c.hovered() { tk.foreground } else { quiet };
                let icon = if open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                };
                paint_icon(painter, chevron_rect.center(), icon, 13.0, color);
            }
            if let Some(icon) = self.icon {
                let color = self.icon_color.filter(|_| !self.muted).unwrap_or(quiet);
                paint_icon(
                    painter,
                    pos2(x0 + 18.0 + 8.0, rect.center().y),
                    icon,
                    14.0,
                    color,
                );
            }
            let g = galley_truncated(
                painter,
                self.label,
                12.5,
                Weight::Regular,
                Color32::PLACEHOLDER,
                label_rect.width(),
            );
            painter.galley(
                pos2(label_rect.left(), rect.center().y - g.size().y / 2.0),
                g,
                fg,
            );
            if let Some(g) = note {
                painter.galley(
                    pos2(
                        rect.right() - 6.0 - g.size().x,
                        rect.center().y - g.size().y / 2.0,
                    ),
                    g,
                    quiet,
                );
            }
            if row.has_focus() {
                paint_focus_ring(ui, rect, tk.radius_sm(), &tk);
            }
        }
        TreeRowResponse {
            row,
            chevron,
            rect,
            label_rect,
        }
    }
}
