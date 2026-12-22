//! Block carry transfer for CRT packing. See CarryBlocks.lean.
use super::{DIGIT_BITS, crt_constants, crt_reconstruct};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Summary {
    base: u64,
    // B - trigger. Zero encodes an unreachable threshold B = 2^64.
    bias: u64,
}

impl Summary {
    fn new(words: &[u64], base: u64) -> Self {
        let bias = if words[1..].iter().all(|&x| x == u64::MAX) {
            words[0]
        } else {
            0
        };
        Self { base, bias }
    }

    fn apply(self, input: u64) -> u64 {
        self.base + u64::from(input.overflowing_add(self.bias).1)
    }

    // Compose from low to high. The upper block can distinguish the
    // two possible carries only when its threshold is exactly base + 1.
    fn then(self, upper: Self) -> Self {
        Self {
            base: upper.apply(self.base),
            bias: if upper.bias == !self.base {
                self.bias
            } else {
                0
            },
        }
    }
}

fn correct(words: &mut [u64], input: u64) {
    let mut carry = input;
    for word in words {
        let (sum, overflow) = word.overflowing_add(carry);
        *word = sum;
        if !overflow {
            break;
        }
        carry = 1;
    }
    // Any overflow beyond this slice is already in its summary.
}

fn normalize(words: &mut [u64], a: &[u64], b: &[u64], c: &[u64]) -> u64 {
    let crt = crt_constants();
    let mut carry = 0;
    for (i, word) in words.iter_mut().enumerate() {
        let j = 2 * i;
        let lo = crt_reconstruct(a[j], b[j], c[j], crt) + carry;
        let hi = crt_reconstruct(a[j + 1], b[j + 1], c[j + 1], crt) + (lo >> DIGIT_BITS);
        *word = u64::from(lo as u32) | ((hi as u64) << DIGIT_BITS);
        carry = hi >> DIGIT_BITS;
    }
    carry as u64
}

fn blocks(words: &mut [u64], a: &[u64], b: &[u64], c: &[u64], workers: usize) -> u64 {
    use std::sync::mpsc::sync_channel;
    let size = words.len().div_ceil(workers);
    let (first, rest) = words.split_at_mut(size);
    std::thread::scope(|scope| {
        let mut jobs = Vec::with_capacity(workers - 1);
        for (i, chunk) in rest.chunks_mut(size).enumerate() {
            let j = 2 * (i + 1) * size;
            let (publish, summary) = sync_channel(1);
            let (send, input) = sync_channel(1);
            scope.spawn(move || {
                let base = normalize(chunk, &a[j..], &b[j..], &c[j..]);
                publish
                    .send(Summary::new(chunk, base))
                    .expect("summary receiver");
                correct(chunk, input.recv().expect("prefix"));
            });
            jobs.push((summary, send));
        }
        let base = normalize(first, a, b, c);
        let mut prefix = Summary::new(first, base);
        for (summary, send) in jobs {
            send.send(prefix.base).expect("correction worker");
            prefix = prefix.then(summary.recv().expect("block summary"));
        }
        prefix.base
    })
}

pub(super) fn pack(a: &[u64], b: &[u64], c: &[u64], budget: usize) -> Vec<u64> {
    let pairs = a.len() / 2;
    let mut out = Vec::with_capacity(pairs + 2);
    out.resize(pairs, 0);
    let workers = budget.min(4).min(pairs / 16384);
    let mut carry = if workers >= 2 {
        blocks(&mut out, a, b, c, workers)
    } else {
        normalize(&mut out, a, b, c)
    };
    // Never summarize a lone 32-bit digit. It could emit more than
    // one unit of additional carry for a 64-bit input.
    let i = 2 * pairs;
    if i < a.len() {
        let last = crt_reconstruct(a[i], b[i], c[i], crt_constants()) + u128::from(carry);
        out.push(last as u64);
        carry = (last >> 64) as u64;
    }
    if carry != 0 {
        out.push(carry);
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ntt::{CRT_RANGE, P1, P2, P3};

    fn check(coeffs: &[u128]) {
        let [a, b, c] = [P1, P2, P3].map(|p| {
            coeffs
                .iter()
                .map(|v| (v % u128::from(p)) as u64)
                .collect::<Vec<_>>()
        });
        // Independent digit-at-a-time reference using the original coefficients.
        let mut carry = 0;
        let mut digits = Vec::new();
        for &x in coeffs {
            let v = x + carry;
            digits.push(v as u32);
            carry = v >> 32;
        }
        while carry != 0 {
            digits.push(carry as u32);
            carry >>= 32;
        }
        while digits.last() == Some(&0) {
            digits.pop();
        }
        let expected: Vec<_> = digits
            .chunks(2)
            .map(|d| u64::from(d[0]) | (u64::from(*d.get(1).unwrap_or(&0)) << 32))
            .collect();
        for workers in [1, 2, 3, 6] {
            assert_eq!(pack(&a, &b, &c, workers), expected);
        }
    }

    #[test]
    fn maximal_carry_and_odd_tail() {
        check(&[]);
        check(&[0]);
        check(&[CRT_RANGE - 1]);
        check(&vec![0; 65536]);
        check(&vec![CRT_RANGE - 1; 131075]);
        let mut v = vec![u128::from(u32::MAX); 131072];
        // Emit a one into a sequence of saturated blocks.
        v[0] += 1;
        check(&v);
        v[65536] = 0;
        check(&v);
    }

    #[test]
    fn summary_matches_ripple_at_thresholds() {
        for lo in [0, 1, 2, u64::MAX - 1, u64::MAX] {
            for hi in [0, u64::MAX - 1, u64::MAX] {
                let words = [lo, hi];
                let a = Summary::new(&words, 7);
                for trigger in [1, 7, 8, 9, u64::MAX] {
                    let b = Summary {
                        base: 10,
                        bias: trigger.wrapping_neg(),
                    };
                    let d = Summary {
                        base: 3,
                        bias: 11u64.wrapping_neg(),
                    };
                    assert_eq!(a.then(b).then(d), a.then(b.then(d)));
                    for input in [0, 1, 2, lo.wrapping_neg(), u64::MAX] {
                        let x = (u128::from(hi) << 64) | u128::from(lo);
                        let (sum, overflow) = x.overflowing_add(u128::from(input));
                        let mut actual = words;
                        correct(&mut actual, input);
                        assert_eq!(actual, [sum as u64, (sum >> 64) as u64]);
                        assert_eq!(a.apply(input), 7 + u64::from(overflow));
                        assert_eq!(a.then(b).apply(input), b.apply(a.apply(input)));
                    }
                }
            }
        }
    }
}
