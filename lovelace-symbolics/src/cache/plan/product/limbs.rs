//! Price the two ways of constructing exactly the same nonzero cofactor.
//! See proofs/incremental/LimbCosts.lean for the additive prefix model.
use super::{Rat, Register, size};

#[derive(Default)]
struct Sweep {
    width: u64,
    work: u64,
}

impl Sweep {
    fn push(&mut self, limbs: u64) {
        self.work += self.width * limbs;
        self.width += limbs;
    }
}

pub(super) fn prefer_division(
    args: &[usize],
    slots: &[Register],
    previous: &[Option<Rat>],
    old: &Rat,
    changes: usize,
) -> bool {
    let legacy = 3 * changes < args.len() - 1;
    if args.len() > 64 {
        return legacy;
    }
    let start = size(old);
    // Explicit limits keep all costs below 2^40, including
    // repeated occurrences. Neither estimate allocates or multiplies Rats.
    if start > 8192 {
        return legacy;
    }
    let mut remove = Sweep {
        width: start as u64,
        work: 0,
    };
    let mut keep = Sweep::default();
    let mut widest = start;
    for &j in args {
        let (route, value) = match &previous[j] {
            Some(before) => (&mut remove, before),
            None => (&mut keep, &slots[j].value),
        };
        let limbs = size(value);
        if limbs > 8192 {
            return legacy;
        }
        widest = widest.max(limbs);
        route.push(limbs as u64);
    }
    if widest < 8 {
        return legacy;
    }
    // Division carries an extra cancellation charge. Only change the
    // count-based decision when savings strictly exceed the scan charge.
    // A pure limb-product score undervalues many short multiplications.
    // Price the first retained operand as a clone, with no multiply.
    const CALL: u64 = 256;
    let division = 2 * (remove.work + CALL * changes as u64);
    let rebuild = keep.work + CALL * (args.len() - changes - 1) as u64;
    let fee = 2 * args.len() as u64;
    if legacy {
        rebuild + fee >= division
    } else {
        division + fee < rebuild
    }
}
