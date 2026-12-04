//! Scene composition from finished sprites.
//!
//! A rule-by-rule port of `kit_casca.py montar` (the floor and wall pieces become a single shell) and of
//! `montagem.py montar` (the shell and the objects), so the image comes out identical to the pipeline's:
//!
//! 1. **Backdrop:** backdrop pieces are pasted by depth (the nearest wins; a tie keeps the
//!    earlier one). The result is a single sheet, which steps back by `backdrop_slack` in the in-front test.
//! 2. **Core:** a pass with only the core of each sheet, to know who owns each pixel.
//! 3. **Outline where it counts:** an outline pixel only goes in if the part it outlines stayed visible (some
//!    core neighbor of the same sheet won there) or if it has no core neighbor at all.
//! 4. **Object-on-object shadow:** the 3D point of each pixel is tested against the shadow map of every
//!    other object; in shadow, the pixel uses the color of the sprite's own "in shadow" version. Then a cleanup
//!    removes stray shadow pixels and closes 1 px holes.
//! 5. **Glass over nothing:** semi-transparent pixels blend with whatever is behind them, back to front.

use std::borrow::Cow;

use crate::pack::{Camera, ShadowMap, ComposeParams, Sprite, Kind, neighborhood};

/// A sprite placed in the scene.
pub struct Placed<'a> {
    pub sprite: &'a Sprite,
    /// Casts shadow on the other objects (object setting in the inspector).
    pub casts_shadow: bool,
    /// Index of the item in the scene.
    pub item: usize,
    /// Corner on the global pixel grid.
    pub gx: i32,
    pub gy: i32,
    /// Added to the depth (displacement · cam_z).
    pub koff: f32,
    /// Displacement in meters (the shadow maps move along).
    pub d: [f64; 3],
}

#[derive(Clone, Copy)]
pub struct Options {
    pub object_shadows: bool,
}

#[derive(Clone)]
pub struct Composite {
    pub gx0: i32,
    pub gy0: i32,
    pub w: usize,
    pub h: usize,
    pub color: Vec<[u8; 4]>,
    /// Scene item owning each pixel (-1 = empty).
    pub item: Vec<i32>,
    /// Matching pixel inside the item's sprite.
    pub local: Vec<u32>,
    /// Depth of each pixel (-inf = empty).
    pub depth_key: Vec<f64>,
    /// Pixel in the cast shadow of another object.
    pub in_shadow: Vec<bool>,
    pub ms: f64,
}

impl Composite {
    pub fn empty() -> Self {
        Self {
            gx0: 0,
            gy0: 0,
            w: 0,
            h: 0,
            color: Vec::new(),
            item: Vec::new(),
            local: Vec::new(),
            depth_key: Vec::new(),
            in_shadow: Vec::new(),
            ms: 0.0,
        }
    }

    /// Index of the global pixel (gx, gy), if it is inside the image.
    pub fn idx(&self, gx: i32, gy: i32) -> Option<usize> {
        let (x, y) = (gx - self.gx0, gy - self.gy0);
        (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h)
            .then(|| y as usize * self.w + x as usize)
    }
}

enum Owner {
    One(usize),
    PerPixel(Vec<i32>, Vec<u32>),
}

struct Sheet<'a> {
    gx: i32,
    gy: i32,
    w: usize,
    h: usize,
    color: Cow<'a, [[u8; 4]]>,
    shadow: Cow<'a, [[u8; 4]]>,
    depth_key: Vec<f32>,
    kcmp: Vec<f32>,
    core: Cow<'a, [bool]>,
    i_mask: Cow<'a, [bool]>,
    has: Cow<'a, [bool]>,
    owner: Owner,
    maps: Vec<(&'a ShadowMap, [f64; 3])>,
}

impl Sheet<'_> {
    fn item(&self, p: usize) -> i32 {
        match &self.owner {
            Owner::One(i) => *i as i32,
            Owner::PerPixel(it, _) => it[p],
        }
    }
    fn local(&self, p: usize) -> u32 {
        match &self.owner {
            Owner::One(_) => p as u32,
            Owner::PerPixel(_, lo) => lo[p],
        }
    }
}

const N8: [(i32, i32); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];
const N4: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// The backdrop pieces pasted into a single shell (kit_casca.py montar).
fn shell<'a>(fs: &[&Placed<'a>], pair: &ComposeParams) -> Option<Sheet<'a>> {
    let gx0 = fs.iter().map(|c| c.gx).min()?;
    let gy0 = fs.iter().map(|c| c.gy).min()?;
    let w = (fs.iter().map(|c| c.gx + c.sprite.w as i32).max()? - gx0) as usize;
    let h = (fs.iter().map(|c| c.gy + c.sprite.h as i32).max()? - gy0) as usize;
    let n = w * h;
    let mut zb = vec![f32::NEG_INFINITY; n];
    let mut color = vec![[0u8; 4]; n];
    let mut shadow = vec![[0u8; 4]; n];
    let mut core = vec![false; n];
    let mut item = vec![-1i32; n];
    let mut local = vec![0u32; n];
    for c in fs {
        let s = c.sprite;
        let (ox, oy) = ((c.gx - gx0) as usize, (c.gy - gy0) as usize);
        for y in 0..s.h {
            for x in 0..s.w {
                let p = y * s.w + x;
                let k = s.depth_key[p] + c.koff;
                let q = (oy + y) * w + ox + x;
                if s.color[p][3] > 0 && k > zb[q] {
                    zb[q] = k;
                    color[q] = s.color[p];
                    shadow[q] = s.shadow[p];
                    core[q] = s.core[p];
                    item[q] = c.item as i32;
                    local[q] = p as u32;
                }
            }
        }
    }
    let depth_key: Vec<f32> = (0..n)
        .map(|q| {
            if color[q][3] > 0 {
                zb[q]
            } else {
                f32::NEG_INFINITY
            }
        })
        .collect();
    let slack = pair.backdrop_slack as f32;
    let kcmp = depth_key.iter().map(|&k| k - slack).collect();
    let (i_mask, has) = neighborhood(w, h, &color, &core);
    Some(Sheet {
        gx: gx0,
        gy: gy0,
        w,
        h,
        color: Cow::Owned(color),
        shadow: Cow::Owned(shadow),
        depth_key,
        kcmp,
        core: Cow::Owned(core),
        i_mask: Cow::Owned(i_mask),
        has: Cow::Owned(has),
        owner: Owner::PerPixel(item, local),
        maps: Vec::new(),
    })
}

fn object<'a>(c: &Placed<'a>) -> Sheet<'a> {
    let s = c.sprite;
    let depth_key: Vec<f32> = s.depth_key.iter().map(|&k| k + c.koff).collect();
    Sheet {
        gx: c.gx,
        gy: c.gy,
        w: s.w,
        h: s.h,
        color: Cow::Borrowed(&s.color),
        shadow: Cow::Borrowed(&s.shadow),
        kcmp: depth_key.clone(),
        depth_key,
        core: Cow::Borrowed(&s.core),
        i_mask: Cow::Borrowed(&s.i_mask),
        has: Cow::Borrowed(&s.has_neighbors),
        owner: Owner::One(c.item),
        maps: if c.casts_shadow {
            s.maps.iter().map(|m| (m, c.d)).collect()
        } else {
            Vec::new()
        },
    }
}

pub fn compose(cam: &Camera, pair: &ComposeParams, items: &[Placed], cfg_opts: Options) -> Composite {
    let t0 = std::time::Instant::now();
    // CENA_PROFILE: time of each stage on stderr
    let profile = std::env::var_os("CENA_PROFILE").is_some();
    let mut stage_t = std::time::Instant::now();
    let mut mark = |stage: &str| {
        if profile {
            eprintln!("PROFILE compose {stage} {:.2} ms", stage_t.elapsed().as_secs_f64() * 1000.0);
        }
        stage_t = std::time::Instant::now();
    };
    let backdrops: Vec<&Placed> = items
        .iter()
        .filter(|c| c.sprite.kind == Kind::Backdrop)
        .collect();
    let mut sheets: Vec<Sheet> = Vec::new();
    if let Some(f) = shell(&backdrops, pair) {
        sheets.push(f);
    }
    sheets.extend(
        items
            .iter()
            .filter(|c| c.sprite.kind == Kind::Object)
            .map(object),
    );
    if sheets.is_empty() {
        return Composite::empty();
    }
    mark("sheets");
    let gx0 = sheets.iter().map(|f| f.gx).min().unwrap();
    let gy0 = sheets.iter().map(|f| f.gy).min().unwrap();
    let w = (sheets.iter().map(|f| f.gx + f.w as i32).max().unwrap() - gx0) as usize;
    let h = (sheets.iter().map(|f| f.gy + f.h as i32).max().unwrap() - gy0) as usize;
    let n = w * h;
    let base = |f: &Sheet| ((f.gx - gx0) as usize, (f.gy - gy0) as usize);

    // 2. core
    let mut zin = vec![f64::NEG_INFINITY; n];
    let mut oin = vec![-1i32; n];
    for (k, f) in sheets.iter().enumerate() {
        let (ox, oy) = base(f);
        for y in 0..f.h {
            for x in 0..f.w {
                let p = y * f.w + x;
                let q = (oy + y) * w + ox + x;
                let kc = f.kcmp[p] as f64;
                if f.color[p][3] == 255 && f.core[p] && kc > zin[q] {
                    zin[q] = kc;
                    oin[q] = k as i32;
                }
            }
        }
    }
    mark("core");
    // 3. outline only where the outlined part stayed visible
    let valid_masks: Vec<Vec<bool>> = sheets
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let (ox, oy) = base(f);
            let mut v = vec![false; f.w * f.h];
            for y in 0..f.h {
                for x in 0..f.w {
                    let p = y * f.w + x;
                    let mut neighbors = false;
                    for (dy, dx) in N8 {
                        let (yy, xx) = (y as i32 + dy, x as i32 + dx);
                        if yy < 0 || xx < 0 || yy as usize >= f.h || xx as usize >= f.w {
                            continue;
                        }
                        let pp = yy as usize * f.w + xx as usize;
                        if f.i_mask[pp]
                            && oin[(oy + yy as usize) * w + ox + xx as usize] == k as i32
                        {
                            neighbors = true;
                            break;
                        }
                    }
                    v[p] = f.i_mask[p] || !f.has[p] || neighbors;
                }
            }
            v
        })
        .collect();
    let mut zcmp = vec![f64::NEG_INFINITY; n];
    let mut zb = vec![f64::NEG_INFINITY; n];
    let mut own = vec![-1i32; n];
    let mut inner = vec![false; n];
    let mut col = vec![[0u8; 4]; n];
    let mut csh = vec![[0u8; 4]; n];
    let mut item = vec![-1i32; n];
    let mut local = vec![0u32; n];
    let mut semi: Vec<(f32, usize, usize, usize, usize)> = Vec::new();
    for (k, f) in sheets.iter().enumerate() {
        let (ox, oy) = base(f);
        let valid = &valid_masks[k];
        for y in 0..f.h {
            for x in 0..f.w {
                let p = y * f.w + x;
                let q = (oy + y) * w + ox + x;
                let a = f.color[p][3];
                let kc = f.kcmp[p] as f64;
                if a == 255 && valid[p] && kc > zcmp[q] {
                    zcmp[q] = kc;
                    zb[q] = f.depth_key[p] as f64;
                    own[q] = k as i32;
                    inner[q] = f.core[p];
                    col[q] = f.color[p];
                    csh[q] = f.shadow[p];
                    item[q] = f.item(p);
                    local[q] = f.local(p);
                }
                if a > 0 && a < 255 {
                    semi.push((f.depth_key[p], oy + y, ox + x, k, p));
                }
            }
        }
    }
    mark("outline");
    // 4. object-on-object shadow
    let ok: Vec<bool> = (0..n)
        .map(|q| own[q] >= 0 && inner[q] && zb[q].is_finite())
        .collect();
    let mut shd = vec![false; n];
    if cfg_opts.object_shadows {
        let (xa, ya, zc, ppm) = (cam.xa, cam.ya, cam.cam_z, cam.ppm);
        let slack = pair.shadow_slack;
        // a pixel is in shadow when any other sheet's shadow map covers it (an OR, so the order does not matter)
        crate::par::fill(&mut shd, |q| {
            if !ok[q] {
                return false;
            }
            let (gx, gy) = ((gx0 + (q % w) as i32) as f64, (gy0 + (q / w) as i32) as f64);
            let (xx, yy) = ((gx + 0.5) / ppm, -(gy + 0.5) / ppm);
            let pw = [0, 1, 2].map(|i| xx * xa[i] + yy * ya[i] + zb[q] * zc[i]);
            for (k, f) in sheets.iter().enumerate() {
                if own[q] == k as i32 {
                    continue;
                }
                for (m, d) in &f.maps {
                    let p = if *d != [0.0; 3] {
                        [pw[0] - d[0], pw[1] - d[1], pw[2] - d[2]]
                    } else {
                        pw
                    };
                    let dot = |a: [f64; 3]| p[0] * a[0] + p[1] * a[1] + p[2] * a[2];
                    let iu = ((dot(m.u) - m.u0) / m.tx).floor();
                    let iv = ((dot(m.v) - m.v0) / m.tx).floor();
                    if iu < 0.0 || iv < 0.0 || iu >= m.w as f64 || iv >= m.h as f64 {
                        continue;
                    }
                    let occ = m.m[iv as usize * m.w + iu as usize] as f64;
                    if occ < dot(m.t) - slack {
                        return true;
                    }
                }
            }
            false
        });
        // cleanup within the same owner: stray shadow goes, 1 px holes close
        let mut cs = vec![0u8; n];
        let mut cp = vec![0u8; n];
        for q in 0..n {
            let (x, y) = ((q % w) as i32, (q / w) as i32);
            for (dy, dx) in N4 {
                let (yy, xx) = (y + dy, x + dx);
                if yy < 0 || xx < 0 || yy as usize >= h || xx as usize >= w {
                    continue;
                }
                let r = yy as usize * w + xx as usize;
                if own[r] == own[q] {
                    cp[q] += 1;
                    cs[q] += shd[r] as u8;
                }
            }
        }
        for q in 0..n {
            if shd[q] && cs[q] == 0 && cp[q] >= 2 {
                shd[q] = false;
            }
            if !shd[q] && ok[q] && cs[q] >= 3 {
                shd[q] = true;
            }
        }
    }
    mark("object shadow");
    let mut out: Vec<[u8; 4]> = (0..n)
        .map(|q| if shd[q] && ok[q] { csh[q] } else { col[q] })
        .collect();
    // 5. glass over nothing, back to front
    semi.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    for (kk, y, x, k, p) in semi {
        let q = y * w + x;
        if kk as f64 <= zb[q] {
            continue;
        }
        let px = sheets[k].color[p];
        if out[q][3] == 0 {
            out[q] = px;
            item[q] = sheets[k].item(p);
            local[q] = sheets[k].local(p);
            continue;
        }
        let kg = ((px[3] as f64 - 110.0) / 120.0).clamp(0.15, 1.0);
        for i in 0..3 {
            out[q][i] = (out[q][i] as f64 * (1.0 - kg) + px[i] as f64 * kg).round_ties_even() as u8;
        }
    }
    mark("glass");
    let in_shadow = (0..n).map(|q| shd[q] && ok[q]).collect();
    Composite {
        gx0,
        gy0,
        w,
        h,
        color: out,
        item,
        local,
        depth_key: zb,
        in_shadow,
        ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}
