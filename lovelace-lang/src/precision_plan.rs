//! Demand-driven evaluation at the consumer boundary. No engine settings are
//! changed. None always means retry through the ordinary interpreter.
use crate::{Engine, Expr, Value, syntax::BinOp};
use lovelace_nat::Nat;
use lovelace_real::Real;
use lovelace_symbolics::cancel;

fn unsigned(engine: &Engine, e: &Expr) -> Option<u64> {
    match e {
        Expr::Number(s) => s.parse().ok(),
        Expr::Var(name, _) => match engine.lookup(name)? {
            Value::Natural(n) => n.to_u64(),
            Value::Integer(i) if !i.is_negative() => i.magnitude().to_u64(),
            _ => None,
        },
        _ => None,
    }
}

// For a denominator coprime to 10, multiplying by 10 permutes remainders.
// A repeat must return to the initial state. The eager divider tests the
// precision limit *before* repetition, so closing exactly at the cap is a cut.
// Restrict the proof to machine words and budgets beyond any leading zero run.
fn ratio(engine: &Engine, a: &Expr, b: &Expr) -> Option<(u64, u64, bool)> {
    let (a, b) = (unsigned(engine, a)?, unsigned(engine, b)?);
    let cap = engine.precision();
    if b % 2 == 0 || b % 5 == 0 || !(20..=100_000).contains(&cap) {
        return None;
    }
    let first = a % b;
    if first == 0 {
        return None;
    }
    let mut r = first;
    for step in 1..cap {
        if step % 256 == 0 && cancel::check() {
            return None;
        }
        r = ((u128::from(r) * 10) % u128::from(b)) as u64;
        if r == first {
            return Some((a, b, true));
        }
    }
    Some((a, b, false))
}

/// Extract a pure integer argument without executing code or moving a
/// diagnostic ahead of the expression it belongs to.
fn signed(engine: &Engine, e: &Expr) -> Option<Value> {
    if let Expr::Neg(inner) = e {
        let n = Nat::from_u64(unsigned(engine, inner)?);
        return Some(Value::Integer(lovelace_int::Int::from_nat(n).negate()));
    }
    Some(Value::Natural(Nat::from_u64(unsigned(engine, e)?)))
}

pub(super) fn arguments(engine: &Engine, name: &str, args: &[Expr]) -> Option<Vec<Value>> {
    if engine.funcs.contains_key(name) || engine.progress_sink.is_some() || cancel::check() {
        return None;
    }
    match (name, args) {
        ("evalf", [body, count]) => {
            let digits = unsigned(engine, count)?;
            if !(1..=1000).contains(&digits) {
                return None;
            }
            let value = prefix(engine, body, digits as usize)?;
            Some(vec![
                Value::Real(value),
                Value::Natural(Nat::from_u64(digits)),
            ])
        }
        ("digit", [Expr::Binary(BinOp::Div, a, b), position])
        | ("digits", [Expr::Binary(BinOp::Div, a, b), position, _]) => {
            let position = signed(engine, position)?;
            let (a, b, true) = ratio(engine, a, b)? else {
                return None;
            };
            let mut values = vec![Value::Natural(Nat::from_u64(a)), position];
            if let Some(count) = args.get(2) {
                values.push(signed(engine, count)?);
            }
            values.push(Value::Natural(Nat::from_u64(b)));
            Some(values)
        }
        _ => None,
    }
}

// The program stores unevaluated kernels. Only after the whole expression
// passes the purity check may a kernel be run. Evaluation uses a value stack.
enum Op {
    Constant(Real),
    Root(u64),
    Scale(Real),
    Quotient(u64, u64),
    Neg,
    Binary(BinOp),
}

fn compile(engine: &Engine, e: &Expr, ops: &mut Vec<Op>, depth: usize) -> Option<()> {
    if depth > 32 || ops.len() >= 64 || cancel::check() {
        return None;
    }
    let op = match e {
        Expr::Number(s) if s.len() <= 128 => Op::Constant(Real::from_str(s)?),
        Expr::Var(name, _) => {
            let value = engine.lookup(name)?;
            match value {
                Value::Natural(_) | Value::Integer(_) => {
                    Op::Constant(crate::builtins::as_real(value)?)
                }
                Value::Real(r) if r.is_exact() && r.period_length() == 0 => Op::Constant(r.clone()),
                _ => return None,
            }
        }
        Expr::Neg(a) => {
            compile(engine, a, ops, depth + 1)?;
            Op::Neg
        }
        Expr::Plus(a) => return compile(engine, a, ops, depth + 1),
        Expr::Call(name, args, _) if name == "sqrt" && !engine.funcs.contains_key(name) => {
            let [arg] = args.as_slice() else {
                return None;
            };
            Op::Root(unsigned(engine, arg)?)
        }
        Expr::Binary(BinOp::Div, a, b) => {
            // A terminating reciprocal can scale any finite interval exactly.
            // Keep all other divisions inside the ordinary precision contract.
            let d = unsigned(engine, b)?;
            if d == 0 {
                return None;
            }
            let mut factor = d;
            while factor % 2 == 0 {
                factor /= 2;
            }
            while factor % 5 == 0 {
                factor /= 5;
            }
            if factor == 1 {
                compile(engine, a, ops, depth + 1)?;
                Op::Scale(Real::from_fraction(
                    &Nat::from_u64(1),
                    &Nat::from_u64(d),
                    1,
                )?)
            } else {
                let (a, b, false) = ratio(engine, a, b)? else {
                    return None;
                };
                Op::Quotient(a, b)
            }
        }
        Expr::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), left, right) => {
            compile(engine, left, ops, depth + 1)?;
            compile(engine, right, ops, depth + 1)?;
            Op::Binary(*op)
        }
        _ => return None,
    };
    if ops.len() >= 64 {
        return None;
    }
    ops.push(op);
    Some(())
}

// Bounds enclose the value the *ambient-precision* engine would store.
// All endpoints are finite decimals, so +, - and * are exact on their
// magnitudes. Inexact provenance propagates independently through Real.
#[derive(Clone)]
struct Bounds {
    lo: Real,
    hi: Real,
}
impl Bounds {
    fn point(value: Real) -> Self {
        Self {
            lo: value.clone(),
            hi: value,
        }
    }

    fn prefix(lo: Real, step: &Real) -> Self {
        if lo.is_exact() {
            Self::point(lo)
        } else {
            Self {
                hi: lo.add(step),
                lo,
            }
        }
    }

    fn combine(self, b: Self, op: BinOp) -> Self {
        match op {
            BinOp::Add => Self {
                lo: self.lo.add(&b.lo),
                hi: self.hi.add(&b.hi),
            },
            BinOp::Sub => Self {
                lo: self.lo.sub(&b.hi),
                hi: self.hi.sub(&b.lo),
            },
            BinOp::Mul => {
                let corners = [
                    self.lo.mul(&b.lo),
                    self.lo.mul(&b.hi),
                    self.hi.mul(&b.lo),
                    self.hi.mul(&b.hi),
                ];
                Self {
                    lo: corners.iter().min().unwrap().clone(),
                    hi: corners.into_iter().max().unwrap(),
                }
            }
            _ => unreachable!("compiler emits only finite arithmetic"),
        }
    }
}

fn root(n: u64, work: usize) -> Real {
    Real::from_int(&lovelace_int::Int::from_nat(Nat::from_u64(n))).sqrt(work)
}

fn evaluate(ops: &[Op], work: usize) -> Option<Bounds> {
    let step = Real::from_str(&format!("0.{}1", "0".repeat(work - 1)))?;
    let mut stack = Vec::<Bounds>::new();
    let mut roots = std::collections::BTreeMap::new();
    for op in ops {
        if cancel::check() {
            return None;
        }
        let next = match op {
            Op::Constant(r) => Bounds::point(r.clone()),
            Op::Root(n) => roots
                .entry(*n)
                .or_insert_with(|| Bounds::prefix(root(*n, work), &step))
                .clone(),
            Op::Scale(scale) => {
                let x = stack.pop()?;
                Bounds {
                    lo: x.lo.mul(scale),
                    hi: x.hi.mul(scale),
                }
            }
            Op::Quotient(a, b) => {
                // The full-precision division is known to truncate. Only
                // materialize the requested prefix, never its cycle table.
                let den = Nat::from_u64(*b);
                let mut text = format!("{}.", a / b);
                for digit in Nat::from_u64(*a).fractional_digits(&den, 0)?.take(work) {
                    text.push(char::from(b'0' + digit));
                }
                Bounds::prefix(Real::from_str(&text)?.mark_inexact(), &step)
            }
            Op::Neg => {
                let x = stack.pop()?;
                Bounds {
                    lo: x.hi.neg(),
                    hi: x.lo.neg(),
                }
            }
            Op::Binary(op) => {
                let b = stack.pop()?;
                stack.pop()?.combine(b, *op)
            }
        };
        stack.push(next);
    }
    stack.pop()
}

// Avoid materializing constants for calls with no deferrable operation.
fn has_kernel(expr: &Expr, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match expr {
        Expr::Call(name, _, _) => name == "sqrt",
        Expr::Binary(BinOp::Div, _, _) => true,
        Expr::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul, a, b) => {
            has_kernel(a, depth + 1) || has_kernel(b, depth + 1)
        }
        Expr::Neg(a) | Expr::Plus(a) => has_kernel(a, depth + 1),
        _ => false,
    }
}

fn prefix(engine: &Engine, body: &Expr, digits: usize) -> Option<Real> {
    let mut work = digits + 8;
    let limit = engine.precision() / 2;
    if work > limit {
        return None;
    }
    if !has_kernel(body, 0) {
        return None;
    }
    let mut ops = Vec::new();
    compile(engine, body, &mut ops, 0)?;
    if !ops
        .iter()
        .any(|op| matches!(op, Op::Root(_) | Op::Quotient(..)))
    {
        return None;
    }
    // For a bare nonnegative root or ratio, truncation commutes with
    // shortening a prefix. An integer radicand has an exact decimal root
    // only if its root is an integer, so provenance is stable too.
    if let [Op::Root(n)] = ops.as_slice() {
        return Some(root(*n, digits));
    }
    // Squaring the same irrational root approaches an integer from below.
    // Independent closed bounds straddle that integer at every refinement.
    if let [Op::Root(a), Op::Root(b), Op::Binary(BinOp::Mul)] = ops.as_slice() {
        if a == b {
            return None;
        }
    }
    if ops.len() == 1 {
        return Some(evaluate(&ops, digits)?.lo);
    }
    for _ in 0..3 {
        let bounds = evaluate(&ops, work)?;
        if bounds.lo.to_decimal_fixed(digits) == bounds.hi.to_decimal_fixed(digits) {
            return Some(bounds.lo);
        }
        work *= 2;
        if work > limit {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::{Parser, tokenize};

    fn planned(engine: &Engine, source: &str) -> bool {
        let expr = Parser::new(tokenize(source).unwrap())
            .single_expression()
            .unwrap();
        let Expr::Call(name, args, _) = expr else {
            panic!("expected call")
        };
        arguments(engine, &name, &args).is_some()
    }

    #[test]
    fn consumer_drives_work_and_ambiguous_prefix_falls_back() {
        let e = Engine::new();
        assert!(planned(&e, "evalf(sqrt(2),8)"));
        assert!(planned(&e, "evalf((sqrt(2)+sqrt(3))*sqrt(2)-5,16)"));
        assert!(planned(&e, "evalf(1000000000000*sqrt(2),12)"));
        assert!(planned(&e, "evalf(1/10007,12)"));
        assert!(planned(&e, "evalf((sqrt(2)+sqrt(3))/2,12)"));
        assert!(planned(&e, "digits(1/97,-1000,12)"));
        for script in [
            "evalf(sqrt(2)*sqrt(2),12)",
            "evalf(sqrt(2),1001)",
            "evalf(sqrt(2),800)",
            "evalf(sqrt(-1),5)",
            "evalf(sqrt(2)+missing,6)",
            "evalf(1/0,5)",
            "evalf(1/7,5)",
            "digit(1/10007,-1)",
        ] {
            assert!(!planned(&e, script), "{script}");
        }
    }

    #[test]
    fn same_payload_as_eager_including_sign_scale_and_provenance() {
        let mut fast = Engine::new();
        let mut eager = Engine::new();
        // An active observer keeps the ordinary interpreter and its progress events.
        eager.set_progress_sink(Some(std::sync::Arc::new(|_, _| {})));
        for precision in [30, 96, 97, 160] {
            fast.set_precision(precision);
            eager.set_precision(precision);
            for body in [
                "sqrt(2)",
                "sqrt(0)",
                "(sqrt(2)+sqrt(3))/2",
                "sqrt(2)/125",
                "sqrt(2)/3",
                "(sqrt(2)+sqrt(2))*3",
                "sqrt(121)",
                "sqrt(18446744073709551615)",
                "1/97",
                "1/10007",
                "123456/10007",
                "sqrt(2)*sqrt(2)",
                "sqrt(2)-sqrt(2)",
                "sqrt(2)*0",
                "-sqrt(2)+1.25",
                "1/10007-sqrt(5)",
                "(sqrt(7)-3)*(sqrt(3)-5)",
                "1000000000000*sqrt(2)",
                "-sqrt(3)*sqrt(2)+4",
                "sqrt(3)-1.7320508075688772935274463415",
            ] {
                for digits in [1, 6, 19] {
                    let source = format!("evalf({body},{digits})");
                    let a = fast.eval(&source).unwrap();
                    let b = eager.eval(&source).unwrap();
                    assert_eq!(
                        fast.format_typed(&a),
                        eager.format_typed(&b),
                        "{source} at {precision}"
                    );
                    if let (Value::Real(x), Value::Real(y)) = (&a, &b) {
                        assert_eq!(x, y, "{source}");
                        assert_eq!(x.is_exact(), y.is_exact(), "{source}");
                        assert_eq!(x.period_length(), y.period_length(), "{source}");
                    }
                }
            }
        }
    }

    #[test]
    fn lexical_values_side_effects_shadowing_and_errors() {
        let mut e = Engine::new();
        e.set_precision(100);
        e.eval("x=2; places=5").unwrap();
        assert!(planned(&e, "evalf(sqrt(x),places)"));
        assert_eq!(
            e.eval("evalf(sqrt(x),places)").unwrap().display(),
            "1.41421"
        );
        assert_eq!(e.eval("x=9; evalf(sqrt(x),places)").unwrap().display(), "3");
        assert_eq!(
            e.eval("x=0; evalf(sqrt(x=x+1),4); x").unwrap().display(),
            "1"
        );
        assert_eq!(e.eval("evalf(1/0,0)").unwrap_err().code, "DivisionByZero");
        assert_eq!(e.precision(), 100);
        e.eval("func sqrt(x)=42").unwrap();
        assert_eq!(e.eval("evalf(sqrt(2),5)").unwrap().display(), "42");
        e.eval("func evalf(x,y)=77").unwrap();
        assert_eq!(e.eval("evalf(1/10007,5)").unwrap().display(), "77");
    }

    #[test]
    fn digit_access_respects_period_boundary() {
        let mut e = Engine::new();
        e.set_precision(96);
        assert!(e.eval("digits(1/97,-1,6)").is_err());
        e.set_precision(97);
        assert_eq!(e.eval("digits(1/97,-1,6)").unwrap().display(), "010309");
        assert_eq!(e.eval("digit(1/97,-1000000)").unwrap().display(), "5");
        e.eval("func digit(x,p)=43").unwrap();
        assert_eq!(e.eval("digit(1/97,-1)").unwrap().display(), "43");
    }
}
