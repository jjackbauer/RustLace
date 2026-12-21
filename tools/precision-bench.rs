//! Run through bench-precision.py against a clean checkout of main.
use lovelace_lang::{Engine, Value};
use std::{hint::black_box, time::Instant};

fn main() {
    for (case, precision, source) in [
        ("sqrt-8", 1000, "evalf(sqrt(2),8)"),
        ("sqrt-80", 1000, "evalf(sqrt(2),80)"),
        ("sqrt-800", 1000, "evalf(sqrt(2),800)"),
        ("short-budget", 30, "evalf(sqrt(2),12)"),
        ("composite", 1000, "evalf((sqrt(2)+sqrt(3))*sqrt(2)-5,16)"),
        ("mean", 1000, "evalf((sqrt(2)+sqrt(3))/2,12)"),
        ("repeat", 1000, "evalf(sqrt(2)+sqrt(2)+sqrt(2),12)"),
        ("refine", 1000, "evalf(1000000000000*sqrt(2),12)"),
        ("boundary", 1000, "evalf(sqrt(2)*sqrt(2),12)"),
        ("perfect", 1000, "evalf(sqrt(144),12)"),
        ("ratio", 1000, "evalf(1/10007,12)"),
        ("ratio-mix", 1000, "evalf(2/10007+sqrt(5),12)"),
        ("recurring", 1000, "evalf(1/7,12)"),
        ("control", 1000, "evalf(17+25,12)"),
        ("unwrapped", 1000, "sqrt(2)"),
    ] {
        let mut e = Engine::new();
        e.set_precision(precision);
        let value = e.eval(source).unwrap();
        let exact = match &value {
            Value::Real(r) | Value::RealClamped(r, _, _) => format!(
                "{}:{}:{}",
                r.is_exact(),
                r.period_start(),
                r.period_length()
            ),
            Value::Integer(_) | Value::Natural(_) => "integer".into(),
            _ => panic!("unexpected result"),
        };
        let signature = format!("{} {exact}", e.format_typed(&value));
        let mut n = 1u128;
        loop {
            let start = Instant::now();
            for _ in 0..n {
                black_box(e.eval(black_box(source)).unwrap());
            }
            let elapsed = start.elapsed().as_nanos();
            if elapsed >= 15_000_000 {
                println!("{case} {} {signature}", elapsed / n);
                break;
            }
            n *= 2;
        }
    }
}
