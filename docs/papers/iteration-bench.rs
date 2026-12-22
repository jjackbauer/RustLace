//! Working paper 3, Figure 1. Same named API at every revision.
use lovelace_symbolics::{Expr, Rat, cache::SymbolicCache};
use std::{hint::black_box, time::Instant};

fn main() {
    let names: [String; 64] = std::array::from_fn(|i| format!("p{i:02}"));
    let expr = Expr::Mul(names.iter().map(|s| Expr::sym(s)).collect());
    let mut cache = SymbolicCache::default();
    for _ in 0..3 {
        cache.expand(&expr);
    }
    let graph = cache.expanded_graph(&expr).unwrap();
    let fixed: [Rat; 64] = std::array::from_fn(|i| Rat::from_i64(i as i64 + 2));
    let fractions: Vec<_> = (2..99)
        .map(|i| Rat::from_i64(-i).div(&Rat::from_i64(i + 1)).unwrap())
        .collect();
    for drift in [false, true] {
        let mut plan = graph.compile().unwrap();
        let mut call = |i: usize, verify: bool| {
            let value = Rat::from_i64((i % 97 + 13) as i64);
            let args: [(&str, &Rat); 64] = std::array::from_fn(|j| {
                let v = if drift {
                    &fractions[((i + 64 - j) / 64) % 97]
                } else if j == 0 {
                    &value
                } else {
                    &fixed[j]
                };
                (names[j].as_str(), v)
            });
            let result = plan.evaluate(black_box(&args)).unwrap();
            if verify {
                assert_eq!(result, graph.evaluate(&args).unwrap());
            }
            black_box(result);
        };
        for i in 0..128 {
            call(i, true);
        }
        let start = Instant::now();
        for i in 128..4224 {
            call(i, false);
        }
        println!("{}", start.elapsed().as_nanos() / 4096);
    }
}
