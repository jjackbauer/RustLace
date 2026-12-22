//! Shared benchmark. Compile against each checkout using selection.py.
use lovelace_symbolics::{Expr, Rat};
use std::{hint::black_box, time::Instant};

fn expr(d: i64, w: usize) -> Expr {
    let x = Expr::sym("x");
    let mut terms = vec![
        Expr::Pow(Box::new(x.clone()), Box::new(Expr::num(d))),
        x,
        Expr::num(1),
    ];
    #[cfg(mainline)]
    if w > 1 {
        terms.push(Expr::num((w - 1) as i64));
    }
    #[cfg(not(mainline))]
    for j in 1..w {
        terms.push(Expr::sym(&format!("z{j:02}")))
    }
    Expr::Add(terms)
}
#[cfg(mainline)]
type Input = Expr;
#[cfg(mainline)]
fn prepare(e: Expr) -> Input {
    e
}
#[cfg(not(mainline))]
type Input = lovelace_symbolics::cache::Graph;
#[cfg(not(mainline))]
fn prepare(e: Expr) -> Input {
    let mut c = lovelace_symbolics::cache::SymbolicCache::default();
    for _ in 0..3 {
        c.expand(&e);
    }
    c.expanded_graph(&e).unwrap()
}
struct Case {
    top: Input,
    bottom: Option<Input>,
    step: Rat,
    n: usize,
    #[cfg(not(mainline))]
    width: usize,
}
impl Case {
    #[cfg(mainline)]
    fn run(&self, mode: &str, mut emit: impl FnMut(Rat)) {
        use lovelace_symbolics::{eval_at, poly_coeffs};
        let prepare = |p: &Expr| (mode == "horner").then(|| poly_coeffs(p, "x").unwrap());
        let a = prepare(&self.top);
        let b = self.bottom.as_ref().and_then(prepare);
        let point = |p: &Expr, c: &Option<Vec<Rat>>, x: &Rat| match c {
            Some(c) => c.iter().rev().fold(Rat::zero(), |acc, t| acc.mul(x).add(t)),
            None => eval_at(p, "x", x).unwrap(),
        };
        let mut x = Rat::zero();
        for i in 0..self.n {
            let mut y = point(&self.top, &a, &x);
            if let Some(q) = &self.bottom {
                y = y.div(&point(q, &b, &x)).unwrap()
            }
            emit(y);
            if i + 1 < self.n {
                x = x.add(&self.step)
            }
        }
    }
    #[cfg(not(mainline))]
    fn run(&self, mode: &str, mut emit: impl FnMut(Rat)) {
        let p = self.top.compile().unwrap();
        let q = self.bottom.as_ref().map(|g| g.compile().unwrap());
        let zero = Rat::zero();
        let one = Rat::one();
        let single = [(&zero, &self.step)];
        let many;
        let axes: &[(&Rat, &Rat)] = if self.width == 1 {
            &single
        } else {
            many = p
                .input_names()
                .map(|s| if s == "x" { single[0] } else { (&one, &zero) })
                .collect::<Vec<_>>();
            &many
        };
        #[cfg(phase29)]
        {
            let (mut a, mut b) = match q {
                Some(q) if mode == "adaptive" => {
                    let (a, b) = p.adaptive_quotient(axes, q, &single, self.n).unwrap();
                    (a, Some(b))
                }
                _ => (
                    p.adaptive_grid(axes, self.n).unwrap(),
                    q.map(|q| q.adaptive_grid(&single, self.n).unwrap()),
                ),
            };
            for _ in 0..self.n {
                emit(if let Some(b) = &mut b {
                    a.next_quotient(b).unwrap().unwrap()
                } else {
                    a.next_value().unwrap()
                });
            }
        }
        #[cfg(not(phase29))]
        if mode == "lifted" {
            let mut a = p.lift_grid(axes).unwrap();
            let mut b = q.map(|q| q.lift_grid(&single).unwrap());
            for _ in 0..self.n {
                emit(if let Some(b) = &mut b {
                    a.next_quotient(b).unwrap().unwrap()
                } else {
                    a.next_value().unwrap()
                });
            }
        } else {
            let mut p = p;
            let mut q = q;
            let j = if self.width == 1 {
                0
            } else {
                p.input_index("x").unwrap()
            };
            let mut x = Rat::zero();
            for i in 0..self.n {
                let mut y = if self.width == 1 {
                    p.evaluate_ordered(&[&x])
                } else if i > 0 && mode == "sparse" {
                    p.evaluate_changes(&[(j, &x)])
                } else {
                    let mut all = vec![&one; self.width];
                    all[j] = &x;
                    p.evaluate_ordered(&all)
                }
                .unwrap();
                if let Some(q) = &mut q {
                    y = y.div(&q.evaluate_ordered(&[&x]).unwrap()).unwrap()
                }
                emit(y);
                if i + 1 < self.n {
                    x = x.add(&self.step)
                }
            }
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let [d, b, q, w, n]: [usize; 5] = std::array::from_fn(|i| args[i + 2].parse().unwrap());
    let c = Case {
        top: prepare(expr(d as i64, w)),
        bottom: (q != 0).then(|| prepare(expr(q as i64, 1))),
        step: Rat::one().div(&Rat::from_i64(b as i64)).unwrap(),
        n,
        #[cfg(not(mainline))]
        width: w,
    };
    if args.len() > 7 {
        c.run(&args[1], |x| println!("{x}"));
        return;
    }
    let mut count = 1u128;
    loop {
        let start = Instant::now();
        for _ in 0..count {
            c.run(&args[1], |x| {
                black_box(x);
            });
        }
        let ns = start.elapsed().as_nanos();
        if ns >= 4_000_000 {
            println!("{}", ns / count);
            break;
        }
        count *= 2;
    }
}
