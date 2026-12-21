//! Long products keep their nonzero product in factored form: a stable
//! cofactor and the current values of a group of mutable occurrences.
use super::{Rat, Register, cancel, size};

struct Group {
    // Membership is by operand position, including duplicate register uses.
    active: Vec<bool>,
    count: usize,
    first: usize,
    zeros: usize,
    fixed: Option<Rat>,
}

impl Group {
    fn reset(&mut self) {
        self.active.fill(false);
        self.count = 0;
        self.zeros = 0;
        self.fixed = None;
    }

    fn include(&mut self, pos: usize) {
        if !self.active[pos] {
            self.active[pos] = true;
            if self.count == 0 {
                self.first = pos;
            }
            self.count += 1;
        }
    }
}

#[derive(Default)]
pub(super) struct Products {
    groups: Vec<Group>,
    pub(super) limbs: usize,
    pub(super) patched: usize,
    pub(super) hits: usize,
    pub(super) zeros: usize,
    pub(super) prepared: bool,
}

impl Products {
    pub(super) fn allocate(&mut self, width: usize) -> usize {
        self.groups.push(Group {
            active: vec![false; width],
            count: 0,
            first: 0,
            zeros: 0,
            fixed: None,
        });
        self.groups.len() - 1
    }

    pub(super) fn clear(&mut self) {
        for group in &mut self.groups {
            group.reset();
        }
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
        let g = &mut self.groups[id];
        let get = |j: usize| &slots[j].value;
        let all = || fold(args.iter().map(|&j| get(j)));
        if full {
            if let Some(c) = &g.fixed {
                self.limbs -= size(c);
            }
            g.reset();
            g.zeros = args.iter().filter(|&&j| get(j).is_zero()).count();
            if g.zeros == 0 {
                return all();
            }
            self.zeros += 1;
            return Some(Rat::zero());
        }

        // The previous register values are valid until this pass ends.
        // Update multiplicities even if the visible product stays zero.
        let mut changes = 0;
        let mut covered = g.fixed.is_some();
        for (pos, &j) in args.iter().enumerate() {
            if let Some(before) = &previous[j] {
                g.zeros -= usize::from(before.is_zero());
                g.zeros += usize::from(get(j).is_zero());
                changes += 1;
                covered &= g.active[pos];
            }
        }
        debug_assert!(changes > 0);
        if !covered {
            if let Some(c) = g.fixed.take() {
                self.limbs -= size(&c);
            }
            // During a zero interval collect the union of writes. The first
            // nonzero answer can build a cofactor for the entire group.
            if !old.is_zero() {
                g.active.fill(false);
                g.count = 0;
            }
            for (pos, &j) in args.iter().enumerate() {
                if previous[j].is_some() {
                    g.include(pos);
                }
            }
        }
        if g.zeros != 0 {
            self.zeros += 1;
            return Some(Rat::zero());
        }

        self.prepared |= old.is_zero();
        if covered {
            self.hits += 1;
            self.patched += 1;
        } else {
            // A stable group must save at least half of a fresh fold on reuse.
            if 2 * g.count > args.len() - 1 {
                return all();
            }
            let fixed = if !old.is_zero() && 3 * changes < args.len() - 1 {
                self.patched += 1;
                let mut c = old.clone();
                for &j in args {
                    if let Some(before) = &previous[j] {
                        if cancel::check() {
                            return None;
                        }
                        c = c.div(before)?;
                    }
                }
                c
            } else {
                // No safe or profitable division. Partition this fresh fold
                // so its stable part survives the next sparse update.
                self.prepared = true;
                fold(
                    args.iter()
                        .zip(&g.active)
                        .filter(|(_, active)| !**active)
                        .map(|(&j, _)| get(j)),
                )?
            };
            self.limbs += size(&fixed);
            g.fixed = Some(fixed);
        }

        let mut result = g.fixed.as_ref()?.mul(get(args[g.first]));
        if g.count == 1 {
            return Some(result);
        }
        for (pos, &j) in args.iter().enumerate() {
            if pos == g.first || !g.active[pos] {
                continue;
            }
            let v = get(j);
            if cancel::check() {
                return None;
            }
            result = result.mul(v);
        }
        Some(result)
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
    fn grouped_factors_survive_hidden_writes_and_invalidate_on_an_outside_write() {
        let mut p = plan(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
        let two = Rat::from_i64(2);
        for (a, b, c, hits) in [
            (1, 1, 1, 0),
            (2, 2, 1, 0),
            (3, 3, 1, 1),
            (0, 4, 1, 0),
            (0, 5, 1, 0),
            (4, 5, 1, 1),
            (0, 5, 1, 0),
            (0, 5, 6, 0),
            (3, 5, 6, 0),
            (4, 5, 6, 1),
        ] {
            let got = p.evaluate(&[
                ("a", &Rat::from_i64(a)),
                ("b", &Rat::from_i64(b)),
                ("c", &Rat::from_i64(c)),
                ("d", &two),
                ("e", &two),
                ("f", &two),
                ("g", &two),
                ("h", &two),
                ("i", &two),
                ("j", &two),
            ]);
            assert_eq!(got, Some(Rat::from_i64(a * b * c * 128)));
            assert_eq!(p.last_cofactor_hits(), hits);
            assert_eq!(p.products.groups[0].zeros, usize::from(a == 0));
        }
    }

    #[test]
    fn zero_count_tracks_occurrences_and_full_refreshes() {
        let mut p = plan(&["x", "x", "x", "y", "z", "a", "b", "c", "d", "e"]);
        let one = Rat::one();
        for n in 0..96 {
            let x = Rat::from_i64((n % 5) - 2);
            let y = Rat::from_i64((n % 7) - 3);
            let z = Rat::from_i64((n % 3) - 1);
            let got = p.evaluate(&[
                ("x", &x),
                ("y", &y),
                ("z", &z),
                ("a", &one),
                ("b", &one),
                ("c", &one),
                ("d", &one),
                ("e", &one),
            ]);
            assert_eq!(got, Some(x.mul(&x).mul(&x).mul(&y).mul(&z)));
            assert_eq!(
                p.products.groups[0].zeros,
                3 * usize::from(x.is_zero()) + usize::from(y.is_zero()) + usize::from(z.is_zero())
            );
        }
    }

    #[test]
    fn wide_group_matches_fresh_products_through_missing_bindings() {
        let names: Vec<_> = (0..70).map(|i| format!("f{i}")).collect();
        let mut p = plan(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let mut vs = vec![Rat::from_i64(2); 70];
        for i in 0..96usize {
            vs[69] = Rat::from_i64((i % 5) as i64 - 2);
            vs[65] = Rat::from_i64((i % 11) as i64 - 4);
            if i % 16 == 0 {
                vs[i / 16] = Rat::from_i64((i / 16 + 3) as i64);
            }
            let args: Vec<_> = names
                .iter()
                .zip(&vs)
                .map(|(s, v)| (s.as_str(), v))
                .collect();
            if i == 45 {
                assert_eq!(p.evaluate(&args[..69]), None);
                assert_eq!(p.products.limbs, 0);
            }
            assert_eq!(
                p.evaluate(&args),
                Some(vs.iter().fold(Rat::one(), |a, b| a.mul(b)))
            );
        }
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
            assert_eq!(p.last_patched_products(), patched, "x={x}, y={y}");
        };
        check(2, 3, 0);
        check(-2, 3, 1);
        check(4, 3, 1);
        check(5, 4, 0);
        check(0, 4, 0);
        // The tie built a cofactor for both x occurrences and y.
        // The next zero exit reuses it even though two occurrences changed.
        check(7, 4, 1);
        check(9, 4, 1);
        assert_eq!(p.last_cofactor_hits(), 1);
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
