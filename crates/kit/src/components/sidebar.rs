//! Sidebar parts — https://ui.shadcn.com/docs/components/sidebar

use egui::{Color32, Frame, Margin, RectAlign, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use crate::components::feedback::TooltipExt;
use crate::components::paint_focus_ring;
use crate::icons::{Icon, paint_icon};
use crate::style::t;
use crate::text::{Weight, galley};
use crate::tokens::over;

/// Side panel frame (`bg-sidebar`; the right border comes from the panel's separator line).
pub fn sidebar_frame(ui: &Ui) -> Frame {
    let tk = t(ui);
    Frame::new().fill(tk.sidebar).inner_margin(Margin::same(8))
}

/// Divider line between groups (`SidebarSeparator`), with vertical breathing room.
pub fn sidebar_separator(ui: &mut Ui) {
    let tk = t(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
    ui.painter().hline(
        (rect.left() + 8.0)..=(rect.right() - 8.0),
        rect.center().y,
        egui::Stroke::new(1.0, over(tk.sidebar, tk.sidebar_border)),
    );
}

/// Group label (`SidebarGroupLabel`: `h-8 px-2 text-xs font-medium text-sidebar-foreground/70`).
pub fn sidebar_group_label(ui: &mut Ui, label: &str) {
    let tk = t(ui);
    let g = galley(
        ui.painter(),
        label,
        12.0,
        Weight::Medium,
        Color32::PLACEHOLDER,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().galley(
        pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0),
        g,
        tk.sidebar_foreground.gamma_multiply(0.7),
    );
}

/// Group label with an icon button on the right (`SidebarGroupLabel` + `SidebarGroupAction`),
/// e.g. "+" to add an item to the group. Returns the button's response.
pub fn sidebar_group_action(ui: &mut Ui, label: &str, icon: Icon, tooltip: &str) -> Response {
    let tk = t(ui);
    let g = galley(
        ui.painter(),
        label,
        12.0,
        Weight::Medium,
        Color32::PLACEHOLDER,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().galley(
        pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0),
        g,
        tk.sidebar_foreground.gamma_multiply(0.7),
    );
    // `absolute right-3 top-3.5 size-5 rounded-md`, the icon at `size-4`.
    let button =
        egui::Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(20.0, 20.0));
    let response = ui
        .interact(
            button,
            ui.scope_id().with(("kit::group_action", label)),
            Sense::click(),
        )
        .tooltip(tooltip);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), tooltip));
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(button, tk.radius_md(), over(tk.sidebar, tk.sidebar_accent));
    }
    let color = if hovered {
        tk.sidebar_accent_foreground
    } else {
        tk.sidebar_foreground.gamma_multiply(0.7)
    };
    paint_icon(ui.painter(), button.center(), icon, 14.0, color);
    response
}

/// Navigation item (`SidebarMenuButton`): `h-8 rounded-md px-2 text-sm`, `size-4` icon.
#[must_use = "Use `kit::sidebar_menu_button(ui, …)`"]
pub struct SidebarItem {
    icon: Icon,
    label: String,
    active: bool,
    badge: Option<String>,
    collapsed: bool,
    raised: bool,
}

impl SidebarItem {
    pub fn new(icon: Icon, label: impl Into<String>) -> Self {
        Self {
            icon,
            label: label.into(),
            active: false,
            badge: None,
            collapsed: false,
            raised: false,
        }
    }

    /// "Raised" style: the active item becomes a card (background, border and shadow) with the
    /// icon in the primary color, and counters get a bordered pill. Pairs well with gray sidebars.
    pub fn raised(mut self, raised: bool) -> Self {
        self.raised = raised;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Counter on the right (`SidebarMenuBadge`).
    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Icon-only mode (`collapsible="icon"`): shows the label as a tooltip.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

pub fn sidebar_menu_button(ui: &mut Ui, item: SidebarItem) -> Response {
    let tk = t(ui);
    let width = if item.collapsed {
        32.0
    } else {
        ui.available_width()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(Role::Link, ui.is_enabled(), item.active, &item.label)
    });

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hovered = response.hovered();
        let accent_bg = over(tk.sidebar, tk.sidebar_accent);
        // Raised-style card background (white in light; one shade above the sidebar in dark).
        let card_bg = if tk.dark { accent_bg } else { tk.background };
        let border = over(tk.sidebar, tk.sidebar_border);
        if item.raised && item.active {
            painter.add(tk.shadow_xs().as_shape(rect, tk.radius_md()));
            painter.rect(
                rect,
                tk.radius_md(),
                card_bg,
                egui::Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
        } else if item.active || hovered {
            let bg = if item.raised {
                over(tk.sidebar, tk.sidebar_accent.gamma_multiply(0.7))
            } else {
                accent_bg
            };
            painter.rect_filled(rect, tk.radius_md(), bg);
        }
        let fg = if item.active || hovered {
            tk.sidebar_accent_foreground
        } else if item.raised {
            tk.sidebar_foreground.gamma_multiply(0.78)
        } else {
            tk.sidebar_foreground
        };
        let icon_color = if item.raised && item.active {
            tk.sidebar_primary
        } else if item.raised && !hovered {
            tk.muted_foreground
        } else {
            fg
        };
        let weight = if item.active {
            Weight::Medium
        } else {
            Weight::Regular
        };
        let icon_x = if item.collapsed {
            rect.center().x
        } else {
            rect.left() + 16.0
        };
        paint_icon(
            painter,
            pos2(icon_x, rect.center().y),
            item.icon,
            16.0,
            icon_color,
        );
        if !item.collapsed {
            let g = galley(
                painter,
                item.label.clone(),
                14.0,
                weight,
                Color32::PLACEHOLDER,
            );
            painter.galley(
                pos2(rect.left() + 32.0, rect.center().y - g.size().y / 2.0),
                g,
                fg,
            );
            if let Some(badge) = &item.badge {
                let g = galley(
                    painter,
                    badge.clone(),
                    12.0,
                    Weight::Medium,
                    Color32::PLACEHOLDER,
                );
                if item.raised {
                    let pill = egui::Rect::from_center_size(
                        pos2(
                            rect.right() - 6.0 - (g.size().x + 12.0) / 2.0,
                            rect.center().y,
                        ),
                        vec2(g.size().x + 12.0, 20.0),
                    );
                    painter.rect(
                        pill,
                        tk.radius_sm().max(4.0),
                        card_bg,
                        egui::Stroke::new(1.0, border),
                        egui::StrokeKind::Inside,
                    );
                    painter.galley(pill.center() - g.size() / 2.0, g, tk.foreground);
                } else {
                    painter.galley(
                        pos2(
                            rect.right() - 8.0 - g.size().x,
                            rect.center().y - g.size().y / 2.0,
                        ),
                        g,
                        fg,
                    );
                }
            }
        }
        if response.has_focus() {
            paint_focus_ring(ui, rect, tk.radius_md(), &tk);
        }
    }
    if item.collapsed {
        response.tooltip_at(item.label, RectAlign::RIGHT)
    } else {
        response
    }
}

/// Large sidebar block (`SidebarMenuButton size="lg"`): a 32×32 `rounded-lg` square with an
/// icon or initials, a title and subtitle, and an optional icon on the right.
/// Used for the brand at the top and for the user in the footer.
#[must_use = "Use `kit::sidebar_block(ui, …)`"]
pub struct SidebarBlock {
    title: String,
    subtitle: String,
    icon: Option<Icon>,
    initials: Option<String>,
    trailing: Option<Icon>,
    collapsed: bool,
    filled: bool,
}

impl SidebarBlock {
    /// Brand/logo: a square filled with `sidebar-primary` and the icon.
    pub fn brand(icon: Icon, title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            icon: Some(icon),
            initials: None,
            trailing: None,
            collapsed: false,
            filled: true,
        }
    }

    /// User: avatar with initials, name, email and a menu chevron.
    pub fn user(name: impl Into<String>, email: impl Into<String>) -> Self {
        let name = name.into();
        let initials = name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .flat_map(char::to_uppercase)
            .collect();
        Self {
            title: name,
            subtitle: email.into(),
            icon: None,
            initials: Some(initials),
            trailing: Some(Icon::ChevronsUpDown),
            collapsed: false,
            filled: false,
        }
    }

    pub fn trailing(mut self, icon: Icon) -> Self {
        self.trailing = Some(icon);
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

pub fn sidebar_block(ui: &mut Ui, block: SidebarBlock) -> Response {
    let tk = t(ui);
    let width = if block.collapsed {
        32.0
    } else {
        ui.available_width()
    };
    let height = if block.collapsed { 32.0 } else { 48.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &block.title));

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() && !block.collapsed {
            painter.rect_filled(rect, tk.radius_md(), over(tk.sidebar, tk.sidebar_accent));
        }
        // No subtitle: compact single-line brand (26×26 logo + larger name).
        let single = block.subtitle.is_empty();
        let side = if single { 26.0 } else { 32.0 };
        let square = egui::Rect::from_center_size(
            pos2(
                if block.collapsed {
                    rect.center().x
                } else {
                    rect.left() + 8.0 + side / 2.0
                },
                rect.center().y,
            ),
            vec2(side, side),
        );
        let (bg, fg) = if block.filled {
            (tk.sidebar_primary, tk.sidebar_primary_foreground)
        } else {
            (
                over(tk.sidebar, tk.sidebar_accent),
                tk.sidebar_accent_foreground,
            )
        };
        let square_radius = if single {
            tk.radius_md().max(6.0)
        } else {
            tk.radius_lg()
        };
        painter.rect_filled(square, square_radius, bg);
        if let Some(icon) = block.icon {
            paint_icon(painter, square.center(), icon, 16.0, fg);
        } else if let Some(initials) = &block.initials {
            let g = galley(
                painter,
                initials.clone(),
                12.0,
                Weight::Medium,
                Color32::PLACEHOLDER,
            );
            painter.galley(square.center() - g.size() / 2.0, g, fg);
        }
        if !block.collapsed {
            let x = square.right() + 8.0;
            let trailing_w = if block.trailing.is_some() { 24.0 } else { 0.0 };
            let max_w = (rect.right() - 8.0 - trailing_w - x).max(0.0);
            let title = galley(
                painter,
                block.title.clone(),
                if single { 18.0 } else { 14.0 },
                Weight::Semibold,
                Color32::PLACEHOLDER,
            );
            let sub = galley(
                painter,
                block.subtitle.clone(),
                12.0,
                Weight::Regular,
                Color32::PLACEHOLDER,
            );
            let clip =
                egui::Rect::from_min_max(pos2(x, rect.top()), pos2(x + max_w, rect.bottom()));
            let p = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
            let total = title.size().y + if single { 0.0 } else { sub.size().y };
            let y = rect.center().y - total / 2.0;
            let sub_h = title.size().y;
            p.galley(pos2(x, y), title, tk.sidebar_foreground);
            p.galley(
                pos2(x, y + sub_h),
                sub,
                tk.sidebar_foreground.gamma_multiply(0.7),
            );
            if let Some(icon) = block.trailing {
                paint_icon(
                    painter,
                    pos2(rect.right() - 16.0, rect.center().y),
                    icon,
                    16.0,
                    tk.sidebar_foreground.gamma_multiply(0.7),
                );
            }
        }
        if response.has_focus() {
            paint_focus_ring(ui, rect, tk.radius_md(), &tk);
        }
    }
    if block.collapsed {
        response.tooltip_at(block.title, RectAlign::RIGHT)
    } else {
        response
    }
}
