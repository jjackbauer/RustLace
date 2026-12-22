//! Phase 19-compatible steady-state paired benchmark. See docs/foundations.md.
use lovelace_symbolics::{Expr, Rat, cache::SymbolicCache};
use std::{hint::black_box, time::Instant};
fn measure(label: &str, mut step: impl FnMut(usize) -> Rat) {
    let mut count = 16;
    loop {
        let start = Instant::now();
        for i in 0..count {
            black_box(step(i));
        }
        let elapsed = start.elapsed().as_nanos();
        if elapsed >= 10_000_000 {
            println!("{label} {}", elapsed / count as u128);
            break;
        }
        count *= 2;
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("alternatives") {
        return alternatives();
    }
    for (n, k, product, fraction) in [
        (8, 1, false, false),
        (64, 1, false, false),
        (120, 1, false, false),
        (120, 4, false, false),
        (120, 1, false, true),
        (64, 64, false, false),
        (64, 1, true, false),
        (120, 1, true, false),
    ] {
        let terms = (0..n).map(|i| Expr::sym(&format!("x{i:04}"))).collect();
        let f = if product {
            Expr::Mul(terms)
        } else {
            Expr::Add(terms)
        };
        let mut cache = SymbolicCache::default();
        for _ in 0..3 {
            cache.expand(&f);
        }
        let g = cache.expanded_graph(&f).expect("graph");
        let mut plan = g.compile().unwrap();
        assert_eq!(plan.input_names().len(), n);
        let one = Rat::one();
        let two = if fraction {
            one.div(&Rat::from_i64(3)).unwrap()
        } else {
            Rat::from_i64(2)
        };
        let a: Vec<_> = (0..k).map(|i| (i, &one)).collect();
        let b: Vec<_> = (0..k).map(|i| (i, &two)).collect();
        let init = plan.evaluate_ordered(&vec![&one; n]).unwrap();
        assert!(plan.can_apply_changes());
        let wanted = if product {
            two.clone()
        } else {
            Rat::from_i64((n - k) as i64).add(&two.mul(&Rat::from_i64(k as i64)))
        };
        assert_eq!(plan.evaluate_changes(&b).unwrap(), wanted);
        assert_eq!(plan.evaluate_changes(&a).unwrap(), init);
        let name = if product {
            "prod"
        } else if fraction {
            "frac"
        } else {
            "sum"
        };
        measure(&format!("{name}-{n}-{k}"), |i| {
            plan.evaluate_changes(if i % 2 == 0 { &b } else { &a })
                .unwrap()
        });
    }
}

// Standalone alternatives. These use the same Rat kernel as the compiled plan.
pub(crate) fn horner(x: &Rat) -> Rat {
    Rat::from_i64(3)
        .mul(x)
        .add(&Rat::from_i64(2))
        .mul(x)
        .mul(x)
        .add(&Rat::from_i64(7))
        .mul(x)
        .add(&Rat::one())
}
pub(crate) fn grid(n: usize, step: &Rat, delta: bool) -> Rat {
    let mut x = Rat::zero();
    if !delta {
        let mut result = Rat::zero();
        for _ in 0..n {
            result = horner(&x);
            black_box(&result);
            x = x.add(step);
        }
        return result;
    }
    let mut row = std::array::from_fn::<_, 5, _>(|_| {
        let v = horner(&x);
        x = x.add(step);
        v
    });
    for j in 1..5 {
        for i in (j..5).rev() {
            row[i] = row[i].sub(&row[i - 1]);
        }
    }
    black_box(&row[0]);
    for _ in 1..n {
        for i in 0..4 {
            row[i] = row[i].add(&row[i + 1]);
        }
        black_box(&row[0]);
    }
    let [v, ..] = row;
    v
}
struct Tree(Vec<Rat>);
impl Tree {
    fn push(&mut self, i: usize, value: &Rat) -> Rat {
        let mut j = self.0.len() / 2 + i;
        self.0[j] = value.clone();
        while j > 1 {
            j /= 2;
            self.0[j] = self.0[2 * j].mul(&self.0[2 * j + 1]);
        }
        self.0[1].clone()
    }
}
// For x=i*a/b, b^4 P(x) is integral. Normalize only emitted values.
pub(crate) fn scaled(n: usize, step: &Rat) -> Rat {
    let den = step.denominator().pow(4);
    let scale = Rat::from_nat(&den);
    let mut x = Rat::zero();
    let mut row = std::array::from_fn::<_, 5, _>(|_| {
        let y = horner(&x).mul(&scale);
        assert!(y.denominator().is_one());
        x = x.add(step);
        y.numerator().clone()
    });
    for j in 1..5 {
        for i in (j..5).rev() {
            row[i] = row[i].sub(&row[i - 1]);
        }
    }
    let mut out = Rat::from_parts(row[0].clone(), den.clone()).unwrap();
    black_box(&out);
    for _ in 1..n {
        for i in 0..4 {
            row[i] = row[i].add(&row[i + 1]);
        }
        out = Rat::from_parts(row[0].clone(), den.clone()).unwrap();
        black_box(&out);
    }
    out
}
fn alternatives() {
    for step in [Rat::one(), Rat::one().div(&Rat::from_i64(3)).unwrap()] {
        for n in 1..=48 {
            assert_eq!(grid(n, &step, false), scaled(n, &step));
            assert_eq!(grid(n, &step, false), grid(n, &step, true));
        }
        for n in [4, 16, 128] {
            assert_eq!(grid(n, &step, false), scaled(n, &step));
            measure(&format!("scaled-{step}-{n}"), |_| {
                scaled(n, black_box(&step))
            });
            for delta in [false, true] {
                measure(&format!("grid-{step}-{n}-{delta}"), |_| {
                    grid(n, black_box(&step), delta)
                });
            }
        }
    }
    for width in [1, 64] {
        let f = Expr::Mul((0..64).map(|i| Expr::sym(&format!("z{i:02}"))).collect());
        let mut cache = SymbolicCache::default();
        for _ in 0..3 {
            cache.expand(&f);
        }
        let g = cache.expanded_graph(&f).unwrap();
        let mut p = g.compile().unwrap();
        let one = Rat::one();
        let two = Rat::from_i64(2);
        let mut tree = Tree(vec![one.clone(); 128]);
        p.evaluate_ordered(&[&one; 64]).unwrap();
        for i in 0..256 {
            let v = if i % 13 == 0 {
                Rat::zero()
            } else {
                Rat::from_i64((i % 7) as i64 - 3)
            };
            assert_eq!(
                tree.push(i % width, &v),
                p.evaluate_changes(&[(i % width, &v)]).unwrap()
            );
        }
        let mut tree = Tree(vec![one.clone(); 128]);
        p.evaluate_ordered(&[&one; 64]).unwrap();
        let input = |i: usize| (i % width, if (i / width) % 2 == 0 { &two } else { &one });
        measure(&format!("tree-{width}"), |i| {
            let (j, v) = input(i);
            tree.push(j, v)
        });
        measure(&format!("plan-{width}"), |i| {
            p.evaluate_changes(&[input(i)]).unwrap()
        });
    }
}
