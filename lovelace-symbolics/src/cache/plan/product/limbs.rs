//! Phase 17's selector using per-product statistics. See IncrementalCosts.lean.
//! Widths belong to operand occurrences, including duplicate registers.
use super::{Rat, size};

#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Stats {
    total: u64,
    cross: u64,
    wide: u64,
}

impl Stats {
    pub(super) fn push(&mut self, value: &Rat) {
        // A pass containing a larger register discards the plan's numeric
        // state before reuse. Clamp transient values to bound the arithmetic.
        let width = size(value).min(8192) as u64;
        self.cross += self.total * width;
        self.total += width;
        self.wide += u64::from(width >= 8);
    }

    pub(super) fn remove(self, out: Self) -> Self {
        let total = self.total - out.total;
        Self {
            total,
            cross: self.cross - out.cross - total * out.total,
            wide: self.wide - out.wide,
        }
    }

    pub(super) fn join(self, other: Self) -> Self {
        Self {
            total: self.total + other.total,
            cross: self.cross + other.cross + self.total * other.total,
            wide: self.wide + other.wide,
        }
    }

    pub(super) fn prefer_division(self, out: Self, old: &Rat, n: usize, k: usize) -> bool {
        let legacy = 3 * k < n - 1;
        if n > 64 || (self.wide + out.wide == 0 && size(old) < 8) {
            return legacy;
        }
        // self is the retained group. The old result and all old operands
        // fit the previous pass's 8192-limb retention budget.
        const CALL: u64 = 256;
        let division = 2 * (size(old) as u64 * out.total + out.cross + CALL * k as u64);
        let rebuild = self.cross + CALL * (n - k - 1) as u64;
        let fee = 2 * n as u64;
        if legacy {
            rebuild + fee >= division
        } else {
            division + fee < rebuild
        }
    }
}
