// Compile against both revisions with distinct crate names.
use std::{hint::black_box, time::Instant};
fn time<T>(mut run: impl FnMut() -> T) -> (T, u128) {
    let mut k = 1;
    loop {
        let start = Instant::now();
        for _ in 1..k {
            black_box(run());
        }
        let result = black_box(run());
        let ns = start.elapsed().as_nanos();
        if ns >= 3_000_000 {
            return (result, ns / k);
        }
        k *= 2;
    }
}
fn main() {
    let text = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut inputs = text.lines().skip(1);
    let d = inputs.next().unwrap();
    let n = inputs.next().unwrap();
    macro_rules! setup {
        ($lib:ident) => {{
            use $lib::{Nat, PreparedDivisor};
            let d = Nat::from_decimal(d).unwrap();
            let n = Nat::from_decimal(n).unwrap();
            let step = n.div_rem(&Nat::from_u64(113)).unwrap().0;
            let p = PreparedDivisor::new(&d, n.limb_count()).unwrap();
            let mut xs = vec![n];
            for i in 0..8 {
                xs.push(xs[i].sub(&step).unwrap());
            }
            black_box(p.div_rem(&xs[0]));
            (xs, p)
        }};
    }
    let (a, p) = setup!(prior);
    let (b, q) = setup!(current);
    for i in 0..9 {
        let old = || time(|| p.div_rem(black_box(&a[i])));
        let new = || time(|| q.div_rem(black_box(&b[i])));
        let (((oq, or), t0), ((nq, nr), t1)) = if i % 2 == 0 {
            (old(), new())
        } else {
            let right = new();
            (old(), right)
        };
        assert_eq!(oq.to_limbs(), nq.to_limbs());
        assert_eq!(or.to_limbs(), nr.to_limbs());
        println!("{},{i},{t0},{t1}", d.len());
    }
}
