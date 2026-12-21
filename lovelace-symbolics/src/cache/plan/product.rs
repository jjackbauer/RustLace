//! Long products keep their nonzero product in factored form: a stable
//! cofactor and the current values of a group of mutable occurrences.
mod history;
mod limbs;
use super::{Rat, Register, cancel, size};
use history::{Decision, History, Policy};
use limbs::Stats;

fn positions(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let pos = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(pos)
    })
}

/// The left side includes the stable cofactor. Right is nonempty and
/// excludes the left positions. Both products are invalidated at zero.
struct Split {
    left: u64,
    right: u64,
    cached: Option<(Rat, Rat)>,
}

impl Split {
    fn limbs(&self) -> usize {
        self.cached.as_ref().map_or(0, |(a, b)| size(a) + size(b))
    }

    fn update(&mut self, changed: u64, c: &Rat, args: &[usize], slots: &[Register]) -> Option<Rat> {
        let terms = |bits: u64| {
            args.iter()
                .enumerate()
                .filter(move |(pos, _)| bits & (1u64 << pos) != 0)
                .map(|(_, &j)| &slots[j].value)
        };
        let (a, b) = if let Some((mut a, mut b)) = self.cached.take() {
            if changed & self.left != 0 {
                a = extend(c.clone(), terms(self.left))?;
            }
            if changed & self.right != 0 {
                b = fold(terms(self.right))?;
            }
            (a, b)
        } else {
            (
                extend(c.clone(), terms(self.left))?,
                fold(terms(self.right))?,
            )
        };
        let result = a.mul(&b);
        self.cached = Some((a, b));
        Some(result)
    }
}

struct Group {
    dirty: u64,
    stats: Stats,
    // Membership is by operand position, including duplicate register uses.
    active: Vec<bool>,
    count: usize,
    first: usize,
    zeros: usize,
    fixed: Option<Rat>,
    split: Option<Box<Split>>,
    subset: u64,
    policy: Policy,
    history: Option<Box<History>>,
}

impl Group {
    fn reset(&mut self) {
        self.dirty = 0;
        self.stats = Stats::default();
        self.active.fill(false);
        self.count = 0;
        self.zeros = 0;
        self.fixed = None;
        self.subset = 0;
        self.history = None;
        self.split = None;
    }

    fn discard_split(&mut self, limbs: &mut usize) {
        if let Some(part) = self.split.take() {
            *limbs -= part.limbs();
        }
    }

    fn select(&mut self, mask: u64) {
        self.active.fill(false);
        self.count = 0;
        let mut bits = mask;
        while bits != 0 {
            self.include(bits.trailing_zeros() as usize);
            bits &= bits - 1;
        }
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
    history_limbs: usize,
    pub(super) restored: usize,
    pub(super) regrouped: usize,
}

impl Products {
    pub(super) fn mark(&mut self, id: usize, position: usize) {
        self.groups[id].dirty |= 1 << position;
    }

    pub(super) fn allocate(&mut self, width: usize) -> usize {
        self.groups.push(Group {
            dirty: 0,
            stats: Stats::default(),
            active: vec![false; width],
            count: 0,
            first: 0,
            zeros: 0,
            fixed: None,
            split: None,
            subset: 0,
            policy: Policy::START,
            history: None,
        });
        self.groups.len() - 1
    }

    pub(super) fn clear(&mut self) {
        for group in &mut self.groups {
            group.reset();
        }
        self.limbs = 0;
        self.history_limbs = 0;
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
            if let Some(h) = &g.history {
                self.limbs -= h.limbs;
                self.history_limbs -= h.limbs;
            }
            g.discard_split(&mut self.limbs);
            g.reset();
            for &j in args {
                g.zeros += usize::from(get(j).is_zero());
                if args.len() <= 64 {
                    g.stats.push(get(j));
                }
            }
            if g.zeros == 0 {
                return all();
            }
            self.zeros += 1;
            return Some(Rat::zero());
        }

        // The previous register values are valid until this pass ends.
        // Update multiplicities even if the visible product stays zero.
        let mask = std::mem::take(&mut g.dirty);
        let mut changes = 0;
        let mut covered = g.fixed.is_some();
        let mut removed = Stats::default();
        let mut added = Stats::default();
        let mut visit = |pos: usize, before: &Rat| {
            let now = get(args[pos]);
            g.zeros -= usize::from(before.is_zero());
            g.zeros += usize::from(now.is_zero());
            changes += 1;
            covered &= g.active[pos];
            if args.len() <= 64 {
                removed.push(before);
                added.push(now);
            }
        };
        if args.len() <= 64 {
            for pos in positions(mask) {
                visit(pos, previous[args[pos]].as_ref()?);
            }
        } else {
            for (pos, &j) in args.iter().enumerate() {
                if let Some(before) = &previous[j] {
                    visit(pos, before);
                }
            }
        }
        // Publish even behind a zero, on a covered hit or on an equal output.
        let retained = g.stats.remove(removed);
        g.stats = retained.join(added);
        #[cfg(test)]
        if args.len() <= 64 {
            let mut scan = Stats::default();
            let mut kept = Stats::default();
            let mut gone = Stats::default();
            for (pos, &j) in args.iter().enumerate() {
                assert_eq!(mask & (1 << pos) != 0, previous[j].is_some());
                scan.push(get(j));
                match &previous[j] {
                    Some(value) => gone.push(value),
                    None => kept.push(get(j)),
                }
            }
            assert_eq!((g.stats, retained, removed), (scan, kept, gone));
        }
        debug_assert!(changes > 0);
        // A stable singleton needs neither history nor a subset check.
        if covered && g.count == 1 && g.zeros == 0 {
            self.prepared |= old.is_zero();
            self.hits += 1;
            self.patched += 1;
            return Some(g.fixed.as_ref()?.mul(get(args[g.first])));
        }
        if !covered || g.zeros != 0 {
            g.discard_split(&mut self.limbs);
        }
        if !covered {
            g.subset = 0;
            if let Some(c) = g.fixed.take() {
                self.limbs -= size(&c);
            }
            // During a zero interval collect the union of writes. The first
            // nonzero answer can build a cofactor for the entire group.
            if !old.is_zero() {
                g.active.fill(false);
                g.count = 0;
            }
            if mask != 0 {
                for pos in positions(mask) {
                    g.include(pos);
                }
            } else {
                for (pos, &j) in args.iter().enumerate() {
                    if previous[j].is_some() {
                        g.include(pos);
                    }
                }
            }
        }
        if g.zeros != 0 {
            self.zeros += 1;
            return Some(Rat::zero());
        }

        self.prepared |= old.is_zero();
        if covered && mask != 0 && changes < g.count && !old.is_zero() {
            // Two consecutive uses of a strict subset justify folding
            // the other active factors into the cofactor. The first
            // narrowed evaluation uses exactly the old number of multiplies.
            if g.subset == mask {
                g.discard_split(&mut self.limbs);
                let mut c = g.fixed.take()?;
                self.limbs -= size(&c);
                for (pos, &j) in args.iter().enumerate() {
                    if g.active[pos] && previous[j].is_none() {
                        if cancel::check() {
                            return None;
                        }
                        c = c.mul(get(j));
                    }
                }
                g.select(mask);
                self.limbs += size(&c);
                g.fixed = Some(c);
                g.subset = 0;
                self.regrouped += 1;
            } else {
                g.subset = mask;
            }
        } else {
            g.subset = 0;
        }
        let mut admit = false;
        if !covered
            && mask != 0
            && 2 * changes < args.len()
            && (!old.is_zero() || 2 * g.count >= args.len())
            && g.policy.allowed()
        {
            let h = g.history.get_or_insert_with(Default::default);
            let before = h.limbs;
            let decision = h.choose(args, slots, mask, old.is_zero());
            g.policy.charge(&decision);
            // Drop stale snapshots and avoid retaining history through a
            // fallback interval. The active cofactor has separate ownership.
            if matches!(g.policy, Policy::Fallback(_)) {
                self.history_limbs -= before;
                self.limbs -= before;
                g.history = None;
            }
            match decision {
                Decision::Ordinary | Decision::Stale => {}
                Decision::Widen(union, right) => {
                    if mask & right == 0 {
                        g.split = Some(Box::new(Split {
                            left: union ^ right,
                            right,
                            cached: None,
                        }));
                    }
                    g.select(union);
                    self.regrouped += 1;
                }
                Decision::Restore(c) => {
                    g.select(mask);
                    self.limbs += size(&c);
                    g.fixed = Some(c);
                    covered = true;
                    self.restored += 1;
                }
                Decision::Admit if g.history.is_none() => {}
                Decision::Admit => {
                    g.select(mask);
                    admit = true;
                }
            }
        }
        if covered {
            self.hits += 1;
            self.patched += 1;
        } else {
            // A stable group must save at least half of a fresh fold on reuse.
            if 2 * g.count > args.len() - 1 {
                return all();
            }
            // Division removes only changed factors. A wider group needs
            // a partitioned fold that excludes the entire union.
            let divide = g.count == changes
                && !old.is_zero()
                && retained.prefer_division(removed, old, args.len(), changes);
            let fixed = if divide {
                self.patched += 1;
                let mut c = old.clone();
                let mut divide_out = |before: &Rat| {
                    if cancel::check() {
                        return None;
                    }
                    c = c.div(before)?;
                    Some(())
                };
                if mask != 0 {
                    for pos in positions(mask) {
                        divide_out(previous[args[pos]].as_ref()?)?;
                    }
                } else {
                    for &j in args {
                        if let Some(before) = &previous[j] {
                            divide_out(before)?;
                        }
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
            if admit {
                let h = g.history.as_mut()?;
                let before = h.limbs;
                h.insert(args, slots, mask, &fixed, self.history_limbs - before);
                self.limbs = self.limbs - before + h.limbs;
                self.history_limbs = self.history_limbs - before + h.limbs;
            }
            self.limbs += size(&fixed);
            g.fixed = Some(fixed);
        }

        if let Some(part) = &mut g.split {
            let before = part.limbs();
            let result = part.update(mask, g.fixed.as_ref()?, args, slots)?;
            self.limbs = self.limbs - before + part.limbs();
            return Some(result);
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
    extend(values.next()?.clone(), values)
}

fn extend<'a>(mut acc: Rat, values: impl Iterator<Item = &'a Rat>) -> Option<Rat> {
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

    const NAMES: [&str; 10] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];

    fn check(p: &mut EvaluationPlan, values: &[Rat; 10]) {
        let args: Vec<_> = NAMES.iter().copied().zip(values).collect();
        let expected = values.iter().fold(Rat::one(), |t, v| t.mul(v));
        assert_eq!(p.evaluate(&args), Some(expected));
        assert!(p.products.history_limbs <= 2048);
        assert_eq!(
            p.products.limbs,
            p.products.history_limbs
                + p.products
                    .groups
                    .iter()
                    .map(|g| g.fixed.as_ref().map_or(0, size)
                        + g.split.as_ref().map_or(0, |s| s.limbs()))
                    .sum::<usize>()
        );
    }

    #[test]
    fn fixed_charge_keeps_two_divisions_for_moderate_inputs() {
        let mut p = plan(&NAMES);
        let wide = Rat::from_i64(2).pow_i64(1024).unwrap().add(&Rat::one());
        let mut v = std::array::from_fn(|_| Rat::from_i64(3));
        v[0] = wide.clone();
        check(&mut p, &v);
        v[0] = Rat::from_i64(5);
        v[1] = wide;
        check(&mut p, &v);
        assert_eq!(p.last_patched_products(), 1);
    }

    #[test]
    fn retained_reciprocal_reverses_the_weighted_miss_choice() {
        let wide = Rat::from_i64(2).pow_i64(8192).unwrap().add(&Rat::one());
        for cancel in [false, true] {
            let mut p = plan(&NAMES);
            let mut v = std::array::from_fn(|_| Rat::from_i64(3));
            v[0] = wide.clone();
            if cancel {
                v[9] = Rat::one().div(&wide).unwrap();
            }
            check(&mut p, &v);
            v[0] = Rat::from_i64(-7);
            v[1] = wide.clone();
            check(&mut p, &v);
            assert!(!p.last_full_pass());
            // The reciprocal shrinks the old result and makes the retained
            // fold wider. Both effects favor division in this case.
            assert_eq!(p.last_patched_products(), usize::from(cancel));
            assert_eq!(p.products.prepared, !cancel);
            v[1] = Rat::from_i64(5);
            check(&mut p, &v);
            assert_eq!(p.last_cofactor_hits(), 1);
        }
    }

    #[test]
    fn three_small_removals_pay_only_with_a_wide_complement() {
        for large in [false, true] {
            let mut p = plan(&NAMES);
            let mut v = std::array::from_fn(|_| Rat::from_i64(3));
            if large {
                v[5..].fill(Rat::from_i64(2).pow_i64(256).unwrap().add(&Rat::one()));
            }
            check(&mut p, &v);
            v[..3].fill(Rat::from_i64(-2));
            check(&mut p, &v);
            assert!(!p.last_full_pass());
            assert_eq!(p.last_patched_products(), usize::from(large));
            v[0] = Rat::zero();
            check(&mut p, &v);
            v[4] = Rat::from_i64(11);
            check(&mut p, &v);
            v[0] = Rat::from_i64(7);
            check(&mut p, &v);
        }
    }

    #[test]
    fn widen_on_a_profitable_cycle_then_shrink_and_validate_outside_writes() {
        let mut p = plan(&NAMES);
        let mut v = std::array::from_fn(|_| Rat::one());
        check(&mut p, &v);
        for step in 0..3 {
            v[step % 2] = Rat::from_i64(step as i64 + 2);
            v[2] = Rat::from_i64(step as i64 + 4);
            check(&mut p, &v);
        }
        assert_eq!(p.last_regrouped_products(), 1);
        assert_eq!(p.products.groups[0].count, 3);
        assert!(p.products.groups[0].split.is_none());
        for k in 7..=8 {
            v[2] = Rat::from_i64(k);
            check(&mut p, &v);
        }
        assert_eq!(p.last_regrouped_products(), 1);
        assert_eq!(p.products.groups[0].count, 1);
        v[0] = Rat::zero();
        check(&mut p, &v);
        v[1] = Rat::from_i64(-3);
        check(&mut p, &v);
        v[0] = Rat::from_i64(12);
        check(&mut p, &v);
    }

    #[test]
    fn split_refreshes_either_side_and_expires_at_zero() {
        let mut p = plan(&NAMES);
        let mut v = std::array::from_fn(|_| Rat::one());
        check(&mut p, &v);
        for i in 0..20 {
            let j = 2 * (i % 2);
            v[j] = Rat::from_i64((i + 2) as i64);
            v[j + 1] = Rat::from_i64((i + 3) as i64);
            check(&mut p, &v);
        }
        assert!(p.products.groups[0].split.is_some());
        v[1] = Rat::zero();
        check(&mut p, &v);
        assert!(p.products.groups[0].split.is_none());
        v[2] = Rat::from_i64(-5);
        check(&mut p, &v);
        v[1] = Rat::from_i64(9);
        check(&mut p, &v);
        p.limbs = 8192;
        check(&mut p, &v);
        assert!(!p.ready);
        assert_eq!(p.products.history_limbs, 0);
        check(&mut p, &v);
        assert!(p.last_full_pass());
    }

    #[test]
    fn exact_history_restores_rotations_and_rejects_drift() {
        let mut p = plan(&NAMES);
        let mut hits = 0;
        for i in 0..40 {
            let mut v = std::array::from_fn(|n| Rat::from_i64(n as i64 + 1));
            v[i % 10] = Rat::from_i64(i as i64 + 17);
            check(&mut p, &v);
            hits += p.last_restored_cofactors();
        }
        assert!(hits >= 18);
        // Change an outside position and leave it changed. One step later
        // the old mask reappears with an invalid saved complement.
        for i in 40..42 {
            let mut v = std::array::from_fn(|n| Rat::from_i64(n as i64 + 1));
            v[5] = Rat::from_i64(99);
            v[i % 10] = Rat::from_i64(i as i64 + 17);
            check(&mut p, &v);
            assert_eq!(p.last_restored_cofactors(), 0);
        }
        assert_eq!(p.products.history_limbs, 0);
        assert_eq!(p.evaluate(&[]), None);
        assert_eq!(p.products.limbs, 0);
        assert!(p.products.groups[0].history.is_none());
    }

    #[test]
    fn unpaid_probe_bound_is_tight_and_survives_resets() {
        let mut p = plan(&NAMES);
        let mut probes = 0;
        for n in 1..=2048 {
            let g = &mut p.products.groups[0];
            if g.policy.allowed() {
                g.policy.charge(&Decision::Ordinary);
                probes += 1;
            }
            assert!(probes <= 30 + n / 16);
            if n % 512 == 32 {
                assert_eq!(probes, 30 + n / 16);
            }
            if n % 11 == 0 {
                p.products.clear();
            }
        }
        assert_eq!(probes, 128);
    }

    #[test]
    fn drifting_complements_skip_961_of_1024_history_lookups() {
        let mut p = plan(&NAMES);
        let mut v = std::array::from_fn(|_| Rat::one());
        check(&mut p, &v);
        let mut skipped = 0;
        for i in 0..1024 {
            let before = p.products.groups[0].policy;
            v[i % 10] = Rat::from_i64(i as i64 + 2);
            check(&mut p, &v);
            assert_ne!(before, p.products.groups[0].policy);
            assert_eq!(p.last_restored_cofactors(), 0);
            if matches!(before, Policy::Fallback(_)) {
                assert!(p.products.groups[0].history.is_none());
                skipped += 1;
            }
        }
        assert_eq!(skipped, 961);
    }

    #[test]
    fn stale_history_falls_back_then_recovers_on_rotation() {
        let mut p = plan(&NAMES);
        let mut v = std::array::from_fn(|_| Rat::one());
        check(&mut p, &v);
        for i in 0..21 {
            v[i % 10] = Rat::from_i64(i as i64 + 2);
            check(&mut p, &v);
        }
        assert_eq!(p.products.groups[0].policy, Policy::Fallback(480));
        for i in 0..480 {
            v[(i + 1) % 10] = Rat::from_i64(i as i64 + 100);
            check(&mut p, &v);
            assert!(p.products.groups[0].history.is_none());
        }
        assert_eq!(p.products.groups[0].policy, Policy::START);
        let mut restored = 0;
        for i in 0..100 {
            let mut values = v.clone();
            values[(i + 1) % 10] = Rat::from_i64(i as i64 + 700);
            check(&mut p, &values);
            restored += p.last_restored_cofactors();
        }
        assert!(restored >= 78);
        assert!(matches!(p.products.groups[0].policy, Policy::Probe(_)));
    }

    #[test]
    fn evolving_groups_match_fresh_folds_including_zero_intervals() {
        let mut p = plan(&NAMES);
        let mut v = std::array::from_fn(|_| Rat::one());
        for i in 0..512usize {
            let x = Rat::from_i64((i % 11) as i64 - 5)
                .div(&Rat::from_i64((i % 7 + 1) as i64))
                .unwrap();
            let mask = match (i / 32) % 5 {
                0 => 3 << (i % 2),
                1 => 1 << (i % 10),
                2 => 1 << 9,
                3 => 0x3ff,
                _ => 3,
            };
            for (j, val) in v.iter_mut().enumerate() {
                if mask & (1 << j) != 0 {
                    *val = x.clone();
                }
            }
            if i % 17 == 0 {
                v[8] = Rat::zero();
            }
            if i % 17 == 5 {
                v[8] = Rat::one();
            }
            check(&mut p, &v);
        }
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
    fn last_bit_and_repeated_edges_survive_hidden_width_changes() {
        let mut names = vec!["x"; 64];
        names[0] = "z";
        names[1] = "y";
        names[63] = "y";
        let mut p = plan(&names);
        let one = Rat::one();
        let zero = Rat::zero();
        let wide = Rat::from_i64(2).pow_i64(512).unwrap();
        for (z, y) in [
            (&one, &one),
            (&zero, &one),
            (&zero, &wide),
            (&one, &wide),
            (&one, &one),
            (&one, &wide),
        ] {
            let args = [("x", &one), ("y", y), ("z", z)];
            assert_eq!(p.evaluate(&args), Some(z.mul(y).mul(y)));
            let g = &p.products.groups[0];
            assert_eq!(g.dirty, 0);
            let mut expected = Stats::default();
            for value in std::iter::repeat_n(&one, 61).chain([z, y, y]) {
                expected.push(value);
            }
            assert_eq!(g.stats, expected);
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
