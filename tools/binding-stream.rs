//! Short streams include plan compilation and the first complete binding.
use lovelace_symbolics::{Expr, Rat, cache::SymbolicCache};
use std::{hint::black_box, time::Instant};

fn main() {
    for n in [10, 64] {
        let labels: Vec<_> = (0..n).map(|i| format!("p{i:02}")).collect();
        let f = Expr::Mul(labels.iter().map(|s| Expr::sym(s)).collect());
        let mut cache = SymbolicCache::default();
        for _ in 0..3 {
            cache.expand(&f);
        }
        let graph = cache.expanded_graph(&f).unwrap();
        let one = Rat::one();
        let values: Vec<_> = (2..34).map(Rat::from_i64).collect();
        let mut args: Vec<_> = labels.iter().map(|s| (s.as_str(), &one)).collect();
        for calls in [1usize, 2, 4, 8, 32] {
            for sparse in [false, true] {
                let mut stream = || {
                    let mut plan = graph.compile().unwrap();
                    #[cfg(bindings)]
                    let index = sparse.then(|| plan.input_index("p00").unwrap());
                    for (i, value) in values[..calls].iter().enumerate() {
                        #[cfg(bindings)]
                        if let Some(j) = index.filter(|_| i > 0) {
                            black_box(plan.evaluate_changes(&[(j, value)]).unwrap());
                            continue;
                        }
                        let _ = i;
                        args[0].1 = value;
                        black_box(plan.evaluate(&args).unwrap());
                    }
                };
                let mut count = 1u64;
                loop {
                    let start = Instant::now();
                    for _ in 0..count {
                        stream();
                    }
                    let ns = start.elapsed().as_nanos();
                    if ns >= 8_000_000 {
                        println!("{n} {calls} {sparse} {}", ns / count as u128);
                        break;
                    }
                    count *= 2;
                }
            }
        }
    }
}
