//! Dialog and AlertDialog — https://ui.shadcn.com/docs/components/dialog

use egui::{
    Align, Area, Color32, Context, Frame, Id, Layout, Margin, Modal, Order, Rect, ScrollArea,
    Sense, Stroke, Ui, UiBuilder, UiKind, pos2, vec2,
};

use crate::components::button::Button;
use crate::components::data::IconTile;
use crate::icons::{Icon, paint_icon};
use crate::style::tokens;
use crate::text::{Weight, text};
use crate::tokens::over;

/// Centered modal window with a dimmed backdrop (`bg-black/50`), title,
/// description, content and close button. Closes on Esc or a click outside.
///
/// ```ignore
/// if self.editing {
///     Dialog::new("edit", "Edit profile")
///         .description("Change your details and save.")
///         .show(ctx, &mut self.editing, |ui| { /* fields + footer */ });
/// }
/// ```
#[must_use = "Call `.show(ctx, &mut open, …)`"]
pub struct Dialog {
    id: Id,
    title: String,
    description: Option<String>,
    width: f32,
    close_button: bool,
}

impl Dialog {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("kit::dialog", id_salt)),
            title: title.into(),
            description: None,
            width: 448.0, // sm:max-w-lg
            close_button: true,
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    /// Shows the dialog while `*open` is `true`; sets it to `false` when closed.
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
            .fill(tk.background)
            .stroke(Stroke::new(1.0, over(tk.background, tk.border)))
            .corner_radius(tk.radius_lg())
            .shadow(tk.shadow_lg())
            .inner_margin(Margin::same(24));
        let modal = Modal::new(self.id)
            .backdrop_color(Color32::from_black_alpha(if tk.dark { 150 } else { 110 }))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(self.width);
                let mut close = false;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(self.width - 32.0);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.label(text(&self.title, 18.0, Weight::Semibold).color(tk.foreground));
                        if let Some(d) = &self.description {
                            ui.label(text(d, 14.0, Weight::Regular).color(tk.muted_foreground));
                        }
                    });
                    if self.close_button {
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                            let color = if resp.hovered() {
                                tk.foreground
                            } else {
                                tk.muted_foreground
                            };
                            paint_icon(ui.painter(), rect.center(), Icon::X, 16.0, color);
                            close |= resp.clicked();
                        });
                    }
                });
                ui.add_space(16.0);
                let inner = add_contents(ui);
                (inner, close)
            });
        let should_close = modal.should_close();
        let (inner, close_clicked) = modal.inner;
        if close_clicked || should_close {
            *open = false;
        }
        Some(inner)
    }
}

/// Dialog footer: right-aligned buttons (`DialogFooter`).
pub fn dialog_footer<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(8.0);
    ui.with_layout(Layout::right_to_left(Align::Center), add_contents)
        .inner
}

/// Result of an [`alert_dialog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertResult {
    Confirmed,
    Cancelled,
}

/// Confirmation ("Are you sure?") with Cancel + an action. Returns the choice on the frame
/// of the click.
///
/// ```ignore
/// match kit::alert_dialog(ctx, "delete", &mut self.confirm, "Delete task?",
///     "This action cannot be undone.", "Delete", true) {
///     Some(AlertResult::Confirmed) => { … }
///     _ => {}
/// }
/// ```
pub fn alert_dialog(
    ctx: &Context,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    open: &mut bool,
    title: &str,
    description: &str,
    action: &str,
    destructive: bool,
) -> Option<AlertResult> {
    let mut result = None;
    let was_open = *open;
    Dialog::new(id_salt, title)
        .description(description)
        .close_button(false)
        .width(420.0)
        .show(ctx, open, |ui| {
            dialog_footer(ui, |ui| {
                let mut confirm = Button::new(action);
                if destructive {
                    confirm = confirm.destructive();
                }
                if ui.add(confirm).clicked() {
                    result = Some(AlertResult::Confirmed);
                }
                if ui.add(Button::new("Cancelar").outline()).clicked() {
                    result = Some(AlertResult::Cancelled);
                }
            });
        });
    if result.is_some() {
        *open = false;
    } else if was_open && !*open {
        result = Some(AlertResult::Cancelled);
    }
    result
}

// ---------------------------------------------------------------------------
// Sheet — https://ui.shadcn.com/docs/components/sheet
// ---------------------------------------------------------------------------

/// Height of the [`Sheet`]'s fixed footer.
const SHEET_FOOTER_H: f32 = 64.0;

/// Modal side panel that slides in from the right, with a dimmed backdrop, a header
/// (icon, title, description and close), a scrollable body and a fixed footer. Closes on Esc,
/// a click outside, or the X.
///
/// ```ignore
/// Sheet::new("prefs", "Preferences").icon(Icon::Settings).show(ctx, &mut self.open, |sheet| {
///     sheet.body(|ui| { /* fields */ });
///     sheet.footer(|ui| { /* buttons */ });
/// });
/// ```
#[must_use = "Call `.show(ctx, &mut open, …)`"]
pub struct Sheet {
    id: Id,
    title: String,
    description: Option<String>,
    icon: Option<Icon>,
    width: f32,
}

/// Parts of an open [`Sheet`]: call `body` and then, optionally, `footer`.
pub struct SheetUi<'a> {
    ui: &'a mut Ui,
    id: Id,
}

impl Sheet {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("kit::sheet", id_salt)),
            title: title.into(),
            description: None,
            icon: None,
            width: 480.0, // sm:max-w-sm is too narrow for forms; 30rem
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Icon in a square tinted with the primary color, to the left of the title.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Shows the panel while `*open` is `true`; sets it to `false` when closed.
    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        add_contents: impl FnOnce(&mut SheetUi<'_>) -> R,
    ) -> Option<R> {
        // Animate even while closed, so the entrance slides in from 0.
        let anim = ctx.animate_bool_with_time(self.id.with("anim"), *open, 0.2);
        if !*open {
            return None;
        }
        let ease = 1.0 - (1.0 - anim).powi(3);
        let tk = tokens(ctx);
        let screen = ctx.content_rect();
        let width = self.width.min(screen.width());
        let x = screen.right() - width + (1.0 - ease) * width;

        let area = Area::new(self.id)
            .kind(UiKind::Modal)
            .sense(Sense::hover())
            .order(Order::Foreground)
            .interactable(true)
            .fixed_pos(pos2(x, screen.top()));
        let frame = Frame::new()
            .fill(tk.background)
            .stroke(Stroke::new(1.0, over(tk.background, tk.border)))
            .shadow(tk.shadow_lg());
        let backdrop =
            Color32::from_black_alpha(((if tk.dark { 150.0 } else { 90.0 }) * ease) as u8);
        let modal = Modal::new(self.id)
            .area(area)
            .backdrop_color(backdrop)
            .frame(frame)
            .show(ctx, |ui| {
                // The 1px border sits outside the content: subtract it so it fits on screen.
                ui.set_width(width - 2.0);
                ui.set_height(screen.height() - 2.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let close = self.header(ui, width - 2.0);
                let mut parts = SheetUi { ui, id: self.id };
                (add_contents(&mut parts), close)
            });
        let should_close = modal.should_close();
        let (inner, close_clicked) = modal.inner;
        if close_clicked || should_close {
            *open = false;
        }
        Some(inner)
    }

    /// Header with a bottom border. Returns `true` if the X was clicked.
    fn header(&self, ui: &mut Ui, width: f32) -> bool {
        let tk = tokens(ui.ctx());
        let mut close = false;
        Frame::new()
            .inner_margin(Margin::symmetric(24, 20))
            .show(ui, |ui| {
                ui.set_width(width - 48.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if let Some(icon) = self.icon {
                        ui.add(IconTile::new(icon).tint(tk.primary).size(36.0));
                    }
                    ui.vertical(|ui| {
                        ui.set_max_width(width - 48.0 - 36.0 - 14.0 - 24.0 - 14.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(text(&self.title, 16.0, Weight::Semibold).color(tk.foreground));
                        if let Some(d) = &self.description {
                            ui.label(text(d, 13.0, Weight::Regular).color(tk.muted_foreground));
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                tk.radius_sm(),
                                over(tk.background, tk.accent),
                            );
                        }
                        let color = if resp.hovered() {
                            tk.foreground
                        } else {
                            tk.muted_foreground
                        };
                        paint_icon(ui.painter(), rect.center(), Icon::X, 16.0, color);
                        close = resp.clicked();
                    });
                });
            });
        let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
        ui.painter()
            .rect_filled(line, 0.0, over(tk.background, tk.border));
        close
    }
}

impl SheetUi<'_> {
    /// Scrollable body (padding 24), leaving room for the footer.
    pub fn body<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        let height = (self.ui.available_height() - SHEET_FOOTER_H).max(0.0);
        let width = self.ui.available_width();
        ScrollArea::vertical()
            .id_salt(self.id.with("body"))
            .auto_shrink([false, false])
            .max_height(height)
            .min_scrolled_height(height)
            .show(self.ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_width(width - 48.0);
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        add_contents(ui)
                    })
                    .inner
            })
            .inner
    }

    /// Fixed footer at the bottom (top border, `muted/50` background), laid out left to right.
    /// To right-align buttons, use `ui.with_layout(Layout::right_to_left(Align::Center), …)`.
    pub fn footer<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        let tk = tokens(self.ui.ctx());
        let full = self.ui.max_rect();
        let rect = Rect::from_min_max(pos2(full.left(), full.bottom() - SHEET_FOOTER_H), full.max);
        let painter = self.ui.painter();
        painter.rect_filled(rect, 0.0, over(tk.background, tk.muted.gamma_multiply(0.5)));
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, over(tk.background, tk.border)),
        );
        let inner = rect.shrink2(vec2(24.0, 0.0));
        self.ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    add_contents(ui)
                },
            )
            .inner
    }
}

// ---------------------------------------------------------------------------
// SidebarDialog — https://ui.shadcn.com/blocks/sidebar#sidebar-13 ("a sidebar in a dialog")
// ---------------------------------------------------------------------------

/// Width of the [`SidebarDialog`]'s navigation column.
const NAV_W: f32 = 216.0;
/// Height of the [`SidebarDialog`]'s page header (title and description).
const PAGE_HEADER_H: f32 = 76.0;
/// Height of the [`SidebarDialog`]'s fixed footer.
const DIALOG_FOOTER_H: f32 = 64.0;
/// Space kept between the dialog and the window edges.
const DIALOG_MARGIN: f32 = 24.0;

/// One row of a [`SidebarDialog`]'s navigation: a group label or a page.
pub enum NavEntry<T> {
    Group(String),
    Page { value: T, icon: Icon, label: String },
}

impl<T> NavEntry<T> {
    pub fn group(label: impl Into<String>) -> Self {
        Self::Group(label.into())
    }

    pub fn page(value: T, icon: Icon, label: impl Into<String>) -> Self {
        Self::Page {
            value,
            icon,
            label: label.into(),
        }
    }
}

/// Centered modal with its pages listed on the left (settings-style): the navigation column
/// on the sidebar color, then the current page's header, a scrollable body and a fixed
/// footer. Closes on Esc, a click outside, or the X. The caller keeps the current page.
///
/// ```ignore
/// let pages = [NavEntry::page(Page::Profile, Icon::User, "Profile"), …];
/// SidebarDialog::new("settings", "Settings")
///     .header(page.title(), page.description())
///     .show(ctx, &mut open, &mut page, &pages, |dialog| {
///         dialog.body(|ui| { /* the page */ });
///         dialog.footer(|ui| { /* buttons, main one first */ });
///     });
/// ```
#[must_use = "Call `.show(ctx, &mut open, &mut page, &pages, …)`"]
pub struct SidebarDialog {
    id: Id,
    title: String,
    page_title: String,
    page_description: Option<String>,
    size: egui::Vec2,
}

/// Parts of an open [`SidebarDialog`]: call `body` and then, optionally, `footer`.
pub struct SidebarDialogUi<'a> {
    ui: &'a mut Ui,
    id: Id,
    body: Rect,
    footer: Rect,
}

impl SidebarDialog {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("kit::sidebar_dialog", id_salt)),
            title: title.into(),
            page_title: String::new(),
            page_description: None,
            size: vec2(880.0, 620.0),
        }
    }

    /// The current page's title and description, shown above its body.
    pub fn header(mut self, title: impl Into<String>, description: Option<&str>) -> Self {
        self.page_title = title.into();
        self.page_description = description.map(str::to_owned);
        self
    }

    /// Largest size; it shrinks to fit the window.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = vec2(width, height);
        self
    }

    /// Shows the dialog while `*open` is `true`; sets it to `false` when closed. Clicking a
    /// page in the navigation sets `*page`.
    pub fn show<T: PartialEq + Clone + std::hash::Hash + std::fmt::Debug, R>(
        self,
        ctx: &Context,
        open: &mut bool,
        page: &mut T,
        pages: &[NavEntry<T>],
        add_contents: impl FnOnce(&mut SidebarDialogUi<'_>) -> R,
    ) -> Option<R> {
        if !*open {
            return None;
        }
        let tk = tokens(ctx);
        let screen = ctx.content_rect();
        let size = vec2(
            self.size
                .x
                .min(screen.width() - 2.0 * DIALOG_MARGIN)
                .max(NAV_W + 320.0),
            self.size
                .y
                .min(screen.height() - 2.0 * DIALOG_MARGIN)
                .max(PAGE_HEADER_H + DIALOG_FOOTER_H + 120.0),
        );
        let frame = Frame::new()
            .fill(tk.background)
            .stroke(Stroke::new(1.0, over(tk.background, tk.border)))
            .corner_radius(tk.radius_lg())
            .shadow(tk.shadow_lg());
        // Each page keeps its own scroll position.
        let page_id = self.id.with(&*page);
        let modal = Modal::new(self.id)
            .backdrop_color(Color32::from_black_alpha(if tk.dark { 150 } else { 110 }))
            .frame(frame)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let radius = corner(tk.radius_lg());

                // Navigation column.
                let nav = Rect::from_min_size(rect.min, vec2(NAV_W, rect.height()));
                ui.painter().rect_filled(
                    nav,
                    egui::CornerRadius {
                        nw: radius,
                        sw: radius,
                        ne: 0,
                        se: 0,
                    },
                    tk.sidebar,
                );
                ui.painter().vline(
                    nav.right() + 0.5,
                    nav.y_range(),
                    Stroke::new(1.0, over(tk.sidebar, tk.sidebar_border)),
                );
                self.nav(ui, nav, page, pages);

                // The page: header with the close button, body, footer.
                let main = Rect::from_min_max(pos2(nav.right() + 1.0, rect.top()), rect.max);
                let header = Rect::from_min_size(main.min, vec2(main.width(), PAGE_HEADER_H));
                let close = self.page_header(ui, header);
                ui.painter().hline(
                    main.x_range(),
                    header.bottom() + 0.5,
                    Stroke::new(1.0, over(tk.background, tk.border)),
                );
                let footer = Rect::from_min_max(
                    pos2(main.left(), main.bottom() - DIALOG_FOOTER_H),
                    main.max,
                );
                let body = Rect::from_min_max(
                    pos2(main.left(), header.bottom() + 1.0),
                    pos2(main.right(), footer.top()),
                );
                let mut parts = SidebarDialogUi {
                    ui,
                    id: page_id,
                    body,
                    footer,
                };
                (add_contents(&mut parts), close)
            });
        let should_close = modal.should_close();
        let (inner, close_clicked) = modal.inner;
        if close_clicked || should_close {
            *open = false;
        }
        Some(inner)
    }

    /// The dialog's title and the pages, grouped.
    fn nav<T: PartialEq + Clone>(
        &self,
        ui: &mut Ui,
        nav: Rect,
        page: &mut T,
        pages: &[NavEntry<T>],
    ) {
        let tk = tokens(ui.ctx());
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(nav.shrink2(vec2(8.0, 0.0)))
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                let (title, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
                let g = crate::text::galley(
                    ui.painter(),
                    &self.title,
                    15.0,
                    Weight::Semibold,
                    Color32::PLACEHOLDER,
                );
                ui.painter().galley(
                    pos2(title.left() + 8.0, title.center().y - g.size().y / 2.0),
                    g,
                    tk.sidebar_foreground,
                );
                ScrollArea::vertical()
                    .id_salt(self.id.with("nav"))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in pages {
                            match entry {
                                NavEntry::Group(label) => {
                                    crate::components::sidebar::sidebar_group_label(ui, label);
                                }
                                NavEntry::Page { value, icon, label } => {
                                    let item = crate::components::sidebar::SidebarItem::new(
                                        *icon,
                                        label.clone(),
                                    )
                                    .active(value == page);
                                    if crate::components::sidebar::sidebar_menu_button(ui, item)
                                        .clicked()
                                    {
                                        *page = value.clone();
                                    }
                                }
                            }
                        }
                    });
            },
        );
    }

    /// Title, description and the X. Returns `true` if the X was clicked.
    fn page_header(&self, ui: &mut Ui, rect: Rect) -> bool {
        let tk = tokens(ui.ctx());
        let inner = rect.shrink2(vec2(24.0, 0.0));
        let painter = ui.painter();
        let title = crate::text::galley(
            painter,
            &self.page_title,
            18.0,
            Weight::Semibold,
            Color32::PLACEHOLDER,
        );
        let description = self
            .page_description
            .as_ref()
            .map(|d| crate::text::galley(painter, d, 13.0, Weight::Regular, Color32::PLACEHOLDER));
        let total = title.size().y + description.as_ref().map_or(0.0, |d| d.size().y + 4.0);
        let mut y = inner.center().y - total / 2.0;
        let title_h = title.size().y;
        painter.galley(pos2(inner.left(), y), title, tk.foreground);
        y += title_h + 4.0;
        if let Some(description) = description {
            painter.galley(pos2(inner.left(), y), description, tk.muted_foreground);
        }
        let button = Rect::from_center_size(
            pos2(inner.right() - 12.0, rect.top() + 26.0),
            vec2(24.0, 24.0),
        );
        let response = ui.interact(button, self.id.with("close"), Sense::click());
        if response.hovered() {
            ui.painter()
                .rect_filled(button, tk.radius_sm(), over(tk.background, tk.accent));
        }
        let color = if response.hovered() {
            tk.foreground
        } else {
            tk.muted_foreground
        };
        paint_icon(ui.painter(), button.center(), Icon::X, 16.0, color);
        response.clicked()
    }
}

/// A token radius as a corner radius.
fn corner(radius: f32) -> u8 {
    radius.round().clamp(0.0, 255.0) as u8
}

impl SidebarDialogUi<'_> {
    /// The current page, scrollable, with padding 24.
    pub fn body<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        let rect = self.body;
        let id = self.id;
        self.ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ScrollArea::vertical()
                        .id_salt(id.with("body"))
                        .auto_shrink([false, false])
                        .max_height(rect.height())
                        .show(ui, |ui| {
                            Frame::new()
                                .inner_margin(Margin::same(24))
                                .show(ui, |ui| {
                                    ui.set_width(rect.width() - 48.0);
                                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                                    add_contents(ui)
                                })
                                .inner
                        })
                        .inner
                },
            )
            .inner
    }

    /// Fixed footer at the bottom (top border, `muted/50` background), laid out right to
    /// left: add the main button first.
    pub fn footer<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        let tk = tokens(self.ui.ctx());
        let rect = self.footer;
        let painter = self.ui.painter();
        painter.rect_filled(
            rect,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: 0,
                se: corner(tk.radius_lg()),
            },
            over(tk.background, tk.muted.gamma_multiply(0.5)),
        );
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, over(tk.background, tk.border)),
        );
        self.ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(rect.shrink2(vec2(24.0, 0.0)))
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    add_contents(ui)
                },
            )
            .inner
    }
}
