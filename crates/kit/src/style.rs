//! Theme installation: fonts, mapping tokens to `egui::Style`, and token access.

use std::sync::Arc;

use egui::{
    Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Id, Margin,
    Stroke, TextStyle, Theme, ThemePreference, Visuals, style::HandleShape, vec2,
};
use serde::{Deserialize, Serialize};

use crate::icons::Icon;
use crate::tokens::{ThemeConfig, Tokens, over};

/// Color mode chosen by the user (shadcn's `ModeToggle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    // The aliases read settings saved before the variants were renamed to English.
    #[default]
    #[serde(alias = "Sistema")]
    System,
    #[serde(alias = "Claro")]
    Light,
    #[serde(alias = "Escuro")]
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System];

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "Sistema",
            ThemeMode::Light => "Claro",
            ThemeMode::Dark => "Escuro",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            ThemeMode::System => Icon::Monitor,
            ThemeMode::Light => Icon::Sun,
            ThemeMode::Dark => Icon::Moon,
        }
    }

    /// Next mode in the System → Light → Dark cycle,
    /// for a toggle shortcut.
    pub fn next(self) -> Self {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }

    pub fn preference(self) -> ThemePreference {
        match self {
            ThemeMode::System => ThemePreference::System,
            ThemeMode::Light => ThemePreference::Light,
            ThemeMode::Dark => ThemePreference::Dark,
        }
    }
}

const GEIST: &[u8] = include_bytes!("../assets/fonts/Geist-Variable.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../assets/fonts/GeistMono-Variable.ttf");

/// Font family name for the Lucide icons.
pub const ICON_FAMILY: &str = "lucide";

#[derive(Clone)]
struct ThemeState {
    config: ThemeConfig,
    light: Tokens,
    dark: Tokens,
}

fn state_id() -> Id {
    Id::unique("kit::theme")
}

/// Installs the fonts (Geist, Geist Mono, Lucide) and applies the theme.
/// Call once when creating the app.
pub fn install(ctx: &Context, config: ThemeConfig) {
    install_fonts(ctx);
    set_theme(ctx, config);
}

/// Switches the theme at runtime (base color, theme color, radius).
pub fn set_theme(ctx: &Context, config: ThemeConfig) {
    let light = Tokens::resolve(&config, false);
    let dark = Tokens::resolve(&config, true);

    ctx.set_visuals_of(Theme::Light, visuals(&light));
    ctx.set_visuals_of(Theme::Dark, visuals(&dark));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Heading, FontId::proportional(20.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();

        let s = &mut style.spacing;
        s.item_spacing = vec2(8.0, 8.0);
        s.button_padding = vec2(16.0, 8.0);
        s.interact_size.y = 36.0; // h-9
        s.window_margin = Margin::same(16);
        s.menu_margin = Margin::same(4);
        s.icon_width = 16.0;
        s.icon_width_inner = 10.0;
        s.icon_spacing = 8.0;
        s.combo_width = 180.0;
        s.text_edit_width = 260.0;
        s.slider_width = 200.0;
        s.slider_rail_height = 6.0;
        // Thin solid bar: reserves space instead of floating over the cards.
        let mut scroll = egui::style::ScrollStyle::solid();
        scroll.bar_width = 6.0;
        scroll.bar_inner_margin = 8.0;
        scroll.bar_outer_margin = 0.0;
        scroll.handle_min_length = 24.0;
        s.scroll = scroll;

        style.animation_time = 0.15;
    });

    ctx.data_mut(|d| {
        d.insert_temp(
            state_id(),
            ThemeState {
                config,
                light,
                dark,
            },
        )
    });
}

/// The currently installed theme configuration.
pub fn theme_config(ctx: &Context) -> ThemeConfig {
    ctx.data(|d| d.get_temp::<ThemeState>(state_id()))
        .map(|s| s.config)
        .unwrap_or_default()
}

/// Tokens for the active theme (light/dark according to `ctx.theme()`).
pub fn tokens(ctx: &Context) -> Tokens {
    let dark = ctx.theme() == Theme::Dark;
    match ctx.data(|d| d.get_temp::<ThemeState>(state_id())) {
        Some(state) if dark => state.dark,
        Some(state) => state.light,
        None => Tokens::resolve(&ThemeConfig::default(), dark),
    }
}

/// Shorthand: tokens from a `Ui`.
pub fn t(ui: &egui::Ui) -> Tokens {
    tokens(ui.ctx())
}

/// Tokens for controls drawn over video or photos: the dark set of the installed theme,
/// whatever the color mode, so the controls read on dark pictures in both themes.
pub fn media_tokens(ctx: &Context) -> Tokens {
    match ctx.data(|d| d.get_temp::<ThemeState>(state_id())) {
        Some(state) => state.dark,
        None => Tokens::resolve(&ThemeConfig::default(), true),
    }
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    fonts
        .font_data
        .insert("Geist".to_owned(), Arc::new(FontData::from_static(GEIST)));
    fonts.font_data.insert(
        "GeistMono".to_owned(),
        Arc::new(FontData::from_static(GEIST_MONO)),
    );
    fonts.font_data.insert(
        ICON_FAMILY.to_owned(),
        Arc::new(
            FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES).tweak(FontTweak {
                // Lucide glyphs sit slightly above the center of the line box.
                y_offset_factor: 0.08,
                ..Default::default()
            }),
        ),
    );

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "Geist".to_owned());
        // Allows icons in the middle of regular text.
        list.push(ICON_FAMILY.to_owned());
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        list.insert(0, "GeistMono".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name(ICON_FAMILY.into()),
        vec![ICON_FAMILY.to_owned()],
    );

    ctx.set_fonts(fonts);
}

/// Maps the tokens to egui's `Visuals`, so native widgets
/// (scroll, TextEdit, ComboBox, tooltips, menus, egui_plot…) follow the same theme.
fn visuals(t: &Tokens) -> Visuals {
    let mut v = if t.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let md = CornerRadius::from(t.radius_md());

    v.panel_fill = t.background;
    v.window_fill = t.popover;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.window_corner_radius = CornerRadius::from(t.radius_lg());
    v.menu_corner_radius = md;
    v.window_shadow = t.shadow_lg();
    v.popup_shadow = t.shadow_md();

    v.extreme_bg_color = t.input_background();
    v.text_edit_bg_color = Some(t.input_background());
    v.faint_bg_color = over(t.background, t.muted.gamma_multiply(0.5));
    v.code_bg_color = t.muted;
    v.hyperlink_color = t.primary;
    v.warn_fg_color = t.warning;
    v.error_fg_color = t.destructive;
    v.weak_text_color = Some(t.muted_foreground);

    v.selection.bg_fill = over(t.background, t.primary.gamma_multiply(0.18));
    v.selection.stroke = Stroke::new(1.0, t.foreground);
    v.slider_trailing_fill = true;
    v.handle_shape = HandleShape::Circle;
    v.striped = false;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.card;
    w.noninteractive.weak_bg_fill = t.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.foreground);
    w.noninteractive.corner_radius = md;

    w.inactive.bg_fill = over(t.background, t.muted);
    w.inactive.weak_bg_fill = over(t.background, t.secondary);
    w.inactive.bg_stroke = Stroke::new(1.0, over(t.background, t.input));
    w.inactive.fg_stroke = Stroke::new(1.0, t.foreground);
    w.inactive.corner_radius = md;
    w.inactive.expansion = 0.0;

    let hover = over(t.background, t.accent);
    w.hovered.bg_fill = hover;
    w.hovered.weak_bg_fill = hover;
    w.hovered.bg_stroke = Stroke::new(1.0, over(t.background, t.input));
    w.hovered.fg_stroke = Stroke::new(1.0, t.accent_foreground);
    w.hovered.corner_radius = md;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = hover;
    w.active.weak_bg_fill = hover;
    w.active.bg_stroke = Stroke::new(1.0, t.ring);
    w.active.fg_stroke = Stroke::new(1.0, t.accent_foreground);
    w.active.corner_radius = md;
    w.active.expansion = 0.0;

    w.open = w.hovered;
    v
}
