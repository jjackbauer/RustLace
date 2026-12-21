//! Build both revisions with tools/bench-selective.py.
use lovelace_nat::Nat;
#[cfg(feature = "candidate")]
use lovelace_nat::{PreparedDivisor, QuotientDigitPlan};
use lovelace_real::Real;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

fn measure<T: Hash>(name: &str, mut f: impl FnMut() -> T) {
    let mut h = DefaultHasher::new();
    f().hash(&mut h);
    let mut n = 1;
    loop {
        let t = Instant::now();
        for _ in 0..n {
            black_box(f());
        }
        let elapsed = t.elapsed().as_nanos();
        if elapsed >= 15_000_000 {
            println!("{name} {} {:016x}", elapsed / n, h.finish());
            break;
        }
        n *= 2;
    }
}

fn main() {
    let one = Nat::from_u64(1);
    for (d, limit) in [(7, 30), (97, 96), (97, 97), (10007, 5000), (10007, 10007)] {
        let den = Nat::from_u64(d);
        measure(&format!("period-{d}-{limit}"), || {
            let r = Real::from_fraction(black_box(&one), &den, limit).unwrap();
            (
                r.to_string(),
                r.period_start(),
                r.period_length(),
                r.is_exact(),
            )
        });
    }
    let den = Nat::from_u64(10007);
    for offset in [10, 1000, 100000] {
        measure(&format!("window-{offset}"), || {
            let a = black_box(&one);
            #[cfg(feature = "candidate")]
            {
                a.fractional_digits(&den, offset as u64)
                    .unwrap()
                    .take(16)
                    .map(|d| char::from(d + b'0'))
                    .collect::<String>()
            }
            #[cfg(not(feature = "candidate"))]
            {
                // Use scaled integers without expanding the preceding period.
                let rem = a.mul_pow10(offset).div_rem(&den).unwrap().1;
                let q = rem.mul_pow10(16).div_rem(&den).unwrap().0;
                format!("{:0>16}", q.to_decimal())
            }
        });
    }
    for size in [100, 1000, 3000] {
        let d = Nat::from_decimal(&"73159".repeat(size / 5)).unwrap();
        let a = Nat::from_decimal(&"92653".repeat(2 * size / 5)).unwrap();
        let _ = (a.limb_count(), d.limb_count());
        #[cfg(feature = "candidate")]
        let prepared = PreparedDivisor::new(&d, a.limb_count()).unwrap();
        for cold in [false, true] {
            measure(
                &format!("divide-{size}-{}", if cold { "cold" } else { "warm" }),
                || {
                    let v = black_box(&a);
                    #[cfg(feature = "candidate")]
                    {
                        if cold {
                            PreparedDivisor::new(&d, v.limb_count()).unwrap().div_rem(v)
                        } else {
                            prepared.div_rem(v)
                        }
                    }
                    #[cfg(not(feature = "candidate"))]
                    {
                        v.div_rem(&d).unwrap()
                    }
                },
            );
        }
    }
    for divisor in [125, 99] {
        let text = "84721".repeat(200);
        let a = Nat::from_decimal(&text).unwrap();
        let _ = (a.limb_count(), a.as_decimal_str());
        let d = Nat::from_u64(divisor);
        #[cfg(feature = "candidate")]
        let plan = QuotientDigitPlan::new(10, text.len(), &d, 1).unwrap();
        for automatic in [false, true] {
            measure(
                &format!("tens-{divisor}-{}", if automatic { "auto" } else { "plan" }),
                || {
                    #[cfg(feature = "candidate")]
                    {
                        if automatic {
                            return u64::from(black_box(&a).quotient_digit(&d, 1).unwrap());
                        }
                        let digits = black_box(text.as_bytes());
                        plan.evaluate(|i| Some((digits[digits.len() - 1 - i] - b'0') as u64))
                            .unwrap()
                    }
                    #[cfg(not(feature = "candidate"))]
                    {
                        black_box(&a)
                            .div_rem(&d)
                            .unwrap()
                            .0
                            .div_rem(&Nat::from_u64(100))
                            .unwrap()
                            .1
                            .to_u64()
                            .unwrap()
                            / 10
                    }
                },
            );
        }
    }
}
