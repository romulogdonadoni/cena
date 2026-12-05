//! Scene (items on the grid), pack library, screen position and the colors of each map.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub mod hierarchy;

use hierarchy::Group;
use crate::light::{LightColor, Lighting};
use crate::composite::{self, Placed, Composite, Options};
use crate::pack::{self, Camera, Pack, Sprite};

/// A scene item: a sprite from a pack, at a grid position (x, y and height steps).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    #[serde(alias = "pacote")]
    pub pack: String,
    pub sprite: String,
    pub pos: [i32; 3],
    /// Hidden in the hierarchy: stays in the scene (and in the file) but is not composed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not", alias = "oculto")]
    pub hidden: bool,
    /// This object's settings in the inspector (own light, shadow, animation). Defaults are not written to the file.
    #[serde(default, skip_serializing_if = "ItemSettings::is_default", alias = "ajustes")]
    pub settings: ItemSettings,
    /// The hierarchy group the item is in (`None`: the top of the scene). See `hierarchy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    /// Its place among its siblings in the hierarchy (`None`: after them, in the order the items were added).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,
}

impl Item {
    pub fn fresh(pack: impl Into<String>, sprite: impl Into<String>, pos: [i32; 3]) -> Self {
        Self {
            pack: pack.into(),
            sprite: sprite.into(),
            pos,
            hidden: false,
            settings: ItemSettings::default(),
            parent: None,
            order: None,
        }
    }
}

/// Settings of a scene object, made in the inspector with it selected.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ItemSettings {
    /// Lit object (candle, lamp, screen): lights its surroundings.
    #[serde(alias = "luz_ligada")]
    pub light_on: bool,
    /// Multiplies the strength of the lit object's light (the global one is in the Light tab).
    #[serde(alias = "luz_forca")]
    pub light_strength: f32,
    /// Multiplies the range of the lit object's light.
    #[serde(alias = "luz_alcance")]
    pub light_range: f32,
    /// Light color; `None` = the object's own (the flame's, the neon's).
    #[serde(alias = "luz_cor")]
    pub light_color: Option<LightColor>,
    /// Casts shadow on the others (object-on-object shadow, from the sun and from point lights).
    #[serde(alias = "faz_sombra")]
    pub casts_shadow: bool,
    /// Receives the scene light; when off, it stays as it came out of the finishing pass.
    #[serde(alias = "recebe_luz")]
    pub receives_light: bool,
    /// Animation speed (1 = the pack's; 0 = stopped on the phase-offset frame).
    #[serde(alias = "anim_vel")]
    pub anim_speed: f32,
    /// Animation phase offset in seconds (two identical candles don't flicker in sync).
    #[serde(alias = "anim_fase")]
    pub anim_phase: f32,
}

impl Default for ItemSettings {
    fn default() -> Self {
        Self {
            light_on: true,
            light_strength: 1.0,
            light_range: 1.0,
            light_color: None,
            casts_shadow: true,
            receives_light: true,
            anim_speed: 1.0,
            anim_phase: 0.0,
        }
    }
}

impl ItemSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The items as composed at time `t` (seconds): a hidden one drops out (empty sprite, does not resolve) and an animated
/// one becomes the frame for that time. The list has the same length and order as `items` (pixel indices still
/// hold for the selection). Also returns the frame signature (changes when any frame changes) and whether anything is animated.
pub fn effective_items(lib: &Library, items: &[Item], t: f64) -> (Vec<Item>, Vec<u16>, bool) {
    let mut out = Vec::with_capacity(items.len());
    let mut signature = Vec::new();
    let mut animated = false;
    for it in items {
        let mut e = it.clone();
        if it.hidden {
            e.sprite.clear();
        } else if let Some(s) = lib.sprite(it)
            && s.frames.len() > 1
            && s.fps > 0.0
        {
            let a = &it.settings;
            let tt = t * a.anim_speed.max(0.0) as f64 + a.anim_phase as f64;
            let q = ((tt * s.fps as f64).floor() as i64).rem_euclid(s.frames.len() as i64) as usize;
            e.sprite = s.frames[q].clone();
            signature.push(q as u16);
            animated = true;
        }
        out.push(e);
    }
    (out, signature, animated)
}

/// The `.cena.json` file.
///
/// The `alias` keys in this file and in `light.rs` are the scene keys written before the English
/// rename (0.0.x builds): they are only read, so older scenes still open.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SceneFile {
    #[serde(alias = "formato")]
    pub format_version: u32,
    #[serde(alias = "nome")]
    pub name: String,
    #[serde(alias = "itens")]
    pub items: Vec<Item>,
    /// Scene lighting (older files don't have it: the finishing-pass lighting is used).
    #[serde(default, alias = "iluminacao")]
    pub lighting: Option<Lighting>,
    /// The hierarchy's groups (older files have none: every item is at the top of the scene).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
}

pub fn save_scene(path: &Path, name: &str, items: &[Item], groups: &[Group], il: &Lighting) -> Result<(), String> {
    let a = SceneFile {
        format_version: 1,
        name: name.to_owned(),
        items: items.to_vec(),
        lighting: Some(il.clone()),
        groups: groups.to_vec(),
    };
    let txt = serde_json::to_string_pretty(&a).map_err(|e| e.to_string())?;
    std::fs::write(path, txt).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn open_file(path: &Path) -> Result<SceneFile, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut a: SceneFile = serde_json::from_str(&txt).map_err(|e| format!("{}: {e}", path.display()))?;
    if a.format_version != 1 {
        return Err(format!("formato {} não suportado", a.format_version));
    }
    // a hand-edited file may point at groups that are not there
    hierarchy::repair(&mut a.items, &mut a.groups);
    Ok(a)
}

#[derive(Default)]
pub struct Library {
    pub root: PathBuf,
    pub packs: Vec<Pack>,
    pub errors: Vec<String>,
}

impl Library {
    pub fn open_file(root: &Path) -> Self {
        let mut b = Library {
            root: root.to_path_buf(),
            ..Default::default()
        };
        for d in pack::list_packs(root) {
            match pack::load(&d) {
                Ok(p) => b.packs.push(p),
                Err(e) => b.errors.push(e),
            }
        }
        for d in pack::list_legacy_packs(root) {
            let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            b.errors.push(format!(
                "{name}: pacote no formato antigo (pacote.json). Exporte de novo com o pacote_cena.py atual."
            ));
        }
        b
    }

    pub fn pack(&self, name: &str) -> Option<usize> {
        self.packs.iter().position(|p| p.name == name)
    }

    pub fn resolve(&self, it: &Item) -> Option<(usize, usize)> {
        let p = self.pack(&it.pack)?;
        Some((p, self.packs[p].sprite(&it.sprite)?))
    }

    pub fn sprite(&self, it: &Item) -> Option<&Sprite> {
        self.resolve(it).map(|(p, s)| &self.packs[p].sprites[s])
    }

    /// The library camera (all packs use the same one; the first pack's is used).
    pub fn camera(&self) -> Option<&Camera> {
        self.packs.first().map(|p| &p.camera)
    }

    /// Items of a pack's original scene.
    pub fn original_scene(&self, p: usize) -> Vec<Item> {
        let pk = &self.packs[p];
        pk.scene
            .iter()
            .map(|i| Item::fresh(pk.name.clone(), i.sprite.clone(), i.pos))
            .collect()
    }
}

/// Displacement in meters of a grid position.
/// Item snapping: a module piece (floor, wall, door) moves module by module (16 steps); everything else, step by step.
pub fn snap_step(lib: &Library, it: &Item) -> i32 {
    match lib.resolve(it) {
        Some((p, s)) if !lib.packs[p].sprites[s].module.is_empty() => lib.packs[p].module_steps.max(1),
        _ => 1,
    }
}

/// Grid steps an item snaps to when it is moved, from the Scene toolbar's snap settings: with snap on, a module piece keeps to
/// its module (`module` steps) and anything else to `value` steps; with snap off nothing snaps (1 step, the finest
/// the grid has).
pub fn snap_steps(module: i32, snap_on: bool, value: i32) -> i32 {
    match (snap_on, module > 1) {
        (false, _) => 1,
        (true, true) => module,
        (true, false) => value.max(1),
    }
}

/// Snaps x and y to the nearest multiple of `n` (module anchors sit on multiples of the module).
pub fn snap(pos: [i32; 3], n: i32) -> [i32; 3] {
    if n <= 1 {
        return pos;
    }
    let r = |v: i32| ((v as f64 / n as f64).round() as i32) * n;
    [r(pos[0]), r(pos[1]), pos[2]]
}

pub fn meters(pk: &Pack, pos: [i32; 3]) -> [f64; 3] {
    [
        pos[0] as f64 * pk.step.h,
        pos[1] as f64 * pk.step.h,
        pos[2] as f64 * pk.step.v,
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Corner of the sprite on the global pixel grid and the depth offset, for the item at position `pos`.
pub fn placement(pk: &Pack, s: &Sprite, pos: [i32; 3]) -> (i32, i32, f32, [f64; 3]) {
    let d = meters(pk, pos);
    let c = &pk.camera;
    (
        s.ox + (dot(d, c.xa) * c.ppm).round() as i32,
        s.oy + (-dot(d, c.ya) * c.ppm).round() as i32,
        dot(d, c.cam_z) as f32,
        d,
    )
}

/// Item pivot in the world (meters): grid point at the center of the base.
pub fn world_pivot(pk: &Pack, s: &Sprite, pos: [i32; 3]) -> [f64; 3] {
    let d = meters(pk, pos);
    [s.pivot[0] + d[0], s.pivot[1] + d[1], s.pivot[2] + d[2]]
}

/// Item box in the world (min and max x, y, z).
pub fn world_bbox(pk: &Pack, s: &Sprite, pos: [i32; 3]) -> [f64; 6] {
    let d = meters(pk, pos);
    let c = s.bbox;
    [
        c[0] + d[0],
        c[1] + d[1],
        c[2] + d[2],
        c[3] + d[0],
        c[4] + d[1],
        c[5] + d[2],
    ]
}

/// The item's sprite rotated `quarter_turns` × 90° (positive = counterclockwise seen from above). `None` if it does not rotate.
/// The 4 orientations rotate around the same pivot, so the grid position does not change.
pub fn rotated(lib: &Library, it: &Item, quarter_turns: i32) -> Option<String> {
    let s = lib.sprite(it)?;
    if s.rotations.len() != 4 {
        return None;
    }
    let i = s.rotations.iter().position(|r| *r == s.id)? as i32;
    Some(s.rotations[(i + quarter_turns).rem_euclid(4) as usize].clone())
}

/// Height step that brings the item's base to the floor (a base already less than 2 cm from the floor counts as on the floor).
pub fn floor_elevation(pk: &Pack, s: &Sprite) -> i32 {
    if s.bbox[2].abs() < 0.02 {
        0
    } else {
        (-s.bbox[2] / pk.step.v).round() as i32
    }
}

/// How far one step in x, in y and in height moves on screen (pixels).
pub fn screen_steps(pk: &Pack) -> [[f64; 2]; 3] {
    let c = &pk.camera;
    [[1, 0, 0], [0, 1, 0], [0, 0, 1]].map(|e| {
        let d = meters(pk, e);
        [dot(d, c.xa) * c.ppm, -dot(d, c.ya) * c.ppm]
    })
}

/// Floor steps (x, y) that best approximate a screen displacement (dx, dy).
pub fn floor_steps(st: &[[f64; 2]; 3], dx: f64, dy: f64) -> [i32; 2] {
    plane_steps(st, 0, 1, dx, dy)
}

/// Steps along axes `i` and `j` (0 = x, 1 = y, 2 = height) that best approximate a screen displacement (dx, dy).
pub fn plane_steps(st: &[[f64; 2]; 3], i: usize, j: usize, dx: f64, dy: f64) -> [i32; 2] {
    let (ex, ey) = (st[i], st[j]);
    let det = ex[0] * ey[1] - ex[1] * ey[0];
    if det.abs() < 1e-9 {
        return [0, 0];
    }
    let a = (dx * ey[1] - dy * ey[0]) / det;
    let b = (ex[0] * dy - ex[1] * dx) / det;
    [a.round() as i32, b.round() as i32]
}

/// Composes the scene. Items whose pack or sprite does not exist are left out (their indices are returned in `missing_list`).
pub fn compose(lib: &Library, items: &[Item], cfg_opts: Options) -> (Composite, Vec<usize>) {
    let mut col: Vec<Placed> = Vec::with_capacity(items.len());
    let mut missing_list = Vec::new();
    for (i, it) in items.iter().enumerate() {
        match lib.resolve(it) {
            Some((p, s)) => {
                let pk = &lib.packs[p];
                let sp = &pk.sprites[s];
                let (gx, gy, koff, d) = placement(pk, sp, it.pos);
                col.push(Placed {
                    sprite: sp,
                    casts_shadow: it.settings.casts_shadow,
                    item: i,
                    gx,
                    gy,
                    koff,
                    d,
                });
            }
            None => missing_list.push(i),
        }
    }
    let Some(pk) = lib.packs.first() else {
        return (Composite::empty(), missing_list);
    };
    (
        composite::compose(&pk.camera, &pk.param, &col, cfg_opts),
        missing_list,
    )
}

// ------------------------------------------------------------------ maps

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MapKind {
    #[default]
    Final,
    Normal,
    Depth,
    Parts,
    Materials,
    Objects,
    Shadow,
}

impl MapKind {
    pub const ALL: [MapKind; 7] = [
        MapKind::Final,
        MapKind::Normal,
        MapKind::Depth,
        MapKind::Parts,
        MapKind::Materials,
        MapKind::Objects,
        MapKind::Shadow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MapKind::Final => "Final",
            MapKind::Normal => "Normal",
            MapKind::Depth => "Profundidade",
            MapKind::Parts => "Partes",
            MapKind::Materials => "Materiais",
            MapKind::Objects => "Objetos",
            MapKind::Shadow => "Sombra projetada",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            MapKind::Final => "A cena montada, como sai no PNG",
            MapKind::Normal => "Direção de cada face (x direita, y cima, z para a câmera)",
            MapKind::Depth => "Mais claro = mais perto da câmera",
            MapKind::Parts => "Cada peça do modelo numa cor",
            MapKind::Materials => "Cada material numa cor, igual em todos os objetos",
            MapKind::Objects => "Cada item da cena numa cor",
            MapKind::Shadow => "Onde cai a sombra projetada, com a luz atual",
        }
    }
}

fn fnv(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Stable categorical color for a number (hue by the golden ratio).
fn categorical(k: u32) -> [u8; 4] {
    let hue = (k as f64 * 0.618_033_988_75).fract();
    let (s, v) = (
        0.55 + 0.25 * ((k >> 3) % 2) as f64,
        0.92 - 0.18 * ((k >> 4) % 2) as f64,
    );
    let i = (hue * 6.0).floor();
    let f = hue * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    let (r, g, b) = match i as i32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]
}

/// The image of one map of the composed scene. `final_img` and `shadow` come from the lighting (`light::illuminate`).
pub fn paint(
    lib: &Library,
    items: &[Item],
    m: &Composite,
    map: MapKind,
    final_img: &[[u8; 4]],
    shadow: &[bool],
) -> Vec<[u8; 4]> {
    if map == MapKind::Final {
        return final_img.to_vec();
    }
    let sprites: Vec<Option<&Sprite>> = items.iter().map(|it| lib.sprite(it)).collect();
    let (mut kmin, mut kmax) = (f64::INFINITY, f64::NEG_INFINITY);
    if map == MapKind::Depth {
        for &k in m.depth_key.iter().filter(|k| k.is_finite()) {
            kmin = kmin.min(k);
            kmax = kmax.max(k);
        }
    }
    (0..m.color.len())
        .map(|q| {
            let a = m.color[q][3];
            let it = m.item[q];
            if a == 0 || it < 0 {
                return [0; 4];
            }
            let Some(s) = sprites[it as usize] else {
                return [0; 4];
            };
            let p = m.local[q] as usize;
            match map {
                MapKind::Final => final_img[q],
                MapKind::Normal => {
                    if !s.has_maps {
                        return [128, 128, 128, 255];
                    }
                    let n = s.normal[p];
                    let c = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                    [c(n[0]), c(n[1]), c(n[2]), 255]
                }
                MapKind::Depth => {
                    let k = m.depth_key[q];
                    if !k.is_finite() || kmax <= kmin {
                        return [90, 90, 90, 255];
                    }
                    let g = (36.0 + (k - kmin) / (kmax - kmin) * 210.0).round() as u8;
                    [g, g, g, 255]
                }
                MapKind::Parts => {
                    let pt = s.part[p];
                    if pt < 0 {
                        return [60, 60, 66, 255];
                    }
                    categorical(fnv(&format!("{}#{pt}", s.id)))
                }
                MapKind::Materials => {
                    let mi = s.material[p];
                    match s.materials.get(mi.max(0) as usize).filter(|_| mi >= 0) {
                        Some(name) => categorical(fnv(name)),
                        None => [60, 60, 66, 255],
                    }
                }
                MapKind::Objects => categorical(fnv(&format!("{}#{it}", s.id))),
                MapKind::Shadow => {
                    if shadow.get(q).copied().unwrap_or(m.in_shadow[q]) {
                        [52, 56, 84, 255]
                    } else {
                        [226, 226, 230, 255]
                    }
                }
            }
        })
        .collect()
}

/// Outline edges of the selected items in the composite, each item outlined on its own (two selected items side by
/// side still show the line between them): (x, y, horizontal) in global grid pixels.
pub fn outline(m: &Composite, selected: &[usize]) -> Vec<(i32, i32, bool)> {
    let mut v = Vec::new();
    let Some(&last) = selected.iter().max() else { return v };
    let mut picked = vec![false; last + 1];
    for &s in selected {
        picked[s] = true;
    }
    let at = |x: i32, y: i32| -> i32 {
        if x >= 0 && y >= 0 && (x as usize) < m.w && (y as usize) < m.h {
            m.item[y as usize * m.w + x as usize]
        } else {
            -1
        }
    };
    for y in 0..m.h as i32 {
        for x in 0..m.w as i32 {
            let it = at(x, y);
            if it < 0 || !picked.get(it as usize).copied().unwrap_or(false) {
                continue;
            }
            let inside = |x: i32, y: i32| at(x, y) == it;
            let (gx, gy) = (x + m.gx0, y + m.gy0);
            if !inside(x, y - 1) {
                v.push((gx, gy, true));
            }
            if !inside(x, y + 1) {
                v.push((gx, gy + 1, true));
            }
            if !inside(x - 1, y) {
                v.push((gx, gy, false));
            }
            if !inside(x + 1, y) {
                v.push((gx + 1, gy, false));
            }
        }
    }
    v
}

/// Saves an RGBA image scaled up `scale_factor` times (without blurring).
pub fn save_png(
    path: &Path,
    w: usize,
    h: usize,
    px: &[[u8; 4]],
    scale_factor: usize,
) -> Result<(), String> {
    let (sw, sh) = (w * scale_factor, h * scale_factor);
    let mut buf = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        for x in 0..sw {
            let c = px[(y / scale_factor) * w + x / scale_factor];
            buf[(y * sw + x) * 4..(y * sw + x) * 4 + 4].copy_from_slice(&c);
        }
    }
    image::save_buffer(path, &buf, sw as u32, sh as u32, image::ColorType::Rgba8)
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{LightColor, Preset};

    #[test]
    fn snap_follows_the_tools_settings() {
        // snap on: module pieces keep to their module, the rest to the chosen value
        assert_eq!(snap_steps(16, true, 4), 16);
        assert_eq!(snap_steps(1, true, 4), 4);
        assert_eq!(snap_steps(1, true, 0), 1);
        // snap off: nothing snaps
        assert_eq!(snap_steps(16, false, 4), 1);
        assert_eq!(snap_steps(1, false, 4), 1);
        assert_eq!(snap([5, -3, 7], snap_steps(1, true, 4)), [4, -4, 7]);
        assert_eq!(snap([5, -3, 7], snap_steps(1, false, 4)), [5, -3, 7]);
    }

    /// A scene saved by the 0.0.x builds, with the keys from before the English rename.
    const LEGACY_SCENE: &str = r#"{
      "formato": 1,
      "nome": "Banheiro",
      "itens": [
        {"pacote": "Banheiro", "sprite": "R_Vaso", "pos": [10, 4, 0]},
        {"pacote": "Vela", "sprite": "R_Vela", "pos": [32, 31, 0], "oculto": true,
         "ajustes": {"luz_ligada": true, "luz_forca": 2.0, "luz_alcance": 1.6, "luz_cor": "Fria",
                     "faz_sombra": false, "recebe_luz": true, "anim_vel": 0.5, "anim_fase": 0.3}}
      ],
      "iluminacao": {"preset": "Personalizada", "direcao": [189.0, 60.0], "sol": 0.36, "sol_cor": -0.75,
                     "ambiente": 0.3, "ambiente_cor": -0.85, "sombras": false, "acesos": 1.0,
                     "acesos_alcance": 1.0,
                     "luzes": [{"pos": [0.95, 0.75, 1.05], "cor": "Rosa", "intensidade": 1.2, "alcance": 1.6}]}
    }"#;

    #[test]
    fn opens_scenes_saved_before_the_english_rename() {
        let s: SceneFile = serde_json::from_str(LEGACY_SCENE).expect("legacy scene parses");
        assert_eq!(s.format_version, 1);
        assert_eq!(s.name, "Banheiro");
        assert_eq!(s.items.len(), 2);
        assert_eq!(s.items[0].pack, "Banheiro");
        assert_eq!(s.items[0].pos, [10, 4, 0]);
        let candle = &s.items[1];
        assert!(candle.hidden);
        assert_eq!(candle.settings.light_strength, 2.0);
        assert_eq!(candle.settings.light_color, Some(LightColor::Cool));
        assert!(!candle.settings.casts_shadow);
        assert_eq!(candle.settings.anim_speed, 0.5);
        assert_eq!(candle.settings.anim_phase, 0.3);
        let l = s.lighting.expect("lighting");
        assert_eq!(l.preset, Preset::Custom);
        assert_eq!(l.direction, Some([189.0, 60.0]));
        assert_eq!(l.sun, 0.36);
        assert_eq!(l.ambient_color, -0.85);
        assert!(!l.shadows);
        assert_eq!(l.emissive_range, 1.0);
        assert_eq!(l.lights.len(), 1);
        assert_eq!(l.lights[0].color, LightColor::Pink);
        assert_eq!(l.lights[0].range, 1.6);
    }

    #[test]
    fn saves_with_english_keys_only() {
        let s: SceneFile = serde_json::from_str(LEGACY_SCENE).expect("legacy scene parses");
        let out = serde_json::to_string(&s).expect("serializes");
        for legacy in ["formato", "itens", "pacote", "iluminacao", "ajustes", "luzes", "Personalizada"] {
            assert!(!out.contains(legacy), "{legacy} written back: {out}");
        }
        let again: SceneFile = serde_json::from_str(&out).expect("round trip");
        assert_eq!(again.items, s.items);
        assert_eq!(again.lighting, s.lighting);
    }

    /// A scene saved by 0.1.5 (English keys, no hierarchy groups) still opens: every item at the top.
    const SCENE_0_1_5: &str = r#"{
      "format_version": 1,
      "name": "Sala",
      "items": [
        {"pack": "Banheiro", "sprite": "R_Vaso", "pos": [10, 4, 0]},
        {"pack": "Banheiro", "sprite": "R_Pia", "pos": [12, 4, 0], "hidden": true}
      ]
    }"#;

    #[test]
    fn opens_scenes_saved_before_hierarchy_groups() {
        for txt in [LEGACY_SCENE, SCENE_0_1_5] {
            let s: SceneFile = serde_json::from_str(txt).expect("scene parses");
            assert!(s.groups.is_empty());
            assert!(s.items.iter().all(|i| i.parent.is_none() && i.order.is_none()));
            let t = super::hierarchy::Tree::new(&s.items, &s.groups);
            let order: Vec<_> = t.order();
            assert_eq!(order, (0..s.items.len()).map(super::hierarchy::Node::Item).collect::<Vec<_>>());
            // and the file written back has no hierarchy keys at all
            let out = serde_json::to_string(&s).unwrap();
            for key in ["groups", "parent", "order"] {
                assert!(!out.contains(key), "{key} written for a scene without groups: {out}");
            }
        }
    }

    #[test]
    fn hierarchy_groups_are_saved_in_the_scene_file() {
        use super::hierarchy::{self, Node};
        let mut s: SceneFile = serde_json::from_str(SCENE_0_1_5).unwrap();
        let g = hierarchy::group_nodes(&mut s.items, &mut s.groups, &[Node::Item(1)], "Pia".into()).unwrap();
        s.groups[0].hidden = true;
        let path = std::env::temp_dir().join(format!("cena-groups-test-{}.cena.json", std::process::id()));
        save_scene(&path, &s.name, &s.items, &s.groups, &Lighting::default()).unwrap();
        let back = open_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back.groups, s.groups);
        assert_eq!(back.items, s.items);
        assert_eq!(back.items[1].parent, Some(g));
        let t = hierarchy::Tree::new(&back.items, &back.groups);
        assert_eq!(t.order(), [Node::Item(0), Node::Group(g), Node::Item(1)]);
        assert_eq!(t.hidden_flags(), [false, true]);
    }

    /// Opens a real scene file when `CENA_TEST_SCENE` points to one (skipped otherwise).
    #[test]
    fn opens_the_scene_in_cena_test_scene() {
        let Some(path) = std::env::var_os("CENA_TEST_SCENE") else { return };
        let s = open_file(Path::new(&path)).expect("scene opens");
        assert!(!s.items.is_empty());
        eprintln!("{}: {} items, lighting {:?}", s.name, s.items.len(), s.lighting.map(|l| l.preset));
    }

    /// Picking a pack folder opens its library; old-format packs are reported, not skipped silently.
    #[test]
    fn library_folder_picking() {
        let base = std::env::temp_dir().join(format!("cena-lib-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("New")).unwrap();
        std::fs::create_dir_all(base.join("Old")).unwrap();
        std::fs::write(base.join("New").join("pack.json"), "{}").unwrap();
        std::fs::write(base.join("Old").join("pacote.json"), "{}").unwrap();

        assert_eq!(pack::resolve_root(&base.join("New")), base);
        assert_eq!(pack::resolve_root(&base), base);
        assert_eq!(pack::resolve_root(&base.join("Old")), base.join("Old"));

        let lib = Library::open_file(&base);
        assert!(lib.packs.is_empty());
        assert!(lib.errors.iter().any(|e| e.starts_with("Old:") && e.contains("formato antigo")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
