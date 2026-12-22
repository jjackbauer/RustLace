//! Prefix of a bit-reversed frequency grid and its mixed inverse.
//! Only ordinary products supply the required zero coefficient tail.
use super::partition::{finish, parts, powers, residue};
use super::{P1, P2, P3, add_mod};

pub(super) fn product<T: Copy + Into<u64> + Sync>(a: &[T], b: &[T], n: usize, p: u64) -> Vec<u64> {
    match p {
        P1 => run::<P1, _>(a, b, n),
        P2 => run::<P2, _>(a, b, n),
        P3 => run::<P3, _>(a, b, n),
        _ => unreachable!(),
    }
}

fn run<const P: u64, T: Copy + Into<u64> + Sync>(a: &[T], b: &[T], n: usize) -> Vec<u64> {
    let k = a.len() + b.len() - 1;
    debug_assert!(k <= n);
    let eval = |digits: &[T]| {
        let mut v = vec![0; n];
        for (x, &d) in v.iter_mut().zip(digits) {
            *x = d.into() % P;
        }
        forward::<P>(&mut v, k, digits.len());
        v
    };
    let (mut x, y) = if n >= 8192 && crate::thread_budget() > 1 {
        std::thread::scope(|s| {
            let left = s.spawn(|| eval(a));
            let right = eval(b);
            (left.join().expect("worker"), right)
        })
    } else {
        (eval(a), eval(b))
    };
    for (x, y) in x[..k].iter_mut().zip(&y) {
        *x = *x * *y % P;
    }
    x[k..].fill(0);
    inverse::<P>(&mut x, k);
    x.truncate(k);
    x
}

// Keep both outputs below 2P. The difference before twisting is below 4P.
#[inline]
fn dif<const P: u64>(x: &mut u64, y: &mut u64, w: u64) {
    let sum = *x + *y;
    *y = residue::<P>(*x + 2 * P - *y, w);
    *x = if sum >= 2 * P { sum - 2 * P } else { sum };
}

fn full<const P: u64>(v: &mut [u64]) {
    let mut n = v.len();
    while n > 2 {
        let roots = powers::<P>(n, false);
        for chunk in v.chunks_exact_mut(n) {
            let (a, b) = chunk.split_at_mut(n / 2);
            for ((x, y), &w) in a.iter_mut().zip(b).zip(roots.iter()) {
                dif::<P>(x, y, w);
            }
        }
        n /= 2;
    }
    // The last DIF root is one. Both words may be lazy before the
    // pointwise multiply, which still fits in 64 bits.
    for pair in v.chunks_exact_mut(2) {
        let (a, b) = (pair[0], pair[1]);
        pair[0] = a + b;
        pair[1] = a + 2 * P - b;
    }
}

// Only the prefix k is observed. Missing right subtrees need no twists.
fn forward<const P: u64>(v: &mut [u64], k: usize, live: usize) {
    let n = v.len();
    if n == 1 {
        return;
    }
    if n == k && live == n {
        return full::<P>(v);
    }
    let h = n / 2;
    let (lo, hi) = v.split_at_mut(h);
    let both = live.saturating_sub(h);
    if k <= h {
        for i in 0..both {
            lo[i] = add_mod(lo[i], hi[i], 2 * P);
        }
        forward::<P>(lo, k, live.min(h));
    } else {
        let roots = powers::<P>(n, false);
        for i in 0..both {
            dif::<P>(&mut lo[i], &mut hi[i], roots[i]);
        }
        for i in both..live.min(h) {
            hi[i] = residue::<P>(lo[i], roots[i]);
        }
        forward::<P>(lo, h, live.min(h));
        forward::<P>(hi, k - h, live.min(h));
    }
}

#[inline]
fn sub<const P: u64>(x: u64, y: u64) -> u64 {
    if x >= y { x - y } else { x + P - y }
}
#[inline]
fn half<const P: u64>(x: u64) -> u64 {
    (x + (x & 1) * P) >> 1
}

// v[..k] holds the spectrum, v[k..] the known time suffix.
// Recover only the first k time values. The tail becomes scratch.
fn inverse<const P: u64>(v: &mut [u64], k: usize) {
    let n = v.len();
    if k == 0 || n == 1 {
        return;
    }
    if k == n {
        return finish::<P>(v, true, parts(n, crate::thread_budget() / 3), 2, n);
    }
    let h = n / 2;
    let (lo, hi) = v.split_at_mut(h);
    if k <= h {
        for i in k..h {
            lo[i] = add_mod(lo[i], hi[i], P);
        }
        inverse::<P>(lo, k);
        for i in 0..k {
            lo[i] = sub::<P>(lo[i], hi[i]);
        }
        return;
    }
    inverse::<P>(lo, h);
    let r = k - h;
    let roots = powers::<P>(n, false);
    // Recover x from s=x+y and known y. Store the right time tail.
    for i in r..h {
        lo[i] = sub::<P>(lo[i], hi[i]);
        hi[i] = residue::<P>(lo[i] + P - hi[i], roots[i]);
    }
    inverse::<P>(hi, r);
    let back = powers::<P>(n, true);
    for i in 0..r {
        let d = residue::<P>(hi[i], back[i]);
        let s = lo[i];
        lo[i] = half::<P>(add_mod(s, d, P));
        hi[i] = half::<P>(sub::<P>(s, d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ntt::ntt;

    fn check<const P: u64>() {
        for d in 1..=7 {
            let n = 1usize << d;
            let a: Vec<_> = (0..n)
                .map(|i| ((i as u64 + 1) * 123456789 - 1) % P)
                .collect();
            let mut dense = a.clone();
            ntt(&mut dense, P, false, 6);
            let rev = |i: usize| i.reverse_bits() >> (usize::BITS - d);
            for k in 1..=n {
                let mut v = a.clone();
                forward::<P>(&mut v, k, n);
                for i in 0..k {
                    assert_eq!(v[i] % P, dense[rev(i)]);
                    v[i] %= P;
                }
                // Deliberately supply a nonzero time suffix for each split.
                v[k..].copy_from_slice(&a[k..]);
                inverse::<P>(&mut v, k);
                assert_eq!(v[..k], a[..k]);
            }
            for live in 1..=n {
                let mut v = a.clone();
                v[live..].fill(0);
                let mut reference = v.clone();
                ntt(&mut reference, P, false, 6);
                for k in [1, n / 2, n / 2 + 1, n - 1, n] {
                    let mut work = v.clone();
                    forward::<P>(&mut work, k, live);
                    for i in 0..k {
                        assert_eq!(work[i] % P, reference[rev(i)]);
                    }
                }
            }
        }
    }

    #[test]
    fn arbitrary_mixed_suffix_and_prefix_match_dense() {
        check::<P1>();
        check::<P2>();
        check::<P3>();
    }

    #[test]
    fn ordinary_coefficients_match_direct_sums() {
        for n in [8usize, 32, 128] {
            for a in 1..=n {
                for b in [1, n + 1 - a, (n + 1 - a).div_ceil(2)] {
                    let x = vec![u64::MAX; a];
                    let y = vec![u64::MAX - 11; b];
                    for p in [P1, P2, P3] {
                        let got = product(&x, &y, n, p);
                        let term = (x[0] % p) * (y[0] % p) % p;
                        assert_eq!(got.len(), a + b - 1);
                        for (i, &value) in got.iter().enumerate() {
                            let overlap = (i + 1).min(a).min(b).min(a + b - 1 - i);
                            assert_eq!(value, term * overlap as u64 % p);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn truncated_product_maximal_limbs() {
        // (B^a-1)(B^b-1), B=2^64. Exercise both sides of a quarter boundary.
        for (a, b) in [(5600, 5600), (5500, 6000), (1024, 10400), (23000, 23000)] {
            let mut expected = vec![0; a + b];
            expected[0] = 1;
            expected[a..].fill(u64::MAX);
            expected[b] -= 1;
            let got = super::super::basis::product(&vec![u64::MAX; a], &vec![u64::MAX; b]).unwrap();
            assert_eq!(got, expected);
        }
    }
}
