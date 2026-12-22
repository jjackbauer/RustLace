//! Phase 32 uses newest-first samples. The engine uses forward differences,
//! so odd orders have the opposite sign for the same input vector.
use super::*;
use std::{hint::black_box, time::Instant};

// A real later-register read on the final three samples. Transform
// (a,b,c) via (a-b,b,c+a-b), restore a and finish the two differences.
// Then prepend each earlier sample using Δ^k f(i) = Δ^(k-1) f(i+1) - Δ^(k-1) f(i).
fn detour(row: &mut Vec<Int>) -> Option<()> {
    if row.len() < 3 {
        return differences::<false>(row);
    }
    let start = row.len() - 3;
    let t = &mut row[start..];
    t[0] = t[0].sub(&t[1]);
    t[2] = t[2].add(&t[0]);
    t[0] = t[0].add(&t[1]);
    t[2] = t[2].sub(&t[1]);
    t[1] = t[1].sub(&t[0]);
    for i in (0..start).rev() {
        if cancel::check() {
            return None;
        }
        for j in i + 1..row.len() {
            row[j] = row[j].sub(&row[j - 1]);
        }
    }
    while row.len() > 1 && row.last()?.is_zero() {
        row.pop();
    }
    Some(())
}

// Independent signed binomial dot products, with exact Pascal coefficients.
fn oracle(samples: &[Int]) -> Vec<Int> {
    let mut coeff = vec![Int::from_i64(1)];
    let mut out = Vec::new();
    for k in 0..samples.len() {
        let mut v = Int::zero();
        for (j, c) in coeff.iter().enumerate() {
            let term = c.mul(&samples[j]);
            v = if (k - j) % 2 == 0 {
                v.add(&term)
            } else {
                v.sub(&term)
            };
        }
        out.push(v);
        coeff.push(Int::from_i64(1));
        for j in (1..=k).rev() {
            coeff[j] = coeff[j].add(&coeff[j - 1]);
        }
    }
    while out.len() > 1 && out.last().unwrap().is_zero() {
        out.pop();
    }
    out
}

fn samples(d: usize, kind: &str) -> Vec<Int> {
    let wide = Int::from_i64(2).pow(1024);
    (0..=d)
        .map(|i| {
            let x = Int::from_i64(i as i64 - (d as i64) / 2);
            match kind {
                "power" => x.pow(d as u64),
                "quadratic" => x.mul(&x).sub(&x),
                "constant" => wide.negate(),
                "zero" => Int::zero(),
                "late" => Int::from_i64(i64::from(i == d)),
                "wide" => {
                    if i % 2 == 0 {
                        wide.add(&x)
                    } else {
                        x.sub(&wide)
                    }
                }
                _ => unreachable!(),
            }
        })
        .collect()
}

type Kernel = fn(&mut Vec<Int>) -> Option<()>;
const ROUTES: [Kernel; 3] = [differences::<false>, detour, differences::<true>];

#[test]
fn signed_binomial_equivalence() {
    for d in (0..=16).chain([31, 32, 64, 127, 128, 255, 256]) {
        for kind in ["power", "quadratic", "constant", "zero", "late", "wide"] {
            let input = samples(d, kind);
            let expected = oracle(&input);
            for (i, kernel) in ROUTES.iter().enumerate() {
                let mut row = input.clone();
                kernel(&mut row).unwrap();
                assert_eq!(row, expected, "{d} {kind} route {i}");
            }
        }
    }
}

#[test]
#[ignore = "release timing experiment"]
fn compare_routes() {
    for d in [2, 8, 32, 128, 256] {
        for kind in ["power", "wide", "quadratic", "constant"] {
            let input = samples(d, kind);
            let expected = oracle(&input);
            let batch = (30000 / (d * (d + 1))).clamp(1, 1024);
            let mut times = [Vec::new(), Vec::new(), Vec::new()];
            for round in 0..10 {
                for offset in 0..3 {
                    let i = (offset + round) % 3;
                    let mut rows = vec![input.clone(); batch];
                    let start = Instant::now();
                    for row in &mut rows {
                        ROUTES[i](black_box(row)).unwrap();
                    }
                    let ns = start.elapsed().as_nanos() / batch as u128;
                    assert!(rows.iter().all(|r| r == &expected));
                    if round > 0 {
                        times[i].push(ns);
                    }
                }
            }
            let [base, via, early] = times.map(|mut t| {
                t.sort_unstable();
                t[4]
            });
            println!("triangle {d} {kind} {base} {via} {early}");
        }
    }
}

fn fixture(d: usize, cancelled: bool) -> EvaluationPlan {
    use crate::{Expr, cache::dag::Pool};
    let pow = |k| Expr::Pow(Box::new(Expr::sym("x")), Box::new(Expr::num(k)));
    let high = pow(d as i64);
    let e = if cancelled {
        Expr::Add(vec![
            high.clone(),
            Expr::Mul(vec![Expr::num(-1), high]),
            pow(2),
        ])
    } else {
        high
    };
    EvaluationPlan::build(&Pool::default().intern(&e)).unwrap()
}

#[test]
fn seeded_stream_agrees_after_cancellation() {
    let start = Rat::from_i64(-5);
    let step = Rat::one().div(&Rat::from_i64(3)).unwrap();
    let axes = [(&start, &step)];
    let mut plan = fixture(32, true);
    assert_eq!(plan.grid_degree(&axes), Some(32));
    let mut grid = plan.seed_with::<true>(&axes, 32).unwrap();
    let mut baseline = fixture(32, true).lift_grid(&axes).unwrap();
    assert_eq!(grid.row, baseline.row);
    assert_eq!(grid.scale(), baseline.scale());
    assert_eq!(grid.order(), 2);
    let mut x = start;
    for _ in 0..100 {
        let value = grid.next_value();
        assert_eq!(value, baseline.next_value());
        assert_eq!(value, Some(x.mul(&x)));
        x = x.add(&step);
    }
}

#[test]
#[ignore = "release timing experiment"]
fn compare_setup() {
    let start = Rat::zero();
    let step = Rat::one();
    let axes = [(&start, &step)];
    for d in [8, 32, 128, 256] {
        for cancelled in [false, true] {
            let mut times = [Vec::new(), Vec::new()];
            let batch = (1024 / (d * d)).max(1);
            for round in 0..11 {
                for offset in 0..2 {
                    let i = (offset + round) % 2;
                    let mut plans: Vec<_> = (0..batch).map(|_| fixture(d, cancelled)).collect();
                    let start = Instant::now();
                    for plan in &mut plans {
                        let bound = plan.grid_degree(&axes).unwrap();
                        let grid = if i == 0 {
                            plan.seed_with::<false>(&axes, bound)
                        } else {
                            plan.seed_with::<true>(&axes, bound)
                        }
                        .unwrap();
                        assert_eq!(black_box(&grid).order(), if cancelled { 2 } else { d });
                    }
                    let ns = start.elapsed().as_nanos() / batch as u128;
                    if round > 0 {
                        times[i].push(ns);
                    }
                }
            }
            let [base, early] = times.map(|mut t| {
                t.sort_unstable();
                (t[4] + t[5]) / 2
            });
            println!("setup {d} {cancelled} {base} {early}");
        }
    }
}
