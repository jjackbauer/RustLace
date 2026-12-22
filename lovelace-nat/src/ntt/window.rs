//! Selective reconstruction of the retained high product. See SelectiveWindow.lean.
use super::high::{Pair, transform};
use super::{P1, P2, P3, add_mod, crt_constants, crt_pack, crt_reconstruct};

// With enough points, Xl*Vh + Xh*V contains both retained terms in
// their correct positions. V is cached whole instead of its low half.
pub(super) fn fused(x: &[u32], cut: usize, fixed: &Pair, p: u64, parallel: bool) -> Pair {
    let (v, vh) = fixed;
    let (l, h) = x.split_at(2 * cut);
    let eval = |digits: &[u32], factor: &[u64]| {
        let mut t = transform(digits, v.len(), p);
        super::pointwise(&mut t, factor, p);
        t
    };
    let (mut sum, other) = if parallel {
        std::thread::scope(|s| {
            let worker = s.spawn(|| eval(h, v));
            let low = eval(l, vh);
            (low, worker.join().expect("high product"))
        })
    } else {
        (eval(l, vh), eval(h, v))
    };
    for (x, y) in sum.iter_mut().zip(other) {
        *x = add_mod(*x, y, p);
    }
    super::ntt(&mut sum, p, true, 3);
    (sum, Vec::new())
}

fn guard(v: u64, width: usize) -> bool {
    let bound = 2 * width as u64 * u64::from(u32::MAX);
    v <= u64::MAX - bound
}

// Keep one guard limb. Each coefficient is a subset of the terms in
// the full product and contains at most 2*width digit products.
pub(super) fn recover(
    rows: &mut [Pair; 3],
    width: usize,
    cut: usize,
    combined: bool,
) -> Option<Vec<u64>> {
    let shift = 2 * cut;
    let start = 2 * (width - cut) - 2;
    let end = 4 * width - shift - 1;
    let primes = [P1, P2, P3];
    let read = |row: usize, i: usize| {
        let (cross, high) = &rows[row];
        if combined {
            cross[i]
        } else {
            add_mod(cross[i], high[i - shift], primes[row])
        }
    };
    let coefficient = |i| crt_reconstruct(read(0, i), read(1, i), read(2, i), crt_constants());
    let guard_word =
        (coefficient(start) as u64).wrapping_add((coefficient(start + 1) as u64) << 32);
    if !guard(guard_word, width) {
        return None;
    }
    let mut packed = if combined {
        let [a, b, c] = rows;
        crt_pack(&a.0[start..], &b.0[start..], &c.0[start..], end - start)
    } else {
        // Delay overwriting H until we know no exact fallback is needed.
        let offset = start - shift;
        for ((cross, high), p) in rows.iter_mut().zip(primes) {
            for (z, &y) in high[offset..].iter_mut().zip(&cross[start..2 * width - 1]) {
                *z = add_mod(*z, y, p);
            }
        }
        let [a, b, c] = rows;
        crt_pack(&a.1[offset..], &b.1[offset..], &c.1[offset..], end - start)
    };
    if !packed.is_empty() {
        packed.remove(0);
    }
    Some(packed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_guard_keeps_exact_high_on_both_layouts() {
        if crate::ntt_threshold() > 1365 {
            return;
        }
        for w in [1365, 1366] {
            let mut x = vec![0u64; w];
            x[w - 1] = 1;
            let mut v = x.clone();
            v[0] = u64::MAX;
            let estimate = super::super::high::HighProduct::default()
                .estimate(&x, &v, w, 2)
                .unwrap();
            assert_eq!(estimate, x[1..]);
        }
    }
    #[test]
    fn certificate_boundary() {
        for w in [1024, 16385, 65536] {
            let last = u64::MAX - 2 * w as u64 * u64::from(u32::MAX);
            assert!(guard(last, w));
            assert!(!guard(last + 1, w));
        }
    }
}
