//! One fixed spectrum for a*y and the fused b*y + u*e.
use super::{
    CRT_RANGE, MAX_DIGIT, P1, P2, P3, crt_pack, high::three, ntt, pointwise, pruned::forward,
    to_digits,
};

pub(crate) struct Fixed {
    rows: [Vec<u64>; 3],
    digits: usize,
}

impl Fixed {
    pub(crate) fn start(a: &[u64], y: &[u64], h: usize) -> (Self, Vec<u64>) {
        let (a, y) = (to_digits(a), to_digits(y));
        // a <= h limbs, y <= h+2. Allow for the upward shift in finish.
        let n = (4 * h + 16).next_power_of_two();
        debug_assert!(a.len() + y.len() <= n + 1);
        let rows = three(n, |_, p| {
            let fixed = forward(&y, n, p, 6);
            let mut x = forward(&a, n, p, 6);
            pointwise(&mut x, &fixed, p);
            ntt(&mut x, p, true, 6);
            (fixed, x)
        });
        let [(f, x), (g, z), (i, w)] = rows;
        (
            Self {
                rows: [f, g, i],
                digits: y.len(),
            },
            crt_pack(&x, &z, &w, a.len() + y.len() - 1),
        )
    }

    fn row<const P: u64>(fixed: &[u64], b: &[u32], u: &[u32], e: &[u32]) -> Vec<u64> {
        let n = fixed.len();
        let (mut left, v, t) = if crate::thread_budget() >= 6 {
            std::thread::scope(|s| {
                let a = s.spawn(|| forward(b, n, P, 9));
                let c = (crate::thread_budget() >= 9).then(|| s.spawn(|| forward(u, n, P, 9)));
                let t = forward(e, n, P, 9);
                let v = c.map_or_else(|| forward(u, n, P, 9), |j| j.join().expect("correction"));
                (a.join().expect("lower"), v, t)
            })
        } else {
            (
                forward(b, n, P, 9),
                forward(u, n, P, 9),
                forward(e, n, P, 9),
            )
        };
        // Both products use canonical residues below 2^30.
        for j in 0..n {
            left[j] = (left[j] * fixed[j] + v[j] * t[j]) % P;
        }
        ntt(&mut left, P, true, 3);
        left
    }

    pub(crate) fn finish(&self, b: &[u64], u: &[u64], e: &[u64]) -> Vec<u64> {
        let n = self.rows[0].len();
        let (b, u, e) = (to_digits(b), to_digits(u), to_digits(e));
        // At most b.len()+u.len() digit products per coefficient.
        let len = (b.len() + self.digits).max(u.len() + e.len()) - 1;
        debug_assert!(len <= n);
        debug_assert!((b.len() + u.len()) as u128 * MAX_DIGIT * MAX_DIGIT < CRT_RANGE);
        let [x, y, z] = three(n, |i, p| match p {
            P1 => Self::row::<P1>(&self.rows[i], &b, &u, &e),
            P2 => Self::row::<P2>(&self.rows[i], &b, &u, &e),
            P3 => Self::row::<P3>(&self.rows[i], &b, &u, &e),
            _ => unreachable!(),
        });
        crt_pack(&x, &y, &z, len)
    }
}
