//! Lucide icons (shadcn/ui's default set), rendered from the icon font.
//!
//! ```ignore
//! ui.add(kit::icon(Icon::Settings));
//! ui.add(kit::icon(Icon::Trash2).size(14.0).color(t.destructive));
//! ```

use egui::{
    Color32, FontFamily, FontId, Painter, Pos2, Response, RichText, Sense, Ui, Widget, vec2,
};
pub use lucide_icons::Icon;

use crate::style::{ICON_FAMILY, t};

/// shadcn's default size (`size-4`).
pub const DEFAULT_SIZE: f32 = 16.0;

/// The Lucide icon font, for drawing icons outside egui (e.g. the tray icon).
pub fn font_bytes() -> &'static [u8] {
    lucide_icons::LUCIDE_FONT_BYTES
}

pub fn family() -> FontFamily {
    FontFamily::Name(ICON_FAMILY.into())
}

/// `RichText` with the icon glyph — useful inside egui's native labels and buttons.
pub fn icon_text(icon: Icon, size: f32) -> RichText {
    RichText::new(icon.unicode().to_string())
        .family(family())
        .size(size)
}

/// Every Lucide icon with its kebab-case name (e.g. `"layout-dashboard"`), in alphabetical order.
/// Built once by scanning the font's Private Use Area.
pub fn all_icons() -> &'static [(Icon, String)] {
    static ALL: std::sync::OnceLock<Vec<(Icon, String)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut list: Vec<(Icon, String)> = ('\u{e000}'..='\u{f8ff}')
            .filter_map(|c| Icon::try_from(c).ok())
            .map(|i| (i, i.to_string()))
            .collect();
        list.sort_by(|a, b| a.1.cmp(&b.1));
        list.dedup_by(|a, b| a.0.unicode() == b.0.unicode());
        list
    })
}

/// Paints the icon centered on `center`.
pub fn paint_icon(painter: &Painter, center: Pos2, icon: Icon, size: f32, color: Color32) {
    let galley = painter.layout_no_wrap(
        icon.unicode().to_string(),
        FontId::new(size, family()),
        color,
    );
    let pos = center - galley.size() / 2.0;
    painter.galley(pos, galley, color);
}

/// Icon widget with configurable size and color.
#[must_use = "Use `ui.add(...)`"]
pub struct IconWidget {
    icon: Icon,
    size: f32,
    color: Option<Color32>,
}

/// Creates an icon (16pt, current text color).
pub fn icon(icon: Icon) -> IconWidget {
    IconWidget {
        icon,
        size: DEFAULT_SIZE,
        color: None,
    }
}

impl IconWidget {
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Uses `muted-foreground`.
    pub fn muted(mut self, ui: &Ui) -> Self {
        self.color = Some(t(ui).muted_foreground);
        self
    }
}

impl Widget for IconWidget {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(self.size, self.size), Sense::hover());
        if ui.is_rect_visible(rect) {
            let color = self.color.unwrap_or_else(|| t(ui).foreground);
            paint_icon(ui.painter(), rect.center(), self.icon, self.size, color);
        }
        response
    }
}
