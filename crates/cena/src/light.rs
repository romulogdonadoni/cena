//! Lighting of the composed scene, recomputed from each sprite's maps.
//!
//! The finishing pass (`acabamento.py`) paints each pixel with a tone from its material's ramp: 0 highlight, 1 top,
//! 2 light side, 3 dark side, 4 curve bottom, 5 line, 8 cast shadow. The tone comes from the face direction (normal)
//! relative to the light, in bands. Here the light changes and the tone changes with it, within the same ramp, so the
//! scene keeps the finishing-pass palette (no gradients):
//!
//! 1. **Direction:** each pixel's band is recomputed with the new light and the tone moves as far as the band moved.
//!    Metal (environment reflection) and whatever emits light keep their tone.
//! 2. **Cast shadow:** with the finishing-pass light, the render's shadow applies (shadow maps). With another direction,
//!    a depth map seen from the sun is built from every pixel of every sprite (each pixel's footprint laid on its own
//!    surface) and a pixel is in shadow if something sits nearer the sun on its line. Objects and walls cast shadow,
//!    the floor doesn't; glass and the daylight seen through a window don't block the sun, so it comes in through the
//!    panes and lands on the floor with the window bars in it.
//! 3. **Intensity and color:** a lit face is multiplied by the main light; dark side, line and shadow by the ambient.
//! 4. **Point lights and lit objects:** brighten in 3 tiers, by distance and by face direction (rings, the way an
//!    artist paints a pool of light).
//!
//! With neutral lighting (the finishing pass's, 100% intensities, no lights) the image is exactly the composite.

use serde::{Deserialize, Serialize};

use crate::scene::{Library, Item};
use crate::composite::Composite;
use crate::pack::{Camera, Material, NO_TONE, Sprite, Kind};

// ------------------------------------------------------------------ settings

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Preset {
    #[default]
    #[serde(alias = "Padrao")]
    Standard,
    #[serde(alias = "Manha")]
    Morning,
    #[serde(alias = "MeioDia")]
    Noon,
    #[serde(alias = "FimDeTarde")]
    LateAfternoon,
    #[serde(alias = "Noite")]
    Night,
    #[serde(alias = "Personalizada")]
    Custom,
}

impl Preset {
    pub const ALL: [Preset; 6] = [
        Preset::Standard,
        Preset::Morning,
        Preset::Noon,
        Preset::LateAfternoon,
        Preset::Night,
        Preset::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Standard => "Padrão (do acabamento)",
            Preset::Morning => "Manhã",
            Preset::Noon => "Meio-dia",
            Preset::LateAfternoon => "Fim de tarde",
            Preset::Night => "Noite",
            Preset::Custom => "Personalizada",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Preset::Standard => "standard",
            Preset::Morning => "morning",
            Preset::Noon => "noon",
            Preset::LateAfternoon => "late-afternoon",
            Preset::Night => "night",
            Preset::Custom => "custom",
        }
    }

    pub fn from_key(s: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key() == s)
    }
}

/// Color of a point light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LightColor {
    #[default]
    #[serde(alias = "Lampada")]
    Lamp,
    #[serde(alias = "Branca")]
    White,
    #[serde(alias = "Fria")]
    Cool,
    #[serde(alias = "Vela")]
    Candle,
    #[serde(alias = "Rosa")]
    Pink,
    #[serde(alias = "Ciano")]
    Cyan,
    #[serde(alias = "Verde")]
    Green,
}

impl LightColor {
    /// The color key written in the pack (`lamp.color`).
    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "lamp" => LightColor::Lamp,
            "white" => LightColor::White,
            "cool" => LightColor::Cool,
            "candle" => LightColor::Candle,
            "pink" => LightColor::Pink,
            "cyan" => LightColor::Cyan,
            "green" => LightColor::Green,
            _ => return None,
        })
    }

    pub const ALL: [LightColor; 7] = [
        LightColor::Lamp,
        LightColor::White,
        LightColor::Cool,
        LightColor::Candle,
        LightColor::Pink,
        LightColor::Cyan,
        LightColor::Green,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LightColor::Lamp => "Lâmpada (quente)",
            LightColor::White => "Branca",
            LightColor::Cool => "Fria",
            LightColor::Candle => "Vela",
            LightColor::Pink => "Neon rosa",
            LightColor::Cyan => "Neon ciano",
            LightColor::Green => "Verde",
        }
    }

    /// Color in sRGB, for display on screen.
    pub fn srgb(self) -> [u8; 3] {
        match self {
            LightColor::Lamp => [255, 200, 130],
            LightColor::White => [255, 255, 250],
            LightColor::Cool => [205, 228, 255],
            LightColor::Candle => [255, 160, 70],
            LightColor::Pink => [255, 90, 200],
            LightColor::Cyan => [80, 240, 255],
            LightColor::Green => [140, 255, 140],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointLight {
    /// Position in meters (same space as the scene).
    pub pos: [f64; 3],
    #[serde(alias = "cor")]
    pub color: LightColor,
    /// 0 to 1.5.
    #[serde(alias = "intensidade")]
    pub intensity: f32,
    /// Radius in meters.
    #[serde(alias = "alcance")]
    pub range: f32,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            pos: [0.0; 3],
            color: LightColor::Lamp,
            intensity: 1.0,
            range: 1.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lighting {
    pub preset: Preset,
    /// Main light: rotation and elevation in degrees. `None` = the finishing-pass direction (the scene comes out like the render).
    #[serde(alias = "direcao")]
    pub direction: Option<[f32; 2]>,
    /// Main light intensity (1 = as in the finishing pass).
    #[serde(alias = "sol")]
    pub sun: f32,
    /// Main light color: -1 cool, 0 neutral, 1 warm.
    #[serde(alias = "sol_cor")]
    pub sun_color: f32,
    /// Ambient intensity (dark side, lines and shadows).
    #[serde(alias = "ambiente")]
    pub ambient: f32,
    #[serde(alias = "ambiente_cor")]
    pub ambient_color: f32,
    /// Cast shadow.
    #[serde(alias = "sombras")]
    pub shadows: bool,
    /// How much lit objects (lamp, candle, screen, neon) light their surroundings (0 = none).
    #[serde(alias = "acesos")]
    pub emissive_gain: f32,
    /// Radius of the lit objects' light, in meters.
    #[serde(alias = "acesos_alcance")]
    pub emissive_range: f32,
    #[serde(alias = "luzes")]
    pub lights: Vec<PointLight>,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            preset: Preset::Standard,
            direction: None,
            sun: 1.0,
            sun_color: 0.0,
            ambient: 1.0,
            ambient_color: 0.0,
            shadows: true,
            emissive_gain: 0.0,
            emissive_range: 1.2,
            lights: Vec::new(),
        }
    }
}

impl Lighting {
    /// The finishing-pass lighting: the scene comes out identical to the composite.
    pub fn neutral(&self) -> bool {
        self.direction.is_none()
            && self.sun == 1.0
            && self.sun_color == 0.0
            && self.ambient == 1.0
            && self.ambient_color == 0.0
            && self.shadows
            && self.emissive_gain == 0.0
            && self.lights.is_empty()
    }

    /// Applies a preset. Point lights stay (they belong to the scene).
    pub fn apply(&mut self, p: Preset) {
        let lights = std::mem::take(&mut self.lights);
        // rotation: 45 = comes from the right of the screen, 135 = from the back, 225 = from the left, 315 = from the front
        *self = match p {
            Preset::Standard | Preset::Custom => Lighting::default(),
            Preset::Morning => Lighting {
                direction: Some([20.0, 32.0]),
                sun: 1.0,
                sun_color: 0.3,
                ambient: 0.95,
                ambient_color: -0.25,
                ..Default::default()
            },
            Preset::Noon => Lighting {
                direction: Some([240.0, 78.0]),
                sun: 1.1,
                sun_color: -0.05,
                ambient: 1.0,
                ambient_color: 0.0,
                ..Default::default()
            },
            Preset::LateAfternoon => Lighting {
                direction: Some([250.0, 22.0]),
                sun: 0.95,
                sun_color: 0.55,
                ambient: 0.78,
                ambient_color: -0.6,
                emissive_gain: 0.5,
                ..Default::default()
            },
            Preset::Night => Lighting {
                direction: Some([200.0, 48.0]),
                sun: 0.36,
                sun_color: -0.75,
                ambient: 0.3,
                ambient_color: -0.85,
                emissive_gain: 1.1,
                emissive_range: 1.3,
                ..Default::default()
            },
        };
        self.preset = p;
        self.lights = lights;
    }
}

// ------------------------------------------------------------------ color

fn s2l(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn l2s(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Luminance 1 (the light changes the color without changing how much it lights).
fn normalize(c: [f32; 3]) -> [f32; 3] {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    if l <= 1e-6 {
        [1.0; 3]
    } else {
        c.map(|v| v / l)
    }
}

/// -1 cool, 0 white, 1 warm (linear multiplier with luminance 1).
fn temperature(t: f32) -> [f32; 3] {
    let t = t.clamp(-1.0, 1.0);
    let target = if t >= 0.0 {
        [1.0, 0.56, 0.24]
    } else {
        [0.48, 0.66, 1.0]
    };
    let k = t.abs();
    normalize([0, 1, 2].map(|i| 1.0 + (target[i] - 1.0) * k))
}

fn oklab_from(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| s2l(v as f32 / 255.0));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn oklab_to(c: [f32; 3]) -> [u8; 3] {
    let l = (c[0] + 0.396_337_78 * c[1] + 0.215_803_76 * c[2]).powi(3);
    let m = (c[0] - 0.105_561_346 * c[1] - 0.063_854_17 * c[2]).powi(3);
    let s = (c[0] - 0.089_484_18 * c[1] - 1.291_485_5 * c[2]).powi(3);
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    [r, g, b].map(|v| (l2s(v) * 255.0).round() as u8)
}

/// Changes a pixel's tone within the material's ramp. A pixel that is exactly the ramp color becomes the new color; one
/// that is not (rug texture, specks, glass in front) moves by the same difference, in OKLab.
fn retone(c: [u8; 3], mat: &Material, from_tone: u8, to_tone: u8) -> [u8; 3] {
    let r = &mat.ramp;
    if from_tone == to_tone || r.len() < 9 {
        return c;
    }
    let (a, b) = (r[from_tone as usize], r[to_tone as usize]);
    if c == a {
        return b;
    }
    let (co, a_ok, bo) = (oklab_from(c), oklab_from(a), oklab_from(b));
    oklab_to([0, 1, 2].map(|i| co[i] + bo[i] - a_ok[i]))
}

// ------------------------------------------------------------------ geometry

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    if l < 1e-12 { a } else { a.map(|v| v / l) }
}

/// Face band by the light (the thresholds of `acabamento.py`; the highlight, tone 0, is handled separately).
fn band(d: f64) -> i32 {
    if d >= 0.45 {
        1
    } else if d >= -0.05 {
        2
    } else if d >= -0.6 {
        3
    } else {
        4
    }
}

/// World light vector from rotation and elevation (degrees).
pub fn light_world(rotation: f32, elevation: f32) -> [f64; 3] {
    let (g, a) = ((rotation as f64).to_radians(), (elevation as f64).to_radians());
    [a.cos() * g.cos(), a.cos() * g.sin(), a.sin()]
}

/// Camera space (x right, y up, z toward the camera) to world.
fn cam_to_world(cam: &Camera, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| v[0] * cam.xa[i] + v[1] * cam.ya[i] + v[2] * cam.cam_z[i])
}

fn world_to_cam(cam: &Camera, v: [f64; 3]) -> [f64; 3] {
    [dot(v, cam.xa), dot(v, cam.ya), dot(v, cam.cam_z)]
}

/// Rotation and elevation of the finishing-pass light.
pub fn default_direction(cam: &Camera, light_cam: [f64; 3]) -> [f32; 2] {
    let w = norm(cam_to_world(cam, light_cam));
    let rotation = w[1].atan2(w[0]).to_degrees().rem_euclid(360.0);
    [
        rotation.round() as f32,
        w[2].clamp(-1.0, 1.0).asin().to_degrees().round() as f32,
    ]
}

/// Where the light comes from, looking at the screen.
pub fn describe(cam: &Camera, rotation: f32) -> &'static str {
    let w = light_world(rotation, 0.0);
    let x = dot(w, cam.xa);
    let f = dot(w, [cam.cam_z[0], cam.cam_z[1], 0.0]);
    let a = f.atan2(x).to_degrees();
    match a {
        a if (-22.5..22.5).contains(&a) => "vem da direita",
        a if (22.5..67.5).contains(&a) => "vem da frente, à direita",
        a if (67.5..112.5).contains(&a) => "vem da frente",
        a if (112.5..157.5).contains(&a) => "vem da frente, à esquerda",
        a if !(-157.5..157.5).contains(&a) => "vem da esquerda",
        a if (-157.5..-112.5).contains(&a) => "vem do fundo, à esquerda",
        a if (-112.5..-67.5).contains(&a) => "vem do fundo",
        _ => "vem do fundo, à direita",
    }
}

/// 3D point (meters) of composite pixel `q`, as in `montagem.py` (pixel center, at its depth).
pub fn point(m: &Composite, cam: &Camera, q: usize) -> Option<[f64; 3]> {
    let z = *m.depth_key.get(q)?;
    if !z.is_finite() {
        return None;
    }
    let x = (m.gx0 + (q % m.w) as i32) as f64 + 0.5;
    let y = (m.gy0 + (q / m.w) as i32) as f64 + 0.5;
    let (xx, yy) = (x / cam.ppm, -y / cam.ppm);
    Some([0, 1, 2].map(|i| xx * cam.xa[i] + yy * cam.ya[i] + z * cam.cam_z[i]))
}

/// Position on the pixel grid (center) of a 3D point.
pub fn project(cam: &Camera, p: [f64; 3]) -> [f64; 2] {
    [dot(p, cam.xa) * cam.ppm, -dot(p, cam.ya) * cam.ppm]
}

/// World normal of pixel `q` (if the sprite has a normal there).
pub fn world_normal(
    lib: &Library,
    items: &[Item],
    m: &Composite,
    cam: &Camera,
    q: usize,
) -> Option<[f64; 3]> {
    let it = *m.item.get(q)?;
    if it < 0 {
        return None;
    }
    let sp = lib.sprite(items.get(it as usize)?)?;
    let n = sp.normal.get(m.local[q] as usize)?;
    if n == &[0.0; 3] {
        return None;
    }
    Some(norm(cam_to_world(cam, n.map(|v| v as f64))))
}

/// Where to put a light clicked at pixel `q`: a hand's width in front of the surface.
pub fn point_to_light(
    lib: &Library,
    items: &[Item],
    m: &Composite,
    cam: &Camera,
    q: usize,
) -> Option<[f64; 3]> {
    let p = point(m, cam, q)?;
    let n = world_normal(lib, items, m, cam, q).unwrap_or(cam.cam_z);
    Some([0, 1, 2].map(|i| p[i] + n[i] * 0.18))
}

// ------------------------------------------------------------------ screen-space shadow

/// Holds the shadows computed on screen (they do not change while the composite and the light direction stay the same).
///
/// It keeps several entries: an animated scene cycles through a few composites (the candle's 12 flame frames), each
/// with its own `serial`, so after one loop every frame finds its shadows here instead of recomputing them.
#[derive(Default)]
pub struct Cache {
    /// Sun shadow per (composite, light direction).
    shadow: Vec<((u64, [u64; 3]), Vec<bool>)>,
    /// Shadow of each point light, per composite and light layout.
    point: Vec<(u64, Vec<Vec<bool>>)>,
}

/// Entries kept per kind (a few animation loops' worth; the oldest goes first).
const CACHE_ENTRIES: usize = 32;

/// The cached value for `key` (moved to the newest end), or `None`. `valid` rejects an entry of the wrong size.
fn cache_get<K: PartialEq, V: Clone>(list: &mut Vec<(K, V)>, key: &K, valid: impl Fn(&V) -> bool) -> Option<V> {
    let i = list.iter().position(|(k, v)| k == key && valid(v))?;
    let e = list.remove(i);
    let v = e.1.clone();
    list.push(e);
    Some(v)
}

fn cache_put<K, V>(list: &mut Vec<(K, V)>, key: K, value: V) {
    if list.len() >= CACHE_ENTRIES {
        list.remove(0);
    }
    list.push((key, value));
}

// ------------------------------------------------------------------ sun shadow map

/// One occluding pixel of a sprite, ready to be drawn into the sun's depth map: its footprint (the pixel square laid on
/// its own surface) seen from the sun. Kept small (f32): a room has a few hundred thousand of them per sun direction.
#[derive(Clone, Copy)]
struct Occluder {
    /// Footprint corners in sun space (u, v).
    uv: [[f32; 2]; 4],
    /// The pixel's center in sun space (u, v, d = distance toward the sun).
    center: [f32; 3],
    /// The surface plane around the center: d = center.d + slope.0·Δu + slope.1·Δv (NaN = facing edge-on: use `dmax`).
    slope: [f32; 2],
    /// Range of d over the footprint: the plane is never read outside it.
    dmin: f32,
    dmax: f32,
    item: i32,
    /// Surface normal (world; NaN when the pixel has none), to tell a concave corner from a convex edge.
    normal: [f32; 3],
}

impl Occluder {
    /// Distance toward the sun at (u, v): on its plane, within its footprint's range.
    fn d_at(&self, u: f64, v: f64) -> f64 {
        let (dmin, dmax) = (self.dmin as f64, self.dmax as f64);
        if self.slope[0].is_nan() {
            return dmax;
        }
        let d = self.center[2] as f64
            + self.slope[0] as f64 * (u - self.center[0] as f64)
            + self.slope[1] as f64 * (v - self.center[1] as f64);
        d.clamp(dmin, dmax)
    }
}

/// Which side of the edge a→b the point p lies on (sign of the cross product).
fn edge_side(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// The point inside a convex quad of either winding.
fn in_quad(q: &[[f64; 2]; 4], p: [f64; 2]) -> bool {
    let e = [0, 1, 2, 3].map(|j| edge_side(q[j], q[(j + 1) % 4], p));
    e.iter().all(|&x| x >= 0.0) || e.iter().all(|&x| x <= 0.0)
}

/// Sun shadow from a depth map seen from the sun (a shadow map), built from every pixel of every sprite, not only the
/// ones that stay visible on screen: a wall hidden behind a sofa still blocks the sun. The walls cast shadow (the floor
/// doesn't), glass lets the light through and the view out of a window (daylight backdrop) is not in the way, so the sun
/// comes in through the panes and lands on the floor with the window bars in it.
fn sun_shadow_map(
    lib: &Library,
    items: &[Item],
    m: &Composite,
    cam: &Camera,
    lw: [f64; 3],
) -> Vec<bool> {
    let (w, h, n) = (m.w, m.h, m.w * m.h);
    let profile = std::env::var_os("CENA_PROFILE").is_some();
    let mut t = std::time::Instant::now();
    let mut mark = |stage: &str| {
        if profile {
            eprintln!(
                "PROFILE sun map {stage} {:.2} ms",
                t.elapsed().as_secs_f64() * 1000.0
            );
        }
        t = std::time::Instant::now();
    };
    let l = norm(lw);
    // sun space: u, v across the light, d toward the sun
    let up = if l[2].abs() > 0.95 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let ua = norm(cross(up, l));
    let va = cross(l, ua);
    let to_sun = |p: [f64; 3]| [dot(p, ua), dot(p, va), dot(p, l)];
    let ppm = cam.ppm;
    let world = |gx: f64, gy: f64, key: f64| -> [f64; 3] {
        let (xx, yy) = (gx / ppm, -gy / ppm);
        [0, 1, 2].map(|i| xx * cam.xa[i] + yy * cam.ya[i] + key * cam.cam_z[i])
    };
    // occluders: each placed sprite's own pixels
    struct Src<'a> {
        s: &'a Sprite,
        gx: i32,
        gy: i32,
        koff: f64,
        item: i32,
        /// A door or window in a wall (point and normal of its glass): it is laid flat on its glass plane, whole
        /// except the glass. The sprite only holds what the camera sees, and the part of the leaf hidden behind the
        /// jamb would otherwise let the sun through the wood.
        portal: Option<([f64; 3], [f64; 3])>,
        /// A wall piece of a pack that gives its wall thickness: the wall also blocks at its outer face (its pixels
        /// moved back by the thickness), so the sun can't slip in between the head of an opening and the door in it.
        back: Option<[f64; 3]>,
    }
    let mut srcs: Vec<Src> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if !it.settings.casts_shadow {
            continue;
        }
        let Some((p, s)) = lib.resolve(it) else {
            continue;
        };
        let pk = &lib.packs[p];
        let sp = &pk.sprites[s];
        let (gx, gy, koff, _) = crate::scene::placement(pk, sp, it.pos);
        let portal = sp.glass_plane.and_then(|(lp, nrm)| {
            (dot(nrm, cam.cam_z).abs() > 0.2)
                .then(|| (world(gx as f64 + lp[0], gy as f64 + lp[1], lp[2] + koff as f64), nrm))
        });
        let back = sp
            .wall_face
            .filter(|_| pk.wall_thickness > 0.0)
            .map(|f| f.map(|v| -v * pk.wall_thickness));
        srcs.push(Src {
            s: sp,
            gx,
            gy,
            koff: koff as f64,
            item: i as i32,
            portal,
            back,
        });
    }
    // every opaque pixel of every source; outline pixels don't block: their depth is a neighbor's guess, and on a
    // casing's edge they shaded the wall beside it in dashes
    let mut cand: Vec<(u32, u32)> = Vec::new();
    for (k, src) in srcs.iter().enumerate() {
        let s = src.s;
        for p in 0..s.w * s.h {
            if s.color[p][3] == 255 && s.depth_key[p].is_finite() && s.core[p] {
                cand.push((k as u32, p as u32));
            }
        }
    }
    mark(&format!("candidates {}", cand.len()));
    // one occluding pixel, moved by `shift` (a wall's outer face)
    let occluder = |k: usize, p: usize, shift: [f64; 3]| -> Option<Occluder> {
        let src = &srcs[k];
        let s = src.s;
        let mt = material_of(s, p);
        if mt.is_some_and(|mt| mt.glass || (mt.emissive && mt.window)) {
            return None;
        }
        let nc = s.normal[p];
        let mut nw = (nc != [0.0; 3]).then(|| norm(cam_to_world(cam, nc.map(|x| x as f64))));
        // the floor casts no shadow; a wall piece casts with every face (its skirting top too, or the sun would leak
        // along the floor line); a one-piece shell (older packs) tells floor from wall by the normal
        if s.module == "floor"
            || s.kind == Kind::Backdrop && s.module != "wall" && nw.is_none_or(|nw| nw[2] >= 0.7)
        {
            return None;
        }
        let (x, y) = (
            (src.gx + (p % s.w) as i32) as f64,
            (src.gy + (p / s.w) as i32) as f64,
        );
        let mut key = s.depth_key[p] as f64 + src.koff;
        if let Some((pc, pn)) = src.portal {
            // a door or window: flat on its glass plane, along the view axis
            let b = world(x + 0.5, y + 0.5, key);
            key += dot([0, 1, 2].map(|i| pc[i] - b[i]), pn) / dot(cam.cam_z, pn);
            nw = Some(pn);
        }
        let c = world(x + 0.5, y + 0.5, key);
        // the pixel square laid on its surface: each corner moved along the view axis onto the plane
        let lim = 2.5 / ppm;
        let den = nw.map_or(0.0, |nw| dot(cam.cam_z, nw));
        let corner = |cx: f64, cy: f64| -> [f64; 3] {
            let b = world(cx, cy, key);
            let t = match nw {
                Some(nw) if den.abs() >= 1e-3 => {
                    (dot([0, 1, 2].map(|i| c[i] - b[i]), nw) / den).clamp(-lim, lim)
                }
                _ => 0.0,
            };
            [0, 1, 2].map(|i| b[i] + t * cam.cam_z[i] + shift[i])
        };
        let cs = [
            corner(x, y),
            corner(x + 1.0, y),
            corner(x + 1.0, y + 1.0),
            corner(x, y + 1.0),
        ]
        .map(to_sun);
        let c = to_sun([0, 1, 2].map(|i| c[i] + shift[i]));
        let (dmin, dmax) = cs
            .iter()
            .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q[2]), a.1.max(q[2])));
        // n·(u ua + v va + d l) = const  ->  ∂d/∂u = -n·ua / n·l, ∂d/∂v = -n·va / n·l
        let slope = nw
            .map(|nw| (dot(l, nw), nw))
            .filter(|(ln, _)| ln.abs() > 0.08)
            .map_or([f32::NAN; 2], |(ln, nw)| {
                [(-dot(nw, ua) / ln) as f32, (-dot(nw, va) / ln) as f32]
            });
        Some(Occluder {
            uv: cs.map(|q| [q[0] as f32, q[1] as f32]),
            center: c.map(|v| v as f32),
            slope,
            dmin: dmin as f32,
            dmax: dmax as f32,
            item: src.item,
            normal: nw.map_or([f32::NAN; 3], |v| v.map(|x| x as f32)),
        })
    };
    let occs: Vec<Occluder> = crate::par::collect(cand.len(), |ci, out| {
        let (k, p) = (cand[ci].0 as usize, cand[ci].1 as usize);
        out.extend(occluder(k, p, [0.0; 3]));
        if let Some(b) = srcs[k].back {
            out.extend(occluder(k, p, b));
        }
    });
    mark(&format!("occluders {}", occs.len()));
    // receivers: the visible pixels, in sun space
    let recv: Vec<Option<[f64; 3]>> = crate::par::map(n, |q| {
        if m.color[q][3] == 0 || m.item[q] < 0 {
            return None;
        }
        point(m, cam, q).map(to_sun)
    });
    if occs.is_empty() {
        return vec![false; n];
    }
    // the map covers the receivers (an occluder outside them shades nothing), cells of one pixel's size
    let (mut u0, mut v0, mut u1, mut v1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for r in recv.iter().flatten() {
        u0 = u0.min(r[0]);
        v0 = v0.min(r[1]);
        u1 = u1.max(r[0]);
        v1 = v1.max(r[1]);
    }
    if u0 > u1 {
        return vec![false; n];
    }
    let mut cell = 1.0 / ppm;
    let pad = 2.0 * cell;
    let (u0, v0) = (u0 - pad, v0 - pad);
    let (mut gw, mut gh) = (
        ((u1 + pad - u0) / cell).ceil() as usize,
        ((v1 + pad - v0) / cell).ceil() as usize,
    );
    while gw * gh > 16_000_000 {
        cell *= 1.5;
        gw = ((u1 + pad - u0) / cell).ceil() as usize;
        gh = ((v1 + pad - v0) / cell).ceil() as usize;
    }
    // each occluder fills the cells whose centers fall in its footprint grown by a third of a cell (in cell units), so
    // neighbors leave no crack; one smaller than a cell fills its nearest cell whole
    const GROW: f64 = 0.35;
    let grown = |o: &Occluder| -> [[f64; 2]; 4] {
        let cu = o.uv.iter().map(|c| c[0] as f64).sum::<f64>() / 4.0;
        let cv = o.uv.iter().map(|c| c[1] as f64).sum::<f64>() / 4.0;
        o.uv.map(|c| {
            let (du, dv) = ((c[0] as f64 - cu) / cell, (c[1] as f64 - cv) / cell);
            let len = (du * du + dv * dv).sqrt().max(1e-9);
            [
                (c[0] as f64 - u0) / cell + du / len * GROW,
                (c[1] as f64 - v0) / cell + dv / len * GROW,
            ]
        })
    };
    // cell range of each occluder: x0, x1, y0, y1 (whole = smaller than a cell, x0 > x1 = off the map)
    let spans: Vec<([i32; 4], bool)> = crate::par::map(occs.len(), |i| {
        let q = grown(&occs[i]);
        let (qx0, qx1) = q
            .iter()
            .fold((f64::MAX, f64::MIN), |a, c| (a.0.min(c[0]), a.1.max(c[0])));
        let (qy0, qy1) = q
            .iter()
            .fold((f64::MAX, f64::MIN), |a, c| (a.0.min(c[1]), a.1.max(c[1])));
        let r = [
            (qx0 - 0.5).ceil().max(0.0) as i32,
            ((qx1 - 0.5).floor() as i64).min(gw as i64 - 1) as i32,
            (qy0 - 0.5).ceil().max(0.0) as i32,
            ((qy1 - 0.5).floor() as i64).min(gh as i64 - 1) as i32,
        ];
        if r[0] <= r[1] && r[2] <= r[3] {
            return (r, false);
        }
        let (ix, iy) = (
            ((qx0 + qx1) / 2.0).floor() as i64,
            ((qy0 + qy1) / 2.0).floor() as i64,
        );
        if ix >= 0 && iy >= 0 && ix < gw as i64 && iy < gh as i64 {
            ([ix as i32, ix as i32, iy as i32, iy as i32], true)
        } else {
            ([1, 0, 1, 0], true)
        }
    });
    let mut rows: Vec<Vec<u32>> = vec![Vec::new(); gh];
    for (i, (r, _)) in spans.iter().enumerate() {
        if r[0] <= r[1] && r[2] <= r[3] {
            for iy in r[2]..=r[3] {
                rows[iy as usize].push(i as u32);
            }
        }
    }
    mark(&format!("spans, grid {gw} x {gh}"));
    // per cell: the nearest occluder to the sun (its index; its depth at the cell's center decides)
    let filled: Vec<Vec<u32>> = crate::par::map(gh, |iy| {
        let mut top = vec![f64::NEG_INFINITY; gw];
        let mut top_i = vec![u32::MAX; gw];
        for &i in &rows[iy] {
            let (o, (r, whole)) = (&occs[i as usize], &spans[i as usize]);
            let q = (!whole).then(|| grown(o));
            for ix in r[0]..=r[1] {
                let pc = [ix as f64 + 0.5, iy as f64 + 0.5];
                let d = match &q {
                    None => o.dmax as f64,
                    Some(q) if in_quad(q, pc) => o.d_at(u0 + pc[0] * cell, v0 + pc[1] * cell),
                    Some(_) => continue,
                };
                let k = ix as usize;
                if d > top[k] {
                    top[k] = d;
                    top_i[k] = i;
                }
            }
        }
        top_i
    });
    let top_i: Vec<u32> = filled.into_iter().flatten().collect();
    mark("raster");
    // a pixel is in shadow if the cell's nearest occluder, read at the receiver's own point (on its plane, within its
    // footprint's range: on a wall the sun grazes the depth changes fast across a cell, and a surface read at the cell's
    // center shaded itself and its coplanar neighbor in dashes), sits nearer the sun by more than a small gap.
    // The gap is 1.2 cm where the receiver's point is inside the occluder's own footprint (not the grown one: that
    // reached past a wall's top edge onto the cap and shaded it in specks); within one object only across a concave
    // corner (the receiver in front of the occluder's face: a wall corner of a one-piece shell came out lit in dashes
    // with a larger gap), not at a convex edge, where the front face's pixel square reaches over the edge onto the face
    // beside it. Elsewhere in the cell: 4.5 cm within one object (a curved face must not shade itself), 2 cm otherwise.
    let shd: Vec<bool> = crate::par::map(n, |q| {
        let Some(r) = recv[q] else { return false };
        let (ix, iy) = (((r[0] - u0) / cell).floor(), ((r[1] - v0) / cell).floor());
        if ix < 0.0 || iy < 0.0 || ix as usize >= gw || iy as usize >= gh {
            return false;
        }
        let i = top_i[iy as usize * gw + ix as usize];
        if i == u32::MAX {
            return false;
        }
        let o = &occs[i as usize];
        let item = m.item[q];
        let inside = in_quad(&o.uv.map(|c| [c[0] as f64, c[1] as f64]), [r[0], r[1]]);
        let concave = o.item != item
            || !o.normal[0].is_nan() && {
                // the receiver in front of the occluder's face
                let rel = [0, 1, 2].map(|j| r[j] - o.center[j] as f64);
                let rel_w = [0, 1, 2].map(|j| rel[0] * ua[j] + rel[1] * va[j] + rel[2] * l[j]);
                dot(rel_w, o.normal.map(|v| v as f64)) >= 0.004
            };
        let gap = if inside && concave {
            0.012
        } else if o.item == item {
            0.045
        } else {
            0.02
        };
        o.d_at(r[0], r[1]) > r[2] + gap
    });
    // cleanup as in the composite: stray shadow goes, 1 px holes close (within the same item)
    let mut out = shd.clone();
    for q in 0..n {
        if m.item[q] < 0 {
            continue;
        }
        let (x, y) = ((q % w) as i32, (q / w) as i32);
        let (mut cp, mut cs) = (0, 0);
        for (dy, dx) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (yy, xx) = (y + dy, x + dx);
            if yy < 0 || xx < 0 || yy as usize >= h || xx as usize >= w {
                continue;
            }
            let r = yy as usize * w + xx as usize;
            if m.item[r] == m.item[q] {
                cp += 1;
                cs += shd[r] as i32;
            }
        }
        if shd[q] && cs == 0 && cp >= 2 {
            out[q] = false;
        }
        if !shd[q] && cs >= 3 {
            out[q] = true;
        }
    }
    out
}

// ------------------------------------------------------------------ illuminate

#[derive(Clone)]
pub struct LitImage {
    pub color: Vec<[u8; 4]>,
    /// Pixel in the cast shadow (for the "Sombra projetada" map).
    pub shadow: Vec<bool>,
    /// Lights that contributed (point lights and those of lit objects).
    #[allow(dead_code)] // kept for debugging and future use
    pub sources: usize,
    pub ms: f64,
}

struct LightSource {
    pos: [f64; 3],
    /// Light color in sRGB (the hue it pulls toward).
    srgb: [u8; 3],
    intensity: f32,
    range: f64,
    /// Item emitting the light (casts no shadow on its own light); -1 = point light placed by hand.
    item: i32,
}

// ------------------------------------------------------------------ point light as pixel art
//
// A point light no longer multiplies the color by orange. Each pixel within reach of a light:
// 1. gets a tier (1, 2 or 3) from the distance, the face direction and whether it is in that light's shadow;
// 2. gets the material ramp tone for the face direction relative to the light (the object's shape shows around the
//    candle, as an artist would paint it);
// 3. gets brighter in 3 fixed steps and pulls the hue: the lit tone toward the light color, the dark one toward violet.
// Each pixel takes the color of ONE light (the strongest there, the sun included): there is no blending, so each
// material gets few new colors, and always the same ones.

/// How far each tier moves from the color the pixel already has (the night one) to the color of the tone lit by the
/// light (0 none, 1 all). Relative to the current color: white china and dark clay rise by the same amount in the 1st
/// ring (before, the china jumped).
const TIER_STEP: [f32; 4] = [0.0, 0.34, 0.58, 0.82];
/// Brightness of the lit tone at the light's center (luminance relative to the tone color).
const TARGET_GLOW: f32 = 0.9;
/// Ceiling of each tier: at most this multiple of the luminance the pixel already had.
const TIER_CEILING: [f32; 4] = [1.0, 1.5, 2.3, 3.5];
/// How far the lit tone moves toward the light's hue, per tier (OKLab).
const TIER_HUE: [f32; 4] = [0.0, 0.026, 0.038, 0.048];
/// Direction of violet in the OKLab ab plane (shadow inside the pool of light).
const VIOLET: [f32; 2] = [0.45, -0.89];
/// Smallest blob of one tier inside a region (pixels): anything smaller disappears.
const MIN_BLOB: usize = 4;
/// Radius of each ring, as a fraction of the light's range: outside the 1st there is no light; inside the 1st, tier 1;
/// inside the 2nd, tier 2; inside the 3rd, tier 3.
const RINGS: [f64; 3] = [1.0, 0.62, 0.32];

/// Luminance (linear) of an sRGB color.
fn luma(c: [u8; 3]) -> f32 {
    let [r, g, b] = c.map(|v| s2l(v as f32 / 255.0));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Hue of a light color: direction in the OKLab ab plane and how saturated it is (0 white, ~1 candle).
fn light_hue(c: [u8; 3]) -> ([f32; 2], f32) {
    let o = oklab_from(c);
    let ch = (o[1] * o[1] + o[2] * o[2]).sqrt();
    if ch < 1e-4 {
        ([0.0, 0.0], 0.0)
    } else {
        ([o[1] / ch, o[2] / ch], (ch / 0.12).min(1.3))
    }
}

/// Color lit by a point light: the current color (sun or night) moving by the tier toward the lit tone (already on the
/// ramp), with the hue pulled. `None` when the light does not brighten the pixel (by day the sun is already stronger
/// than the candle).
fn point_color(
    current: [u8; 3],
    rgb: [u8; 3],
    tier: usize,
    dark: bool,
    hue_tint: ([f32; 2], f32),
) -> Option<[u8; 3]> {
    let w = TIER_STEP[tier];
    let a = current.map(|v| s2l(v as f32 / 255.0));
    let target = rgb.map(|v| s2l(v as f32 / 255.0) * TARGET_GLOW);
    let la = 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2];
    let lt = 0.2126 * target[0] + 0.7152 * target[1] + 0.0722 * target[2];
    if lt <= la * 1.02 {
        return None;
    }
    let mut lin: [f32; 3] = [0, 1, 2].map(|i| a[i] + (target[i] - a[i]) * w);
    // at most N times the brightness it already had: white china does not jump more than clay in the same ring
    let ll = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
    let ceiling = la.max(0.004) * TIER_CEILING[tier];
    if ll > ceiling && ll > la {
        let t = ((ceiling - la) / (ll - la)).clamp(0.0, 1.0);
        lin = [0, 1, 2].map(|i| a[i] + (lin[i] - a[i]) * t);
    }
    let mut o = oklab_from(lin.map(|v| (l2s(v) * 255.0).round() as u8));
    let c0 = (o[1] * o[1] + o[2] * o[2]).sqrt();
    let (dir, sat) = hue_tint;
    let h = TIER_HUE[tier] * sat;
    if dark {
        o[1] += dir[0] * h * 0.35 + VIOLET[0] * 0.022;
        o[2] += dir[1] * h * 0.35 + VIOLET[1] * 0.022;
    } else {
        o[1] += dir[0] * h;
        o[2] += dir[1] * h;
    }
    // the hue moves, but the color saturates only a little (clay under the candle does not turn pure orange)
    let c1 = (o[1] * o[1] + o[2] * o[2]).sqrt();
    let cmax = c0.max(0.04) + h * 0.5;
    if c1 > cmax {
        o[1] *= cmax / c1;
        o[2] *= cmax / c1;
    }
    Some(oklab_to(o))
}

/// Signature of the per-object settings that change the shadow (so the shadow cache knows when to redo it).
pub fn settings_signature(items: &[Item]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    for (i, it) in items.iter().enumerate() {
        if !it.settings.casts_shadow {
            i.hash(&mut hs);
        }
    }
    hs.finish()
}

/// Screen-space shadow of a point light: from the pixel's 3D point we march toward the light; if a scene object is in
/// front of the path (by depth), the pixel does not receive that light. Only pixels within its reach. `true` = in shadow.
fn point_shadow(m: &Composite, cam: &Camera, occluder: &[bool], ls: &LightSource) -> Vec<bool> {
    let (w, h, n) = (m.w, m.h, m.w * m.h);
    const BIAS: f64 = 0.03;
    const THICKNESS: f64 = 0.55;
    let s = ls.pos;
    let sz = dot(s, cam.cam_z);
    let sp = project(cam, s);
    let mut shd: Vec<bool> = crate::par::map(n, |q| {
        if m.color[q][3] == 0 || m.item[q] < 0 || m.item[q] == ls.item {
            return false;
        }
        let Some(p) = point(m, cam, q) else { return false };
        let v = [0, 1, 2].map(|i| s[i] - p[i]);
        if dot(v, v) >= ls.range * ls.range {
            return false;
        }
        let z = m.depth_key[q];
        let pp = project(cam, p);
        let (dx, dy) = (sp[0] - pp[0], sp[1] - pp[1]);
        let len = dx.abs().max(dy.abs());
        let n_steps = (len.ceil() as usize).max(4);
        let (qx, qy) = ((q % w) as f64, (q / w) as f64);
        for j in 1..n_steps {
            let t = j as f64 / n_steps as f64;
            let dist_px = len * t;
            let (ix, iy) = ((qx + dx * t).round(), (qy + dy * t).round());
            if ix < 0.0 || iy < 0.0 || ix >= w as f64 || iy >= h as f64 {
                break;
            }
            let r = iy as usize * w + ix as usize;
            if !occluder[r] || m.item[r] == ls.item || (m.item[r] == m.item[q] && dist_px < 3.0) {
                continue;
            }
            let zs = m.depth_key[r];
            if !zs.is_finite() {
                continue;
            }
            let zk = z + (sz - z) * t;
            if zs > zk + BIAS && zs - zk < THICKNESS {
                return true;
            }
        }
        false
    });
    // cleanup as in the sun shadow, twice: stray shadow goes, holes close (within the same item)
    for _ in 0..2 {
        let before = shd.clone();
        for q in 0..n {
            if m.item[q] < 0 {
                continue;
            }
            let (x, y) = ((q % w) as i32, (q / w) as i32);
            let (mut cp, mut cs) = (0, 0);
            for (dy, dx) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (yy, xx) = (y + dy, x + dx);
                if yy < 0 || xx < 0 || yy as usize >= h || xx as usize >= w {
                    continue;
                }
                let r = yy as usize * w + xx as usize;
                if m.item[r] == m.item[q] {
                    cp += 1;
                    cs += before[r] as i32;
                }
            }
            if before[q] && cs <= 1 && cp >= 3 {
                shd[q] = false;
            }
            if !before[q] && cs >= 3 {
                shd[q] = true;
            }
        }
    }
    shd
}

/// Cleans up the point-light tiers: within each region (same item, same part, same tone by the light), a tier blob
/// smaller than [`MIN_BLOB`] pixels takes its neighbors' tier, and 1 px spikes disappear.
fn clean_tiers(w: usize, h: usize, region: &[u64], tier: &mut [u8]) {
    let n = w * h;
    let neighbors = |q: usize| {
        let (x, y) = ((q % w) as i64, (q / w) as i64);
        [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .filter_map(move |(dx, dy)| {
                let (xx, yy) = (x + dx, y + dy);
                (xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h)
                    .then(|| yy as usize * w + xx as usize)
            })
    };
    for _ in 0..2 {
        // small blobs
        let mut comp = vec![u32::MAX; n];
        let mut stack = Vec::new();
        let mut members = Vec::new();
        for s in 0..n {
            if region[s] == u64::MAX || comp[s] != u32::MAX {
                continue;
            }
            comp[s] = s as u32;
            stack.push(s);
            members.clear();
            while let Some(q) = stack.pop() {
                members.push(q);
                for r in neighbors(q) {
                    if comp[r] == u32::MAX && region[r] == region[s] && tier[r] == tier[s] {
                        comp[r] = s as u32;
                        stack.push(r);
                    }
                }
            }
            if members.len() >= MIN_BLOB {
                continue;
            }
            let mut counter = [0usize; 4];
            for &q in &members {
                for r in neighbors(q) {
                    if region[r] == region[s] && tier[r] != tier[s] {
                        counter[tier[r] as usize] += 1;
                    }
                }
            }
            if let Some((k, &c)) = counter.iter().enumerate().max_by_key(|(_, c)| **c)
                && c > 0
            {
                for &q in &members {
                    tier[q] = k as u8;
                }
            }
        }
        // 1 px spikes: the two opposite neighbors equal to each other and different from the pixel
        let before = tier.to_vec();
        for q in 0..n {
            if region[q] == u64::MAX {
                continue;
            }
            let (x, y) = (q % w, q / w);
            for (a, b) in [
                (x.checked_sub(1).map(|xx| y * w + xx), (x + 1 < w).then(|| y * w + x + 1)),
                (y.checked_sub(1).map(|yy| yy * w + x), (y + 1 < h).then(|| (y + 1) * w + x)),
            ] {
                if let (Some(a), Some(b)) = (a, b)
                    && region[a] == region[q]
                    && region[b] == region[q]
                    && before[a] == before[b]
                    && before[a] != before[q]
                {
                    tier[q] = before[a];
                    break;
                }
            }
        }
    }
}

enum ToneClass {
    Lit,
    Dark,
    Neutral,
}

fn sprite_of<'a>(
    sprites: &[Option<&'a Sprite>],
    m: &Composite,
    q: usize,
) -> Option<(&'a Sprite, usize)> {
    let it = m.item[q];
    if it < 0 {
        return None;
    }
    sprites
        .get(it as usize)
        .copied()
        .flatten()
        .map(|s| (s, m.local[q] as usize))
}

fn material_of(s: &Sprite, p: usize) -> Option<&Material> {
    let mi = s.material[p];
    if mi < 0 {
        None
    } else {
        s.mats.get(mi as usize)
    }
}

/// The sprite lights its surroundings: a light fixture, or a lit part that is not window glass.
pub fn emits_light(s: &Sprite) -> bool {
    s.lamp.is_some() || s.mats.iter().any(|m| m.emissive && !m.window)
}

/// A light fixture: strength and the color named in the pack (`None` = the color of its lit parts).
fn lamp_of(s: &Sprite) -> Option<(f32, Option<LightColor>)> {
    s.lamp
        .as_ref()
        .map(|l| (l.strength, l.color.as_deref().and_then(LightColor::from_key)))
}

pub fn illuminate(
    lib: &Library,
    items: &[Item],
    m: &Composite,
    il: &Lighting,
    serial: u64,
    cache: &mut Cache,
) -> LitImage {
    let t0 = std::time::Instant::now();
    let n = m.w * m.h;
    let (Some(pk), true) = (lib.packs.first(), n > 0) else {
        return LitImage {
            color: m.color.clone(),
            shadow: m.in_shadow.clone(),
            sources: 0,
            ms: 0.0,
        };
    };
    if il.neutral() {
        return LitImage {
            color: m.color.clone(),
            shadow: m.in_shadow.clone(),
            sources: 0,
            ms: t0.elapsed().as_secs_f64() * 1000.0,
        };
    }
    let cam = &pk.camera;
    let l0 = norm(pk.light);
    let lw0 = norm(cam_to_world(cam, l0));
    let lw = match il.direction {
        Some([g, a]) => light_world(g, a),
        None => lw0,
    };
    // the finishing-pass direction (or within 1.5° of it): tones and shadow from the render
    let is_default = dot(lw, lw0) > 1.5f64.to_radians().cos();
    let l1 = if is_default {
        l0
    } else {
        norm(world_to_cam(cam, lw))
    };
    let sprites: Vec<Option<&Sprite>> = items.iter().map(|it| lib.sprite(it)).collect();
    let sprite_of = |q: usize| sprite_of(&sprites, m, q);
    // settings of the object owning each pixel (inspector): casts shadow, receives light, own light
    let adj = |k: i32| items.get(k as usize).map(|it| &it.settings);
    let casts_shadow = |q: usize| adj(m.item[q]).is_none_or(|a| a.casts_shadow);
    let receives = |q: usize| adj(m.item[q]).is_none_or(|a| a.receives_light);
    let material = material_of;
    // CENA_PROFILE: time of each stage on stderr
    let profile = std::env::var_os("CENA_PROFILE").is_some();
    let mut stage_t = std::time::Instant::now();
    let mut mark = |stage: &str| {
        if profile {
            eprintln!("PROFILE light {stage} {:.2} ms", stage_t.elapsed().as_secs_f64() * 1000.0);
        }
        stage_t = std::time::Instant::now();
    };

    // cast shadow
    let shadow: Vec<bool> = if !il.shadows {
        vec![false; n]
    } else if is_default {
        (0..n)
            .map(|q| m.in_shadow[q] || sprite_of(q).is_some_and(|(s, p)| s.tone[p] == 8))
            .collect()
    } else {
        let key = (serial ^ settings_signature(items), lw.map(f64::to_bits));
        if let Some(hit) = cache_get(&mut cache.shadow, &key, |v| v.len() == n) {
            hit
        } else {
            let fresh = sun_shadow_map(lib, items, m, cam, lw);
            cache_put(&mut cache.shadow, key, fresh.clone());
            fresh
        }
    };
    mark("sun shadow");

    // lights: point lights and those of lit objects
    let mut sources: Vec<LightSource> = il
        .lights
        .iter()
        .map(|l| LightSource {
            pos: l.pos,
            srgb: l.color.srgb(),
            intensity: l.intensity,
            range: l.range.max(0.05) as f64,
            item: -1,
        })
        .collect();
    if il.emissive_gain > 0.0 {
        let mut acc: std::collections::HashMap<i32, ([f64; 3], [f64; 3], [f32; 3], usize, f32)> =
            Default::default();
        // light fixtures by name: the light comes out of their glass or lit part (or the middle of the object, if there is none)
        let mut fixtures: std::collections::HashMap<
            i32,
            (f32, Option<LightColor>, [f64; 3], usize, [f64; 3], usize),
        > = Default::default();
        // average (linear) color of the lit parts of each fixture, for those without a named color (neon)
        let mut fixture_color: std::collections::HashMap<i32, ([f32; 3], usize)> = Default::default();
        // frame glow of each lit item (the animated candle flickers: a bigger flame lights more)
        let mut item_glow: std::collections::HashMap<i32, f32> = Default::default();
        for q in 0..n {
            let Some((s, p)) = sprite_of(q) else { continue };
            item_glow.insert(m.item[q], s.glow);
            if s.kind == Kind::Object
                && let Some((f, c)) = lamp_of(s)
                && let Some(pt) = point(m, cam, q)
            {
                let e = fixtures
                    .entry(m.item[q])
                    .or_insert((f, c, [0.0; 3], 0, [0.0; 3], 0));
                let glows = material(s, p).is_some_and(|mt| mt.glass || mt.emissive);
                if material(s, p).is_some_and(|mt| mt.emissive) {
                    let e = fixture_color.entry(m.item[q]).or_insert(([0.0; 3], 0));
                    for i in 0..3 {
                        e.0[i] += s2l(m.color[q][i] as f32 / 255.0);
                    }
                    e.1 += 1;
                }
                for i in 0..3 {
                    if glows {
                        e.2[i] += pt[i];
                    }
                    e.4[i] += pt[i];
                }
                if glows {
                    e.3 += 1;
                }
                e.5 += 1;
                continue;
            }
            let Some(mt) = material(s, p).filter(|mt| mt.emissive && !mt.window) else {
                continue;
            };
            let strength = mt.light_strength;
            let Some(pt) = point(m, cam, q) else { continue };
            let nw = world_normal(lib, items, m, cam, q).unwrap_or(cam.cam_z);
            let e = acc
                .entry(m.item[q])
                .or_insert(([0.0; 3], [0.0; 3], [0.0; 3], 0, 0.0));
            for i in 0..3 {
                e.0[i] += pt[i];
                e.1[i] += nw[i];
                e.2[i] += s2l(m.color[q][i] as f32 / 255.0);
            }
            e.3 += 1;
            e.4 = e.4.max(strength);
        }
        let mut lamps: Vec<_> = fixtures.into_iter().collect();
        lamps.sort_by_key(|(k, _)| *k);
        // light color from the linear average of the lit parts: the strongest channel goes to 1
        let srgb_of = |total: [f32; 3], c: usize| -> [u8; 3] {
            let color = total.map(|v| v / c.max(1) as f32);
            let mx = color.iter().cloned().fold(1e-6, f32::max);
            color.map(|v| (l2s((v / mx).max(0.05)) * 255.0).round() as u8)
        };
        // the flame flickers, but the ring moves only a little: half the flicker on strength and none on range
        let osc = |b: f32| 1.0 + (b - 1.0) * 0.5;
        for (k, (strength, color, sb, cb, st, ct)) in lamps {
            let (total, c) = if cb > 0 { (sb, cb) } else { (st, ct) };
            let c = c.max(1) as f64;
            let b = item_glow.get(&k).copied().unwrap_or(1.0);
            let srgb = match color {
                Some(cl) => cl.srgb(),
                None => fixture_color
                    .get(&k)
                    .map(|(s, c)| srgb_of(*s, *c))
                    .unwrap_or([255, 255, 250]),
            };
            let a = adj(k).cloned().unwrap_or_default();
            if !a.light_on {
                continue;
            }
            sources.push(LightSource {
                pos: [0, 1, 2].map(|i| total[i] / c + cam.cam_z[i] * 0.06),
                srgb: a.light_color.map(LightColor::srgb).unwrap_or(srgb),
                intensity: il.emissive_gain * strength * osc(b) * a.light_strength,
                range: (il.emissive_range * strength.sqrt() * a.light_range).max(0.05) as f64,
                item: k,
            });
        }
        let mut groups: Vec<_> = acc.into_iter().collect();
        groups.sort_by_key(|(k, _)| *k);
        for (kk, (sp, sn, sc, c, strength)) in groups {
            let b = item_glow.get(&kk).copied().unwrap_or(1.0);
            let k = c as f64;
            let nn = norm(sn.map(|v| v / k));
            let a = adj(kk).cloned().unwrap_or_default();
            if !a.light_on {
                continue;
            }
            sources.push(LightSource {
                pos: [0, 1, 2].map(|i| sp[i] / k + nn[i] * 0.08),
                srgb: a.light_color.map(LightColor::srgb).unwrap_or_else(|| srgb_of(sc, c)),
                intensity: il.emissive_gain * strength * osc(b) * a.light_strength,
                range: (il.emissive_range * strength.sqrt() * a.light_range).max(0.05) as f64,
                item: kk,
            });
        }
    }

    mark("sources");
    let sun = temperature(il.sun_color).map(|v| v * il.sun);
    let amb = temperature(il.ambient_color).map(|v| v * il.ambient);
    // per pixel: the color, the tone the color came from (so the point light can retone from it) and whether it is a
    // ramp pixel
    let toned: Vec<([u8; 4], u8, bool)> = crate::par::map(n, |q| {
        let c = m.color[q];
        let unchanged = (c, NO_TONE, false);
        if c[3] == 0 || !receives(q) {
            return unchanged;
        }
        let Some((s, p)) = sprite_of(q) else { return unchanged };
        let mt = material(s, p);
        if mt.is_some_and(|mt| mt.emissive) {
            if mt.is_some_and(|mt| mt.window) && sun != [1.0; 3] {
                // window glass: the daylight outside (at night it darkens along with the main light)
                let f = sun.map(|v| v.min(1.25));
                let k = |i: usize| (l2s(s2l(c[i] as f32 / 255.0) * f[i]) * 255.0).round() as u8;
                return ([k(0), k(1), k(2), c[3]], NO_TONE, false);
            }
            return unchanged;
        }
        let nc = s.normal[p];
        let tone = s.tone[p];
        let mut rgb = [c[0], c[1], c[2]];
        let mut from_tone = NO_TONE;
        let mut ramp_ok = false;
        let tone_class;
        match mt {
            Some(mt) if tone != NO_TONE && tone != 5 && nc != [0.0; 3] && mt.ramp.len() >= 9 => {
                let nd = nc.map(|v| v as f64);
                let (f0, f1) = (band(dot(nd, l0)), band(dot(nd, l1)));
                // the current tone (with the shadow the composite applied) and the lit tone underneath it
                let in_shadow_before = tone == 8 || (m.in_shadow[q] && tone <= 2);
                let from = if in_shadow_before { 8 } else { tone };
                from_tone = from;
                ramp_ok = !mt.metal;
                let base = if tone == 8 { f0.clamp(1, 2) } else { tone as i32 };
                let lit = if mt.metal || is_default {
                    base
                } else if base == 0 {
                    if f1 <= 1 { 0 } else { f1 }
                } else {
                    (base + f1 - f0).clamp(1, 4)
                };
                let to_tone = if shadow[q] && lit <= 2 {
                    8
                } else {
                    lit as u8
                };
                rgb = retone(rgb, mt, from, to_tone);
                tone_class = if to_tone <= 2 {
                    ToneClass::Lit
                } else {
                    ToneClass::Dark
                };
            }
            _ if tone == 5 => tone_class = ToneClass::Dark,
            _ => tone_class = ToneClass::Neutral,
        }
        let f = match tone_class {
            ToneClass::Lit => sun,
            ToneClass::Dark => amb,
            ToneClass::Neutral => [0, 1, 2].map(|i| (sun[i] + amb[i]) * 0.5),
        };
        if f != [1.0; 3] {
            rgb = [0, 1, 2].map(|i| (l2s(s2l(rgb[i] as f32 / 255.0) * f[i]) * 255.0).round() as u8);
        }
        ([rgb[0], rgb[1], rgb[2], c[3]], from_tone, ramp_ok)
    });
    let mut out: Vec<[u8; 4]> = toned.iter().map(|t| t.0).collect();
    let from_tone: Vec<u8> = toned.iter().map(|t| t.1).collect();
    let ramp_ok: Vec<bool> = toned.iter().map(|t| t.2).collect();
    drop(toned);
    mark("sun tone");

    // point light (lights placed by hand and lit objects) as pixel art
    if !sources.is_empty() {
        // shadow of each point light: cast by the objects (except glass and lit parts) and the walls
        let point_shadows: Vec<Vec<bool>> = if il.shadows {
            // A light placed by hand is keyed by its position. The light of a lit object follows the object, so it is
            // keyed by the object alone: its position only changes with the scene (`serial`) or with the animation
            // frame (the flame flickers ~1 cm), and a flickering flame must not redo every shadow on every frame.
            let key = {
                use std::hash::{Hash, Hasher};
                let mut hs = std::collections::hash_map::DefaultHasher::new();
                serial.hash(&mut hs);
                settings_signature(items).hash(&mut hs);
                for ls in &sources {
                    if ls.item < 0 {
                        ls.pos.map(f64::to_bits).hash(&mut hs);
                    }
                    ls.range.to_bits().hash(&mut hs);
                    ls.item.hash(&mut hs);
                }
                hs.finish()
            };
            let count = sources.len();
            if let Some(hit) = cache_get(&mut cache.point, &key, |v| v.len() == count && v.iter().all(|m| m.len() == n)) {
                hit
            } else {
                let occluder: Vec<bool> = crate::par::map(n, |q| {
                    casts_shadow(q) && sprite_of(q).is_some_and(|(s, p)| {
                        if material_of(s, p).is_some_and(|mt| mt.glass || mt.emissive) {
                            return false;
                        }
                        if s.kind == Kind::Backdrop {
                            let nw = cam_to_world(cam, s.normal[p].map(|v| v as f64));
                            return nw[2] < 0.7;
                        }
                        true
                    })
                });
                let fresh: Vec<Vec<bool>> = sources
                    .iter()
                    .map(|ls| point_shadow(m, cam, &occluder, ls))
                    .collect();
                cache_put(&mut cache.point, key, fresh.clone());
                fresh
            }
        } else {
            Vec::new()
        };
        mark("point shadows");
        // tier (0 to 3), dominant light and tone by the light, per pixel
        let debug_px = std::env::var("CENA_DEBUG_PX").ok().and_then(|v| {
            let p: Vec<usize> = v.split(',').filter_map(|x| x.parse().ok()).collect();
            (p.len() == 2).then(|| p[1] * m.w + p[0])
        });
        // (tier, dominant light, tone by the light, region)
        let none = (0u8, 0u16, NO_TONE, u64::MAX);
        let tiered: Vec<(u8, u16, u8, u64)> = crate::par::map(n, |q| {
            if out[q][3] == 0 || !receives(q) {
                return none;
            }
            let Some((s, p)) = sprite_of(q) else { return none };
            if material(s, p).is_some_and(|mt| mt.emissive) {
                return none;
            }
            let Some(pt) = point(m, cam, q) else { return none };
            let nc = s.normal[p];
            let nw = (nc != [0.0; 3]).then(|| norm(cam_to_world(cam, nc.map(|v| v as f64))));
            // rings by distance (the way an artist paints the pool): 3 fixed radii that grow with the light's strength;
            // the face direction only decides whether it receives the light (facing away it doesn't) and the tone
            let mut best = (0u8, f64::MAX, 0usize, 0.0f64);
            for (i, ls) in sources.iter().enumerate() {
                if point_shadows.get(i).is_some_and(|sm| sm[q]) {
                    continue;
                }
                let v = [0, 1, 2].map(|k| ls.pos[k] - pt[k]);
                let d = dot(v, v).sqrt();
                let radius = ls.range * (ls.intensity.max(0.0) as f64).sqrt();
                if d >= radius {
                    continue;
                }
                let mut cosf = match nw {
                    Some(nw) => dot(nw, v) / d.max(1e-6),
                    None => 0.7,
                };
                // the candle wax, the lampshade: the fixture itself lights up around the light
                if m.item[q] == ls.item {
                    cosf = cosf.max(0.5);
                }
                if cosf <= 0.0 {
                    continue;
                }
                // a face at a grazing angle receives less: the ring shrinks (the wall right next to the candle does not light the whole radius)
                let r = d / (radius * (0.35 + 0.65 * cosf.min(1.0)).sqrt());
                let k = RINGS.iter().filter(|&&a| r < a).count() as u8;
                if k > best.0 || (k == best.0 && r < best.1) {
                    best = (k, r, i, cosf);
                }
            }
            if debug_px == Some(q) {
                for (i, ls) in sources.iter().enumerate() {
                    let v = [0, 1, 2].map(|k| ls.pos[k] - pt[k]);
                    let d = dot(v, v).sqrt();
                    eprintln!(
                        "PX item {} sprite {} source {i} d {d:.3} radius {:.3} cos {:?} shadow {}",
                        m.item[q],
                        s.id,
                        ls.range * (ls.intensity.max(0.0) as f64).sqrt(),
                        nw.map(|nw| dot(nw, v) / d),
                        point_shadows.get(i).is_some_and(|sm| sm[q])
                    );
                }
                eprintln!("PX normal {:?} best {:?}", nw, (best.0, best.1, best.2));
            }
            let k = best.0;
            if k == 0 {
                return none;
            }
            let tp = if nw.is_some() { band(best.3) as u8 } else { NO_TONE };
            // region: same item, same part and same tone by the light (the tier is cleaned up within it)
            let reg = ((m.item[q] as u32 as u64) << 32)
                | ((s.part[p] as u32 as u64 & 0xff_ffff) << 8)
                | tp as u64;
            (k, best.2 as u16, tp, reg)
        });
        let mut tier: Vec<u8> = tiered.iter().map(|t| t.0).collect();
        let dominant: Vec<u16> = tiered.iter().map(|t| t.1).collect();
        let tone_p: Vec<u8> = tiered.iter().map(|t| t.2).collect();
        let lit_region: Vec<u64> = tiered.iter().map(|t| t.3).collect();
        drop(tiered);
        mark("point tiers");
        // pixels without point light next to lit pixels also join the region (so the cleanup sees the edge)
        let region: Vec<u64> = crate::par::map(n, |q| {
            if lit_region[q] != u64::MAX || out[q][3] == 0 {
                return lit_region[q];
            }
            let Some((s, p)) = sprite_of(q) else { return u64::MAX };
            if material(s, p).is_some_and(|mt| mt.emissive) {
                return u64::MAX;
            }
            let nc = s.normal[p];
            if let (Some(pt), true) = (point(m, cam, q), nc != [0.0; 3]) {
                // the tone it would get from the nearest light (to fall in the same region as its lit neighbor)
                let nw = norm(cam_to_world(cam, nc.map(|v| v as f64)));
                let ls = sources
                    .iter()
                    .min_by(|a, b| {
                        let d_a = [0, 1, 2].map(|k| a.pos[k] - pt[k]);
                        let db = [0, 1, 2].map(|k| b.pos[k] - pt[k]);
                        dot(d_a, d_a).total_cmp(&dot(db, db))
                    })
                    .unwrap();
                let v = norm([0, 1, 2].map(|k| ls.pos[k] - pt[k]));
                let t = band(dot(nw, v)) as u64;
                return ((m.item[q] as u32 as u64) << 32)
                    | ((s.part[p] as u32 as u64 & 0xff_ffff) << 8)
                    | t;
            }
            u64::MAX
        });
        drop(lit_region);
        mark("regions");
        clean_tiers(m.w, m.h, &region, &mut tier);
        mark("clean tiers");
        if let Some(dump_path) = std::env::var_os("CENA_DEBUG_RING") {
            // debug: tier in gray (0 dark, 3 light); in the shadow of some point light, in red
            let color: Vec<[u8; 4]> = (0..n)
                .map(|q| {
                    if out[q][3] == 0 {
                        return [0, 0, 0, 0];
                    }
                    if point_shadows.iter().any(|sm| sm[q]) && tier[q] == 0 {
                        return [150, 30, 30, 255];
                    }
                    let v = 40 + tier[q] * 70;
                    [v, v, v, 255]
                })
                .collect();
            let _ = crate::scene::save_png(std::path::Path::new(&dump_path), m.w, m.h, &color, 1);
        }
        let hue_tints: Vec<_> = sources.iter().map(|ls| light_hue(ls.srgb)).collect();
        let lit: Vec<Option<[u8; 4]>> = crate::par::map(n, |q| {
            let k = tier[q] as usize;
            if k == 0 {
                return None;
            }
            let (s, p) = sprite_of(q)?;
            let c = m.color[q];
            let mt = material(s, p);
            let tone = s.tone[p];
            // the tone by the point light (the shape around it), starting from the tone the color came from
            let (rgb, dark) = match mt {
                Some(mt) if ramp_ok[q] && tone_p[q] != NO_TONE => {
                    let to_tone = if tone == 0 && tone_p[q] <= 1 { 0 } else { tone_p[q] };
                    (retone([c[0], c[1], c[2]], mt, from_tone[q], to_tone), to_tone >= 3)
                }
                Some(mt) if from_tone[q] != NO_TONE => {
                    // metal: the tone stays (environment reflection)
                    (retone([c[0], c[1], c[2]], mt, from_tone[q], tone), tone >= 3)
                }
                _ => ([c[0], c[1], c[2]], tone == 5),
            };
            let is_line = tone == 5;
            // the color already there (sun or night) moves toward the lit tone; if the sun is already stronger, it stays
            let current = [out[q][0], out[q][1], out[q][2]];
            let fresh = point_color(
                current,
                rgb,
                if is_line { k.min(2) } else { k },
                dark || is_line,
                hue_tints[dominant[q] as usize],
            )?;
            (luma(fresh) > luma(current)).then_some([fresh[0], fresh[1], fresh[2], c[3]])
        });
        for (q, v) in lit.into_iter().enumerate() {
            if let Some(v) = v {
                out[q] = v;
            }
        }
        mark("point color");
    }
    if std::env::var_os("CENA_DEBUG_LIGHT").is_some() {
        for f in &sources {
            eprintln!(
                "source {:?} color {:?} strength {:.2} range {:.2} item {}",
                f.pos.map(|v| (v * 100.0).round() / 100.0),
                f.srgb,
                f.intensity,
                f.range,
                f.item
            );
        }
    }
    LitImage {
        color: out,
        shadow,
        sources: sources.len(),
        ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}
