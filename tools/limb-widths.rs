use lovelace_nat::Nat;
use std::{hint::black_box, time::Instant};
fn make(n: usize, seed: u64) -> Nat {
    let mut v = seed;
    let k = ((n * 64 - 12) as f64 * std::f64::consts::LOG10_2) as usize;
    let mut text = String::from("7");
    for _ in 1..k {
        v = v.wrapping_mul(6364136223846793005).wrapping_add(1);
        text.push((48 + (v >> 32) as u8 % 10) as char)
    }
    let a = Nat::from_decimal(&text).unwrap();
    assert_eq!(a.limb_count(), n);
    a
}
fn main() {
    for w in std::env::args().skip(1) {
        let n: usize = w.parse().unwrap();
        let a = make(n, 23);
        let b = make(n, 11);
        let c = make(2 * n, 37);
        for (name, run) in [("div", 0), ("close", 1), ("add", 2), ("sub", 3)] {
            let (x, y) = if a > b { (&a, &b) } else { (&b, &a) };
            let f = || match run {
                0 => black_box(&c).div_rem(y).unwrap(),
                1 => black_box(x).div_rem(y).unwrap(),
                2 => (black_box(x).add(y), Nat::zero()),
                _ => (black_box(x).sub(y).unwrap(), Nat::zero()),
            };
            let (q, r) = f();
            if run < 2 {
                assert!(r < *y && q.mul(y).add(&r) == *if run == 0 { &c } else { x })
            }
            let mut ts = vec![];
            for _ in 0..3 {
                let mut k = 1;
                loop {
                    let t = Instant::now();
                    for _ in 0..k {
                        black_box(f());
                    }
                    let ns = t.elapsed().as_nanos();
                    if ns > 1000000 {
                        ts.push(ns / k);
                        break;
                    }
                    k *= 2;
                }
            }
            ts.sort();
            println!("{n},{name},{}", ts[1]);
        }
    }
}
