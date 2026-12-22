//! Fused permutation and zero-pruned forward stages. See Pruned.lean.
use super::partition::{finish, parts, powers, residue};
use super::{P1, P2, P3, ntt};

pub(super) fn forward<T: Copy + Into<u64>>(a: &[T], n: usize, p: u64, lanes: usize) -> Vec<u64> {
    debug_assert!(a.len() <= n);
    if n < 32 || a.len() > n / 2 {
        let mut v = vec![0; n];
        for (x, &d) in v.iter_mut().zip(a) {
            *x = d.into() % p;
        }
        ntt(&mut v, p, false, lanes);
        return v;
    }
    let count = parts(n, crate::thread_budget() / lanes);
    match p {
        P1 => seed::<P1, _>(a, n, count),
        P2 => seed::<P2, _>(a, n, count),
        P3 => seed::<P3, _>(a, n, count),
        _ => unreachable!(),
    }
}

fn seed<const P: u64, T: Copy + Into<u64>>(a: &[T], n: usize, count: usize) -> Vec<u64> {
    let q = n / 4;
    let shift = usize::BITS - q.ilog2();
    let twist = powers::<P>(4, false)[1];
    let mut v = Vec::with_capacity(n);
    // Bit reversal reads quarters 0,2,1,3. Quarters 2 and 3 are zero.
    // No stage after this one reads a partially initialized block.
    for i in 0..q {
        let j = i.reverse_bits() >> shift;
        let x = a.get(j).map_or(0, |&d| d.into() % P);
        if let Some(&digit) = a.get(j + q) {
            let y = digit.into() % P;
            let z = residue::<P>(y, twist);
            v.extend_from_slice(&[x + y, x + z, x + P - y, x + P - z]);
        } else {
            v.extend_from_slice(&[x; 4]);
        }
    }
    finish::<P>(&mut v, false, count, 8, n);
    v
}

#[cfg(test)]
mod tests {
    use super::super::partition::inverse_prefix;
    use super::*;

    fn check<const P: u64>() {
        for n in [32usize, 64, 256, 8192, 65536] {
            let q = n / 4;
            let a: Vec<_> = (0..n)
                .map(|i| u64::MAX.wrapping_sub((i as u64).wrapping_mul(0x9e3779b97f4a7c15)))
                .collect();
            let lengths: Vec<_> = if n <= 64 {
                (0..=n).collect()
            } else {
                vec![0, 1, q - 1, q, q + 1, 2 * q - 1, 2 * q, 2 * q + 1, n]
            };
            for m in lengths {
                let mut full = vec![0; n];
                for (x, &d) in full.iter_mut().zip(&a[..m]) {
                    *x = d % P;
                }
                ntt(&mut full, P, false, 6);
                assert_eq!(forward(&a[..m], n, P, 6), full);
                if m <= 2 * q && n == 8192 {
                    for count in [1, 2, 4] {
                        assert_eq!(seed::<P, _>(&a[..m], n, count), full);
                    }
                }
            }
        }
    }
    #[test]
    fn padded_forward_matches_full_spectra() {
        check::<P1>();
        check::<P2>();
        check::<P3>();
    }
    #[test]
    fn final_inverse_suffix_is_dead() {
        for p in [P1, P2, P3] {
            for n in [2usize, 4, 32, 64, 8192, 1 << 18] {
                let a: Vec<_> = (0..n).map(|i| (p - 1 - i as u64) % p).collect();
                let mut full = a.clone();
                ntt(&mut full, p, true, 3);
                let lengths: Vec<_> = if n <= 64 {
                    (n / 2 + 1..=n).collect()
                } else {
                    vec![n / 2 + 1, 3 * n / 4, n - 1, n]
                };
                for k in lengths {
                    let mut actual = a.clone();
                    inverse_prefix(&mut actual, p, k);
                    assert_eq!(actual[..k], full[..k]);
                }
            }
        }
    }
}
