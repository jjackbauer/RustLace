//! Run via bench-symbolic.py. The baseline uses specialized truth tables.
use lovelace_lang::{Engine, Value};
use lovelace_symbolics::Expr;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

fn measure<T>(name: &str, mut f: impl FnMut() -> T, signature: impl FnOnce(T) -> String) {
    let mut hash = DefaultHasher::new();
    signature(f()).hash(&mut hash);
    let mut n = 1;
    loop {
        let start = Instant::now();
        for _ in 0..n {
            black_box(f());
        }
        let elapsed = start.elapsed().as_nanos();
        if elapsed >= 15_000_000 {
            println!("{name} {} {}", elapsed / n, hash.finish());
            break;
        }
        n *= 2;
    }
}

#[cfg(not(feature = "candidate"))]
fn table(n: usize, equality: bool, coupled: bool) -> usize {
    let size = 1usize << n;
    let test = |x: usize, w: usize| {
        if coupled {
            x == (w ^ (w >> 1))
        } else if equality {
            x == w
        } else {
            (x & w).count_ones() % 2 == 1
        }
    };
    let mut basis = [0u128; 128];
    for x in 1..size {
        let mut row = 0u128;
        for w in 1..size {
            row |= ((test(x, w) ^ test(0, w) ^ test(x, 0) ^ test(0, 0)) as u128) << w;
        }
        while row != 0 {
            let j = row.trailing_zeros() as usize;
            if basis[j] == 0 {
                basis[j] = row;
                break;
            }
            row ^= basis[j];
        }
    }
    basis.iter().filter(|&&r| r != 0).count()
}

fn main() {
    for count in [8, 1024] {
        let expr = Expr::Add(
            (0..1024)
                .map(|i| Expr::sym(&format!("x{}", i % count)))
                .collect(),
        );
        measure(
            &format!("symbols-{count}"),
            || black_box(&expr).free_symbols(),
            |v| format!("{v:?}"),
        );
    }
    for (n, k) in [(4, 4), (32, 2), (64, 2)] {
        let names: Vec<_> = (0..n).map(|i| Expr::sym(&format!("x{i}"))).collect();
        let poly = |i: usize| {
            Expr::Add(
                (0..k)
                    .map(|j: usize| Expr::pow(names[(i + j) % n].clone(), Expr::num(2)))
                    .collect(),
            )
        };
        let mut e = Engine::new();
        e.set_variable(
            "vars",
            Value::Vector(names.iter().cloned().map(Value::Symbolic).collect()),
        );
        e.set_variable(
            "fs",
            Value::Vector((0..n).map(|i| Value::Symbolic(poly(i))).collect()),
        );
        e.set_variable("f", Value::Symbolic(poly(0)));
        for (op, src) in [("jac", "jacobian(fs,vars)"), ("hess", "hessian(f,vars)")] {
            measure(
                &format!("{op}-{n}"),
                || e.eval(black_box(src)).unwrap(),
                |v| format!("{v:?}"),
            );
        }
    }
    for n in [3usize, 5, 7] {
        #[cfg(feature = "candidate")]
        let names: Vec<_> = (0..2 * n).map(|i| format!("a{i}")).collect();
        for kind in ["dot", "eq", "product", "coupled"] {
            let equality = kind != "dot";
            let coupled = kind == "coupled";
            let name = format!("{kind}-{n}");
            #[cfg(feature = "candidate")]
            let run = {
                use lovelace_symbolics::{RelOp, interaction};
                let labels: Vec<_> = names.iter().map(String::as_str).collect();
                let pairs: Vec<_> = (0..n)
                    .map(|i| {
                        let (a, b) = (Expr::sym(labels[i]), Expr::sym(labels[n + i]));
                        let b = if coupled && i + 1 < n {
                            Expr::Add(vec![b, Expr::sym(labels[n + i + 1])])
                        } else {
                            b
                        };
                        if equality {
                            Expr::Rel(RelOp::Eq, Box::new(a), Box::new(b))
                        } else {
                            Expr::Mul(vec![a, b])
                        }
                    })
                    .collect();
                let tests = if kind == "product" {
                    vec![Expr::Mul(pairs)]
                } else if equality {
                    pairs
                } else {
                    vec![Expr::Add(pairs)]
                };
                move || {
                    interaction::analyze(black_box(&tests), &labels[..n], &labels[n..])
                        .unwrap()
                        .rank
                }
            };
            #[cfg(not(feature = "candidate"))]
            let run = || table(black_box(n), black_box(equality), black_box(coupled));
            measure(&name, run, |rank| {
                assert_eq!(rank, if equality { (1 << n) - 2 } else { n });
                rank.to_string()
            });
        }
    }
}
