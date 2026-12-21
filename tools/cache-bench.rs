//! Compare identical Engine calls across main, phase 9 and phase 10.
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
        if name.starts_with("evaluate-") {
            engine.eval("u=(x+1)^8").unwrap();
        }
        if name == "large-independent" {
            engine.eval(r#"t=symbol("t");p=g+t^3"#).unwrap();
        }
        let mut run = |i: usize| {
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
        let mut hash = DefaultHasher::new();
        for i in [0, 1, 2, 99, 0] {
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
}
