//! Design tokens in the shadcn/ui format.
//!
//! The names follow shadcn's CSS variables (`--background`, `--primary`,
//! `--muted-foreground`…), and the values come from the Tailwind scales used by the
//! official themes (Zinc/Slate/Stone/Gray/Neutral base colors + theme colors).

use egui::{Color32, Shadow};
use serde::{Deserialize, Serialize};

/// Base color (the neutral scale that defines background, borders and text).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BaseColor {
    #[default]
    Zinc,
    Slate,
    Stone,
    Gray,
    Neutral,
}

impl BaseColor {
    pub const ALL: [BaseColor; 5] = [
        BaseColor::Zinc,
        BaseColor::Slate,
        BaseColor::Stone,
        BaseColor::Gray,
        BaseColor::Neutral,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BaseColor::Zinc => "Zinc",
            BaseColor::Slate => "Slate",
            BaseColor::Stone => "Stone",
            BaseColor::Gray => "Gray",
            BaseColor::Neutral => "Neutral",
        }
    }

    /// Tailwind scale 50, 100, 200 … 900, 950.
    fn scale(self) -> [Color32; 11] {
        let hexes: [u32; 11] = match self {
            BaseColor::Zinc => [
                0xfafafa, 0xf4f4f5, 0xe4e4e7, 0xd4d4d8, 0xa1a1aa, 0x71717a, 0x52525b, 0x3f3f46,
                0x27272a, 0x18181b, 0x09090b,
            ],
            BaseColor::Slate => [
                0xf8fafc, 0xf1f5f9, 0xe2e8f0, 0xcbd5e1, 0x94a3b8, 0x64748b, 0x475569, 0x334155,
                0x1e293b, 0x0f172a, 0x020617,
            ],
            BaseColor::Stone => [
                0xfafaf9, 0xf5f5f4, 0xe7e5e4, 0xd6d3d1, 0xa8a29e, 0x78716c, 0x57534e, 0x44403c,
                0x292524, 0x1c1917, 0x0c0a09,
            ],
            BaseColor::Gray => [
                0xf9fafb, 0xf3f4f6, 0xe5e7eb, 0xd1d5db, 0x9ca3af, 0x6b7280, 0x4b5563, 0x374151,
                0x1f2937, 0x111827, 0x030712,
            ],
            BaseColor::Neutral => [
                0xfafafa, 0xf5f5f5, 0xe5e5e5, 0xd4d4d4, 0xa3a3a3, 0x737373, 0x525252, 0x404040,
                0x262626, 0x171717, 0x0a0a0a,
            ],
        };
        hexes.map(hex)
    }
}

/// Theme color: overrides `primary` and `ring` (as in shadcn's themes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeColor {
    /// Neutral primary (black in light mode, near-white in dark mode) — shadcn's classic look.
    #[default]
    Default,
    Blue,
    /// Extension (not in shadcn): sky blue, lighter and less violet than `Blue`.
    Sky,
    Green,
    Orange,
    Red,
    Rose,
    Violet,
    Yellow,
}

impl ThemeColor {
    pub const ALL: [ThemeColor; 9] = [
        ThemeColor::Default,
        ThemeColor::Blue,
        ThemeColor::Sky,
        ThemeColor::Green,
        ThemeColor::Orange,
        ThemeColor::Red,
        ThemeColor::Rose,
        ThemeColor::Violet,
        ThemeColor::Yellow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeColor::Default => "Padrão",
            ThemeColor::Blue => "Azul",
            ThemeColor::Sky => "Céu",
            ThemeColor::Green => "Verde",
            ThemeColor::Orange => "Laranja",
            ThemeColor::Red => "Vermelho",
            ThemeColor::Rose => "Rosa",
            ThemeColor::Violet => "Violeta",
            ThemeColor::Yellow => "Amarelo",
        }
    }

    /// `(primary, primary_foreground)` for light and dark mode.
    fn primary(self, dark: bool) -> Option<(Color32, Color32)> {
        let (light, dark_pair) = match self {
            ThemeColor::Default => return None,
            ThemeColor::Blue => ((0x2563eb, 0xf8fafc), (0x3b82f6, 0x0f172a)),
            ThemeColor::Sky => ((0x1a8cea, 0xffffff), (0x3d9ff0, 0xffffff)),
            ThemeColor::Green => ((0x16a34a, 0xf0fdf4), (0x22c55e, 0x052e16)),
            ThemeColor::Orange => ((0xf97316, 0xfafaf9), (0xea580c, 0xfafaf9)),
            ThemeColor::Red => ((0xdc2626, 0xfef2f2), (0xdc2626, 0xfef2f2)),
            ThemeColor::Rose => ((0xe11d48, 0xfff1f2), (0xe11d48, 0xfff1f2)),
            ThemeColor::Violet => ((0x7c3aed, 0xfafafa), (0x6d28d9, 0xfafafa)),
            ThemeColor::Yellow => ((0xfacc15, 0x422006), (0xfacc15, 0x422006)),
        };
        let (p, f) = if dark { dark_pair } else { light };
        Some((hex(p), hex(f)))
    }

    /// Swatch for theme pickers.
    pub fn swatch(self, base: BaseColor) -> Color32 {
        self.primary(false)
            .map(|(p, _)| p)
            .unwrap_or_else(|| base.scale()[9])
    }
}

/// Persistable theme configuration (the equivalent of shadcn's `components.json` + CSS).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub base: BaseColor,
    pub color: ThemeColor,
    /// Base radius in points (shadcn: `--radius`, default 0.625rem = 10px).
    pub radius: f32,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            base: BaseColor::Zinc,
            color: ThemeColor::Default,
            radius: 10.0,
        }
    }
}

/// Hues for categories and types (tinted icons, badges, avatars), from the Tailwind
/// palette: shade 600 in the light theme and 400 in the dark one, for contrast against
/// the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hue {
    Red,
    Orange,
    Amber,
    Green,
    Emerald,
    Teal,
    Sky,
    Blue,
    Violet,
    Pink,
}

impl Hue {
    pub const ALL: [Hue; 10] = [
        Hue::Red,
        Hue::Orange,
        Hue::Amber,
        Hue::Green,
        Hue::Emerald,
        Hue::Teal,
        Hue::Sky,
        Hue::Blue,
        Hue::Violet,
        Hue::Pink,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Hue::Red => "red",
            Hue::Orange => "orange",
            Hue::Amber => "amber",
            Hue::Green => "green",
            Hue::Emerald => "emerald",
            Hue::Teal => "teal",
            Hue::Sky => "sky",
            Hue::Blue => "blue",
            Hue::Violet => "violet",
            Hue::Pink => "pink",
        }
    }

    /// (600, 400) from the Tailwind scale.
    fn shades(self) -> (u32, u32) {
        match self {
            Hue::Red => (0xdc2626, 0xf87171),
            Hue::Orange => (0xea580c, 0xfb923c),
            Hue::Amber => (0xd97706, 0xfbbf24),
            Hue::Green => (0x16a34a, 0x4ade80),
            Hue::Emerald => (0x059669, 0x34d399),
            Hue::Teal => (0x0d9488, 0x2dd4bf),
            Hue::Sky => (0x0284c7, 0x38bdf8),
            Hue::Blue => (0x2563eb, 0x60a5fa),
            Hue::Violet => (0x7c3aed, 0xa78bfa),
            Hue::Pink => (0xdb2777, 0xf472b6),
        }
    }
}

/// Radius options offered by shadcn (0, 0.3, 0.5, 0.625, 0.75, 1 rem).
pub const RADIUS_OPTIONS: [f32; 6] = [0.0, 4.8, 8.0, 10.0, 12.0, 16.0];

/// All color tokens + radius of a resolved theme (light or dark).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub background: Color32,
    pub foreground: Color32,
    pub card: Color32,
    pub card_foreground: Color32,
    pub popover: Color32,
    pub popover_foreground: Color32,
    pub primary: Color32,
    pub primary_foreground: Color32,
    pub secondary: Color32,
    pub secondary_foreground: Color32,
    pub muted: Color32,
    pub muted_foreground: Color32,
    pub accent: Color32,
    pub accent_foreground: Color32,
    pub destructive: Color32,
    pub destructive_foreground: Color32,
    pub border: Color32,
    pub input: Color32,
    pub ring: Color32,
    pub chart: [Color32; 5],
    pub sidebar: Color32,
    pub sidebar_foreground: Color32,
    pub sidebar_primary: Color32,
    pub sidebar_primary_foreground: Color32,
    pub sidebar_accent: Color32,
    pub sidebar_accent_foreground: Color32,
    pub sidebar_border: Color32,
    /// Extensions (not in base shadcn, but common in real-world projects).
    pub success: Color32,
    pub warning: Color32,
    pub info: Color32,
    pub radius: f32,
}

impl Tokens {
    pub fn resolve(config: &ThemeConfig, dark: bool) -> Self {
        let s = config.base.scale();
        let mut t = if dark {
            Self {
                dark: true,
                background: s[10],
                foreground: s[0],
                card: s[9],
                card_foreground: s[0],
                popover: s[9],
                popover_foreground: s[0],
                primary: s[2],
                primary_foreground: s[9],
                secondary: s[8],
                secondary_foreground: s[0],
                muted: s[8],
                muted_foreground: s[4],
                accent: s[8],
                accent_foreground: s[0],
                destructive: hex(0xff6467),
                destructive_foreground: hex(0xffffff),
                // Translucent borders, as in shadcn v4 (oklch(1 0 0 / 10%)).
                border: Color32::from_white_alpha(26),
                input: Color32::from_white_alpha(38),
                ring: s[5],
                chart: [
                    hex(0x1447e6),
                    hex(0x00bc7d),
                    hex(0xfe9a00),
                    hex(0xad46ff),
                    hex(0xff2056),
                ],
                sidebar: s[9],
                sidebar_foreground: s[0],
                sidebar_primary: hex(0x1447e6),
                sidebar_primary_foreground: s[0],
                sidebar_accent: s[8],
                sidebar_accent_foreground: s[0],
                sidebar_border: Color32::from_white_alpha(26),
                success: hex(0x22c55e),
                warning: hex(0xf59e0b),
                info: hex(0x3b82f6),
                radius: config.radius,
            }
        } else {
            Self {
                dark: false,
                background: Color32::WHITE,
                foreground: s[10],
                card: Color32::WHITE,
                card_foreground: s[10],
                popover: Color32::WHITE,
                popover_foreground: s[10],
                primary: s[9],
                primary_foreground: s[0],
                secondary: s[1],
                secondary_foreground: s[9],
                muted: s[1],
                muted_foreground: s[5],
                accent: s[1],
                accent_foreground: s[9],
                destructive: hex(0xe7000b),
                destructive_foreground: hex(0xffffff),
                border: s[2],
                input: s[2],
                ring: s[4],
                chart: [
                    hex(0xf54900),
                    hex(0x009689),
                    hex(0x104e64),
                    hex(0xffb900),
                    hex(0xfe9a00),
                ],
                sidebar: s[0],
                sidebar_foreground: s[10],
                sidebar_primary: s[9],
                sidebar_primary_foreground: s[0],
                sidebar_accent: s[1],
                sidebar_accent_foreground: s[9],
                sidebar_border: s[2],
                success: hex(0x16a34a),
                warning: hex(0xd97706),
                info: hex(0x2563eb),
                radius: config.radius,
            }
        };

        if let Some((primary, fg)) = config.color.primary(dark) {
            t.primary = primary;
            t.primary_foreground = fg;
            t.ring = primary;
            t.sidebar_primary = primary;
            t.sidebar_primary_foreground = fg;
        }
        t
    }

    /// A hue's color adjusted to the theme (600 in light, 400 in dark).
    pub fn hue(&self, hue: Hue) -> Color32 {
        let (light, dark) = hue.shades();
        hex(if self.dark { dark } else { light })
    }

    // --- Radii (Tailwind's rounded-sm/md/lg/xl, derived from --radius) ---------

    pub fn radius_sm(&self) -> f32 {
        (self.radius - 4.0).max(0.0)
    }

    pub fn radius_md(&self) -> f32 {
        (self.radius - 2.0).max(0.0)
    }

    pub fn radius_lg(&self) -> f32 {
        self.radius
    }

    pub fn radius_xl(&self) -> f32 {
        if self.radius == 0.0 {
            0.0
        } else {
            self.radius + 4.0
        }
    }

    // --- Shadows (shadow-xs/sm/md/lg) --------------------------------------------

    pub fn shadow_xs(&self) -> Shadow {
        self.shadow(1, 2, 0, if self.dark { 40 } else { 10 })
    }

    pub fn shadow_sm(&self) -> Shadow {
        self.shadow(1, 3, 0, if self.dark { 60 } else { 18 })
    }

    pub fn shadow_md(&self) -> Shadow {
        self.shadow(4, 12, 0, if self.dark { 90 } else { 22 })
    }

    pub fn shadow_lg(&self) -> Shadow {
        self.shadow(10, 30, 0, if self.dark { 120 } else { 28 })
    }

    fn shadow(&self, y: i8, blur: u8, spread: u8, alpha: u8) -> Shadow {
        Shadow {
            offset: [0, y],
            blur,
            spread,
            color: Color32::from_black_alpha(alpha),
        }
    }

    // --- Utilities -----------------------------------------------------------------

    /// Input field background (`bg-transparent` in light, `bg-input/30` in dark).
    pub fn input_background(&self) -> Color32 {
        if self.dark {
            over(self.background, self.input.gamma_multiply(0.3))
        } else {
            self.background
        }
    }

    /// Focus ring (`ring-ring/50`, 3px).
    pub fn focus_ring(&self) -> Color32 {
        self.ring.gamma_multiply(0.5)
    }
}

/// Color from `0xRRGGBB`.
pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Composites `top` (premultiplied, possibly translucent) over an opaque `bottom`.
pub fn over(bottom: Color32, top: Color32) -> Color32 {
    let a = top.a() as f32 / 255.0;
    let c = |b: u8, t: u8| (t as f32 + b as f32 * (1.0 - a)).round().min(255.0) as u8;
    Color32::from_rgb(
        c(bottom.r(), top.r()),
        c(bottom.g(), top.g()),
        c(bottom.b(), top.b()),
    )
}

/// Simple gamma-space interpolation between two opaque colors.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}
