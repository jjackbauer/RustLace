//! Adaptive decisions are local to one product and its ordered occurrences.
//! A mask predicts reuse. Only exact factor comparisons authorize it.
use super::{Rat, Register, size};

const WINDOW: usize = 16;
const MAX_LIMBS: usize = 2048;

// The reserve in BoundedPolicy.lean is 15 * remaining probes while
// exploring and 480 - remaining skips during fallback. A full sweep
// invalidates cached values but cannot mint a new exploration budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Policy {
    Probe(u8),
    Fallback(u16),
}

impl Policy {
    pub(super) const START: Self = Self::Probe(32);

    pub(super) fn allowed(&mut self) -> bool {
        match *self {
            Self::Probe(_) => return true,
            Self::Fallback(1) => *self = Self::START,
            Self::Fallback(n) => *self = Self::Fallback(n - 1),
        }
        false
    }

    pub(super) fn charge(&mut self, decision: &Decision) {
        let Self::Probe(n) = *self else {
            unreachable!()
        };
        *self = match decision {
            Decision::Restore(_) => return,
            Decision::Stale => Self::Fallback(480),
            _ if n == 1 => Self::Fallback(480),
            _ => Self::Probe(n - 1),
        };
    }
}

struct Entry {
    mask: u64,
    complement: Box<[Rat]>,
    value: Rat,
    limbs: usize,
}

#[derive(Default)]
pub(super) struct History {
    recent: [u64; WINDOW],
    cursor: usize,
    entries: Vec<Entry>,
    replace: usize,
    pub(super) limbs: usize,
}

pub(super) enum Decision {
    Ordinary,
    Stale,
    Widen(u64, u64),
    Restore(Rat),
    Admit,
}

fn width(mask: u64) -> usize {
    mask.count_ones() as usize
}

fn miss(n: usize, mask: u64) -> usize {
    (n - 1).min(3 * width(mask))
}

fn outside<'a>(
    args: &'a [usize],
    slots: &'a [Register],
    mask: u64,
) -> impl Iterator<Item = &'a Rat> {
    args.iter()
        .enumerate()
        .filter(move |(pos, _)| mask & (1u64 << pos) == 0)
        .map(|(_, &j)| &slots[j].value)
}

impl History {
    pub(super) fn choose(
        &mut self,
        args: &[usize],
        slots: &[Register],
        mask: u64,
        exiting: bool,
    ) -> Decision {
        let n = args.len();
        let prev = self.recent[(self.cursor + WINDOW - 1) % WINDOW];
        let older = self.recent[(self.cursor + WINDOW - 2) % WINDOW];
        let repeated = self.recent.contains(&mask);
        self.recent[self.cursor] = mask;
        self.cursor = (self.cursor + 1) % WINDOW;
        // On A,B,A, forecast two further cycles. Charge the incremental
        // cost of a partitioned fold now and one tracking unit per reuse.
        if !exiting && older == mask && prev != 0 && prev != mask {
            let union = prev | mask;
            let a = width(union);
            if 2 * a < n
                && (n - 1 - miss(n, mask)) + 4 * (a + 1) < 2 * (miss(n, mask) + miss(n, prev))
            {
                return Decision::Widen(union, prev);
            }
        }
        let base = if exiting { n - 1 } else { miss(n, mask) };
        if !repeated || width(mask) + 1 >= base {
            return Decision::Ordinary;
        }
        if let Some(entry) = self.entries.iter().find(|e| e.mask == mask) {
            if outside(args, slots, mask).eq(entry.complement.iter()) {
                return Decision::Restore(entry.value.clone());
            }
            return Decision::Stale;
        }
        Decision::Admit
    }

    pub(super) fn insert(
        &mut self,
        args: &[usize],
        slots: &[Register],
        mask: u64,
        c: &Rat,
        other: usize,
    ) {
        let limbs = size(c) + outside(args, slots, mask).map(size).sum::<usize>();
        let evicted = if self.entries.len() == WINDOW {
            self.entries[self.replace].limbs
        } else {
            0
        };
        if other + self.limbs - evicted + limbs > MAX_LIMBS {
            return;
        }
        let entry = Entry {
            mask,
            complement: outside(args, slots, mask).cloned().collect(),
            value: c.clone(),
            limbs,
        };
        if self.entries.len() == WINDOW {
            self.entries[self.replace] = entry;
            self.replace = (self.replace + 1) % WINDOW;
        } else {
            self.entries.push(entry);
        }
        self.limbs = self.limbs - evicted + limbs;
    }
}
