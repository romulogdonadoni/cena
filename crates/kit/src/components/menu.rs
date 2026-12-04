//! DropdownMenu and menu items — https://ui.shadcn.com/docs/components/dropdown-menu

use egui::{
    Color32, InnerResponse, Popup, PopupCloseBehavior, RectAlign, Response, Role, Sense, Stroke,
    Ui, WidgetInfo, pos2, vec2,
};

use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::over;

/// Menu item: `rounded-sm px-2 py-1.5 text-sm`, icon, shortcut and check mark.
#[must_use = "Use `kit::menu_item(ui, …)`"]
pub struct MenuItem {
    label: String,
    icon: Option<Icon>,
    shortcut: Option<String>,
    checked: Option<bool>,
    destructive: bool,
    submenu: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            checked: None,
            destructive: false,
            submenu: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Shows a check mark (✓) on the right when `true` — for selection / checkbox items.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
}

/// Draws a menu item spanning the popup's width.
pub fn menu_item(ui: &mut Ui, item: MenuItem) -> Response {
    let tk = t(ui);
    let label = galley(
        ui.painter(),
        item.label.clone(),
        14.0,
        Weight::Regular,
        Color32::PLACEHOLDER,
    );
    let shortcut = item.shortcut.as_ref().map(|s| {
        galley(
            ui.painter(),
            s.clone(),
            12.0,
            Weight::Regular,
            Color32::PLACEHOLDER,
        )
    });
    let icon_w = if item.icon.is_some() { 16.0 + 8.0 } else { 0.0 };
    let trailing_w = shortcut.as_ref().map_or(0.0, |g| g.size().x + 16.0)
        + if item.checked.is_some() || item.submenu {
            24.0
        } else {
            0.0
        };
    let min_w = 8.0 + icon_w + label.size().x + trailing_w + 8.0;
    let width = ui.available_width().max(min_w);

    // A submenu trigger only opens on hover; a click would close the whole menu.
    let sense = if item.submenu {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, ui.is_enabled(), &item.label));

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() || response.has_focus();
        let (fg, icon_color) = match (item.destructive, hovered) {
            (true, _) => (tk.destructive, tk.destructive),
            (false, true) => (tk.accent_foreground, tk.accent_foreground),
            (false, false) => (tk.popover_foreground, tk.muted_foreground),
        };
        let painter = ui.painter();
        if hovered {
            let bg = if item.destructive {
                over(
                    tk.popover,
                    tk.destructive
                        .gamma_multiply(if tk.dark { 0.2 } else { 0.1 }),
                )
            } else {
                over(tk.popover, tk.accent)
            };
            painter.rect_filled(rect, tk.radius_sm(), bg);
        }
        let mut x = rect.left() + 8.0;
        let cy = rect.center().y;
        if let Some(icon) = item.icon {
            paint_icon(painter, pos2(x + 8.0, cy), icon, 16.0, icon_color);
            x += icon_w;
        }
        painter.galley(pos2(x, cy - label.size().y / 2.0), label, fg);

        let mut right = rect.right() - 8.0;
        if item.submenu {
            paint_icon(
                painter,
                pos2(right - 8.0, cy),
                Icon::ChevronRight,
                16.0,
                tk.muted_foreground,
            );
            right -= 24.0;
        }
        if let Some(checked) = item.checked {
            if checked {
                paint_icon(painter, pos2(right - 8.0, cy), Icon::Check, 16.0, fg);
            }
            right -= 24.0;
        }
        if let Some(g) = shortcut {
            let pos = pos2(right - g.size().x, cy - g.size().y / 2.0);
            painter.galley(pos, g, tk.muted_foreground);
        }
    }
    response
}

/// Item that opens a submenu on hover (`DropdownMenuSub`), with an arrow on the right.
///
/// ```ignore
/// kit::menu_sub(ui, MenuItem::new("Snooze").icon(Icon::AlarmClock), |ui| {
///     if kit::menu_item(ui, MenuItem::new("1 hour")).clicked() { … }
/// });
/// ```
pub fn menu_sub<R>(
    ui: &mut Ui,
    mut item: MenuItem,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    item.submenu = true;
    let response = menu_item(ui, item);
    egui::containers::menu::SubMenu::new()
        .show(ui, &response, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.set_min_width(180.0);
            add_contents(ui)
        })
        .map(|r| r.inner)
}

/// Section label inside the menu (`px-2 py-1.5 text-sm font-medium`).
pub fn menu_label(ui: &mut Ui, label: &str) {
    let tk = t(ui);
    let g = galley(
        ui.painter(),
        label,
        14.0,
        Weight::Medium,
        Color32::PLACEHOLDER,
    );
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width().max(g.size().x + 16.0), 32.0),
        Sense::hover(),
    );
    ui.painter().galley(
        pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0),
        g,
        tk.popover_foreground,
    );
}

/// Muted line under a [`menu_label`] (`px-2 pb-1.5 text-xs text-muted-foreground`).
pub fn menu_description(ui: &mut Ui, text: &str) {
    let tk = t(ui);
    let width = ui.available_width();
    let g = crate::text::galley_wrapped(
        ui.painter(),
        text,
        12.0,
        Weight::Regular,
        Color32::PLACEHOLDER,
        (width - 16.0).max(40.0),
    );
    let (rect, _) = ui.allocate_exact_size(vec2(width, g.size().y + 6.0), Sense::hover());
    ui.painter().galley(
        pos2(rect.left() + 8.0, rect.top() - 4.0),
        g,
        tk.muted_foreground,
    );
}

/// Menu separator (`-mx-1 my-1 h-px bg-border`).
pub fn menu_separator(ui: &mut Ui) {
    let tk = t(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        (rect.left() - 4.0)..=(rect.right() + 4.0),
        rect.center().y,
        Stroke::new(1.0, over(tk.popover, tk.border)),
    );
}

/// Dropdown menu opened by clicking the trigger (closes when an item is clicked).
///
/// ```ignore
/// let trigger = ui.add(Button::new("Open").outline());
/// DropdownMenu::new(&trigger).show(|ui| {
///     kit::menu_label(ui, "My account");
///     kit::menu_separator(ui);
///     if kit::menu_item(ui, MenuItem::new("Profile").icon(Icon::User)).clicked() { … }
/// });
/// ```
pub struct DropdownMenu<'r> {
    trigger: &'r Response,
    width: f32,
    align: RectAlign,
    keep_open: bool,
}

impl<'r> DropdownMenu<'r> {
    pub fn new(trigger: &'r Response) -> Self {
        Self {
            trigger,
            width: 220.0,
            align: RectAlign::BOTTOM_START,
            keep_open: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Menu position relative to the trigger (e.g. `RectAlign::RIGHT_END`).
    pub fn align(mut self, align: RectAlign) -> Self {
        self.align = align;
        self
    }

    /// Aligns the menu's right edge with the trigger's.
    pub fn align_end(mut self) -> Self {
        self.align = RectAlign::BOTTOM_END;
        self
    }

    /// Clicks inside the menu keep it open (for menus with sliders or switches); it closes
    /// on clicks outside, Esc, or `ui.close()` from an item.
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    pub fn show<R>(self, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
        let close = if self.keep_open {
            PopupCloseBehavior::CloseOnClickOutside
        } else {
            PopupCloseBehavior::CloseOnClick
        };
        Popup::menu(self.trigger)
            .width(self.width)
            .gap(4.0)
            .align(self.align)
            .close_behavior(close)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.set_min_width(self.width - 8.0);
                add_contents(ui)
            })
    }
}

/// Menu opened by right-clicking the target (`ContextMenu`), styled like [`DropdownMenu`].
///
/// ```ignore
/// let row = ui.add(Label::new("Item").sense(Sense::click()));
/// ContextMenu::new(&row).show(|ui| {
///     if kit::menu_item(ui, MenuItem::new("Rename").icon(Icon::Pencil)).clicked() { … }
/// });
/// ```
pub struct ContextMenu<'r> {
    target: &'r Response,
    width: f32,
    keep_open: bool,
}

impl<'r> ContextMenu<'r> {
    pub fn new(target: &'r Response) -> Self {
        Self {
            target,
            width: 220.0,
            keep_open: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Clicks inside the menu keep it open (for menus with sliders or switches); it closes
    /// on clicks outside, Esc, or `ui.close()` from an item.
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    pub fn show<R>(self, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
        let close = if self.keep_open {
            PopupCloseBehavior::CloseOnClickOutside
        } else {
            PopupCloseBehavior::CloseOnClick
        };
        Popup::context_menu(self.target)
            .width(self.width)
            .close_behavior(close)
            .show(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.set_min_width(self.width - 8.0);
                add_contents(ui)
            })
    }
}
