//! Exact updates for long products. Each input index here is an occurrence,
//! so a shared register can contribute more than once to a product.
use super::{Rat, Register, cancel, size};

#[derive(Default)]
pub(super) struct Products {
    // One excluded operand position and the product of all other factors.
    cofactors: Vec<Option<(usize, Rat)>>,
    pub(super) limbs: usize,
    pub(super) patched: usize,
    pub(super) zeros: usize,
    pub(super) recovered: bool,
}

impl Products {
    pub(super) fn allocate(&mut self) -> usize {
        self.cofactors.push(None);
        self.cofactors.len() - 1
    }

    pub(super) fn clear(&mut self) {
        self.cofactors.fill(None);
        self.limbs = 0;
    }

    pub(super) fn evaluate(
        &mut self,
        id: usize,
        args: &[usize],
        slots: &[Register],
        previous: &[Option<Rat>],
        old: &Rat,
        full: bool,
    ) -> Option<Rat> {
        let get = |pos: usize| &slots[args[pos]].value;
        // Invalidate even if the resulting product happens to be unchanged.
        let saved = self.cofactors[id].take();
        if let Some((_, c)) = &saved {
            self.limbs -= size(c);
        }
        let mut changes = 0;
        let mut pos = 0;
        let mut zero = false;
        for (k, &j) in args.iter().enumerate() {
            zero |= slots[j].value.is_zero();
            if !full && previous[j].is_some() {
                changes += 1;
                pos = k;
            }
        }
        let cached = saved.filter(|(k, _)| changes == 1 && *k == pos);
        if zero {
            // Keep a valid cofactor across a zero interval. Never multiply
            // large hidden factors merely to prepare for a future update.
            if let Some((k, c)) = cached {
                self.remember(id, k, c);
            }
            self.zeros += 1;
            return Some(Rat::zero());
        }

        // A zero exit can force a rebuild even when the next update
        // with this mask would qualify for incremental division.
        self.recovered |= !full && old.is_zero();
        if changes == 1 {
            let c = if let Some((_, c)) = cached {
                self.patched += 1;
                c
            } else if !old.is_zero() {
                self.patched += 1;
                old.div(previous[args[pos]].as_ref()?)?
            } else {
                // Last zero disappeared and no valid cofactor survived.
                // Recover it in n-2 multiplies, then multiply by the new value.
                fold((0..args.len()).filter(|&k| k != pos).map(get))?
            };
            let result = c.mul(get(pos));
            self.remember(id, pos, c);
            return Some(result);
        }
        // Estimate a division at two multiplication units. Ties rebuild.
        if changes > 0 && 3 * changes < args.len() - 1 && !old.is_zero() {
            let mut value = old.clone();
            for &j in args {
                if let Some(before) = &previous[j] {
                    if cancel::check() {
                        return None;
                    }
                    value = value.div(before)?.mul(&slots[j].value);
                }
            }
            self.patched += 1;
            return Some(value);
        }
        fold(args.iter().map(|&j| &slots[j].value))
    }

    fn remember(&mut self, id: usize, pos: usize, c: Rat) {
        self.limbs += size(&c);
        self.cofactors[id] = Some((pos, c));
    }
}

fn fold<'a>(mut values: impl Iterator<Item = &'a Rat>) -> Option<Rat> {
    let mut acc = values.next()?.clone();
    for value in values {
        if cancel::check() {
            return None;
        }
        acc = acc.mul(value);
    }
    Some(acc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Expr,
        cache::{EvaluationPlan, dag::Pool},
    };

    fn plan(names: &[&str]) -> EvaluationPlan {
        let e = Expr::Mul(names.iter().map(|s| Expr::sym(s)).collect());
        EvaluationPlan::build(&Pool::default().intern(&e)).unwrap()
    }

    #[test]
    fn cofactor_survives_only_changes_to_the_excluded_occurrence() {
        let mut p = plan(&["x", "a", "b", "c", "d"]);
        let two = Rat::from_i64(2);
        for (x, a, patched, zero) in [
            (0, 1, 0, 1),
            (2, 1, 0, 0),
            (3, 1, 1, 0),
            (0, 1, 0, 1),
            (-2, 1, 1, 0),
            (0, 1, 0, 1),
            (0, 3, 0, 1),
            (0, 0, 0, 1),
            (1, 0, 0, 1),
            (1, 4, 0, 0),
            (1, 5, 1, 0),
            (2, 5, 1, 0),
        ] {
            let got = p.evaluate(&[
                ("x", &Rat::from_i64(x)),
                ("a", &Rat::from_i64(a)),
                ("b", &two),
                ("c", &two),
                ("d", &two),
            ]);
            assert_eq!(got, Some(Rat::from_i64(x * a * 8)));
            assert_eq!(
                (p.last_patched_products(), p.last_zero_products()),
                (patched, zero)
            );
        }
    }

    #[test]
    fn repeated_edges_and_weighted_ties() {
        let mut p = plan(&["x", "x", "y", "a", "b", "c", "d", "e", "f", "g"]);
        let one = Rat::one();
        let mut check = |x, y, patched| {
            let got = p.evaluate(&[
                ("x", &Rat::from_i64(x)),
                ("y", &Rat::from_i64(y)),
                ("a", &one),
                ("b", &one),
                ("c", &one),
                ("d", &one),
                ("e", &one),
                ("f", &one),
                ("g", &one),
            ]);
            assert_eq!(got, Some(Rat::from_i64(x * x * y)));
            assert_eq!(p.last_patched_products(), patched);
        };
        check(2, 3, 0);
        check(-2, 3, 1);
        check(4, 3, 1);
        check(5, 4, 0);
        check(0, 4, 0);
        check(7, 4, 0);
        check(9, 4, 1);
    }

    #[test]
    fn product_cache_is_cleared_on_failure_and_size_limit() {
        let mut p = plan(&["x", "a", "b", "c", "d"]);
        let one = Rat::one();
        let two = Rat::from_i64(2);
        let mut args = [
            ("x", &one),
            ("a", &two),
            ("b", &two),
            ("c", &two),
            ("d", &two),
        ];
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(16)));
        args[0].1 = &two;
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(32)));
        assert!(p.products.limbs > 0);
        assert_eq!(p.evaluate(&args[..4]), None);
        assert_eq!(p.products.limbs, 0);
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(32)));
        assert!(p.last_full_pass());
        // Exercise the retention boundary without constructing a huge integer.
        p.limbs = 8192;
        args[0].1 = &one;
        assert_eq!(p.evaluate(&args), Some(Rat::from_i64(16)));
        assert_eq!(p.products.limbs, 0);
        assert!(!p.ready);
    }

    #[test]
    fn changing_nested_fractions_match_fresh_products() {
        let x = Expr::sym("x");
        let y = Expr::sym("y");
        let z = Expr::sym("z");
        let xy = Expr::Mul(vec![x.clone(), y.clone(), x.clone(), y.clone(), x.clone()]);
        let e = Expr::Add(vec![
            Expr::Mul(vec![xy.clone(), z.clone(), z.clone(), y.clone(), x.clone()]),
            xy,
            x,
            y,
            z,
        ]);
        let mut p = EvaluationPlan::build(&Pool::default().intern(&e)).unwrap();
        let fraction = |v, d| Rat::from_i64(v).div(&Rat::from_i64(d)).unwrap();
        for i in 0..512 {
            let a = fraction((i / 13) % 7 - 3, 3);
            let b = fraction((i / 5) % 5 - 2, 5);
            let c = fraction(i % 9 - 4, 7);
            let inner = a.pow_i64(3).unwrap().mul(&b.pow_i64(2).unwrap());
            let outer = inner.mul(&c).mul(&c).mul(&b).mul(&a);
            let expected = outer.add(&inner).add(&a).add(&b).add(&c);
            assert_eq!(
                p.evaluate(&[("z", &c), ("x", &a), ("y", &b)]),
                Some(expected)
            );
        }
    }
}
