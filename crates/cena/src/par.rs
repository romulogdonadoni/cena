//! Per-pixel work split across the CPU cores with scoped threads (no extra dependency).
//!
//! Every helper gives the same result as the sequential loop it replaces: each index is computed by the same
//! function, only on another thread, and results land in index order.

use std::sync::OnceLock;

/// Smallest amount of work per thread: below this, spawning costs more than it saves.
const MIN_PER_THREAD: usize = 4096;

/// Worker threads (all logical cores; `CENA_THREADS` overrides it, `1` runs everything on the calling thread).
pub fn threads() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("CENA_THREADS")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n: &usize| n >= 1)
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    })
}

/// Fills `out[i] = f(i)` for every index, in parallel.
pub fn fill<T: Send>(out: &mut [T], f: impl Fn(usize) -> T + Sync) {
    let n = out.len();
    let t = threads().min(n / MIN_PER_THREAD).max(1);
    if t == 1 {
        for (i, o) in out.iter_mut().enumerate() {
            *o = f(i);
        }
        return;
    }
    let chunk = n.div_ceil(t);
    let f = &f;
    std::thread::scope(|s| {
        for (c, part) in out.chunks_mut(chunk).enumerate() {
            s.spawn(move || {
                for (j, o) in part.iter_mut().enumerate() {
                    *o = f(c * chunk + j);
                }
            });
        }
    });
}

/// `(0..n).map(f).collect()`, in parallel.
pub fn map<T: Send + Clone + Default>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut v = vec![T::default(); n];
    fill(&mut v, f);
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_as_sequential() {
        let n = 100_003;
        let f = |i: usize| (i as u64).wrapping_mul(2654435761) % 977;
        let seq: Vec<u64> = (0..n).map(f).collect();
        assert_eq!(super::map(n, f), seq);
        assert_eq!(super::map(7, f), (0..7).map(f).collect::<Vec<_>>());
    }
}
