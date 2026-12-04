//! Card — https://ui.shadcn.com/docs/components/card

use egui::{Align, Frame, InnerResponse, Layout, Margin, Stroke, Ui};

use crate::style::t;
use crate::text::{Weight, text};
use crate::tokens::over;

/// Bordered container with `rounded-xl` and `shadow-sm`.
///
/// ```ignore
/// Card::new().show(ui, |ui| {
///     kit::card_header(ui, "Account", "Manage your details");
///     /* content */
/// });
/// ```
#[must_use = "Call `.show(ui, …)`"]
pub struct Card {
    padding: i8,
    fill_width: bool,
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Card {
    pub fn new() -> Self {
        Self {
            padding: 24,
            fill_width: true,
        }
    }

    /// Inner padding (default 24, like `py-6 px-6`).
    pub fn padding(mut self, padding: i8) -> Self {
        self.padding = padding;
        self
    }

    /// By default the card takes the available width; `false` fits it to the content.
    pub fn fill_width(mut self, fill: bool) -> Self {
        self.fill_width = fill;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let tk = t(ui);
        Frame::new()
            .fill(tk.card)
            .stroke(Stroke::new(1.0, over(tk.background, tk.border)))
            .corner_radius(tk.radius_xl())
            .shadow(tk.shadow_sm())
            .inner_margin(Margin::same(self.padding))
            .show(ui, |ui| {
                if self.fill_width {
                    ui.set_min_width(ui.available_width());
                }
                add_contents(ui)
            })
    }
}

/// `CardTitle`: `font-semibold leading-none`.
pub fn card_title(ui: &mut Ui, title: impl Into<String>) {
    let c = t(ui).card_foreground;
    ui.label(text(title, 16.0, Weight::Semibold).color(c));
}

/// `CardDescription`: `text-sm text-muted-foreground`.
pub fn card_description(ui: &mut Ui, description: impl Into<String>) {
    let c = t(ui).muted_foreground;
    ui.label(text(description, 14.0, Weight::Regular).color(c));
}

/// Title + description + spacing before the content.
pub fn card_header(ui: &mut Ui, title: impl Into<String>, description: impl Into<String>) {
    let description = description.into();
    card_title(ui, title);
    if !description.is_empty() {
        ui.add_space(-4.0);
        card_description(ui, description);
    }
    ui.add_space(12.0);
}

/// Header with a right-aligned action (`CardAction`).
pub fn card_header_action(
    ui: &mut Ui,
    title: impl Into<String>,
    description: impl Into<String>,
    action: impl FnOnce(&mut Ui),
) {
    let (title, description) = (title.into(), description.into());
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            card_title(ui, title);
            if !description.is_empty() {
                ui.add_space(-4.0);
                card_description(ui, description);
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Min), action);
    });
    ui.add_space(12.0);
}

/// Footer: a horizontal row with spacing above it (`CardFooter`).
pub fn card_footer<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(12.0);
    ui.horizontal(add_contents).inner
}
