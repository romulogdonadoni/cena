//! Move gizmo in the style of 3D editors: one arrow with a cone per axis (red = x, blue = y,
//! green = height), one square per plane (in the color of the axis normal to it) and the center (free on the floor).
//! The blue arrow points to −y (front-left on screen): the three fan out around the pivot
//! (red bottom right, blue bottom left, green up) and the squares sit one on
//! each side. Dragging still follows the world axis; the label counts positive toward each arrow's tip.
//! The handle under the pointer or being dragged turns yellow; while dragging, the others dim.
//! Fixed size on screen (does not follow the zoom). Colors only from the `kit` tokens.

use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, vec2};
use kit::Tokens;

use crate::light;
use crate::pack::Camera;

/// Length of the longest arrow on screen (points).
const LENGTH: f32 = 96.0;
/// Where the cone starts, as a fraction of the arrow.
const BASE_CONE: f32 = 0.78;
/// Cone radius, as a fraction of the arrow.
const CONE_RADIUS: f32 = 0.072;
/// Plane square: from `PLANE_A` to `PLANE_B` of the arrow, along both of its axes.
const PLANE_A: f32 = 0.10;
const PLANE_B: f32 = 0.42;
/// Center radius (points).
const CENTER_RADIUS: f32 = 5.5;
/// Direction of each arrow relative to the world axis (the blue one points to −y).
pub const AXIS_SIGN: [i32; 3] = [1, -1, 1];

/// Gizmo handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Arrow: only along the axis (0 = x, 1 = y, 2 = height).
    Axis(usize),
    /// Plane square: along the two axes that are not `n` (2 = floor, 1 = x–height plane, 0 = y–height plane).
    Plane(usize),
    /// Center: free on the floor.
    Center,
}

/// The two axes that are not `n`.
pub fn others(n: usize) -> [usize; 2] {
    match n {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    }
}

pub struct Gizmo {
    pub o: Pos2,
    /// Each world axis on screen, already at arrow length (orthographic projection: linear).
    pub v: [Vec2; 3],
    /// Axes from farthest to nearest to the camera (drawing order).
    order: [usize; 3],
    /// The cone base faces the camera (so its cap shows).
    cap: [bool; 3],
}

impl Gizmo {
    pub fn new(o: Pos2, cam: &Camera) -> Self {
        let e = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let raw = e.map(|w| {
            let p = light::project(cam, w);
            vec2(p[0] as f32, p[1] as f32)
        });
        let larger = raw.iter().map(|v| v.length()).fold(1e-6, f32::max);
        let v = [0, 1, 2].map(|k| raw[k] * (LENGTH / larger) * AXIS_SIGN[k] as f32);
        // depth of each arrow tip: ±e_k · cam_z (cam_z points to the camera; larger = nearer)
        let depth = [0, 1, 2].map(|k| cam.cam_z[k] * AXIS_SIGN[k] as f64);
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| depth[a].total_cmp(&depth[b]));
        let cap = depth.map(|z| z < 0.0);
        Self { o, v, order, cap }
    }

    /// Rectangle covering the whole gizmo on screen (arrows, cones and squares).
    pub fn bounds(&self) -> eframe::egui::Rect {
        let mut r = eframe::egui::Rect::from_center_size(self.o, Vec2::splat(2.0 * (CENTER_RADIUS + 2.0)));
        for k in 0..3 {
            let (sil, _) = self.cone(k);
            for p in sil {
                r.extend_with(p);
            }
            for q in self.plane(k) {
                r.extend_with(q);
            }
        }
        r
    }

    fn tip(&self, k: usize) -> Pos2 {
        self.o + self.v[k]
    }

    /// Silhouette of the cone of arrow `k` (convex hull of the tip and the base circle) and the base circle.
    fn cone(&self, k: usize) -> (Vec<Pos2>, Vec<Pos2>) {
        let [i, j] = others(k);
        let c = self.o + self.v[k] * BASE_CONE;
        let base: Vec<Pos2> = (0..20)
            .map(|s| {
                let a = s as f32 / 20.0 * std::f32::consts::TAU;
                c + (self.v[i] * a.cos() + self.v[j] * a.sin()) * CONE_RADIUS
            })
            .collect();
        let mut pts = base.clone();
        pts.push(self.tip(k));
        (convex_hull(pts), base)
    }

    /// Square of the plane normal to `n`.
    fn plane(&self, n: usize) -> [Pos2; 4] {
        let [i, j] = others(n);
        let p = |a: f32, b: f32| self.o + self.v[i] * a + self.v[j] * b;
        [
            p(PLANE_A, PLANE_A),
            p(PLANE_B, PLANE_A),
            p(PLANE_B, PLANE_B),
            p(PLANE_A, PLANE_B),
        ]
    }

    /// Handle under point `p`: cones, center, planes and finally the shafts.
    pub fn handle_at(&self, p: Pos2) -> Option<Handle> {
        for &k in self.order.iter().rev() {
            let (sil, _) = self.cone(k);
            if inside(&sil, p) || p.distance(self.tip(k)) <= 8.0 {
                return Some(Handle::Axis(k));
            }
        }
        if p.distance(self.o) <= CENTER_RADIUS + 3.0 {
            return Some(Handle::Center);
        }
        // the three squares sit in different quadrants of the screen: they don't compete for the pointer
        for n in 0..3 {
            if inside(&self.plane(n), p) {
                return Some(Handle::Plane(n));
            }
        }
        let mut best: Option<(f32, usize)> = None;
        for k in 0..3 {
            let d = segment_distance(p, self.o, self.o + self.v[k] * BASE_CONE);
            if d <= 6.0 && best.is_none_or(|m| d < m.0) {
                best = Some((d, k));
            }
        }
        best.map(|(_, k)| Handle::Axis(k))
    }

    /// Draws the gizmo. `hovered` = handle under the pointer; `active` = handle being dragged.
    pub fn draw(&self, painter: &Painter, tk: &Tokens, hovered: Option<Handle>, active: Option<Handle>) {
        let axis_color = [tk.destructive, tk.info, tk.success];
        let highlight = tk.warning;
        // while dragging: the other handles dim
        let dimmed = |a: Handle| active.is_some_and(|x| x != a);
        let color = |a: Handle, base: Color32| -> Color32 {
            if active == Some(a) || (active.is_none() && hovered == Some(a)) {
                highlight
            } else if dimmed(a) {
                base.gamma_multiply(0.5)
            } else {
                base
            }
        };
        let shadow = Color32::from_black_alpha(if active.is_some() { 50 } else { 100 });

        // guide: the line of the axis (or the plane) being dragged
        if let Some(Handle::Axis(k)) = active {
            let d = self.v[k] / self.v[k].length().max(1e-6);
            let (a, b) = (self.o - d * 2000.0, self.o + d * 2000.0);
            painter.extend(Shape::dashed_line(
                &[a, b],
                Stroke::new(1.0, axis_color[k].gamma_multiply(0.7)),
                6.0,
                4.0,
            ));
        }

        // planes (behind the arrows)
        for &n in &self.order {
            let a = Handle::Plane(n);
            let c = color(a, axis_color[n]);
            let highlighted = active == Some(a) || (active.is_none() && hovered == Some(a));
            let q = self.plane(n).to_vec();
            painter.add(Shape::convex_polygon(
                q,
                c.gamma_multiply(if highlighted { 0.55 } else { 0.30 }),
                Stroke::new(1.2, c),
            ));
        }

        // arrows, from farthest to nearest
        for &k in &self.order {
            let a = Handle::Axis(k);
            let c = color(a, axis_color[k]);
            let stroke_w = if active == Some(a) || (active.is_none() && hovered == Some(a)) {
                4.0
            } else {
                3.0
            };
            let end = self.o + self.v[k] * (BASE_CONE + 0.02);
            painter.line_segment([self.o, end], Stroke::new(stroke_w + 2.0, shadow));
            painter.line_segment([self.o, end], Stroke::new(stroke_w, c));
            let (sil, base) = self.cone(k);
            painter.add(Shape::convex_polygon(sil.clone(), c, Stroke::new(1.0, shadow)));
            if self.cap[k] {
                // the cone cap facing the camera, one shade darker
                painter.add(Shape::convex_polygon(
                    convex_hull(base.clone()),
                    c.lerp_to_gamma(Color32::BLACK, 0.28),
                    Stroke::NONE,
                ));
            }
            // highlight: the cone's edge line on the lit side (top left)
            if let Some(b) = base
                .iter()
                .min_by(|p, q| (p.x + p.y).total_cmp(&(q.x + q.y)))
            {
                painter.line_segment(
                    [self.tip(k), *b],
                    Stroke::new(1.5, c.lerp_to_gamma(Color32::WHITE, 0.45)),
                );
            }
        }

        // center
        let a = Handle::Center;
        let highlighted = active == Some(a) || (active.is_none() && hovered == Some(a));
        let r = if highlighted { CENTER_RADIUS + 1.0 } else { CENTER_RADIUS };
        let backdrop = if highlighted { highlight } else { tk.popover };
        let backdrop = if dimmed(a) { backdrop.gamma_multiply(0.4) } else { backdrop };
        painter.circle_filled(self.o, r + 1.0, shadow);
        painter.circle_filled(self.o, r, backdrop);
        painter.circle_stroke(
            self.o,
            r,
            Stroke::new(1.5, if dimmed(a) { tk.foreground.gamma_multiply(0.4) } else { tk.foreground }),
        );
    }
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Convex hull (monotone chain), counterclockwise.
fn convex_hull(mut pts: Vec<Pos2>) -> Vec<Pos2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| a.distance(*b) < 1e-4);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: Pos2, a: Pos2, b: Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut below: Vec<Pos2> = Vec::new();
    for &p in &pts {
        while below.len() >= 2 && cross(below[below.len() - 2], below[below.len() - 1], p) <= 0.0 {
            below.pop();
        }
        below.push(p);
    }
    let mut above: Vec<Pos2> = Vec::new();
    for &p in pts.iter().rev() {
        while above.len() >= 2 && cross(above[above.len() - 2], above[above.len() - 1], p) <= 0.0 {
            above.pop();
        }
        above.push(p);
    }
    below.pop();
    above.pop();
    below.extend(above);
    below
}

/// `p` inside the convex polygon `poly` (either winding).
fn inside(poly: &[Pos2], p: Pos2) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut sign = 0.0f32;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let c = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

/// Displacement text ("x +13 cm · altura −4 cm"), only for the axes that changed. `d` in world
/// steps; the sign is the arrow's (moving toward the tip = +).
pub fn displacement(d: [i32; 3], step_h: f64, step_v: f64) -> Option<String> {
    let d = [0, 1, 2].map(|k| d[k] * AXIS_SIGN[k]);
    let name_list = ["x", "y", "altura"];
    let parts: Vec<String> = (0..3)
        .filter(|&k| d[k] != 0)
        .map(|k| {
            let m = d[k] as f64 * if k == 2 { step_v } else { step_h };
            let cm = m * 100.0;
            let s = if cm > 0.0 { "+" } else { "−" };
            format!("{} {s}{:.0} cm", name_list[k], cm.abs())
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}
