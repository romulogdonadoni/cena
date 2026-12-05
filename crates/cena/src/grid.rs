//! The floor grid of the Scene toolbar. Its lines lie on the floor plane and only show where the floor itself shows:
//! objects and walls stand in front of them, as they would in front of lines painted on the floor.

use crate::composite::Composite;
use crate::pack::{Camera, Sprite};
use crate::scene::{Item, Library};

/// Highest a floor pixel can be (meters): the top of the floor tiles, with a margin. A rug still counts as floor,
/// a table top does not.
const FLOOR_TOP: f64 = 0.06;

/// Which composite pixels show the floor: facing up, at floor height. `items` are the items the composite was made
/// from.
pub fn floor_mask(lib: &Library, items: &[Item], m: &Composite, cam: &Camera) -> Vec<bool> {
    let sprites: Vec<Option<&Sprite>> = items.iter().map(|it| lib.sprite(it)).collect();
    (0..m.w * m.h)
        .map(|q| {
            let Some(sp) = usize::try_from(m.item[q]).ok().and_then(|i| *sprites.get(i)?) else {
                return false;
            };
            let Some(n) = sp.normal.get(m.local[q] as usize) else {
                return false;
            };
            // the normal is in camera space: its world z, over its length
            let n = n.map(f64::from);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let up = n[0] * cam.xa[2] + n[1] * cam.ya[2] + n[2] * cam.cam_z[2];
            len > 0.0
                && up / len > 0.8
                && crate::light::point(m, cam, q).is_some_and(|p| p[2] < FLOOR_TOP)
        })
        .collect()
}

/// The parts of the segment `a`–`b` (global pixel grid coordinates) that lie over floor pixels of the mask, as
/// segments in the same coordinates. The segment is walked a quarter pixel at a time.
pub fn floor_runs(
    mask: &[bool],
    m: &Composite,
    a: [f64; 2],
    b: [f64; 2],
) -> Vec<([f64; 2], [f64; 2])> {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let n = (len * 4.0).ceil().max(1.0) as usize;
    let at = |i: usize| {
        let t = i as f64 / n as f64;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    let floor = |p: [f64; 2]| {
        m.idx(p[0].floor() as i32, p[1].floor() as i32)
            .is_some_and(|q| mask.get(q).copied().unwrap_or(false))
    };
    let mut runs = Vec::new();
    let mut start: Option<[f64; 2]> = None;
    let mut last = a;
    for i in 0..=n {
        let p = at(i);
        match (floor(p), start) {
            (true, None) => start = Some(p),
            (false, Some(s)) => {
                runs.push((s, last));
                start = None;
            }
            _ => {}
        }
        last = p;
    }
    if let Some(s) = start {
        runs.push((s, last));
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 10 × 4 composite at the grid origin.
    fn composite() -> Composite {
        let mut m = Composite::empty();
        m.w = 10;
        m.h = 4;
        m
    }

    #[test]
    fn a_line_shows_only_over_the_floor() {
        let m = composite();
        // row 1 is floor except pixels 4 and 5 (an object standing on it)
        let mut mask = vec![false; m.w * m.h];
        for x in 0..10 {
            mask[m.w + x] = !(4..=5).contains(&x);
        }
        let runs = floor_runs(&mask, &m, [0.0, 1.5], [10.0, 1.5]);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].0, [0.0, 1.5]);
        assert!((runs[0].1[0] - 3.75).abs() < 1e-9, "stops before the object: {:?}", runs[0]);
        assert!((runs[1].0[0] - 6.0).abs() < 1e-9, "starts again after it: {:?}", runs[1]);
        assert!((runs[1].1[0] - 9.75).abs() < 1e-9, "ends on the last floor pixel: {:?}", runs[1]);
    }

    #[test]
    fn no_floor_no_line() {
        let m = composite();
        let mask = vec![false; m.w * m.h];
        assert!(floor_runs(&mask, &m, [0.0, 1.5], [10.0, 3.5]).is_empty());
        // outside the composite there is no floor either
        let all = vec![true; m.w * m.h];
        assert!(floor_runs(&all, &m, [20.0, 1.5], [30.0, 1.5]).is_empty());
    }
}
