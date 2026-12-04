//! Lottie animations.
//!
//! [`velato`] parses and animates the file, [`vello_cpu`] rasterizes each frame at the
//! screen's real pixel size, and the frame is shown as an egui texture. Everything is pure
//! Rust: no GPU work beyond the texture upload, and no C++ toolchain.
//!
//! Colors follow the theme: an animation uses placeholder colors (sRGB `255, 0, slot`,
//! see [`token_for_slot`]) that are replaced with theme tokens when a frame is drawn, so one
//! file works in both themes and with any accent color. Other colors are drawn as they are.
//!
//! ```ignore
//! static STAGE: LazyLock<LottieAsset> = LazyLock::new(|| {
//!     LottieAsset::from_slice(include_bytes!("stage.json")).expect("bundled animation")
//! });
//! ui.add(Lottie::new(&STAGE).width(160.0));
//! ```
//!
//! Only frames that change are drawn: the last frame is cached per widget, and a repaint is
//! requested at the animation's frame rate only while the widget is visible. During a
//! [capture](crate::capture) animations show their poster frame.

use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use egui::{
    Color32, ColorImage, Id, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, Vec2,
    Widget, pos2,
};
use velato::model::{ImageAsset, fixed};
use velato::{Composition, RenderSink, Renderer};
use vello_cpu::kurbo::{Affine, Shape};
use vello_cpu::peniko::{BlendMode, Brush, Color, Fill};
use vello_cpu::{PaintType, Pixmap, RenderContext, Resources};

use crate::Tokens;
use crate::style::t;

/// Largest side drawn, in physical pixels.
const MAX_SIDE: f32 = 2048.0;
/// Curve flattening tolerance, in the animation's own units.
const TOLERANCE: f64 = 0.05;

/// Theme token behind a placeholder slot (`blue` of an sRGB `255, 0, blue` color).
pub fn token_for_slot(tokens: &Tokens, slot: u8) -> Option<Color32> {
    Some(match slot {
        0xC8 => tokens.foreground,
        0xC9 => tokens.muted_foreground,
        0xCA => tokens.border,
        0xCB => tokens.muted,
        0xCC => tokens.card,
        0xCD => tokens.primary,
        0xCE => tokens.primary_foreground,
        0xCF => tokens.destructive,
        0xD0 => tokens.success,
        0xD1 => tokens.background,
        0xD2 => tokens.warning,
        _ => return None,
    })
}

/// A parsed animation. Parse once (e.g. in a `LazyLock`) and share it between widgets.
pub struct LottieAsset {
    composition: Composition,
    poster: f64,
}

impl LottieAsset {
    /// Parses a Lottie JSON file.
    pub fn from_slice(json: &[u8]) -> Result<Self, velato::Error> {
        let composition = Composition::from_slice(json)?;
        let poster = composition.frames.start;
        Ok(Self {
            composition,
            poster,
        })
    }

    /// Frame shown when the animation isn't playing (paused, or during a capture).
    /// Defaults to the first frame; pick one where everything is visible.
    pub fn poster(mut self, frame: f64) -> Self {
        self.poster = frame;
        self
    }

    /// Size the animation was made at, in points.
    pub fn size(&self) -> Vec2 {
        Vec2::new(
            self.composition.width as f32,
            self.composition.height as f32,
        )
    }

    /// Frame range of one loop, in the animation's frames.
    pub fn frames(&self) -> std::ops::Range<f64> {
        self.composition.frames.clone()
    }

    /// Draws one frame into an image of `size` physical pixels (fitted and centered),
    /// with the colors of `tokens`. For previews and snapshot tests.
    pub fn render_frame(&self, frame: f64, size: [u16; 2], tokens: &Tokens) -> ColorImage {
        Player::default().rasterize(&self.composition, frame, size, tokens)
    }

    /// Length of one loop.
    pub fn duration(&self) -> Duration {
        let frames = self.composition.frames.end - self.composition.frames.start;
        Duration::from_secs_f64((frames / self.composition.frame_rate).max(0.0))
    }
}

/// Plays a [`LottieAsset`] in a loop, at its natural size unless told otherwise.
#[must_use = "Add it with `ui.add(…)` or draw it with `.paint_at(ui, rect)`"]
pub struct Lottie<'a> {
    asset: &'a LottieAsset,
    size: Option<Vec2>,
    speed: f64,
    playing: bool,
    id_salt: Option<u64>,
}

impl<'a> Lottie<'a> {
    pub fn new(asset: &'a LottieAsset) -> Self {
        Self {
            asset,
            size: None,
            speed: 1.0,
            playing: true,
            id_salt: None,
        }
    }

    /// Exact size; the animation is scaled to fit and centered (aspect ratio kept).
    pub fn size(mut self, size: impl Into<Vec2>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// Width, with the height from the animation's aspect ratio.
    pub fn width(mut self, width: f32) -> Self {
        let natural = self.asset.size();
        let height = if natural.x > 0.0 {
            width * natural.y / natural.x
        } else {
            width
        };
        self.size = Some(Vec2::new(width, height));
        self
    }

    /// Playback speed (1 = as authored).
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }

    /// `false` shows the poster frame instead of playing.
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// Distinguishes several animations drawn with [`Lottie::paint_at`] in one `Ui`.
    pub fn id_salt(mut self, salt: impl Hash) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        salt.hash(&mut hasher);
        self.id_salt = Some(hasher.finish());
        self
    }

    fn display_size(&self) -> Vec2 {
        self.size.unwrap_or_else(|| self.asset.size())
    }

    /// Draws into `rect` without taking space in the layout (e.g. over a video).
    pub fn paint_at(self, ui: &Ui, rect: Rect) {
        let id = ui.scope_id().with(("lottie", self.id_salt));
        self.paint(ui, rect, id);
    }

    fn paint(&self, ui: &Ui, rect: Rect, id: Id) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let ctx = ui.ctx();
        let pixels_per_point = ctx.pixels_per_point();
        let width = (rect.width() * pixels_per_point)
            .round()
            .clamp(1.0, MAX_SIDE) as u16;
        let height = (rect.height() * pixels_per_point)
            .round()
            .clamp(1.0, MAX_SIDE) as u16;
        let tokens = t(ui);

        let composition = &self.asset.composition;
        let length = composition.frames.end - composition.frames.start;
        let frame = if self.playing && !crate::capture::is_active() && length > 0.0 {
            let rate = composition.frame_rate.max(1.0);
            let time = ui.input(|i| i.time);
            ctx.request_repaint_after(Duration::from_secs_f64(1.0 / rate.min(60.0)));
            // Whole frames, so repaints within one frame reuse the cached texture.
            composition.frames.start + (time * rate * self.speed).rem_euclid(length).floor()
        } else {
            self.asset.poster
        };

        let key = FrameKey {
            frame: frame.to_bits(),
            width,
            height,
            palette: palette_hash(&tokens),
            asset: std::ptr::from_ref(self.asset) as usize,
        };
        let state = ctx.data_mut(|data| {
            data.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Player::default())))
                .clone()
        });
        let Ok(mut player) = state.lock() else {
            return;
        };
        if player.key != Some(key) {
            player.draw(ctx, id, composition, frame, [width, height], &tokens);
            player.key = Some(key);
        }
        if let Some(texture) = &player.texture {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
        }
    }
}

impl Widget for Lottie<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(self.display_size(), Sense::hover());
        let id = match self.id_salt {
            Some(salt) => ui.scope_id().with(salt),
            None => response.id,
        };
        self.paint(ui, rect, id);
        response
    }
}

/// What the cached texture shows.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FrameKey {
    frame: u64,
    width: u16,
    height: u16,
    palette: u64,
    asset: usize,
}

/// Per-widget renderer state, kept between frames.
#[derive(Default)]
struct Player {
    key: Option<FrameKey>,
    renderer: Renderer,
    context: Option<RenderContext>,
    resources: Option<Resources>,
    pixmap: Option<Pixmap>,
    texture: Option<TextureHandle>,
}

impl Player {
    fn draw(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        composition: &Composition,
        frame: f64,
        size: [u16; 2],
        tokens: &Tokens,
    ) {
        let image = self.rasterize(composition, frame, size, tokens);
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => {
                self.texture =
                    Some(ctx.load_texture(format!("lottie-{id:?}"), image, TextureOptions::LINEAR));
            }
        }
    }

    /// Draws one frame, fitted and centered in `width` × `height` physical pixels.
    fn rasterize(
        &mut self,
        composition: &Composition,
        frame: f64,
        [width, height]: [u16; 2],
        tokens: &Tokens,
    ) -> ColorImage {
        let context = match &mut self.context {
            Some(context) if context.width() == width && context.height() == height => {
                context.reset();
                context
            }
            slot => slot.insert(RenderContext::new(width, height)),
        };

        // Fit and center, keeping the aspect ratio.
        let (source_w, source_h) = (composition.width as f64, composition.height as f64);
        let scale =
            (f64::from(width) / source_w.max(1.0)).min(f64::from(height) / source_h.max(1.0));
        let offset = (
            (f64::from(width) - source_w * scale) / 2.0,
            (f64::from(height) - source_h * scale) / 2.0,
        );
        let transform = Affine::translate(offset) * Affine::scale(scale);
        self.renderer.append(
            composition,
            frame,
            transform,
            1.0,
            &mut ThemedSink { context, tokens },
        );
        context.flush();

        let pixmap = match &mut self.pixmap {
            Some(pixmap) if pixmap.width() == width && pixmap.height() == height => {
                pixmap.data_as_u8_slice_mut().fill(0);
                pixmap
            }
            slot => slot.insert(Pixmap::new(width, height)),
        };
        let resources = self.resources.get_or_insert_with(Resources::new);
        context.render(&mut *pixmap, resources);

        ColorImage::from_rgba_premultiplied(
            [usize::from(width), usize::from(height)],
            pixmap.data_as_u8_slice(),
        )
    }
}

/// Hash of the tokens an animation can use, so a theme change redraws the frame.
fn palette_hash(tokens: &Tokens) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for slot in 0xC8..=0xD2 {
        token_for_slot(tokens, slot).hash(&mut hasher);
    }
    hasher.finish()
}

/// Draws velato's output into a `vello_cpu` context, swapping placeholders for tokens.
struct ThemedSink<'a> {
    context: &'a mut RenderContext,
    tokens: &'a Tokens,
}

impl ThemedSink<'_> {
    fn paint(&self, brush: &Brush) -> Option<PaintType> {
        match brush {
            Brush::Solid(color) => Some(PaintType::Solid(themed(*color, self.tokens))),
            Brush::Gradient(gradient) => Some(PaintType::Gradient(gradient.clone())),
            // Bundled animations have no images.
            Brush::Image(_) => None,
        }
    }
}

/// Swaps a placeholder color for its token, keeping the animation's opacity.
fn themed(color: Color, tokens: &Tokens) -> Color {
    let rgba = color.to_rgba8();
    if rgba.r != 255 || rgba.g != 0 {
        return color;
    }
    let Some(token) = token_for_slot(tokens, rgba.b) else {
        return color;
    };
    let [r, g, b, a] = token.to_srgba_unmultiplied();
    Color::from_rgba8(r, g, b, 255).with_alpha(f32::from(a) / 255.0 * color.components[3])
}

impl RenderSink for ThemedSink<'_> {
    fn push_layer(
        &mut self,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        shape: &impl Shape,
    ) {
        self.context.set_transform(transform);
        let clip = shape.to_path(TOLERANCE);
        self.context
            .push_layer(Some(&clip), Some(blend.into()), Some(alpha), None, None);
    }

    fn push_clip_layer(&mut self, transform: Affine, shape: &impl Shape) {
        self.context.set_transform(transform);
        self.context.push_clip_layer(&shape.to_path(TOLERANCE));
    }

    fn pop_layer(&mut self) {
        self.context.pop_layer();
    }

    fn draw(
        &mut self,
        stroke: Option<&fixed::Stroke>,
        transform: Affine,
        brush: &fixed::Brush,
        shape: &impl Shape,
    ) {
        let Some(paint) = self.paint(brush) else {
            return;
        };
        self.context.set_transform(transform);
        self.context.set_paint(paint);
        let path = shape.to_path(TOLERANCE);
        match stroke {
            Some(stroke) => {
                self.context.set_stroke(stroke.clone());
                self.context.stroke_path(&path);
            }
            None => {
                self.context.set_fill_rule(Fill::NonZero);
                self.context.fill_path(&path);
            }
        }
    }

    fn draw_image(&mut self, _asset: &ImageAsset, _transform: Affine, _alpha: f64) {}
}

/// Animations that ship with the kit.
pub mod animations {
    use super::{LazyLock, LottieAsset};

    fn bundled(json: &[u8], poster: f64) -> LottieAsset {
        LottieAsset::from_slice(json)
            .expect("bundled animations are checked by the kit's tests")
            .poster(poster)
    }

    /// "Ao vivo" dot with a ring that grows and fades (32 × 32, 1.5 s).
    pub static LIVE: LazyLock<LottieAsset> =
        LazyLock::new(|| bundled(include_bytes!("../../assets/lottie/live.json"), 24.0));

    /// Signal arcs lighting up from the center, for "connecting" states (96 × 96, 1.6 s).
    pub static CONNECTING: LazyLock<LottieAsset> =
        LazyLock::new(|| bundled(include_bytes!("../../assets/lottie/connecting.json"), 56.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_animations_parse() {
        for asset in [&*animations::LIVE, &*animations::CONNECTING] {
            assert!(asset.size().x > 0.0);
            assert!(asset.duration() > Duration::ZERO);
        }
    }

    #[test]
    fn placeholders_become_tokens() {
        let tokens = crate::tokens::Tokens::resolve(&crate::ThemeConfig::default(), false);
        let placeholder = Color::from_rgba8(255, 0, 0xCD, 255).with_alpha(0.5);
        let [r, g, b, _] = tokens.primary.to_srgba_unmultiplied();
        let out = themed(placeholder, &tokens).to_rgba8();
        assert_eq!((out.r, out.g, out.b), (r, g, b));
        assert!((i32::from(out.a) - 128).abs() <= 1, "alpha {}", out.a);

        let plain = Color::from_rgba8(10, 20, 30, 255);
        assert_eq!(themed(plain, &tokens).to_rgba8(), plain.to_rgba8());
    }

    #[test]
    fn a_frame_has_pixels_where_the_dot_is() {
        let tokens = crate::tokens::Tokens::resolve(&crate::ThemeConfig::default(), false);
        let mut context = RenderContext::new(32, 32);
        let mut renderer = Renderer::new();
        renderer.append(
            &animations::LIVE.composition,
            0.0,
            Affine::IDENTITY,
            1.0,
            &mut ThemedSink {
                context: &mut context,
                tokens: &tokens,
            },
        );
        context.flush();
        let mut pixmap = Pixmap::new(32, 32);
        context.render(&mut pixmap, &mut Resources::new());
        let center = pixmap.data()[16 * 32 + 16];
        assert_eq!(center.a, 255, "the dot is opaque at the center");
        let [r, _, _, _] = tokens.destructive.to_srgba_unmultiplied();
        assert!((i32::from(center.r) - i32::from(r)).abs() <= 2);
        assert_eq!(pixmap.data()[0].a, 0, "corners stay transparent");
    }
}
