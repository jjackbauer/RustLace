//! Phase 28. Run from the repository root using docs/lifting.md.
use lovelace_symbolics::{
    Expr, Rat,
    cache::{Graph, SymbolicCache},
};
use std::{hint::black_box, time::Instant};
fn graph(e: Expr) -> Graph {
    let mut cache = SymbolicCache::default();
    for _ in 0..3 {
        cache.expand(&e);
    }
    cache.expanded_graph(&e).unwrap()
}
fn poly(k: i64) -> Graph {
    let x = Expr::sym("x");
    graph(Expr::Add(vec![
        Expr::Pow(Box::new(x.clone()), Box::new(Expr::num(k))),
        x,
        Expr::num(1),
    ]))
}
fn run(
    g: &Graph,
    den: Option<&Graph>,
    step: &Rat,
    n: usize,
    lift: bool,
    mut emit: impl FnMut(Rat),
) {
    let zero = Rat::zero();
    let mut p = g.compile().unwrap();
    let mut q = den.map(|b| b.compile().unwrap());
    if lift {
        let mut a = p.lift_grid(&[(&zero, step)]).unwrap();
        let mut b = q.map(|p| p.lift_grid(&[(&zero, step)]).unwrap());
        for _ in 0..n {
            emit(match &mut b {
                Some(b) => a.next_quotient(b).unwrap().unwrap(),
                None => a.next_value().unwrap(),
            });
        }
    } else {
        let mut x = zero;
        for i in 0..n {
            let a = p.evaluate_ordered(&[&x]).unwrap();
            emit(match &mut q {
                Some(b) => a.div(&b.evaluate_ordered(&[&x]).unwrap()).unwrap(),
                None => a,
            });
            if i + 1 < n {
                x = x.add(step)
            }
        }
    }
}
fn time(mut f: impl FnMut()) -> u128 {
    let mut count = 1;
    loop {
        let t = Instant::now();
        for _ in 0..count {
            f()
        }
        let elapsed = t.elapsed().as_nanos();
        if elapsed >= 6_000_000 {
            return elapsed / count;
        }
        count *= 2;
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("quartic") {
        return quartic();
    }
    println!("degree,step_den,divisor_degree,count,scale_bits,run,ordered_ns,lifted_ns");
    for (k, b, q) in [
        (4, 3, 0),
        (8, 1, 0),
        (8, 3, 0),
        (8, 65537, 0),
        (16, 3, 0),
        (32, 3, 0),
        (8, 3, 4),
    ] {
        let g = poly(k);
        let den = (q != 0).then(|| poly(q));
        let step = Rat::one().div(&Rat::from_i64(b)).unwrap();
        let grid = g
            .compile()
            .unwrap()
            .lift_grid(&[(&Rat::zero(), &step)])
            .unwrap();
        let bits = grid.scale().bit_length();
        for n in [4, 32, 128, 512] {
            let values = |lift| {
                let mut out = Vec::new();
                run(&g, den.as_ref(), &step, n, lift, |v| out.push(v));
                out
            };
            assert_eq!(values(false), values(true));
            let measure = |lift| {
                time(|| {
                    run(&g, den.as_ref(), black_box(&step), n, lift, |v| {
                        black_box(v);
                    })
                })
            };
            for rep in 1..=9 {
                let (a, b1) = if rep % 2 == 1 {
                    (measure(false), measure(true))
                } else {
                    let t = measure(true);
                    (measure(false), t)
                };
                println!("{k},{b},{q},{n},{bits},{rep},{a},{b1}");
            }
        }
    }
}

#[allow(dead_code)]
mod foundations;
fn quartic() {
    let x = Expr::sym("x");
    let term = |c, k| {
        Expr::Mul(vec![
            Expr::num(c),
            Expr::Pow(Box::new(x.clone()), Box::new(Expr::num(k))),
        ])
    };
    let g = graph(Expr::Add(vec![
        term(3, 4),
        term(2, 3),
        term(7, 1),
        Expr::num(1),
    ]));
    let step = Rat::one().div(&Rat::from_i64(3)).unwrap();
    let grid = g
        .compile()
        .unwrap()
        .lift_grid(&[(&Rat::zero(), &step)])
        .unwrap();
    println!("samples,scale,run,horner_ns,specialized_ns,ordered_ns,lifted_ns");
    for n in [4, 16, 128, 512] {
        let mut x = Rat::zero();
        run(&g, None, &step, n, true, |v| {
            assert_eq!(v, foundations::horner(&x));
            x = x.add(&step);
        });
        assert_eq!(
            foundations::scaled(n, &step),
            foundations::grid(n, &step, false)
        );
        for rep in 0..12 {
            let mut times = [0; 4];
            for offset in 0..4 {
                let k = (rep + offset) % 4;
                times[k] = time(|| match k {
                    0 => {
                        black_box(foundations::grid(n, black_box(&step), false));
                    }
                    1 => {
                        black_box(foundations::scaled(n, black_box(&step)));
                    }
                    _ => run(&g, None, black_box(&step), n, k == 3, |v| {
                        black_box(v);
                    }),
                });
            }
            let [h, s, o, l] = times;
            println!("{n},{},{rep},{h},{s},{o},{l}", grid.scale().to_decimal());
        }
    }
}
