//! Compare Engine calls and a separate direct API workload across revisions.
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
    for name in [
        "product-one",
        "product-two",
        "product-tie",
        "product-dense",
        "product-fraction",
        "product-zero-held",
        "product-zero-cross",
        "product-zeros",
        "product-rotate",
        "product-hidden",
        "product-rare",
        "product-wave",
        "product-pairs",
        "product-overlap",
        "product-disjoint",
        "product-shrink",
        "product-drift",
        "product-mobile32",
        "product-mobile256",
        "product-mobile1024",
        "product-mobile8192",
        "product-ratio512",
        "product-cancel512",
        "product-retained256",
        "product-retained1024",
        "product-stable1024",
    ] {
        product::<10>(name);
    }
    for name in ["binding-ordered10", "binding-sparse10"] {
        product::<10>(name);
    }
    for name in ["binding-ordered32", "binding-sparse32"] {
        product::<32>(name);
    }
    for name in ["binding-ordered64", "binding-sparse64", "binding-dense64", "binding-reverse64"] {
        product::<64>(name);
    }
    for name in ["product-drift32", "product-drift64", "product-steady64"] {
        if name == "product-drift32" {
            product::<32>(name);
        } else {
            product::<64>(name);
        }
    }
}

// Use distinct symbols so expansion cannot merge repeated factors into powers.
fn product<const N: usize>(name: &str) {
    use lovelace_symbolics::Rat;
    let labels: [String; N] = std::array::from_fn(|j| {
        if N == 10 { ((b'a' + j as u8) as char).to_string() } else { format!("p{j:02}") }
    });
    let names: [&str; N] = std::array::from_fn(|j| labels[j].as_str());
    let f = Expr::Mul(names.iter().map(|s| Expr::sym(s)).collect());
    #[cfg(not(feature = "plans"))]
    let tree = lovelace_symbolics::expand(&f);
    #[cfg(feature = "plans")]
    let mut plan = {
        let mut cache = lovelace_symbolics::cache::SymbolicCache::default();
        for _ in 0..3 {
            cache.expand(&f);
        }
        let graph = cache.expanded_graph(&f).unwrap();
        assert!(matches!(graph.expression(),Expr::Mul(ref args) if args.len()==N));
        graph.compile().unwrap()
    };
    let fixed: [Rat; N] = std::array::from_fn(|j| Rat::from_i64(j as i64 + 2));
    #[cfg(feature = "bindings")]
    if name.starts_with("binding-") && name != "binding-reverse64" {
        // Both optimized APIs use the plan's order. Charge caller work to
        // build the submitted vector, but compile the layout once per stream.
        let order: Vec<_> = plan.input_names()
            .map(|s| names.iter().position(|&t| t == s).unwrap()).collect();
        let index = plan.input_index(names[0]).unwrap();
        let initial: [&Rat; N] = std::array::from_fn(|j| &fixed[order[j]]);
        plan.evaluate_ordered(&initial).unwrap();
        let ordered = name.starts_with("binding-ordered");
        measure(name, &mut |i| {
            let value = Rat::from_i64((i % 97 + 13) as i64);
            let result = if ordered {
                let mut values = initial;
                values[index] = &value;
                plan.evaluate_ordered(&values)
            } else if name == "binding-dense64" {
                let changes: [(usize, &Rat); N] = std::array::from_fn(|j| (j, &value));
                plan.evaluate_changes(&changes)
            } else {
                plan.evaluate_changes(&[(index, &value)])
            };
            Value::Symbolic(Expr::Num(result.unwrap()))
        });
        return;
    }
    let zero = Rat::zero();
    let fractions: Vec<_> = (2..99)
        .map(|j| Rat::from_i64(-j).div(&Rat::from_i64(j + 1)).unwrap())
        .collect();
    // Keep large input construction outside timed calls. The moving value
    // leaves a different small integer behind on each lap.
    let bits = match name {
        "product-mobile32" => 32,
        "product-mobile256" | "product-retained256" => 256,
        "product-mobile1024" | "product-stable1024" | "product-retained1024" => 1024,
        "product-mobile8192" => 8192,
        "product-ratio512" | "product-cancel512" => 512,
        _ => 1,
    };
    let power = Rat::from_i64(2).pow_i64(bits).unwrap();
    let wide = power.add(&Rat::one());
    let inverse = Rat::one().div(&wide).unwrap();
    let ratio = wide.div(&power).unwrap();
    let small: Vec<_> = (13..110).map(Rat::from_i64).collect();
    let mut run = |i: usize| {
        let mut args: [(&str, &Rat); N] = std::array::from_fn(|j| (names[j], &fixed[j]));
        let value = Rat::from_i64((i % 97 + 13) as i64);
        let k = match name {
            "binding-dense64" => N,
            "product-two" => 2,
            "product-tie" => 3,
            "product-dense" => 10,
            _ => 1,
        };
        for arg in &mut args[..k] {
            arg.1 = &value;
        }
        match name {
            "product-mobile32" | "product-mobile256" | "product-mobile1024"
            | "product-mobile8192" | "product-ratio512" | "product-cancel512" => {
                let n = if name == "product-cancel512" { 9 } else { 10 };
                for (j, a) in args[..n].iter_mut().enumerate() {
                    a.1 = &small[((i + n - j) / n) % 97];
                }
                args[i % n].1 = if name == "product-ratio512" { &ratio } else { &wide };
                if n == 9 { args[9].1 = &inverse; }
            }
            "product-retained256" | "product-retained1024" => {
                // Three changes per step among five positions. No stable
                // pair of masks, and five large factors remain untouched.
                for (j, a) in args[..5].iter_mut().enumerate() {
                    a.1 = &small[((3*i + 5 - j) / 5) % 97];
                }
                for a in &mut args[5..] { a.1 = &wide; }
            }
            "product-stable1024" => args[9].1 = &wide,
            "binding-reverse64" => args.reverse(),
            "product-fraction" => args[0].1 = &fractions[i % 97],
            "product-zero-held" => args[9].1 = &zero,
            "product-zero-cross" if i % 2 == 0 => args[0].1 = &zero,
            "product-zeros" => {
                if i % 4 < 2 {
                    args[8].1 = &zero;
                }
                if (1..=2).contains(&(i % 4)) {
                    args[9].1 = &zero;
                }
            }
            "product-hidden" | "product-rare" => {
                let period = if name == "product-hidden" { 2 } else { 32 };
                if i % period != 0 {
                    args[9].1 = &zero;
                }
            }
            "product-wave" => {
                args[0].1 = &fixed[0];
                args[i % 9].1 = &value;
                if i % 16 != 0 {
                    args[9].1 = &zero;
                }
            }
            "product-overlap" | "product-disjoint" => {
                // Hold the other pair at its last value while this one changes.
                let offset = if name == "product-overlap" { 1 } else { 2 };
                let even = &fractions[(i / 2) % 97];
                let odd = &fractions[((i + 1) / 2) % 97];
                args[0].1 = even;
                args[offset + 1].1 = odd;
                if offset == 1 {
                    args[1].1 = &value;
                } else {
                    args[1].1 = even;
                    args[2].1 = odd;
                }
            }
            "product-shrink" => {
                let block = &fractions[(i / 32) % 97];
                for a in &mut args[1..4] {
                    a.1 = block;
                }
            }
            "product-drift" | "product-drift32" | "product-drift64" => {
                // Same rotating masks, but the complement drifts each lap.
                args[0].1 = &fixed[0];
                for (j, a) in args.iter_mut().enumerate() {
                    a.1 = &fractions[((i + N - j) / N) % 97];
                }
            }
            "product-pairs" => {
                args[1].1 = &fractions[i % 97];
            }
            "product-rotate" => {
                args[0].1 = &fixed[0];
                args[i % 10].1 = &value;
            }
            _ => {}
        }
        #[cfg(not(feature = "plans"))]
        let result = {
            let mut t =
                lovelace_symbolics::substitute(&tree, args[0].0, &Expr::Num(args[0].1.clone()));
            for &(s, v) in &args[1..] {
                t = lovelace_symbolics::substitute(&t, s, &Expr::Num(v.clone()));
            }
            t
        };
        #[cfg(feature = "plans")]
        let result = Expr::Num(plan.evaluate(&args).unwrap());
        Value::Symbolic(result)
    };
    measure(name, &mut run);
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
