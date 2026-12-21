//! Compare Engine calls and a separate direct API workload across three revisions.
use lovelace_lang::{Engine, Value};
use lovelace_symbolics::Expr;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

fn setup() -> Engine {
    let mut e = Engine::new();
    e.eval(r#"x=symbol("x");y=symbol("y");z=symbol("z");f=(x+y+z)^4;g=sin(f)+cos(f)+exp(f);h=(y+z)^4+x^3;vars=[x,y,z];fs=[g,g,g]"#).unwrap();
    e
}

// Debug includes the lazy binary and decimal caches of Nat. Populate both
// before comparing the exact tree, including child order and array shape.
// This touches only sampled results, outside the timed region.
fn normalize(e: &Expr) {
    let rational = |r: &lovelace_symbolics::Rat| {
        for n in [r.numerator().magnitude(), r.denominator()] {
            let _ = n.limb_count();
            let _ = n.to_decimal();
        }
    };
    match e {
        Expr::Num(r) => rational(r),
        Expr::Complex(a, b) => {
            rational(a);
            rational(b);
        }
        Expr::Fun(_, args) | Expr::Add(args) | Expr::Mul(args) => args.iter().for_each(normalize),
        Expr::Pow(a, b) | Expr::Div(a, b) | Expr::Rel(_, a, b) => {
            normalize(a);
            normalize(b);
        }
        Expr::Sym(_) | Expr::Real(_) => {}
    }
}

fn signature(v: &Value, hash: &mut DefaultHasher) {
    match v {
        Value::Symbolic(e) => normalize(e),
        Value::Array(a) => a.iter().for_each(|v| signature(v, hash)),
        _ => {}
    }
    format!("{v:?}").hash(hash);
    v.typed().hash(hash);
}

fn main() {
    for (name, source) in [
        ("diff-expanded", "diff(expand(f),x)"),
        ("diff-shared", "diff(expand(g),x)"),
        ("subs-shared", "subs(expand(g),x,y)"),
        ("changing-shared", "subs(expand(g),x,k)"),
        ("evaluate-expanded", "subs(expand(u),x,k)"),
        ("evaluate-even", "subs(expand(u),x,k)"),
        ("evaluate-derivative", "subs(diff(u,x),x,k)"),
        ("second-derivative", "diff(diff(g,x),y)"),
        ("warm-diff", "diff(g,x)"),
        ("warm-expand", "expand(f)"),
        ("shared-expansion", "expand(g)"),
        ("mixed-stream", "diff(g,x)"),
        ("warm-subs", "subs(g,x,2)"),
        ("warm-jacobian", "jacobian(fs,vars)"),
        ("unrelated", "diff(g,x)"),
        ("changing-replacement", "subs(h,x,k)"),
        ("large-independent", "subs(p,t,k)"),
        ("changing-input", "diff(g+x*k,x)"),
        ("unique-diff", "diff((x+k)^3,x)"),
        ("cold-cse", "diff(g,x)"),
        ("cold-expand-cse", "expand(g)"),
        ("warm-hessian", "hessian(f,vars)"),
        ("cold-single", "diff(f,x)"),
        ("numeric", "17+25"),
    ] {
        let mut engine = setup();
        if name == "evaluate-even" {
            engine.eval("u=(x^2+1)^6").unwrap();
        } else if name.starts_with("evaluate-") {
            engine.eval("u=(x+1)^8").unwrap();
        }
        if name == "large-independent" {
            engine.eval(r#"t=symbol("t");p=g+t^3"#).unwrap();
        }
        let mut run = |i: usize| {
            if name == "evaluate-even" {
                let magnitude = (i / 2 + 2) as i64;
                engine.set_variable(
                    "k",
                    Value::Symbolic(Expr::num(if i % 2 == 0 { magnitude } else { -magnitude })),
                );
            }
            if name == "mixed-stream" {
                // Each new derivative competes with the recurring derivative.
                for j in 0..8 {
                    engine.set_variable("k", Value::Symbolic(Expr::num((8 * i + j + 2) as i64)));
                    black_box(engine.eval("diff((x+k)^3,x)").unwrap());
                }
            }
            if name.starts_with("cold") {
                engine = setup();
            }
            if matches!(
                name,
                "changing-shared"
                    | "evaluate-expanded"
                    | "evaluate-derivative"
                    | "unrelated"
                    | "changing-replacement"
                    | "large-independent"
                    | "changing-input"
                    | "unique-diff"
            ) {
                engine.set_variable("k", Value::Symbolic(Expr::num(i as i64 + 2)));
            }
            engine.eval(black_box(source)).unwrap()
        };
        measure(name, &mut run);
    }
    for name in [
        "api-one",
        "api-both",
        "api-alternating",
        "api-blocks",
        "api-repeat",
        "api-short",
        "api-heavy-only",
    ] {
        direct(name);
    }
}

// All versions start with the same expanded polynomial. Vary one input
// or both. Keep the input range independent of the adaptive batch size.
fn direct(name: &str) {
    use lovelace_symbolics::Rat;
    let f = Expr::add(
        Expr::sym("x"),
        Expr::pow(Expr::add(Expr::sym("y"), Expr::num(1)), Expr::num(8)),
    );
    #[cfg(not(feature = "candidate"))]
    let tree = lovelace_symbolics::expand(&f);
    #[cfg(feature = "candidate")]
    let graph = {
        let mut cache = lovelace_symbolics::cache::SymbolicCache::default();
        for _ in 0..3 {
            cache.expand(&f);
        }
        cache.expanded_graph(&f).unwrap()
    };
    #[cfg(feature = "plans")]
    let mut plan = graph.compile().unwrap();
    let mut run = |i: usize| {
        let x = Rat::from_i64(if matches!(name, "api-repeat" | "api-heavy-only") {
            2
        } else {
            (i % 1000 + 2) as i64
        });
        let dense = match name {
            "api-alternating" => i % 2 == 0,
            "api-blocks" => (i / 32) % 2 == 0,
            "api-one" | "api-repeat" => false,
            _ => true,
        };
        let y = Rat::from_i64(match name {
            "api-alternating" => ((i / 2) % 97 + 3) as i64,
            "api-blocks" if !dense => (((i / 32) * 32 - 1) % 97 + 3) as i64,
            _ if dense => (i % 97 + 3) as i64,
            _ => 7,
        });
        #[cfg(not(feature = "candidate"))]
        let value = {
            use lovelace_symbolics::substitute;
            substitute(&substitute(&tree, "x", &Expr::Num(x)), "y", &Expr::Num(y))
        };
        #[cfg(all(feature = "candidate", not(feature = "plans")))]
        let value = Expr::Num(graph.evaluate(&[("x", &x), ("y", &y)]).unwrap());
        #[cfg(feature = "plans")]
        if name == "api-short" && i % 3 == 0 {
            plan = graph.compile().unwrap();
        }
        #[cfg(feature = "plans")]
        let value = Expr::Num(plan.evaluate(&[("x", &x), ("y", &y)]).unwrap());
        Value::Symbolic(value)
    };
    measure(name, &mut run);
}

fn measure(name: &str, run: &mut impl FnMut(usize) -> Value) {
    let mut hash = DefaultHasher::new();
    for i in [0, 1, 2, 3, 8, 9, 31, 32, 33, 63, 64, 99, 0] {
        signature(&run(i), &mut hash);
    }
    let mut n = 1;
    let mut start_index = 100;
    loop {
        let start = Instant::now();
        for i in start_index..start_index + n {
            black_box(run(i));
        }
        let elapsed = start.elapsed().as_nanos();
        if elapsed >= 15_000_000 {
            println!("{name} {} {}", elapsed / n as u128, hash.finish());
            break;
        }
        start_index += n;
        n *= 2;
    }
}
