//! Compare identical Engine calls across main, phase 7 and phase 8.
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

fn main() {
    for (name, source) in [
        ("warm-diff", "diff(g,x)"),
        ("warm-expand", "expand(f)"),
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
        if name == "large-independent" {
            engine.eval(r#"t=symbol("t");p=g+t^3"#).unwrap();
        }
        let mut run = |i: usize| {
            if name.starts_with("cold") {
                engine = setup();
            }
            if matches!(
                name,
                "unrelated"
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
            format!("{:?}", run(i)).hash(&mut hash);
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
