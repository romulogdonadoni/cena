//! Pack of finished sprites, exported by the pixel-art pipeline (`pacote_cena.py`, formats 1 and 2).
//!
//! ```text
//! <pack>/pack.json                 camera, grid step, sprites, shadow maps and the original scene
//! <pack>/sprites/<id>.png          lit color
//! <pack>/sprites/<id>_shadow.png   the whole sprite as it looks in the cast shadow of another object
//! <pack>/sprites/<id>.bin          depth f32, core u8, normal f32×3, part i32, material i16 and, in format 2,
//!                                 tone u8 (h × w each)
//! <pack>/shadow_maps/<object>.bin  shadow map f32 as seen by the light
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Orthographic camera locked to the pixel grid (the same for every sprite in the pack).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Camera {
    pub ppm: f64,
    /// Camera axis (points to the camera): depth K = P·cam_z, larger = nearer.
    pub cam_z: [f64; 3],
    pub xa: [f64; 3],
    pub ya: [f64; 3],
}

/// Size of one grid step, in meters: `h` horizontal (2 × 1 px), `v` vertical (1 px).
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct GridStep {
    pub h: f64,
    pub v: f64,
}

/// Composition parameters (the same as in `montagem.py`).
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct ComposeParams {
    /// Outline: edge depth + margin.
    #[allow(dead_code)] // part of the pack format; the outline uses the per-pixel core instead
    pub margin: f64,
    /// Shadow: slack in the map.
    pub shadow_slack: f64,
    /// The backdrop (floor and wall) steps back by this distance in the in-front test.
    pub backdrop_slack: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Floor and wall: the room's backdrop, composed before the objects.
    Backdrop,
    Object,
}

/// A scene item: sprite and position in whole grid steps (x, y, height).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct PackItem {
    pub sprite: String,
    pub pos: [i32; 3],
}

#[derive(Deserialize)]
struct SpriteJson {
    id: String,
    kind: String,
    group: String,
    w: usize,
    h: usize,
    ox: i32,
    oy: i32,
    #[serde(default)]
    #[allow(dead_code)] // part of the pack format
    objects: Vec<String>,
    #[serde(default)]
    materials: Vec<String>,
    #[serde(default)]
    maps: bool,
    #[serde(default)]
    ramps: Vec<Vec<[u8; 3]>>,
    #[serde(default)]
    flags: Vec<Vec<String>>,
    #[serde(default)]
    light_strength: Vec<f32>,
    #[serde(default)]
    lamp: Option<Lamp>,
    #[serde(default)]
    pivot: Option<[f64; 3]>,
    #[serde(default)]
    bbox: Option<[f64; 6]>,
    #[serde(default)]
    rot: u16,
    #[serde(default)]
    rotations: Vec<String>,
    #[serde(default)]
    variant: bool,
    /// Animated sprite: the frames in order (the 1st is itself), frames per second and this frame's glow
    /// (flame size / the average: the light the object casts flickers along).
    #[serde(default)]
    frames: Vec<String>,
    #[serde(default)]
    fps: f32,
    #[serde(default = "one")]
    glow: f32,
    /// Module piece (floor, wall, door): the family's standard image size, and snapping module by module.
    #[serde(default)]
    module: String,
}

fn one() -> f32 {
    1.0
}

#[derive(Deserialize)]
struct ShadowMapJson {
    object: String,
    sprite: String,
    w: usize,
    h: usize,
    u0: f64,
    v0: f64,
    tx: f64,
    u: [f64; 3],
    v: [f64; 3],
    t: [f64; 3],
}

#[derive(Deserialize)]
struct PackJson {
    format_version: u32,
    name: String,
    #[serde(default)]
    generated: String,
    camera: Camera,
    step: GridStep,
    light: [f64; 3],
    composite: ComposeParams,
    sprites: Vec<SpriteJson>,
    shadow_maps: Vec<ShadowMapJson>,
    scene: Vec<PackItem>,
    /// The floor and wall kit module (side in meters and the image size of each family).
    #[serde(default)]
    module: Option<ModuleJson>,
}

#[derive(Deserialize)]
struct ModuleJson {
    meters: f64,
    /// Thickness of the kit's walls in meters (0 = not given).
    #[serde(default)]
    wall_thickness: f64,
}

/// Shadow map of an object: depth as seen by the light, on a (u, v) grid with step `tx`.
pub struct ShadowMap {
    #[allow(dead_code)] // the object name, for debugging
    pub object: String,
    pub w: usize,
    pub h: usize,
    pub u0: f64,
    pub v0: f64,
    pub tx: f64,
    pub u: [f64; 3],
    pub v: [f64; 3],
    pub t: [f64; 3],
    pub m: Vec<f32>,
}

/// Finishing-pass tone: 0 highlight, 1 top, 2 light side, 3 dark side, 4 curve bottom, 5 line, 8 cast shadow.
pub const NO_TONE: u8 = 255;

/// Colors of a material (`acabamento.ramp`): tones 0–5, light ink, dark ink and the cast shadow.
#[derive(Clone, Debug, Default)]
pub struct Material {
    pub ramp: Vec<[u8; 3]>,
    /// Emits light: the scene light does not change its color.
    pub emissive: bool,
    /// Chrome and stainless steel: the tone comes from the environment reflection, not from the light direction.
    pub metal: bool,
    /// Glass: the color is the blend with whatever is behind it.
    pub glass: bool,
    /// Window glass (lit in the finish): it is daylight, so it follows the sun and lights nothing around it.
    pub window: bool,
    /// How much a lit material lights its surroundings (1 = a whole lamp or flame, 0.12 = a screen).
    pub light_strength: f32,
}

/// A light fixture (the bulb may hide behind glass): strength and color of the light it casts.
#[derive(Clone, Debug, Deserialize)]
pub struct Lamp {
    pub strength: f32,
    /// `None` = the color of its lit material (a neon sign).
    #[serde(default)]
    pub color: Option<String>,
}

pub struct Sprite {
    pub id: String,
    pub kind: Kind,
    pub group: String,
    pub w: usize,
    pub h: usize,
    /// Corner of the sprite on the global pixel grid, with the item at position 0.
    pub ox: i32,
    pub oy: i32,
    pub materials: Vec<String>,
    /// Ramp and kind of each material in `materials` (empty in format-1 packs).
    pub mats: Vec<Material>,
    /// The sprite has normals and parts (old ones, without `maps`, only have color and depth).
    pub has_maps: bool,
    pub color: Vec<[u8; 4]>,
    pub shadow: Vec<[u8; 4]>,
    pub depth_key: Vec<f32>,
    pub core: Vec<bool>,
    /// x right, y up, z toward the camera.
    pub normal: Vec<[f32; 3]>,
    pub part: Vec<i32>,
    pub material: Vec<i16>,
    /// Finishing-pass tone at each pixel ([`NO_TONE`] outside the sprite, or in format 1).
    pub tone: Vec<u8>,
    /// Opaque core (the composition calls it I) and "one of the 8 neighbors is opaque core".
    pub i_mask: Vec<bool>,
    pub has_neighbors: Vec<bool>,
    pub maps: Vec<ShadowMap>,
    /// Visible pixels (for the library).
    #[allow(dead_code)]
    pub px: usize,
    /// Pivot in the world (meters) with the item at position 0: grid point at the center of the base. It is where the
    /// move arrows sit and what the object rotates around (newer packs provide it; without it, it comes from the box).
    pub pivot: [f64; 3],
    /// Box in the world with the item at position 0: min and max x, y, z.
    pub bbox: [f64; 6],
    /// The box came from the pack (exact); without it, it is estimated from the visible pixels.
    pub exact_bbox: bool,
    /// Rotation in degrees (0, 90, 180, 270; counterclockwise seen from above).
    pub rot: u16,
    /// The 4 orientations of this object, in the order 0, 90, 180, 270 (empty = does not rotate).
    pub rotations: Vec<String>,
    /// Module family (floor, wall, door) or empty: a module piece moves module by module.
    pub module: String,
    /// A door or window piece: mean point of its glass (sprite pixel x, y and depth key) and the glass's facing (world).
    /// The sun map lays the piece flat on that plane.
    pub glass_plane: Option<GlassPlane>,
    /// A wall piece: the direction its inner face looks to (world, level), for the wall's thickness in the sun map.
    pub wall_face: Option<[f64; 3]>,
    /// A light fixture (named in the pack by the exporter).
    pub lamp: Option<Lamp>,
    /// Rotated orientation of another sprite: kept out of the library.
    pub variant: bool,
    /// Animated sprite: the frames in order (the 1st is itself; empty = static). The frames have the same size and the
    /// same origin: Cena only swaps the image.
    pub frames: Vec<String>,
    /// Animation frames per second.
    pub fps: f32,
    /// This frame's glow (1 = the average): multiplies the light the object casts.
    pub glow: f32,
}

pub struct Pack {
    pub name: String,
    #[allow(dead_code)]
    pub dir: PathBuf,
    #[allow(dead_code)]
    pub generated: String,
    pub camera: Camera,
    pub step: GridStep,
    pub light: [f64; 3],
    pub param: ComposeParams,
    pub sprites: Vec<Sprite>,
    pub scene: Vec<PackItem>,
    /// Grid steps in one kit module (16 = 70.7 cm); 0 without a kit.
    pub module_steps: i32,
    /// Thickness of the kit's walls in meters (0 = not given: the walls block the sun at their inner face only).
    pub wall_thickness: f64,
    index: HashMap<String, usize>,
}

impl Pack {
    pub fn sprite(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// Groups in order of appearance (backdrop first).
    pub fn groups(&self) -> Vec<String> {
        let mut g: Vec<String> = Vec::new();
        for kind in [Kind::Backdrop, Kind::Object] {
            for s in self.sprites.iter().filter(|s| s.kind == kind) {
                if !g.contains(&s.group) {
                    g.push(s.group.clone());
                }
            }
        }
        g
    }
}

/// The library folder for a folder the user picked: picking one pack folder (the one
/// holding `pack.json`) by mistake opens the library that contains it.
pub fn resolve_root(picked: &Path) -> PathBuf {
    if picked.join("pack.json").is_file()
        && let Some(parent) = picked.parent()
    {
        return parent.to_path_buf();
    }
    picked.to_path_buf()
}

/// Subfolders written by the old Portuguese exporter (`pacote.json`), which this
/// version cannot read; they need to be exported again.
pub fn list_legacy_packs(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.join("pacote.json").is_file() && !p.join("pack.json").is_file())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// The packs in a folder: each subfolder with a `pack.json`.
pub fn list_packs(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.join("pack.json").is_file())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn png(path: &Path) -> Result<(usize, usize, Vec<[u8; 4]>), String> {
    let img = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let px = img
        .into_raw()
        .chunks_exact(4)
        .map(|c| [c[0], c[1], c[2], c[3]])
        .collect();
    Ok((w, h, px))
}

fn le<const N: usize>(b: &[u8], i: usize) -> [u8; N] {
    b[i * N..i * N + N].try_into().unwrap()
}

/// A door or window's glass: mean point (sprite pixel x, y and depth key) and its facing (world).
pub type GlassPlane = ([f64; 3], [f64; 3]);

/// The planes the sun map needs from a module piece (they don't change with the light): a door or window's glass plane
/// and a wall's face direction. See [`Sprite::glass_plane`] and [`Sprite::wall_face`].
#[allow(clippy::too_many_arguments)]
fn face_planes(
    cam: &Camera,
    module: &str,
    w: usize,
    color: &[[u8; 4]],
    normal: &[[f32; 3]],
    depth_key: &[f32],
    material: &[i16],
    mats: &[Material],
) -> (Option<GlassPlane>, Option<[f64; 3]>) {
    let to_world = |n: [f32; 3]| -> [f64; 3] {
        [0, 1, 2].map(|i| n[0] as f64 * cam.xa[i] + n[1] as f64 * cam.ya[i] + n[2] as f64 * cam.cam_z[i])
    };
    let unit = |v: [f64; 3]| -> Option<[f64; 3]> {
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (len > 1e-9).then(|| v.map(|x| x / len))
    };
    let solid = |p: usize| color[p][3] == 255 && normal[p] != [0.0; 3];
    let glass = (module == "door")
        .then(|| {
            let (mut pc, mut nc, mut k) = ([0.0; 3], [0.0; 3], 0usize);
            for p in 0..color.len() {
                let is_glass = material[p] >= 0 && mats.get(material[p] as usize).is_some_and(|m| m.glass);
                if solid(p) && is_glass {
                    let at = [(p % w) as f64 + 0.5, (p / w) as f64 + 0.5, depth_key[p] as f64];
                    let nw = to_world(normal[p]);
                    for j in 0..3 {
                        pc[j] += at[j];
                        nc[j] += nw[j];
                    }
                    k += 1;
                }
            }
            (k > 0).then(|| unit(nc).map(|n| (pc.map(|v| v / k as f64), n))).flatten()
        })
        .flatten();
    // the most common level-facing normal of the piece: its inner face
    let face = (module == "wall")
        .then(|| {
            let mut acc = [0.0; 3];
            for (p, &n) in normal.iter().enumerate() {
                if solid(p)
                    && let Some(nw) = unit(to_world(n))
                    && nw[2].abs() < 0.3
                {
                    for j in 0..3 {
                        acc[j] += nw[j];
                    }
                }
            }
            unit([acc[0], acc[1], 0.0])
        })
        .flatten();
    (glass, face)
}

/// Computes I (opaque core) and "some N8 neighbor is I", within the sprite bounds.
pub fn neighborhood(w: usize, h: usize, color: &[[u8; 4]], core: &[bool]) -> (Vec<bool>, Vec<bool>) {
    let i_mask: Vec<bool> = (0..w * h).map(|p| core[p] && color[p][3] == 255).collect();
    let mut has = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut t = false;
            'v: for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dy == 0 && dx == 0 {
                        continue;
                    }
                    let (yy, xx) = (y as i32 + dy, x as i32 + dx);
                    if yy >= 0
                        && xx >= 0
                        && (yy as usize) < h
                        && (xx as usize) < w
                        && i_mask[yy as usize * w + xx as usize]
                    {
                        t = true;
                        break 'v;
                    }
                }
            }
            has[y * w + x] = t;
        }
    }
    (i_mask, has)
}

/// Box of the visible points in the world (core with depth) and the pivot at the center of the base, snapped to the grid.
fn bbox_from_pixels(
    cam: &Camera,
    step: &GridStep,
    (ox, oy, w): (i32, i32, usize),
    depth_key: &[f32],
    core: &[bool],
) -> ([f64; 6], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for (i, (&k, &m)) in depth_key.iter().zip(core).enumerate() {
        if !m || !k.is_finite() {
            continue;
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let gx = (ox + x) as f64 + 0.5;
        let gy = (oy + y) as f64 + 0.5;
        let (u, v, kk) = (gx / cam.ppm, -gy / cam.ppm, k as f64);
        for c in 0..3 {
            let p = u * cam.xa[c] + v * cam.ya[c] + kk * cam.cam_z[c];
            lo[c] = lo[c].min(p);
            hi[c] = hi[c].max(p);
        }
    }
    if !lo[0].is_finite() {
        return ([0.0; 6], [0.0; 3]);
    }
    let h = step.h;
    let pivot = [
        ((lo[0] + hi[0]) / 2.0 / h).round() * h,
        ((lo[1] + hi[1]) / 2.0 / h).round() * h,
        lo[2].max(0.0),
    ];
    ([lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]], pivot)
}

pub fn load(dir: &Path) -> Result<Pack, String> {
    let txt = std::fs::read_to_string(dir.join("pack.json"))
        .map_err(|e| format!("{}: {e}", dir.join("pack.json").display()))?;
    let pj: PackJson = serde_json::from_str(&txt).map_err(|e| format!("pack.json: {e}"))?;
    if !(1..=2).contains(&pj.format_version) {
        return Err(format!(
            "formato {} não suportado (esperado 1 ou 2)",
            pj.format_version
        ));
    }
    let per_px = if pj.format_version >= 2 { 24 } else { 23 };
    let mut maps_by_sprite: HashMap<String, Vec<ShadowMap>> = HashMap::new();
    for m in pj.shadow_maps {
        let f = dir.join("shadow_maps").join(format!("{}.bin", m.object));
        let b = std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        if b.len() != m.w * m.h * 4 {
            return Err(format!(
                "{}: tamanho {} (esperado {})",
                f.display(),
                b.len(),
                m.w * m.h * 4
            ));
        }
        let mm = (0..m.w * m.h)
            .map(|i| f32::from_le_bytes(le::<4>(&b, i)))
            .collect();
        maps_by_sprite
            .entry(m.sprite.clone())
            .or_default()
            .push(ShadowMap {
                object: m.object,
                w: m.w,
                h: m.h,
                u0: m.u0,
                v0: m.v0,
                tx: m.tx,
                u: m.u,
                v: m.v,
                t: m.t,
                m: mm,
            });
    }
    let mut sprites = Vec::with_capacity(pj.sprites.len());
    for s in pj.sprites {
        let base = dir.join("sprites");
        let (w, h, color) = png(&base.join(format!("{}.png", s.id)))?;
        let (w2, h2, shadow) = png(&base.join(format!("{}_shadow.png", s.id)))?;
        if (w, h) != (s.w, s.h) || (w2, h2) != (w, h) {
            return Err(format!("{}: PNG size differs from pack.json", s.id));
        }
        let n = w * h;
        let bf = base.join(format!("{}.bin", s.id));
        let b = std::fs::read(&bf).map_err(|e| format!("{}: {e}", bf.display()))?;
        if b.len() != n * per_px {
            return Err(format!(
                "{}: tamanho {} (esperado {})",
                bf.display(),
                b.len(),
                n * per_px
            ));
        }
        let (bk, r) = b.split_at(n * 4);
        let (bi, r) = r.split_at(n);
        let (bn, r) = r.split_at(n * 12);
        let (bp, r) = r.split_at(n * 4);
        let (bm, bt) = r.split_at(n * 2);
        let depth_key: Vec<f32> = (0..n).map(|i| f32::from_le_bytes(le::<4>(bk, i))).collect();
        let core: Vec<bool> = bi.iter().map(|&v| v != 0).collect();
        let normal: Vec<[f32; 3]> = (0..n)
            .map(|i| {
                [
                    f32::from_le_bytes(le::<4>(bn, i * 3)),
                    f32::from_le_bytes(le::<4>(bn, i * 3 + 1)),
                    f32::from_le_bytes(le::<4>(bn, i * 3 + 2)),
                ]
            })
            .collect();
        let part = (0..n).map(|i| i32::from_le_bytes(le::<4>(bp, i))).collect();
        let material: Vec<i16> = (0..n).map(|i| i16::from_le_bytes(le::<2>(bm, i))).collect();
        let tone = if bt.len() == n {
            bt.to_vec()
        } else {
            vec![NO_TONE; n]
        };
        let mats: Vec<Material> = s
            .ramps
            .iter()
            .enumerate()
            .map(|(k, r)| {
                let f = s.flags.get(k).map(Vec::as_slice).unwrap_or_default();
                let has = |x: &str| f.iter().any(|v| v == x);
                Material {
                    ramp: r.clone(),
                    emissive: has("emissive"),
                    metal: has("metal"),
                    glass: has("glass"),
                    window: has("window"),
                    light_strength: s.light_strength.get(k).copied().unwrap_or(0.6),
                }
            })
            .collect();
        let (glass_plane, wall_face) = face_planes(&pj.camera, &s.module, w, &color, &normal, &depth_key, &material, &mats);
        let (i_mask, has_neighbors) = neighborhood(w, h, &color, &core);
        let px = color.iter().filter(|c| c[3] > 0).count();
        let (bbox, pivot, exact_bbox) = match (s.bbox, s.pivot) {
            (Some(c), Some(p)) => (c, p, true),
            _ => {
                let (c, p) = bbox_from_pixels(&pj.camera, &pj.step, (s.ox, s.oy, w), &depth_key, &core);
                (c, p, false)
            }
        };
        sprites.push(Sprite {
            kind: if s.kind == "backdrop" {
                Kind::Backdrop
            } else {
                Kind::Object
            },
            maps: maps_by_sprite.remove(&s.id).unwrap_or_default(),
            id: s.id,
            group: s.group,
            w,
            h,
            ox: s.ox,
            oy: s.oy,
            materials: s.materials,
            mats,
            has_maps: s.maps,
            color,
            shadow,
            depth_key,
            core,
            normal,
            part,
            material,
            tone,
            i_mask,
            has_neighbors,
            px,
            pivot,
            bbox,
            exact_bbox,
            rot: s.rot,
            rotations: s.rotations,
            variant: s.variant,
            frames: s.frames,
            fps: s.fps,
            glow: s.glow,
            module: s.module,
            glass_plane,
            wall_face,
            lamp: s.lamp,
        });
    }
    let index = sprites
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.clone(), i))
        .collect();
    Ok(Pack {
        name: pj.name,
        dir: dir.to_path_buf(),
        generated: pj.generated,
        camera: pj.camera,
        step: pj.step,
        light: pj.light,
        param: pj.composite,
        sprites,
        scene: pj.scene,
        module_steps: pj
            .module
            .as_ref()
            .map(|m| (m.meters / pj.step.h).round() as i32)
            .unwrap_or(0),
        wall_thickness: pj.module.as_ref().map_or(0.0, |m| m.wall_thickness),
        index,
    })
}
