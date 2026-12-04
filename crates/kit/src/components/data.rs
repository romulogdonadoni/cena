//! Table and Avatar — https://ui.shadcn.com/docs/components/table

use egui::{
    Align, Color32, Id, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder, Widget, pos2, vec2,
};

use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::over;

#[derive(Clone, Copy, Debug)]
enum ColumnWidth {
    Fixed(f32),
    /// Splits the remaining space in proportion to the weight.
    Fill(f32),
}

#[derive(Clone, Debug)]
struct Column {
    title: String,
    width: ColumnWidth,
    align: Align,
}

/// Table with a header, rows with a bottom border, and hover (`hover:bg-muted/50`).
///
/// ```ignore
/// let clicked = Table::new("orders")
///     .column("Order", 96.0)
///     .column_fill("Customer", 1.0)
///     .column_right("Amount", 110.0)
///     .show(ui, orders.len(), |row| {
///         let o = &orders[row.index()];
///         row.cell(|ui| { ui.label(&o.id); });
///         row.cell(|ui| { ui.label(&o.customer); });
///         row.cell(|ui| { ui.label(&o.amount); });
///     });
/// ```
#[must_use = "Call `.show(ui, …)`"]
pub struct Table {
    id: Id,
    columns: Vec<Column>,
    row_height: f32,
    selected: Option<usize>,
    bordered: bool,
}

impl Table {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id: Id::unique(("kit::table", id_salt)),
            columns: Vec::new(),
            row_height: 44.0,
            selected: None,
            bordered: false,
        }
    }

    /// Fixed-width column with centered content (checkboxes, icons). Use `row.cell_center`.
    pub fn column_center(mut self, title: impl Into<String>, width: f32) -> Self {
        self.columns.push(Column {
            title: title.into(),
            width: ColumnWidth::Fixed(width),
            align: Align::Center,
        });
        self
    }

    /// Rounded bordered frame with a `bg-muted/50` header (a table inside a panel).
    pub fn bordered(mut self) -> Self {
        self.bordered = true;
        self
    }

    pub fn column(mut self, title: impl Into<String>, width: f32) -> Self {
        self.columns.push(Column {
            title: title.into(),
            width: ColumnWidth::Fixed(width),
            align: Align::Min,
        });
        self
    }

    /// Column that takes up the leftover space (`weight` relative to the other `fill` columns).
    pub fn column_fill(mut self, title: impl Into<String>, weight: f32) -> Self {
        self.columns.push(Column {
            title: title.into(),
            width: ColumnWidth::Fill(weight),
            align: Align::Min,
        });
        self
    }

    /// Fixed-width column with right-aligned content (numeric values).
    pub fn column_right(mut self, title: impl Into<String>, width: f32) -> Self {
        self.columns.push(Column {
            title: title.into(),
            width: ColumnWidth::Fixed(width),
            align: Align::Max,
        });
        self
    }

    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Highlights the selected row (`data-state=selected:bg-muted`).
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Draws the table. Returns the index of the clicked row, if any.
    pub fn show(
        self,
        ui: &mut Ui,
        rows: usize,
        mut add_row: impl FnMut(&mut TableRow<'_>),
    ) -> Option<usize> {
        let tk = t(ui);
        let width = ui.available_width();
        let widths = self.resolve_widths(width);
        let border = over(tk.background, tk.border);

        // Header (h-10, font-medium, text-foreground)
        let (header, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
        let radius = tk.radius_lg();
        if self.bordered {
            let r = radius as u8;
            ui.painter().rect_filled(
                header,
                egui::CornerRadius {
                    nw: r,
                    ne: r,
                    sw: 0,
                    se: 0,
                },
                over(tk.background, tk.muted.gamma_multiply(0.5)),
            );
        }
        let pad = if self.bordered { 16.0 } else { 8.0 };
        let mut x = header.left();
        for (col, w) in self.columns.iter().zip(&widths) {
            let cell_pad = if x == header.left() { pad } else { 8.0 };
            let cell = Rect::from_min_max(
                pos2(x + cell_pad, header.top()),
                pos2(x + w - 8.0, header.bottom()),
            );
            let g = galley(
                ui.painter(),
                col.title.clone(),
                14.0,
                Weight::Medium,
                Color32::PLACEHOLDER,
            );
            let gx = match col.align {
                Align::Max => cell.right() - g.size().x,
                Align::Center => cell.center().x - g.size().x / 2.0,
                Align::Min => cell.left(),
            };
            ui.painter().galley(
                pos2(gx, cell.center().y - g.size().y / 2.0),
                g,
                tk.foreground,
            );
            x += w;
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom() - 0.5,
            Stroke::new(1.0, border),
        );

        let mut clicked = None;
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        for index in 0..rows {
            let (rect, response) =
                ui.allocate_exact_size(vec2(width, self.row_height), Sense::click());
            let response = ui
                .interact(rect, self.id.with(index), Sense::click())
                .union(response);
            if ui.is_rect_visible(rect) {
                let bg = if self.selected == Some(index) {
                    Some(over(tk.background, tk.muted))
                } else if response.hovered() {
                    Some(over(tk.background, tk.muted.gamma_multiply(0.5)))
                } else {
                    None
                };
                if let Some(bg) = bg {
                    ui.painter().rect_filled(rect, 0.0, bg);
                }
                if index + 1 < rows {
                    ui.painter().hline(
                        rect.x_range(),
                        rect.bottom() - 0.5,
                        Stroke::new(1.0, border),
                    );
                }
                let mut row = TableRow {
                    ui,
                    rect,
                    columns: &self.columns,
                    widths: &widths,
                    next: 0,
                    x: rect.left(),
                    index,
                    first_pad: pad,
                };
                add_row(&mut row);
            }
            if response.clicked() {
                clicked = Some(index);
            }
        }
        ui.spacing_mut().item_spacing.y = spacing;
        if self.bordered {
            let outer = Rect::from_min_max(header.min, pos2(header.right(), ui.cursor().top()));
            ui.painter().rect_stroke(
                outer,
                radius,
                Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
        }
        clicked
    }

    fn resolve_widths(&self, total: f32) -> Vec<f32> {
        let fixed: f32 = self
            .columns
            .iter()
            .map(|c| match c.width {
                ColumnWidth::Fixed(w) => w,
                ColumnWidth::Fill(_) => 0.0,
            })
            .sum();
        let weights: f32 = self
            .columns
            .iter()
            .map(|c| match c.width {
                ColumnWidth::Fill(w) => w,
                ColumnWidth::Fixed(_) => 0.0,
            })
            .sum();
        let rest = (total - fixed).max(0.0);
        self.columns
            .iter()
            .map(|c| match c.width {
                ColumnWidth::Fixed(w) => w,
                ColumnWidth::Fill(w) if weights > 0.0 => rest * w / weights,
                ColumnWidth::Fill(_) => 0.0,
            })
            .collect()
    }
}

/// A row being built; call `cell` once per column, in order.
pub struct TableRow<'a> {
    ui: &'a mut Ui,
    rect: Rect,
    columns: &'a [Column],
    widths: &'a [f32],
    next: usize,
    x: f32,
    index: usize,
    first_pad: f32,
}

impl TableRow<'_> {
    /// Row index (0-based).
    pub fn index(&self) -> usize {
        self.index
    }

    /// Adds the contents of the next cell (`p-2 align-middle`).
    pub fn cell<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let col = self.columns.get(self.next)?;
        let w = self.widths[self.next];
        let left_pad = if self.next == 0 { self.first_pad } else { 8.0 };
        let rect = Rect::from_min_max(
            pos2(self.x + left_pad, self.rect.top()),
            pos2(self.x + w - 8.0, self.rect.bottom()),
        );
        self.next += 1;
        self.x += w;
        let layout = if col.align == Align::Max {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        let mut child = self
            .ui
            .new_child(UiBuilder::new().max_rect(rect).layout(layout));
        child.set_clip_rect(rect.intersect(self.ui.clip_rect()));
        Some(add_contents(&mut child))
    }

    /// Next cell, with content of a known size centered in it
    /// (e.g. `row.cell_center(vec2(16.0, 16.0), |ui| ui.add(Checkbox::new(&mut v)))`).
    pub fn cell_center<R>(
        &mut self,
        size: egui::Vec2,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        self.columns.get(self.next)?;
        let w = self.widths[self.next];
        let cell = Rect::from_min_size(pos2(self.x, self.rect.top()), vec2(w, self.rect.height()));
        self.next += 1;
        self.x += w;
        let rect = Rect::from_center_size(cell.center(), size);
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        Some(add_contents(&mut child))
    }
}

// ---------------------------------------------------------------------------
// IconTile — an icon in a rounded square (item type, channel, panel header)
// ---------------------------------------------------------------------------

/// Rounded square with an icon: tinted by a color, neutral (`bg-muted`), or outlined.
///
/// ```ignore
/// ui.add(IconTile::new(Icon::Sparkles).tint(tk.info));
/// ui.add(IconTile::new(Icon::Bell)); // neutral
/// ```
#[must_use = "Use `ui.add(...)`"]
pub struct IconTile {
    icon: Icon,
    size: f32,
    tint: Option<Color32>,
    outline: bool,
}

impl IconTile {
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            size: 28.0,
            tint: None,
            outline: false,
        }
    }

    /// Soft background and icon in the given color.
    pub fn tint(mut self, color: Color32) -> Self {
        self.tint = Some(color);
        self
    }

    /// Card background with a border (for third-party brands and logos).
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Widget for IconTile {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(self.size, self.size), Sense::hover());
        if ui.is_rect_visible(rect) {
            let radius = (self.size * 0.25).round();
            let painter = ui.painter();
            // Light mode keeps the icon's own color; dark mode lightens it a bit for legibility.
            let fg = match (self.tint, tk.dark) {
                (Some(c), true) => crate::components::feedback::tone_text(&tk, c),
                (Some(c), false) => c,
                (None, _) => tk.muted_foreground,
            };
            if self.outline {
                painter.rect(
                    rect,
                    radius,
                    tk.card,
                    Stroke::new(1.0, over(tk.background, tk.border)),
                    egui::StrokeKind::Inside,
                );
            } else {
                let bg = match self.tint {
                    Some(c) => over(
                        tk.background,
                        c.gamma_multiply(if tk.dark { 0.16 } else { 0.08 }),
                    ),
                    None => over(
                        tk.background,
                        tk.muted.gamma_multiply(if tk.dark { 1.0 } else { 0.7 }),
                    ),
                };
                painter.rect_filled(rect, radius, bg);
            }
            paint_icon(
                painter,
                rect.center(),
                self.icon,
                (self.size * 0.55).round(),
                fg,
            );
        }
        response
    }
}

// ---------------------------------------------------------------------------
// Avatar — https://ui.shadcn.com/docs/components/avatar
// ---------------------------------------------------------------------------

/// Round avatar with initials (or an icon) on `bg-muted`.
#[must_use = "Use `ui.add(...)`"]
pub struct Avatar {
    initials: String,
    size: f32,
    color: Option<Color32>,
    icon: Option<Icon>,
}

impl Avatar {
    /// Builds the initials from a name ("Ana Souza" → "AS").
    pub fn new(name: &str) -> Self {
        let initials: String = name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .flat_map(char::to_uppercase)
            .collect();
        Self {
            initials,
            size: 32.0,
            color: None,
            icon: None,
        }
    }

    pub fn icon(icon: Icon) -> Self {
        Self {
            initials: String::new(),
            size: 32.0,
            color: None,
            icon: Some(icon),
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Background tinted with a color (useful to tell people apart).
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for Avatar {
    fn ui(self, ui: &mut Ui) -> Response {
        let tk = t(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(self.size, self.size), Sense::hover());
        if ui.is_rect_visible(rect) {
            let (bg, fg) = match self.color {
                Some(c) => (
                    over(
                        tk.background,
                        c.gamma_multiply(if tk.dark { 0.3 } else { 0.18 }),
                    ),
                    crate::components::feedback::tone_text(&tk, c),
                ),
                None => (over(tk.background, tk.muted), tk.foreground),
            };
            let painter = ui.painter();
            painter.circle_filled(rect.center(), self.size / 2.0, bg);
            if let Some(icon) = self.icon {
                paint_icon(painter, rect.center(), icon, self.size * 0.5, fg);
            } else {
                let g = galley(
                    painter,
                    self.initials,
                    self.size * 0.4,
                    Weight::Medium,
                    Color32::PLACEHOLDER,
                );
                painter.galley(rect.center() - g.size() / 2.0, g, fg);
            }
        }
        response
    }
}
