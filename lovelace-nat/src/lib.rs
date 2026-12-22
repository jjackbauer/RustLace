//! Arbitrary-precision natural numbers over 64-bit binary limbs.
//!
//! A value is a little-endian array of base-2^64 limbs with no most-significant zero limb;
//! zero is the empty array. This mirrors the reference implementation, which stores
//! \`ulong[]\` limbs and converts to and from decimal text only at the boundary.

#![forbid(unsafe_code)]

pub(crate) mod bz;
pub mod digit_store;
mod selective;
pub use selective::{PreparedDivisor, QuotientDigitPlan};
pub(crate) mod newton;
pub(crate) mod ntt;

#[cfg(test)]
mod proof_small_domain;
#[cfg(test)]
mod round39_natural_api;

pub use digit_store::{DigitStore, DigitStoreError};

use std::cmp::Ordering;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Rem, RemAssign, Sub, SubAssign};
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering as AtomicOrdering};

/// The reference's type name, kept as an alias for source compatibility with
/// `Lovelace.Natural.Natural`. Rust's canonical name for the type is [`Nat`].
pub type Natural = Nat;

/// The additive Rust equivalent of the reference's `INumber<Natural>` identity surface.
///
/// C# binds these through a generic interface; Rust has no interface inheritance, so the
/// equivalent is a trait. Only the members the reference's tests exercise are required here:
/// the additive/multiplicative identities, the zero predicate, and the radix.
pub trait Number: Sized + Eq + Ord {
    /// The additive identity.
    fn zero() -> Self;
    /// The multiplicative identity.
    fn one() -> Self;
    /// True when this is the additive identity.
    fn is_zero(&self) -> bool;
    /// The radix the decimal rendering uses (10, the reference's `Natural.Radix`).
    fn radix() -> u32 {
        10
    }
}

/// The reference's `Natural.DisplayDigits` global: the maximum number of digits to display,
/// with -1 meaning no limit. Rust arithmetic does not consult this ambient setting (values are
/// rendered in full); the static exists so a host or test that configures the reference surface
/// can observe the same value. Reads and writes are atomic, as in the reference.
static DISPLAY_DIGITS: AtomicI64 = AtomicI64::new(-1);

/// The reference's `Natural.Precision` global: the arithmetic precision hint, with -1 meaning
/// "unset". Like `DISPLAY_DIGITS` this is configuration only on the Rust side.
static PRECISION: AtomicI64 = AtomicI64::new(-1);

/// The largest power of ten that fits in a u64: 10^19.
const DEC_CHUNK: u64 = 10_000_000_000_000_000_000;
/// Digits per decimal chunk.
const DEC_DIGITS: usize = 19;
/// Multiplies two limb slices through the fast path; used by the division module.
pub(crate) fn mul_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let left = Nat::from_limbs(a.to_vec());
    let right = Nat::from_limbs(b.to_vec());
    left.mul(&right).limbs().to_vec()
}

/// Test hook: long division only, bypassing the divide-and-conquer path.
pub fn knuth_probe(numerator: &Nat, divisor: &Nat) -> Option<(Nat, Nat)> {
    numerator.div_rem_knuth(divisor)
}

/// Test hook: runs the Newton-reciprocal path directly and reports its raw result.
pub fn newton_probe(numerator: &Nat, divisor: &Nat) -> Option<(Nat, Nat)> {
    let (q, r) = newton::div_rem_newton(numerator.limbs(), divisor.limbs())?;
    Some((Nat::from_limbs(q), Nat::from_limbs(r)))
}

/// Test hook: runs the divide-and-conquer path directly and reports its raw result.
pub fn bz_probe(numerator: &Nat, divisor: &Nat) -> Option<(Nat, Nat)> {
    let (q, r) = bz::div_rem_bz(numerator.limbs(), divisor.limbs())?;
    Some((Nat::from_limbs(q), Nat::from_limbs(r)))
}

/// Worker budget: `LOVELACE_THREADS` can pin it for determinism experiments.
pub(crate) fn thread_budget() -> usize {
    static BUDGET: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *BUDGET.get_or_init(|| {
        match std::env::var("LOVELACE_THREADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
        {
            Some(n) if n > 0 => n,
            _ => std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1),
        }
    })
}

/// Divisor limb count from which divide-and-conquer division is attempted.
const BZ_THRESHOLD: usize = 10_240;

/// Limb count from which the transform multiply is used. Overridable with
/// `LOVELACE_NTT_THRESHOLD` so the crossover can be measured without rebuilding.
fn ntt_threshold() -> usize {
    static VALUE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        std::env::var("LOVELACE_NTT_THRESHOLD")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(1024)
    })
}

/// Limb count below which schoolbook multiplication is faster.
const KARATSUBA_THRESHOLD: usize = 32;

/// An arbitrary-precision natural number.
///
/// A value is held in one or both of two forms, materialised lazily and cached, exactly as the
/// reference implementation does: binary limbs (absent until converted from a decimal string) and
/// the canonical decimal digits (absent until rendered from limbs). At least one form is always
/// present; zero is "0" with no limbs. Parsing therefore costs a string copy, and the conversion
/// is paid only when arithmetic needs it.
#[derive(Debug, Default)]
pub struct Nat {
    /// Little-endian base-2^64 limbs; no trailing zero limb. Absent until materialised.
    limbs_cache: std::sync::OnceLock<Vec<u64>>,
    /// The decimal rendering. Absent until rendered; `Arc<str>` so a clone shares the cached
    /// allocation exactly as the reference's copy constructor shares its immutable string.
    decimal: std::sync::OnceLock<Arc<str>>,
}

impl Clone for Nat {
    fn clone(&self) -> Nat {
        // Copy the limbs when they exist and share the cached rendering when it exists, exactly
        // as the reference's copy constructor clones the limb array and shares the immutable
        // decimal string. A value with neither form (only zero) carries "0".
        let out = Nat::default();
        if let Some(limbs) = self.limbs_cache.get() {
            let _ = out.limbs_cache.set(limbs.clone());
        }
        match self.decimal.get() {
            Some(text) => {
                let _ = out.decimal.set(Arc::clone(text));
            }
            None if self.limbs_cache.get().is_none() => {
                let _ = out.decimal.set(Arc::from("0"));
            }
            None => {}
        }
        out
    }
}

impl PartialEq for Nat {
    fn eq(&self, other: &Nat) -> bool {
        self.limbs() == other.limbs()
    }
}

impl Eq for Nat {}

impl std::hash::Hash for Nat {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.limbs().hash(state);
    }
}

impl Nat {
    /// Builds from little-endian limbs.
    fn from_limbs(limbs: Vec<u64>) -> Nat {
        let out = Nat::default();
        let mut trimmed = limbs;
        while trimmed.last() == Some(&0) {
            trimmed.pop();
        }
        let _ = out.limbs_cache.set(trimmed);
        out
    }

    /// The limbs, mutably, materialising them first when only the decimal form exists.
    fn limbs_mut(&mut self) -> &mut Vec<u64> {
        if self.limbs_cache.get().is_none() {
            let parsed = self.limbs().to_vec();
            let _ = self.limbs_cache.set(parsed);
        }
        self.limbs_cache.get_mut().expect("materialised")
    }

    /// The limbs, materialising them from the decimal form if necessary.
    #[allow(clippy::let_and_return)]
    fn limbs(&self) -> &[u64] {
        if let Some(value) = self.limbs_cache.get() {
            return value;
        }
        let text = self.decimal.get().cloned();
        let parsed = parse_limbs(text.as_deref().unwrap_or("0"));
        self.limbs_cache.get_or_init(|| parsed)
    }
}

impl Nat {
    /// The value zero.
    pub fn zero() -> Nat {
        Nat::from_limbs(Vec::new())
    }

    /// Builds a value from a u64.
    pub fn from_u64(value: u64) -> Nat {
        if value == 0 {
            Nat::zero()
        } else {
            Nat::from_limbs(vec![value])
        }
    }

    /// Builds a value from a non-negative signed integer.
    ///
    /// This is the Rust equivalent of the reference's `Natural(int)` constructor: a negative
    /// value is refused, as the reference throws `ArgumentOutOfRangeException`. The refusal is
    /// reported as `None` so nothing panics.
    pub fn from_i64(value: i64) -> Option<Nat> {
        if value < 0 {
            None
        } else {
            Some(Nat::from_u64(value as u64))
        }
    }

    /// Parses an optional decimal digit string. `None` is a missing input (the reference's
    /// `Parse(null)` throws and `TryParse(null)` answers false); either way the parse fails.
    pub fn from_decimal_opt(text: Option<&str>) -> Option<Nat> {
        text.and_then(Nat::from_decimal)
    }

    /// Parses a byte span of ASCII decimal digits, the Rust equivalent of the reference's
    /// `ISpanParsable` char-span overload (which accepts the same grammar).
    pub fn from_ascii(bytes: &[u8]) -> Option<Nat> {
        std::str::from_utf8(bytes).ok().and_then(Nat::from_decimal)
    }

    /// The reference's `TryGetExactInt64`: the value when it fits in a signed 64-bit integer.
    pub fn try_get_exact_i64(&self) -> Option<i64> {
        match self.limbs().len() {
            0 => Some(0),
            1 if self.limbs()[0] <= i64::MAX as u64 => Some(self.limbs()[0] as i64),
            _ => None,
        }
    }

    /// The value as an `i64`, when it fits.
    pub fn to_i64(&self) -> Option<i64> {
        self.try_get_exact_i64()
    }

    /// The number of base-2^64 limbs in the canonical representation (zero has none).
    pub fn limb_count(&self) -> usize {
        self.limbs().len()
    }

    /// The position of the highest set bit plus one; zero has a bit length of zero.
    pub fn bit_length(&self) -> u64 {
        let limbs = self.limbs();
        match limbs.last() {
            None => 0,
            Some(top) => (limbs.len() as u64 - 1) * 64 + (64 - top.leading_zeros() as u64),
        }
    }

    /// A copy of the little-endian base-2^64 limbs, the representation the reference calls
    /// `GetLimbs`. This is a structural query, never part of a value's identity.
    pub fn to_limbs(&self) -> Vec<u64> {
        self.limbs().to_vec()
    }

    /// The number of decimal digits in the canonical rendering (zero has one).
    pub fn decimal_digit_count(&self) -> usize {
        self.as_decimal_str().len()
    }

    /// The reference's `ShiftLeftDecimal(k)`: multiplies by ten raised to `k`, which appends
    /// `k` decimal zeros to the canonical rendering.
    pub fn shift_left_decimal(&self, k: usize) -> Nat {
        self.mul_pow10(k)
    }

    /// The cached canonical decimal rendering as a borrowed slice.
    ///
    /// Repeated calls on the same value return the same allocation, which is the observable
    /// property behind the reference's `Assert.Same(first, second)` cache tests.
    pub fn as_decimal_str(&self) -> &str {
        if let Some(text) = self.decimal.get() {
            return text;
        }
        let limbs = self.limbs().to_vec();
        let text = render_decimal(&limbs);
        self.decimal.get_or_init(|| Arc::from(text))
    }

    /// Writes the canonical decimal rendering as ASCII bytes into `out`.
    ///
    /// Returns the number of bytes written, or `None` when the buffer is too small. This is the
    /// Rust equivalent of the reference's `ISpanFormattable.TryFormat` (which also reports
    /// `false` and writes nothing when the destination cannot hold the text).
    pub fn write_decimal(&self, out: &mut [u8]) -> Option<usize> {
        let text = self.as_decimal_str();
        if out.len() < text.len() {
            return None;
        }
        out[..text.len()].copy_from_slice(text.as_bytes());
        Some(text.len())
    }

    /// The greatest common divisor, by Euclid's algorithm.
    pub fn gcd(&self, other: &Nat) -> Nat {
        let mut a = self.clone();
        let mut b = other.clone();
        while !b.is_zero() {
            let remainder = a.div_rem(&b).expect("nonzero divisor").1;
            a = b;
            b = remainder;
        }
        a
    }

    /// The least common multiple; zero when either operand is zero.
    pub fn lcm(&self, other: &Nat) -> Nat {
        if self.is_zero() || other.is_zero() {
            return Nat::zero();
        }
        let gcd = self.gcd(other);
        self.div_rem(&gcd).expect("nonzero gcd").0.mul(other)
    }

    /// Increments in place, the Rust equivalent of the reference's `++` operator.
    pub fn increment(&mut self) {
        *self = self.add_small(1);
    }

    /// Decrements in place; `false` when the value is zero (the reference's `--` on zero
    /// throws rather than wrapping).
    pub fn decrement(&mut self) -> bool {
        match self.sub(&Nat::from_u64(1)) {
            Some(value) => {
                *self = value;
                true
            }
            None => false,
        }
    }

    /// The reference's `Natural.DisplayDigits` global; -1 means no limit.
    pub fn display_digits() -> i64 {
        DISPLAY_DIGITS.load(AtomicOrdering::SeqCst)
    }

    /// Sets the reference's `Natural.DisplayDigits` global.
    pub fn set_display_digits(value: i64) {
        DISPLAY_DIGITS.store(value, AtomicOrdering::SeqCst);
    }

    /// The reference's `Natural.Precision` global; -1 means unset.
    pub fn precision() -> i64 {
        PRECISION.load(AtomicOrdering::SeqCst)
    }

    /// Sets the reference's `Natural.Precision` global.
    pub fn set_precision(value: i64) {
        PRECISION.store(value, AtomicOrdering::SeqCst);
    }

    /// Parses a decimal digit string. The digits are canonicalised and stored; limbs are
    /// materialised only when arithmetic needs them.
    pub fn from_decimal(text: &str) -> Option<Nat> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        if !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // One pass: validate and find the first significant digit together, then copy once.
        let bytes = trimmed.as_bytes();
        let mut first = None;
        for (index, &byte) in bytes.iter().enumerate() {
            if !byte.is_ascii_digit() {
                return None;
            }
            if first.is_none() && byte != b'0' {
                first = Some(index);
            }
        }
        let out = Nat::default();
        let canonical = match first {
            Some(index) => trimmed[index..].to_string(),
            None => "0".to_string(),
        };
        let _ = out.decimal.set(Arc::from(canonical));
        Some(out)
    }

    /// Renders the value as decimal digits, memoising the result.
    pub fn to_decimal(&self) -> String {
        self.as_decimal_str().to_string()
    }

    /// Renders by repeated division by 10^19; only used for small values.
    fn to_decimal_direct(&self) -> String {
        let mut chunks: Vec<u64> = Vec::new();
        let mut current = self.clone();
        let divisor = Nat::from_u64(DEC_CHUNK);
        while !current.is_zero() {
            let (q, r) = current.div_rem(&divisor).expect("nonzero divisor");
            chunks.push(r.to_u64().unwrap_or(0));
            current = q;
        }
        let mut out = String::new();
        out.push_str(&chunks[chunks.len() - 1].to_string());
        for chunk in chunks.iter().rev().skip(1) {
            out.push_str(&format!("{:019}", chunk));
        }
        out
    }

    /// An upper estimate of the decimal digit count, used to choose the split point.
    fn approx_digits(&self) -> usize {
        if self.limbs().is_empty() {
            return 1;
        }
        let top = self.limbs()[self.limbs().len() - 1];
        let top_digits = 20 - (top as f64).log10().ceil() as i32 as usize;
        (self.limbs().len() - 1) * DEC_DIGITS + top_digits.clamp(1, DEC_DIGITS)
    }

    /// True when the value is zero.
    pub fn is_zero(&self) -> bool {
        self.limbs().is_empty()
    }

    /// True when the value is one.
    pub fn is_one(&self) -> bool {
        self.limbs().len() == 1 && self.limbs()[0] == 1
    }

    /// Addition.
    pub fn add(&self, other: &Nat) -> Nat {
        let (mut a, mut b) = (self.limbs(), other.limbs());
        if a.len() < b.len() {
            std::mem::swap(&mut a, &mut b);
        }
        let mut out = Vec::with_capacity(a.len() + 1);
        out.extend_from_slice(a);
        let (low, high) = out.split_at_mut(b.len());
        let mut carry = false;
        for (slot, &rhs) in low.iter_mut().zip(b) {
            let (sum, c1) = slot.overflowing_add(rhs);
            let (sum, c2) = sum.overflowing_add(u64::from(carry));
            *slot = sum;
            carry = c1 | c2;
        }
        for slot in high {
            if !carry {
                break;
            }
            (*slot, carry) = slot.overflowing_add(1);
        }
        if carry {
            out.push(1);
        }
        Nat::from_limbs(out)
    }

    /// Subtraction; `None` when the result would be negative.
    pub fn sub(&self, other: &Nat) -> Option<Nat> {
        let (a, b) = (self.limbs(), other.limbs());
        if a.len() < b.len() {
            return None;
        }
        let mut out = a.to_vec();
        let (low, high) = out.split_at_mut(b.len());
        let mut borrow = false;
        for (slot, &rhs) in low.iter_mut().zip(b) {
            let (diff, b1) = slot.overflowing_sub(rhs);
            let (diff, b2) = diff.overflowing_sub(u64::from(borrow));
            *slot = diff;
            borrow = b1 | b2;
        }
        for slot in high {
            if !borrow {
                break;
            }
            (*slot, borrow) = slot.overflowing_sub(1);
        }
        if borrow {
            None
        } else {
            Some(Nat::from_limbs(out))
        }
    }

    /// Multiplication: schoolbook below the Karatsuba threshold, split above it.
    pub fn mul(&self, other: &Nat) -> Nat {
        if self.is_zero() || other.is_zero() {
            return Nat::zero();
        }
        // The transform wins on wide operands; below that its three passes cost more than the
        // schoolbook loops it replaces.
        // Both operands must be wide enough: a long number times a single limb is a linear
        // pass, and paying for three transforms to do it dominates everything above.
        let widest = self.limbs().len().max(other.limbs().len());
        let narrowest = self.limbs().len().min(other.limbs().len());
        if narrowest >= ntt_threshold() && widest <= ntt::MAX_NTT_LIMBS {
            let product = ntt::mul_ntt(self.limbs(), other.limbs());
            return Nat::from_limbs(product);
        }
        if self.limbs().len().min(other.limbs().len()) >= KARATSUBA_THRESHOLD {
            return self.mul_karatsuba(other);
        }
        self.mul_schoolbook(other)
    }

    /// Splits at a limb boundary, returning the low and high halves.
    fn split_at(&self, at: usize) -> (Nat, Nat) {
        if at >= self.limbs().len() {
            return (self.clone(), Nat::zero());
        }
        (
            Nat::from_limbs(self.limbs()[..at].to_vec()),
            Nat::from_limbs(self.limbs()[at..].to_vec()),
        )
    }

    fn mul_karatsuba(&self, other: &Nat) -> Nat {
        let len = self.limbs().len().max(other.limbs().len());
        let half = len / 2;
        let (a0, a1) = self.split_at(half);
        let (b0, b1) = other.split_at(half);
        let z0 = a0.mul(&b0);
        let z2 = a1.mul(&b1);
        let z1 = a0
            .add(&a1)
            .mul(&b0.add(&b1))
            .sub(&z0)
            .unwrap_or_else(Nat::zero)
            .sub(&z2)
            .unwrap_or_else(Nat::zero);
        z0.add(&z1.shift_limbs(half)).add(&z2.shift_limbs(2 * half))
    }

    fn shift_limbs(&self, count: usize) -> Nat {
        if self.is_zero() {
            return Nat::zero();
        }
        let mut limbs = vec![0u64; count];
        limbs.extend_from_slice(self.limbs());
        Nat::from_limbs(limbs)
    }

    fn mul_schoolbook(&self, other: &Nat) -> Nat {
        let right = other.limbs();
        let mut out = vec![0u64; self.limbs().len() + right.len()];
        for (i, &a) in self.limbs().iter().enumerate() {
            if a == 0 {
                continue;
            }
            let mut carry: u128 = 0;
            for (j, &b) in right.iter().enumerate() {
                let t = (a as u128) * (b as u128) + (out[i + j] as u128) + carry;
                out[i + j] = t as u64;
                carry = t >> 64;
            }
            let mut k = i + right.len();
            while carry != 0 {
                let t = out[k] as u128 + carry;
                out[k] = t as u64;
                carry = t >> 64;
                k += 1;
            }
        }
        Nat::from_limbs(out)
    }

    /// Division returning quotient and remainder; `None` on a zero divisor.
    ///
    /// Balanced wide inputs share a short reciprocal across two blocks.
    /// On fallback, sufficiently wide inputs try Burnikel-Ziegler. Its
    /// answer is *verified* (`q*d + r == n` and `r < d`) before it is published; anything else
    /// falls back to long division, so the result is exact whatever the fast path does.
    pub fn div_rem(&self, divisor: &Nat) -> Option<(Nat, Nat)> {
        // Short quotients need only a few long-division steps.
        let width = divisor.limbs().len();
        let p = self.limb_count().saturating_sub(width);
        if (4096..=ntt::MAX_NTT_LIMBS).contains(&width) && (width / 2..=width + 1).contains(&p) {
            let result = if selective::project::enabled() {
                selective::project::divide(self, divisor)
            } else {
                selective::split::divide(self, divisor)
            };
            if result.is_some() {
                return result;
            }
        }
        if width >= BZ_THRESHOLD && p >= width / 4 {
            if let Some((q, r)) = bz::div_rem_bz(self.limbs(), divisor.limbs()) {
                let quotient = Nat::from_limbs(q);
                let remainder = Nat::from_limbs(r);
                let check = quotient.mul(divisor).add(&remainder);
                if check == *self && remainder < *divisor {
                    return Some((quotient, remainder));
                }
            }
        }
        self.div_rem_knuth(divisor)
    }

    /// Long division (Knuth algorithm D); the base case and the fallback.
    pub(crate) fn div_rem_knuth(&self, divisor: &Nat) -> Option<(Nat, Nat)> {
        if divisor.is_zero() {
            return None;
        }
        match self.cmp(divisor) {
            Ordering::Less => return Some((Nat::zero(), self.clone())),
            Ordering::Equal => return Some((Nat::from_u64(1), Nat::zero())),
            Ordering::Greater => {}
        }
        if divisor.limbs().len() == 1 {
            let (q, r) = self.div_small(divisor.limbs()[0]);
            return Some((q, Nat::from_u64(r)));
        }
        let n = divisor.limbs().len();
        let m = self.limbs().len() - n;
        // Knuth algorithm D: normalise so the divisor's top bit is set.
        let shift = divisor.limbs()[n - 1].leading_zeros();
        let v = shift_left(divisor, shift);
        let mut u = shift_left(self, shift);
        u.limbs_mut().resize(self.limbs().len() + 1, 0);
        let b: u128 = 1u128 << 64;
        let u = u.limbs_mut();
        let v_top = v.limbs()[n - 1] as u128;
        let v_next = v.limbs()[n - 2] as u128;
        let v_slice = &v.limbs()[..n];
        let mut q = vec![0u64; m + 1];
        for j in (0..=m).rev() {
            let numerator = ((u[j + n] as u128) << 64) | u[j + n - 1] as u128;
            let mut qhat = numerator / v_top;
            let mut rhat = numerator % v_top;
            let u_next = u[j + n - 2] as u128;
            while qhat >= b || qhat * v_next > (rhat << 64) | u_next {
                qhat -= 1;
                rhat += v_top;
                if rhat >= b {
                    break;
                }
            }
            // Multiply and subtract over slice pairs: no indexing, no i128, borrow as a flag.
            let (window, rest) = u.split_at_mut(j + n);
            let low = &mut window[j..];
            // Fold the subtraction borrow into the product carry. For
            // base B, carry <= qhat, so the product never exceeds qhat * B.
            let mut carry = 0u128;
            for (slot, &limb) in low.iter_mut().zip(v_slice) {
                let product = qhat * u128::from(limb) + carry;
                let (diff, borrow) = slot.overflowing_sub(product as u64);
                *slot = diff;
                carry = (product >> 64) + u128::from(borrow);
            }
            let (diff, borrow) = rest[0].overflowing_sub(carry as u64);
            rest[0] = diff;
            if borrow {
                // The estimate was one too large: add the divisor back.
                qhat -= 1;
                let mut carry: u128 = 0;
                for (slot, &divisor_limb) in low.iter_mut().zip(v_slice.iter()) {
                    let total = *slot as u128 + (divisor_limb as u128) + carry;
                    *slot = total as u64;
                    carry = total >> 64;
                }
                rest[0] = (rest[0] as u128 + carry) as u64;
            }
            q[j] = qhat as u64;
        }
        let quotient = Nat::from_limbs(q);
        let remainder = shift_right(&Nat::from_limbs(u[..n].to_vec()), shift);
        Some((quotient, remainder))
    }

    /// Raises to a non-negative integer power.
    pub fn pow(&self, mut exponent: u64) -> Nat {
        let mut result = Nat::from_u64(1);
        let mut base = self.clone();
        while exponent > 0 {
            if exponent & 1 == 1 {
                result = result.mul(&base);
            }
            exponent >>= 1;
            if exponent > 0 {
                base = base.mul(&base);
            }
        }
        result
    }

    /// The factorial of `n`.
    ///
    /// A balanced binary product tree: neighbours are multiplied first, so operand sizes stay even
    /// all the way up. Measured against the reference's per-worker contiguous ranges on this host,
    /// the tree was more than twice as fast (48 ms against 100 ms at 20 000!), so it is what ships
    /// even though the reference does it differently.
    pub fn factorial(n: u64) -> Nat {
        if n < 2 {
            return Nat::from_u64(1);
        }
        product_range(2, n)
    }

    /// Multiplies by ten raised to `exponent`.
    pub fn mul_pow10(&self, exponent: usize) -> Nat {
        if self.is_zero() {
            return Nat::zero();
        }
        let mut result = self.clone();
        let mut remaining = exponent;
        // A limb shift would multiply by 2^64, not 10^19, so scale by the decimal chunk.
        while remaining >= DEC_DIGITS {
            result = result.mul_small(DEC_CHUNK);
            remaining -= DEC_DIGITS;
        }
        if remaining > 0 {
            let mut factor: u64 = 1;
            for _ in 0..remaining {
                factor *= 10;
            }
            result = result.mul_small(factor);
        }
        result
    }

    /// The value as a u64, when it fits.
    pub fn to_u64(&self) -> Option<u64> {
        match self.limbs().len() {
            0 => Some(0),
            1 => Some(self.limbs()[0]),
            _ => None,
        }
    }

    /// Multiplies by a single limb.
    pub(crate) fn mul_small(&self, factor: u64) -> Nat {
        if factor == 0 || self.is_zero() {
            return Nat::zero();
        }
        let mut out = Vec::with_capacity(self.limbs().len() + 1);
        let mut carry: u128 = 0;
        for &limb in self.limbs() {
            let t = (limb as u128) * (factor as u128) + carry;
            out.push(t as u64);
            carry = t >> 64;
        }
        if carry != 0 {
            out.push(carry as u64);
        }
        Nat::from_limbs(out)
    }

    /// Adds a single limb.
    fn add_small(&self, value: u64) -> Nat {
        if value == 0 {
            return self.clone();
        }
        let mut out = self.limbs().to_vec();
        let mut carry = value;
        let mut i = 0usize;
        while carry != 0 {
            if i == out.len() {
                out.push(carry);
                break;
            }
            let (sum, overflow) = out[i].overflowing_add(carry);
            out[i] = sum;
            carry = u64::from(overflow);
            i += 1;
        }
        Nat::from_limbs(out)
    }

    /// Divides by a single nonzero limb, returning quotient and remainder.
    fn div_small(&self, divisor: u64) -> (Nat, u64) {
        let limbs = self.limbs();
        let mut out = vec![0u64; limbs.len()];
        let mut remainder: u128 = 0;
        for i in (0..limbs.len()).rev() {
            let current = (remainder << 64) | limbs[i] as u128;
            out[i] = (current / divisor as u128) as u64;
            remainder = current % divisor as u128;
        }
        (Nat::from_limbs(out), remainder as u64)
    }

    fn normalized(mut self) -> Nat {
        if self.limbs_cache.get().is_some() {
            while self.limbs_mut().last() == Some(&0) {
                self.limbs_mut().pop();
            }
        }
        self
    }
}

/// The product of every integer in `[lo, hi]`, by recursive halving.
///
/// Above a chunk threshold the two halves are multiplied on separate worker threads. The tree
/// shape — and therefore the result — does not depend on the scheduling, so the output is
/// identical for any thread budget.
fn product_range(lo: u64, hi: u64) -> Nat {
    if lo > hi {
        return Nat::from_u64(1);
    }
    if lo == hi {
        return Nat::from_u64(lo);
    }
    if hi - lo == 1 {
        return Nat::from_u64(lo).mul(&Nat::from_u64(hi));
    }
    let mid = lo + (hi - lo) / 2;
    let parallel = (hi - lo) > factorial_leaf() && thread_budget() > 1;
    if parallel {
        let (left, right) = std::thread::scope(|scope| {
            let handle = scope.spawn(|| product_range(lo, mid));
            let right = product_range(mid + 1, hi);
            (handle.join().expect("worker"), right)
        });
        left.mul(&right)
    } else {
        product_range(lo, mid).mul(&product_range(mid + 1, hi))
    }
}

/// Range width above which the factorial tree forks; overridable so the leaf size can be
/// measured rather than guessed.
fn factorial_leaf() -> u64 {
    static VALUE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        std::env::var("LOVELACE_FACTORIAL_LEAF")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(2048)
    })
}

/// Decimal digits to limbs.
pub(crate) fn parse_limbs(text: &str) -> Vec<u64> {
    let digits = text.trim_start_matches('0');
    if digits.is_empty() {
        return Vec::new();
    }
    parse_digits(digits.as_bytes()).limbs().to_vec()
}

/// Limbs to decimal digits, by splitting on a power of ten and recursing.
///
/// The two halves are rendered on separate workers above a threshold; the tree shape does not
/// depend on scheduling, so the digits are identical for any worker budget.
fn render_decimal(limbs: &[u64]) -> String {
    render_decimal_depth(limbs, 0)
}

fn render_decimal_depth(limbs: &[u64], depth: usize) -> String {
    let value = Nat::from_limbs(limbs.to_vec());
    if value.limbs().is_empty() {
        return "0".to_string();
    }
    if value.limbs().len() <= 2 {
        return value.to_decimal_direct();
    }
    let digits = value.approx_digits();
    let half = digits / 2;
    if half == 0 {
        return value.to_decimal_direct();
    }
    let divisor = pow10(half);
    match value.div_rem(&divisor) {
        Some((q, r)) => {
            let parallel = depth < 3 && half >= PARALLEL_RENDER_THRESHOLD && thread_budget() > 1;
            let (left, right) = if parallel {
                std::thread::scope(|scope| {
                    let handle = scope.spawn(|| render_decimal_depth(q.limbs(), depth + 1));
                    let right = render_decimal_depth(r.limbs(), depth + 1);
                    (handle.join().expect("worker"), right)
                })
            } else {
                (
                    render_decimal_depth(q.limbs(), depth + 1),
                    render_decimal_depth(r.limbs(), depth + 1),
                )
            };
            let mut padded = String::with_capacity(half.max(right.len()));
            if right.len() < half {
                for _ in 0..(half - right.len()) {
                    padded.push('0');
                }
            }
            padded.push_str(&right);
            format!("{}{}", left, padded)
        }
        None => value.to_decimal_direct(),
    }
}

/// Digit count above which the two halves of a rendering are produced on separate workers.
const PARALLEL_RENDER_THRESHOLD: usize = 20_000;

/// Parses decimal digits by splitting the string in half and recursing.
///
/// Above the threshold the two halves are parsed on separate workers, down to a bounded depth.
/// The tree shape does not depend on scheduling, so the result is identical for any budget.
fn parse_digits(bytes: &[u8]) -> Nat {
    parse_digits_depth(bytes, 0)
}

fn parse_digits_depth(bytes: &[u8], depth: usize) -> Nat {
    if bytes.len() <= DEC_DIGITS {
        return Nat::from_u64(parse_chunk(bytes));
    }
    let half = bytes.len() / 2;
    let (hi, lo) = bytes.split_at(bytes.len() - half);
    let parallel = depth < 3 && bytes.len() >= PARALLEL_PARSE_THRESHOLD && thread_budget() > 1;
    let (high, low) = if parallel {
        std::thread::scope(|scope| {
            let handle = scope.spawn(|| parse_digits_depth(hi, depth + 1));
            let low = parse_digits_depth(lo, depth + 1);
            (handle.join().expect("worker"), low)
        })
    } else {
        (
            parse_digits_depth(hi, depth + 1),
            parse_digits_depth(lo, depth + 1),
        )
    };
    high.mul(&pow10(half)).add(&low)
}

/// Width in digits above which parsing forks.
const PARALLEL_PARSE_THRESHOLD: usize = 20000;

/// Powers of ten already computed, keyed by exponent. Decimal conversion asks for the same
/// handful of exponents at every recursion level, and recomputing them was the dominant cost.
static POW10_CACHE: std::sync::OnceLock<std::sync::Mutex<Vec<(usize, Nat)>>> =
    std::sync::OnceLock::new();

/// The power of ten as a natural number.
fn pow10(exponent: usize) -> Nat {
    if exponent == 0 {
        return Nat::from_u64(1);
    }
    let cache = POW10_CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((_, value)) = guard.iter().find(|(e, _)| *e == exponent) {
            return value.clone();
        }
    }
    let value = if exponent % 2 == 0 {
        let half = pow10(exponent / 2);
        half.mul(&half)
    } else {
        pow10(exponent - 1).mul_small(10)
    };
    if let Ok(mut guard) = cache.lock() {
        if !guard.iter().any(|(e, _)| *e == exponent) {
            guard.push((exponent, value.clone()));
        }
    }
    value
}

fn parse_chunk(bytes: &[u8]) -> u64 {
    let mut value: u64 = 0;
    for &b in bytes {
        value = value * 10 + (b - b'0') as u64;
    }
    value
}

fn shift_left(value: &Nat, shift: u32) -> Nat {
    if shift == 0 {
        return value.clone();
    }
    let mut out = Vec::with_capacity(value.limbs().len() + 1);
    let mut carry: u64 = 0;
    for &limb in value.limbs() {
        out.push((limb << shift) | carry);
        carry = if shift == 64 { 0 } else { limb >> (64 - shift) };
    }
    if carry != 0 {
        out.push(carry);
    }
    Nat::from_limbs(out)
}

fn shift_right(value: &Nat, shift: u32) -> Nat {
    if shift == 0 {
        // Still normalise: the caller may hand over a slice with trailing zero limbs, and a
        // non-canonical Nat compares unequal to the same value built any other way.
        return value.clone().normalized();
    }
    let limbs = value.limbs();
    let mut out = vec![0u64; limbs.len()];
    let mut carry: u64 = 0;
    for i in (0..limbs.len()).rev() {
        let limb = limbs[i];
        out[i] = (limb >> shift) | carry;
        carry = limb << (64 - shift);
    }
    Nat::from_limbs(out)
}

impl PartialOrd for Nat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Nat {
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (self.limbs(), other.limbs());
        a.len()
            .cmp(&b.len())
            .then_with(|| a.iter().rev().cmp(b.iter().rev()))
    }
}

impl std::fmt::Display for Nat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_decimal_str())
    }
}

/// The error returned when a decimal string is not a canonical natural-number literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseNatError;

impl std::fmt::Display for ParseNatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a non-negative decimal digit string")
    }
}

impl std::error::Error for ParseNatError {}

/// The error returned when a negative signed integer is converted to a natural number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NegativeNatural;

impl std::fmt::Display for NegativeNatural {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a natural number cannot be negative")
    }
}

impl std::error::Error for NegativeNatural {}

/// The Rust equivalent of the reference's `IParsable<Natural>`: `Natural.Parse` throws a
/// `FormatException` on malformed input; Rust returns `Err` with the same refusal.
impl FromStr for Nat {
    type Err = ParseNatError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Nat::from_decimal(text).ok_or(ParseNatError)
    }
}

/// The Rust equivalent of the reference's implicit `ulong` constructor.
impl From<u64> for Nat {
    fn from(value: u64) -> Nat {
        Nat::from_u64(value)
    }
}

/// The Rust equivalent of the reference's `Natural(int)` constructor: negative values are
/// refused exactly as the reference's `ArgumentOutOfRangeException` path refuses them.
impl TryFrom<i64> for Nat {
    type Error = NegativeNatural;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        Nat::from_i64(value).ok_or(NegativeNatural)
    }
}

impl Number for Nat {
    fn zero() -> Nat {
        Nat::zero()
    }

    fn one() -> Nat {
        Nat::from_u64(1)
    }

    fn is_zero(&self) -> bool {
        Nat::is_zero(self)
    }
}

// Operator traits are implemented for references only. A by-value `impl Add for Nat` would be
// selected ahead of the existing inherent `Nat::add(&self, &Nat)` for calls such as
// `a.add(&b)` (method resolution prefers a receiver that needs no autoref), silently moving
// the operand. Reference implementations keep the operators additive and leave every existing
// call site's resolution unchanged.
impl<'b> Add<&'b Nat> for &Nat {
    type Output = Nat;

    fn add(self, rhs: &'b Nat) -> Nat {
        Nat::add(self, rhs)
    }
}

impl<'b> Sub<&'b Nat> for &Nat {
    type Output = Nat;

    fn sub(self, rhs: &'b Nat) -> Nat {
        Nat::sub(self, rhs).expect("natural subtraction underflow")
    }
}

impl<'b> Mul<&'b Nat> for &Nat {
    type Output = Nat;

    fn mul(self, rhs: &'b Nat) -> Nat {
        Nat::mul(self, rhs)
    }
}

impl<'b> Div<&'b Nat> for &Nat {
    type Output = Nat;

    fn div(self, rhs: &'b Nat) -> Nat {
        Nat::div_rem(self, rhs).expect("division by zero").0
    }
}

impl<'b> Rem<&'b Nat> for &Nat {
    type Output = Nat;

    fn rem(self, rhs: &'b Nat) -> Nat {
        Nat::div_rem(self, rhs).expect("division by zero").1
    }
}

impl AddAssign for Nat {
    fn add_assign(&mut self, rhs: Nat) {
        *self = Nat::add(self, &rhs);
    }
}

impl AddAssign<&Nat> for Nat {
    fn add_assign(&mut self, rhs: &Nat) {
        *self = Nat::add(self, rhs);
    }
}

/// The reference's `IIncrementOperators` `++`: adding one.
impl AddAssign<u64> for Nat {
    fn add_assign(&mut self, rhs: u64) {
        *self = Nat::add(self, &Nat::from_u64(rhs));
    }
}

impl SubAssign for Nat {
    fn sub_assign(&mut self, rhs: Nat) {
        *self = Nat::sub(self, &rhs).expect("natural subtraction underflow");
    }
}

impl SubAssign<&Nat> for Nat {
    fn sub_assign(&mut self, rhs: &Nat) {
        *self = Nat::sub(self, rhs).expect("natural subtraction underflow");
    }
}

/// The reference's `IDecrementOperators` `--`: subtracting one (and refusing below zero).
impl SubAssign<u64> for Nat {
    fn sub_assign(&mut self, rhs: u64) {
        *self = Nat::sub(self, &Nat::from_u64(rhs)).expect("natural subtraction underflow");
    }
}

impl MulAssign for Nat {
    fn mul_assign(&mut self, rhs: Nat) {
        *self = Nat::mul(self, &rhs);
    }
}

impl MulAssign<&Nat> for Nat {
    fn mul_assign(&mut self, rhs: &Nat) {
        *self = Nat::mul(self, rhs);
    }
}

impl DivAssign for Nat {
    fn div_assign(&mut self, rhs: Nat) {
        *self = Nat::div_rem(self, &rhs).expect("division by zero").0;
    }
}

impl DivAssign<&Nat> for Nat {
    fn div_assign(&mut self, rhs: &Nat) {
        *self = Nat::div_rem(self, rhs).expect("division by zero").0;
    }
}

impl RemAssign for Nat {
    fn rem_assign(&mut self, rhs: Nat) {
        *self = Nat::div_rem(self, &rhs).expect("division by zero").1;
    }
}

impl RemAssign<&Nat> for Nat {
    fn rem_assign(&mut self, rhs: &Nat) {
        *self = Nat::div_rem(self, rhs).expect("division by zero").1;
    }
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::Nat;

    #[test]
    fn AddSub_GivenLongCarryChains_PropagateAcrossUnequalWidths() {
        let one = Nat::from_u64(1);
        let zero = Nat::zero();
        let max = Nat::from_limbs(vec![u64::MAX; 257]);
        let power = one.shift_limbs(257);
        assert_eq!(max.add(&one), power);
        assert_eq!(one.add(&max), power);
        assert_eq!(power.sub(&one), Some(max.clone()));
        assert_eq!(max.sub(&max), Some(zero.clone()));
        assert_eq!(max.add(&zero), max);
        assert_eq!(zero.sub(&one), None);
        assert_eq!(one.sub(&Nat::from_u64(2)), None);
        assert_eq!(
            Nat::from_limbs(vec![0, 1]).sub(&Nat::from_limbs(vec![1, 1])),
            None
        );
    }

    #[test]
    fn Mul_GivenRandomSizes_CrossesTheTransformAndKaratsubaPaths() {
        // The transform path is only trustworthy if it agrees with the independent Karatsuba
        // implementation over the sizes where both are legal.
        let mut state: u64 = 0x9E3779B97F4A7C15;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for &len in &[256usize, 257, 300, 400, 512] {
            let mut a = Vec::with_capacity(len);
            for _ in 0..len {
                a.push(next() | 1);
            }
            let mut b = Vec::with_capacity(len);
            for _ in 0..len {
                b.push(next());
            }
            let left = Nat::from_limbs(a.clone());
            let right = Nat::from_limbs(b.clone());
            let via_transform = left.mul(&right);
            let via_karatsuba = left.mul_karatsuba(&right);
            assert_eq!(
                via_transform.to_decimal(),
                via_karatsuba.to_decimal(),
                "transform and Karatsuba disagree at {len} limbs"
            );
        }
    }

    #[test]
    fn zero_GivenNoArguments_ReturnsCanonicalZero() {
        let zero = Nat::zero();
        assert!(zero.is_zero());
        assert!(!zero.is_one());
        assert_eq!(zero.to_decimal(), "0");
        assert_eq!(zero.to_u64(), Some(0));
    }

    #[test]
    fn default_GivenNoArguments_EqualsZero() {
        assert_eq!(Nat::default(), Nat::zero());
    }

    #[test]
    fn from_u64_GivenZero_ReturnsZero() {
        assert_eq!(Nat::from_u64(0).to_decimal(), "0");
    }

    #[test]
    fn from_u64_GivenOne_IsOne() {
        assert!(Nat::from_u64(1).is_one());
    }

    #[test]
    fn from_u64_GivenMaximum_RoundTripsThroughU64() {
        let value = Nat::from_u64(u64::MAX);
        assert_eq!(value.to_decimal(), "18446744073709551615");
        assert_eq!(value.to_u64(), Some(u64::MAX));
    }

    #[test]
    fn from_u64_GivenLimbBoundary_EncodesTwoLimbs() {
        assert_eq!(Nat::from_u64(1_000_000_000).to_decimal(), "1000000000");
    }

    #[test]
    fn from_decimal_GivenEmptyString_ReturnsNone() {
        assert!(Nat::from_decimal("").is_none());
    }

    #[test]
    fn from_decimal_GivenNonDigit_ReturnsNone() {
        assert!(Nat::from_decimal("12a3").is_none());
    }

    #[test]
    fn from_decimal_GivenLeadingMinus_ReturnsNone() {
        assert!(Nat::from_decimal("-1").is_none());
    }

    #[test]
    fn from_decimal_GivenLeadingZeros_Canonicalizes() {
        let value = Nat::from_decimal("00000123").unwrap();
        assert_eq!(value.to_decimal(), "123");
    }

    #[test]
    fn from_decimal_GivenAllZeros_ReturnsZero() {
        let value = Nat::from_decimal("000000000000").unwrap();
        assert!(value.is_zero());
        assert_eq!(value.to_decimal(), "0");
    }

    #[test]
    fn to_decimal_GivenInteriorZeroLimb_PadsNineDigits() {
        let value = Nat::from_decimal("1000000000000000001").unwrap();
        assert_eq!(value.to_decimal(), "1000000000000000001");
    }

    #[test]
    fn add_GivenZeroOperand_ReturnsOther() {
        let value = Nat::from_decimal("12345678901234567890").unwrap();
        assert_eq!(value.add(&Nat::zero()), value);
    }

    #[test]
    fn add_GivenCarryAcrossLimbBoundary_Propagates() {
        let value = Nat::from_u64(999_999_999).add(&Nat::from_u64(1));
        assert_eq!(value.to_decimal(), "1000000000");
    }

    #[test]
    fn add_GivenCarryChainAcrossThreeLimbs_Propagates() {
        let value = Nat::from_decimal("999999999999999999")
            .unwrap()
            .add(&Nat::from_u64(1));
        assert_eq!(value.to_decimal(), "1000000000000000000");
    }

    #[test]
    fn sub_GivenLargerFromSmaller_ReturnsNone() {
        assert!(Nat::from_u64(1).sub(&Nat::from_u64(2)).is_none());
    }

    #[test]
    fn sub_GivenEqualOperands_ReturnsZero() {
        let value = Nat::from_decimal("12345678901234567890").unwrap();
        assert!(value.sub(&value).unwrap().is_zero());
    }

    #[test]
    fn sub_GivenBorrowAcrossLimbs_Propagates() {
        let value = Nat::from_decimal("1000000000000000000")
            .unwrap()
            .sub(&Nat::from_u64(1))
            .unwrap();
        assert_eq!(value.to_decimal(), "999999999999999999");
    }

    #[test]
    fn sub_GivenOneLessThanLimbBoundary_ReturnsLimbMinusOne() {
        let value = Nat::from_u64(1_000_000_000).sub(&Nat::from_u64(1)).unwrap();
        assert_eq!(value.to_decimal(), "999999999");
    }

    #[test]
    fn mul_GivenZeroOperand_ReturnsZero() {
        let product = Nat::from_decimal("98765432109876543210")
            .unwrap()
            .mul(&Nat::zero());
        assert!(product.is_zero());
    }

    #[test]
    fn mul_GivenOneOperand_ReturnsSame() {
        let value = Nat::from_decimal("98765432109876543210").unwrap();
        assert_eq!(value.mul(&Nat::from_u64(1)), value);
    }

    #[test]
    fn mul_GivenLimbBoundaryValues_ReturnsExactSquare() {
        let value = Nat::from_u64(999_999_999);
        assert_eq!(value.mul(&value).to_decimal(), "999999998000000001");
    }

    #[test]
    fn mul_GivenLargeOperands_ReturnsExactProduct() {
        let left = Nat::from_decimal("12345678901234567890").unwrap();
        let right = Nat::from_decimal("98765432109876543210").unwrap();
        assert_eq!(
            left.mul(&right).to_decimal(),
            "1219326311370217952237463801111263526900"
        );
    }

    #[test]
    fn div_rem_GivenZeroDivisor_ReturnsNone() {
        assert!(Nat::from_u64(42).div_rem(&Nat::zero()).is_none());
    }

    #[test]
    fn div_rem_GivenSmallerDividend_ReturnsZeroQuotientAndDividendRemainder() {
        let (quotient, remainder) = Nat::from_u64(42).div_rem(&Nat::from_u64(100)).unwrap();
        assert_eq!(quotient.to_decimal(), "0");
        assert_eq!(remainder.to_decimal(), "42");
    }

    #[test]
    fn div_rem_GivenExactDivision_ReturnsZeroRemainder() {
        let dividend = Nat::from_decimal("1000000000000000000").unwrap();
        let divisor = Nat::from_u64(1_000_000_000);
        let (quotient, remainder) = dividend.div_rem(&divisor).unwrap();
        assert_eq!(quotient.to_decimal(), "1000000000");
        assert!(remainder.is_zero());
    }

    #[test]
    fn div_rem_GivenRemainder_ReturnsExactQuotientAndRemainder() {
        let dividend = Nat::from_decimal("1000000000000000001").unwrap();
        let divisor = Nat::from_u64(1_000_000_000);
        let (quotient, remainder) = dividend.div_rem(&divisor).unwrap();
        assert_eq!(quotient.to_decimal(), "1000000000");
        assert_eq!(remainder.to_decimal(), "1");
    }

    #[test]
    fn div_rem_GivenMultiLimbDivisor_ReturnsExactQuotientAndRemainder() {
        let dividend = Nat::from_decimal("98765432109876543210").unwrap();
        let divisor = Nat::from_u64(123_456_789);
        let (quotient, remainder) = dividend.div_rem(&divisor).unwrap();
        assert_eq!(quotient.to_decimal(), "800000007370");
        assert_eq!(remainder.to_decimal(), "8280");
    }

    #[test]
    fn div_rem_GivenEqualOperands_ReturnsOneAndZero() {
        let value = Nat::from_decimal("12345678901234567890").unwrap();
        let (quotient, remainder) = value.div_rem(&value).unwrap();
        assert!(quotient.is_one());
        assert!(remainder.is_zero());
    }

    #[test]
    fn pow_GivenZeroExponent_ReturnsOne() {
        assert!(
            Nat::from_decimal("12345678901234567890")
                .unwrap()
                .pow(0)
                .is_one()
        );
    }

    #[test]
    fn pow_GivenZeroBaseAndZeroExponent_ReturnsOne() {
        assert!(Nat::zero().pow(0).is_one());
    }

    #[test]
    fn pow_GivenTwoToHundred_ReturnsKnownValue() {
        assert_eq!(
            Nat::from_u64(2).pow(100).to_decimal(),
            "1267650600228229401496703205376"
        );
    }

    #[test]
    fn pow_GivenZeroBaseAndPositiveExponent_ReturnsZero() {
        assert!(Nat::zero().pow(37).is_zero());
    }

    #[test]
    fn factorial_GivenZero_ReturnsOne() {
        assert!(Nat::factorial(0).is_one());
    }

    #[test]
    fn factorial_GivenOne_ReturnsOne() {
        assert!(Nat::factorial(1).is_one());
    }

    #[test]
    fn factorial_GivenTwenty_ReturnsKnownValue() {
        assert_eq!(Nat::factorial(20).to_decimal(), "2432902008176640000");
    }

    #[test]
    fn factorial_GivenHundred_Has158DigitsAndKnownValue() {
        let value = Nat::factorial(100);
        assert_eq!(value.to_decimal().len(), 158);
        assert_eq!(
            value.to_decimal(),
            "93326215443944152681699238856266700490715968264381621468592963895217599993229915608941463976156518286253697920827223758251185210916864000000000000000000000000"
        );
    }

    #[test]
    fn factorial_GivenThousand_Has2568DigitsAndKnownChecksum() {
        let text = Nat::factorial(1000).to_decimal();
        assert_eq!(text.len(), 2568);
        assert!(text.starts_with("402387260077093773543702433923"));
        let trailing_zeroes = text.bytes().rev().take_while(|byte| *byte == b'0').count();
        assert_eq!(trailing_zeroes, 249);
        let digit_sum: u32 = text.bytes().map(|byte| u32::from(byte - b'0')).sum();
        assert_eq!(digit_sum, 10539);
    }

    #[test]
    fn mul_pow10_GivenZeroExponent_ReturnsSame() {
        let value = Nat::from_decimal("12345678901234567890").unwrap();
        assert_eq!(value.mul_pow10(0), value);
    }

    #[test]
    fn mul_pow10_GivenNine_AppendsZeroLimb() {
        assert_eq!(Nat::from_u64(123).mul_pow10(9).to_decimal(), "123000000000");
    }

    #[test]
    fn mul_pow10_GivenNineteen_CrossesTwoLimbs() {
        assert_eq!(
            Nat::from_u64(42).mul_pow10(19).to_decimal(),
            "420000000000000000000"
        );
    }

    #[test]
    fn to_u64_GivenValueAboveMaximum_ReturnsNone() {
        let value = Nat::from_decimal("18446744073709551616").unwrap();
        assert_eq!(value.to_u64(), None);
    }

    #[test]
    fn ord_GivenDifferentMagnitudes_OrdersNumerically() {
        let larger = Nat::from_decimal("1000000000000000000").unwrap();
        let smaller = Nat::from_decimal("999999999999999999").unwrap();
        assert!(larger > smaller);
    }

    // ------------------------------------------------------------------
    // Ports of Lovelace.Natural.Tests. Each test reproduces the C# method's
    // concrete operands and concrete expected value. Rust has no operator
    // overloads, so the C# operators are exercised through the named methods
    // they delegate to, and a C# exception is represented by the Option/None
    // that Rust returns for the same rejected input.
    // ------------------------------------------------------------------
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    #[test]
    fn add_GivenOneTwentyThreeAndFourHundredFiftySix_Returns579() {
        // NaturalAddTests.Add_GivenTwoPositiveNumbers_ReturnsCorrectSum: 123 + 456 == "579".
        let sum = Nat::from_u64(123).add(&Nat::from_u64(456));
        assert_eq!(sum.to_decimal(), "579");
    }

    #[test]
    fn add_GivenZeroOnLeft_ReturnsOther() {
        // NaturalAddTests.Add_GivenZeroAndN_ReturnsN: 0 + 42 == "42".
        assert_eq!(Nat::zero().add(&Nat::from_u64(42)).to_decimal(), "42");
    }

    #[test]
    fn add_GivenZeroOnRight_ReturnsOther() {
        // NaturalAddTests.Add_GivenNAndZero_ReturnsN: 42 + 0 == "42".
        assert_eq!(Nat::from_u64(42).add(&Nat::zero()).to_decimal(), "42");
    }

    #[test]
    fn add_GivenCarryPropagationCases_ProduceExpectedSums() {
        // NaturalAddTests.Add_GivenCarryPropagation theory rows:
        // (9,1)=="10", (99,1)=="100", (999,1)=="1000", (999,999)=="1998".
        let cases = [
            (9_u64, 1_u64, "10"),
            (99, 1, "100"),
            (999, 1, "1000"),
            (999, 999, "1998"),
        ];
        for (left, right, expected) in cases {
            assert_eq!(
                Nat::from_u64(left).add(&Nat::from_u64(right)).to_decimal(),
                expected
            );
        }
    }

    #[test]
    fn add_GivenSingleDigitCarry_ReturnsEighteen() {
        // NaturalAddTests.Add_GivenSingleDigitCarry: 9 + 9 == "18".
        assert_eq!(Nat::from_u64(9).add(&Nat::from_u64(9)).to_decimal(), "18");
    }

    #[test]
    fn add_GivenUlongMaxPlusItself_ExceedsU64() {
        // NaturalAddTests.Add_GivenLargeNumbers: ulong.MaxValue * 2 ==
        // "36893488147419103230".
        let max = Nat::from_u64(u64::MAX);
        assert_eq!(max.add(&max).to_decimal(), "36893488147419103230");
    }

    #[test]
    fn add_GivenUlongMaxPlusOne_ReturnsPowerOfTwoTo64() {
        // NaturalAddTests.Add_GivenUlongMaxPlusOne and
        // NaturalBinaryLimbTests.Add_GivenCarryAcrossLimbBoundary both assert
        // (2^64 - 1) + 1 == 2^64 == "18446744073709551616".
        let sum = Nat::from_u64(u64::MAX).add(&Nat::from_u64(1));
        assert_eq!(sum.to_decimal(), "18446744073709551616");
    }

    #[test]
    fn add_GivenValues_IsCommutative() {
        // NaturalAddTests.Add_IsCommutative theory rows (123,456), (1,999), (0,12345).
        for (a, b) in [(123_u64, 456_u64), (1, 999), (0, 12345)] {
            let left = Nat::from_u64(a).add(&Nat::from_u64(b));
            let right = Nat::from_u64(b).add(&Nat::from_u64(a));
            assert_eq!(left.to_decimal(), right.to_decimal());
        }
    }

    #[test]
    fn add_GivenThreeValues_IsAssociative() {
        // NaturalAddTests.Add_IsAssociative theory rows:
        // (1,2,3), (100,200,300), (999,1,1000).
        for (a, b, c) in [(1_u64, 2_u64, 3_u64), (100, 200, 300), (999, 1, 1000)] {
            let na = Nat::from_u64(a);
            let nb = Nat::from_u64(b);
            let nc = Nat::from_u64(c);
            assert_eq!(
                na.add(&nb).add(&nc).to_decimal(),
                na.add(&nb.add(&nc)).to_decimal()
            );
        }
    }

    #[test]
    fn add_GivenResults_StartWithNonZeroDigit() {
        // NaturalAddTests.Add_GivenResult_HasNoLeadingZeros theory rows:
        // (5,5), (100,900), (999,1) must not start with '0'.
        for (a, b) in [(5_u64, 5_u64), (100, 900), (999, 1)] {
            let text = Nat::from_u64(a).add(&Nat::from_u64(b)).to_decimal();
            assert!(!text.starts_with('0'), "result {text} has a leading zero");
        }
    }

    #[test]
    fn sub_GivenTenMinusThree_ReturnsSeven() {
        // NaturalSubtractTests.Subtract_GivenLargerMinusSmallerNumber: 10 - 3 == "7".
        assert_eq!(
            Nat::from_u64(10)
                .sub(&Nat::from_u64(3))
                .unwrap()
                .to_decimal(),
            "7"
        );
    }

    #[test]
    fn sub_GivenEqualFive_ReturnsZero() {
        // NaturalSubtractTests.Subtract_GivenEqualNumbers: 5 - 5 is zero.
        let value = Nat::from_u64(5).sub(&Nat::from_u64(5)).unwrap();
        assert!(value.is_zero());
    }

    #[test]
    fn sub_GivenFortyTwoMinusZero_ReturnsFortyTwo() {
        // NaturalSubtractTests.Subtract_GivenSubtractZero_ReturnsSelf: 42 - 0 == "42".
        assert_eq!(
            Nat::from_u64(42).sub(&Nat::zero()).unwrap().to_decimal(),
            "42"
        );
    }

    #[test]
    fn sub_GivenBorrowPropagationCases_ProduceExpectedDifferences() {
        // NaturalSubtractTests.Subtract_GivenBorrowPropagation rows:
        // (1000,1)=="999", (1000,100)=="900", (1000,999)=="1".
        let cases = [
            (1000_u64, 1_u64, "999"),
            (1000, 100, "900"),
            (1000, 999, "1"),
        ];
        for (left, right, expected) in cases {
            assert_eq!(
                Nat::from_u64(left)
                    .sub(&Nat::from_u64(right))
                    .unwrap()
                    .to_decimal(),
                expected
            );
        }
    }

    #[test]
    fn sub_GivenThreeMinusTen_ReturnsNone() {
        // NaturalSubtractTests.Subtract_GivenSmallerMinusLarger: 3 - 10 throws
        // InvalidOperationException; Rust reports the same rejection as None.
        assert!(Nat::from_u64(3).sub(&Nat::from_u64(10)).is_none());
    }

    #[test]
    fn sub_GivenZeroMinusOne_ReturnsNone() {
        // NaturalSubtractTests.Subtract_GivenZeroMinusNonZero: 0 - 1 is rejected.
        assert!(Nat::zero().sub(&Nat::from_u64(1)).is_none());
    }

    #[test]
    fn sub_GivenUlongMaxMinusOne_ReturnsUlongMaxMinusOne() {
        // NaturalSubtractTests.Subtract_GivenLargeNumbers:
        // 18446744073709551615 - 1 == "18446744073709551614".
        let difference = Nat::from_u64(u64::MAX).sub(&Nat::from_u64(1)).unwrap();
        assert_eq!(difference.to_decimal(), "18446744073709551614");
    }

    #[test]
    fn sub_GivenHundredMinusNinetyNine_ReturnsOne() {
        // NaturalSubtractTests.Subtract_GivenResult_HasNoLeadingZeros:
        // 100 - 99 == "1".
        assert_eq!(
            Nat::from_u64(100)
                .sub(&Nat::from_u64(99))
                .unwrap()
                .to_decimal(),
            "1"
        );
    }

    #[test]
    fn sub_GivenPowerOfTwoTo64MinusOne_ReturnsUlongMax() {
        // NaturalBinaryLimbTests.Sub_GivenBorrowAcrossLimbBoundary:
        // 2^64 - 1 == 18446744073709551615.
        let power = Nat::from_decimal("18446744073709551616").unwrap();
        let difference = power.sub(&Nat::from_u64(1)).unwrap();
        assert_eq!(difference, Nat::from_u64(u64::MAX));
        assert_eq!(difference.to_decimal(), "18446744073709551615");
    }

    #[test]
    fn mul_GivenTwelveAndThirtyFour_ReturnsFourHundredEight() {
        // NaturalMultiplyTests.Multiply_GivenTwoPositiveNumbers: 12 * 34 == "408".
        assert_eq!(
            Nat::from_u64(12).mul(&Nat::from_u64(34)).to_decimal(),
            "408"
        );
    }

    #[test]
    fn mul_GivenZeroOperandCases_ReturnsZero() {
        // NaturalMultiplyTests.Multiply_GivenZeroAndN (0 * 987) and
        // Multiply_GivenNAndZero (987 * 0) both produce zero.
        assert!(Nat::zero().mul(&Nat::from_u64(987)).is_zero());
        assert!(Nat::from_u64(987).mul(&Nat::zero()).is_zero());
    }

    #[test]
    fn mul_GivenOneOperand_ReturnsOriginal() {
        // NaturalMultiplyTests.Multiply_GivenOneAndN (1 * 123456789) and
        // Multiply_GivenNAndOne (987654321 * 1).
        assert_eq!(
            Nat::from_u64(1)
                .mul(&Nat::from_u64(123_456_789))
                .to_decimal(),
            "123456789"
        );
        assert_eq!(
            Nat::from_u64(987_654_321)
                .mul(&Nat::from_u64(1))
                .to_decimal(),
            "987654321"
        );
    }

    #[test]
    fn mul_GivenNineTimesNine_ReturnsEightyOne() {
        // NaturalMultiplyTests.Multiply_GivenCarryAcrossAllDigits: 9 * 9 == "81".
        assert_eq!(Nat::from_u64(9).mul(&Nat::from_u64(9)).to_decimal(), "81");
    }

    #[test]
    fn mul_GivenNinesAndPowersCases_ProduceExpectedProducts() {
        // NaturalMultiplyTests.Multiply_GivenPowersAndNinesVariants rows:
        // (99,99)=="9801", (999,999)=="998001", (1000,1000)=="1000000".
        let cases = [
            (99_u64, 99_u64, "9801"),
            (999, 999, "998001"),
            (1000, 1000, "1000000"),
        ];
        for (left, right, expected) in cases {
            assert_eq!(
                Nat::from_u64(left).mul(&Nat::from_u64(right)).to_decimal(),
                expected
            );
        }
    }

    #[test]
    fn mul_GivenValues_IsCommutative() {
        // NaturalMultiplyTests.Multiply_IsCommutative rows: (3,7), (12,34), (100,999).
        for (a, b) in [(3_u64, 7_u64), (12, 34), (100, 999)] {
            assert_eq!(
                Nat::from_u64(a).mul(&Nat::from_u64(b)).to_decimal(),
                Nat::from_u64(b).mul(&Nat::from_u64(a)).to_decimal()
            );
        }
    }

    #[test]
    fn mul_GivenUlongMaxTimesTwo_ExceedsU64() {
        // NaturalMultiplyTests.Multiply_GivenLargeNumbers:
        // 18446744073709551615 * 2 == "36893488147419103230".
        assert_eq!(
            Nat::from_u64(u64::MAX).mul(&Nat::from_u64(2)).to_decimal(),
            "36893488147419103230"
        );
    }

    #[test]
    fn mul_GivenTenBillionSquared_ReturnsTwentyOneDigitProduct() {
        // NaturalMultiplyTests.Multiply_GivenTwoLargeNumbers:
        // 10_000_000_000^2 == "100000000000000000000".
        let ten_billion = Nat::from_u64(10_000_000_000);
        assert_eq!(
            ten_billion.mul(&ten_billion).to_decimal(),
            "100000000000000000000"
        );
    }

    #[test]
    fn mul_GivenTenTimesTen_ReturnsOneHundred() {
        // NaturalMultiplyTests.Multiply_GivenResult_HasNoLeadingZeros: 10 * 10 == "100".
        assert_eq!(
            Nat::from_u64(10).mul(&Nat::from_u64(10)).to_decimal(),
            "100"
        );
    }

    #[test]
    fn mul_GivenTwentyFiveTimesFour_ReturnsOneHundred() {
        // NaturalMultiplyTests.Multiply_GivenMultiDigitCarryChain: 25 * 4 == "100".
        assert_eq!(Nat::from_u64(25).mul(&Nat::from_u64(4)).to_decimal(), "100");
    }

    #[test]
    fn mul_GivenHundredTrillionTimesTwo_ReturnsTwoHundredTrillion() {
        // NaturalMultiplyTests.Multiply_GivenFifteenDigitOperand:
        // 100000000000000 * 2 == "200000000000000".
        let value = Nat::from_decimal("100000000000000").unwrap();
        assert_eq!(value.mul(&Nat::from_u64(2)).to_decimal(), "200000000000000");
    }

    #[test]
    fn mul_GivenFifteenNinesSquared_ReturnsThirtyDigitProduct() {
        // NaturalMultiplyTests.Multiply_GivenTwoFifteenDigitNumbers:
        // (10^15 - 1)^2 == "999999999999998000000000000001".
        let value = Nat::from_decimal("999999999999999").unwrap();
        assert_eq!(
            value.mul(&value).to_decimal(),
            "999999999999998000000000000001"
        );
    }

    #[test]
    fn mul_GivenHundredFiftyDigitPowersOfTen_ReturnsThreeHundredDigitResult() {
        // NaturalMultiplyTests.Multiply_GivenHundredFiftyDigitPowersOfTen:
        // 10^150 * 10^150 == 10^300 ("1" followed by 300 zeros).
        let power = format!("1{}", "0".repeat(150));
        let value = Nat::from_decimal(&power).unwrap();
        let expected = format!("1{}", "0".repeat(300));
        assert_eq!(value.mul(&value).to_decimal(), expected);
        assert_eq!(expected.len(), 301);
    }

    #[test]
    fn mul_GivenLimbBoundarySquared_ReturnsExactSquare() {
        // NaturalBinaryLimbTests.Mul_GivenLimbOverflow: (2^64 - 1)^2 ==
        // 340282366920938463426481119284349108225.
        let max = Nat::from_u64(u64::MAX);
        assert_eq!(
            max.mul(&max).to_decimal(),
            "340282366920938463426481119284349108225"
        );
    }

    #[test]
    fn div_rem_GivenTwelveByFour_ReturnsThreeAndZero() {
        // NaturalDivideTests.DivRem_GivenExactDivision (12/4 -> 3 r 0) and
        // OperatorModulo_GivenExactDivision (12 % 4 == 0).
        let (quotient, remainder) = Nat::from_u64(12).div_rem(&Nat::from_u64(4)).unwrap();
        assert_eq!(quotient, Nat::from_u64(3));
        assert!(remainder.is_zero());
    }

    #[test]
    fn div_rem_GivenThirteenByFour_ReturnsThreeAndOne() {
        // NaturalDivideTests.DivRem_GivenNonExactDivision (13/4 -> 3 r 1) and
        // OperatorModulo_GivenNonExactDivision (13 % 4 == 1).
        let (quotient, remainder) = Nat::from_u64(13).div_rem(&Nat::from_u64(4)).unwrap();
        assert_eq!(quotient, Nat::from_u64(3));
        assert_eq!(remainder, Nat::from_u64(1));
    }

    #[test]
    fn div_rem_GivenThreeByTen_ReturnsZeroAndThree() {
        // NaturalDivideTests.DivRem_GivenDividendSmallerThanDivisor (3/10 -> 0 r 3)
        // and OperatorModulo_GivenDividendSmallerThanDivisor (3 % 10 == 3).
        let (quotient, remainder) = Nat::from_u64(3).div_rem(&Nat::from_u64(10)).unwrap();
        assert!(quotient.is_zero());
        assert_eq!(remainder, Nat::from_u64(3));
    }

    #[test]
    fn div_rem_GivenTwelveThousandThreeHundredFortyFiveByOne_ReturnsSelf() {
        // NaturalDivideTests.DivRem_GivenDivisorOne: 12345 / 1 -> 12345 r 0.
        let (quotient, remainder) = Nat::from_u64(12_345).div_rem(&Nat::from_u64(1)).unwrap();
        assert_eq!(quotient, Nat::from_u64(12_345));
        assert!(remainder.is_zero());
    }

    #[test]
    fn div_rem_GivenNinetyNineByNinetyNine_ReturnsOneAndZero() {
        // NaturalDivideTests.DivRem_GivenEqualOperands: 99 / 99 -> 1 r 0.
        let (quotient, remainder) = Nat::from_u64(99).div_rem(&Nat::from_u64(99)).unwrap();
        assert!(quotient.is_one());
        assert!(remainder.is_zero());
    }

    #[test]
    fn div_rem_GivenFiveByZero_ReturnsNone() {
        // NaturalDivideTests.DivRem_GivenDivisorZero (5 / 0) and
        // OperatorDivide_GivenDivisorZero (5 / 0) both throw DivideByZeroException;
        // Rust reports the same rejection as None.
        assert!(Nat::from_u64(5).div_rem(&Nat::zero()).is_none());
    }

    #[test]
    fn div_rem_GivenVariousInputs_MatchesCSharp() {
        // NaturalDivideTests.DivRem_GivenVariousInputs rows:
        // (100,3)->(33,1), (1000,7)->(142,6), (999,9)->(111,0), (0,5)->(0,0).
        let cases = [
            (100_u64, 3_u64, 33_u64, 1_u64),
            (1000, 7, 142, 6),
            (999, 9, 111, 0),
            (0, 5, 0, 0),
        ];
        for (dividend, divisor, expected_quotient, expected_remainder) in cases {
            let (quotient, remainder) = Nat::from_u64(dividend)
                .div_rem(&Nat::from_u64(divisor))
                .unwrap();
            assert_eq!(quotient, Nat::from_u64(expected_quotient));
            assert_eq!(remainder, Nat::from_u64(expected_remainder));
        }
    }

    #[test]
    fn div_rem_GivenTwentyByFour_ReturnsFive() {
        // NaturalDivideTests.OperatorDivide_GivenExactDivision: 20 / 4 == 5.
        let (quotient, _) = Nat::from_u64(20).div_rem(&Nat::from_u64(4)).unwrap();
        assert_eq!(quotient, Nat::from_u64(5));
    }

    #[test]
    fn div_rem_GivenSeventeenByThree_ReturnsFive() {
        // NaturalDivideTests.OperatorDivide_GivenNonExactDivision: 17 / 3 == 5.
        let (quotient, _) = Nat::from_u64(17).div_rem(&Nat::from_u64(3)).unwrap();
        assert_eq!(quotient, Nat::from_u64(5));
    }

    #[test]
    fn div_rem_GivenUlongMaxBySeven_ReturnsExpectedQuotientAndOne() {
        // NaturalDivideTests.DivRem_GivenUlongMaxValueDividend:
        // 18446744073709551615 / 7 == 2635249153387078802 remainder 1.
        let (quotient, remainder) = Nat::from_u64(u64::MAX).div_rem(&Nat::from_u64(7)).unwrap();
        assert_eq!(quotient, Nat::from_u64(2_635_249_153_387_078_802));
        assert_eq!(remainder, Nat::from_u64(1));
    }

    #[test]
    fn div_rem_GivenProductByPrime_ReturnsOriginalAndZero() {
        // NaturalDivideTests.DivRem_GivenProductAsDividend:
        // (1_000_000_000 * 999_999_937) / 999_999_937 == 1_000_000_000 r 0.
        let a = Nat::from_u64(1_000_000_000);
        let b = Nat::from_u64(999_999_937);
        let product = a.mul(&b);
        let (quotient, remainder) = product.div_rem(&b).unwrap();
        assert_eq!(quotient, a);
        assert!(remainder.is_zero());
    }

    #[test]
    fn factorial_GivenFive_ReturnsOneHundredTwenty() {
        // NaturalFactorialTests.Factorial_GivenSmallValue: 5! == 120.
        assert_eq!(Nat::factorial(5), Nat::from_u64(120));
    }

    #[test]
    fn factorial_GivenTen_ReturnsThreeMillionSixHundredTwentyEightThousandEightHundred() {
        // NaturalFactorialTests.Factorial_Given10: 10! == "3628800".
        assert_eq!(Nat::factorial(10).to_decimal(), "3628800");
    }

    #[test]
    fn factorial_GivenTwentyOne_ReturnsBeyondUlongMax() {
        // NaturalFactorialTests.Factorial_GivenLargeValue: 21! == "51090942171709440000".
        assert_eq!(Nat::factorial(21).to_decimal(), "51090942171709440000");
    }

    #[test]
    fn pow_GivenSevenToZero_ReturnsOne() {
        // NaturalPowTests.Pow_GivenExponentZero: 7^0 == 1.
        assert_eq!(Nat::from_u64(7).pow(0), Nat::from_u64(1));
    }

    #[test]
    fn pow_GivenThirteenToOne_ReturnsThirteen() {
        // NaturalPowTests.Pow_GivenExponentOne: 13^1 == 13.
        assert_eq!(Nat::from_u64(13).pow(1), Nat::from_u64(13));
    }

    #[test]
    fn pow_GivenTwoToTen_ReturnsOneThousandTwentyFour() {
        // NaturalPowTests.Pow_GivenKnownValue: 2^10 == 1024.
        assert_eq!(Nat::from_u64(2).pow(10), Nat::from_u64(1024));
    }

    #[test]
    fn pow_GivenZeroToFive_ReturnsZero() {
        // NaturalPowTests.Pow_GivenBaseZeroAndNonZeroExponent: 0^5 == 0.
        assert!(Nat::zero().pow(5).is_zero());
    }

    #[test]
    fn pow_GivenTwoToSixtyFour_ReturnsPowerOfTwoBeyondU64() {
        // NaturalPowTests.Pow_GivenLargeExponent: 2^64 == "18446744073709551616".
        assert_eq!(
            Nat::from_u64(2).pow(64).to_decimal(),
            "18446744073709551616"
        );
    }

    #[test]
    fn pow_GivenThreeToSeven_ReturnsTwoThousandOneHundredEightySeven() {
        // NaturalPowTests.Pow_GivenOddExponent: 3^7 == 2187.
        assert_eq!(Nat::from_u64(3).pow(7), Nat::from_u64(2187));
    }

    #[test]
    fn pow_GivenOneToFifty_ReturnsOne() {
        // NaturalPowTests.Pow_GivenBaseOneAndAnyExponent: 1^50 == 1.
        assert_eq!(Nat::from_u64(1).pow(50), Nat::from_u64(1));
    }

    #[test]
    fn from_u64_GivenTwelveThousandThreeHundredFortyFive_Returns12345() {
        // NaturalConstructorTests.Constructor_GivenUlong_StoresCorrectDigitSequence.
        assert_eq!(Nat::from_u64(12_345).to_decimal(), "12345");
    }

    #[test]
    fn from_u64_GivenSmallValues_RoundTrip() {
        // NaturalConstructorTests.Constructor_GivenUlong_ToStringRoundTrips rows:
        // 1, 9, 10, 100, 999, 1000. Also covers Parse_GivenSingleDigit ("9") and
        // TryParse_GivenValidString ("999").
        let cases = [
            (1_u64, "1"),
            (9, "9"),
            (10, "10"),
            (100, "100"),
            (999, "999"),
            (1000, "1000"),
        ];
        for (value, expected) in cases {
            assert_eq!(Nat::from_u64(value).to_decimal(), expected);
        }
    }

    #[test]
    fn from_u64_GivenIntRangeValues_RoundTrip() {
        // NaturalConstructorTests.Constructor_GivenPositiveInt_MatchesExpectedString
        // rows 1, 42, int.MaxValue, and Constructor_GivenPositiveInt_StoresCorrectValue.
        let cases = [(1_u64, "1"), (42, "42"), (2_147_483_647, "2147483647")];
        for (value, expected) in cases {
            assert_eq!(Nat::from_u64(value).to_decimal(), expected);
        }
    }

    #[test]
    fn from_decimal_GivenTwelveThousandThreeHundredFortyFive_Returns12345() {
        // NaturalConstructorTests.Constructor_GivenValidString (and the span overload)
        // and NaturalParseTests.Parse_GivenValidDecimalString all parse "12345".
        let value = Nat::from_decimal("12345").unwrap();
        assert_eq!(value, Nat::from_u64(12_345));
        assert_eq!(value.to_decimal(), "12345");
    }

    #[test]
    fn from_decimal_GivenZeroLiteral_IsZero() {
        // NaturalConstructorTests.Constructor_GivenStringZero,
        // Constructor_GivenSpanZero and NaturalParseTests.Parse_GivenZeroString
        // (also TryParse_GivenZeroString).
        let value = Nat::from_decimal("0").unwrap();
        assert!(value.is_zero());
        assert_eq!(value.to_decimal(), "0");
    }

    #[test]
    fn from_decimal_GivenDoubleOhSeven_CanonicalizesToSeven() {
        // NaturalConstructorTests.Constructor_GivenStringWithLeadingZeros,
        // NaturalDecimalCacheTests.ParseToString_GivenLeadingZeros, and
        // NaturalParseTests.Parse_GivenLeadingZeros all parse "007" as "7".
        let value = Nat::from_decimal("007").unwrap();
        assert_eq!(value, Nat::from_u64(7));
        assert_eq!(value.to_decimal(), "7");
    }

    #[test]
    fn from_decimal_GivenUlongMaxLiteral_EqualsFromU64Max() {
        // NaturalParseTests.Parse_GivenLargeNumber: "18446744073709551615" == ulong.MaxValue.
        let value = Nat::from_decimal("18446744073709551615").unwrap();
        assert_eq!(value, Nat::from_u64(u64::MAX));
    }

    #[test]
    fn from_decimal_GivenPowerOfTwoTo64Literal_RoundTrips() {
        // NaturalConstructorTests.Constructor_GivenStringLargeNumber and
        // NaturalParseTests.Parse_GivenNumberBeyondUlongMax use
        // "18446744073709551616" (ulong.MaxValue + 1).
        let literal = "18446744073709551616";
        assert_eq!(Nat::from_decimal(literal).unwrap().to_decimal(), literal);
    }

    #[test]
    fn from_decimal_GivenWhitespace_ReturnsNone() {
        // NaturalParseTests.Parse_GivenWhitespaceString: "   " throws FormatException.
        assert!(Nat::from_decimal("   ").is_none());
    }

    #[test]
    fn from_decimal_GivenAlpha_ReturnsNone() {
        // NaturalParseTests.TryParse_GivenInvalidString: "abc" is rejected.
        assert!(Nat::from_decimal("abc").is_none());
    }

    #[test]
    fn from_decimal_GivenSingleDigit_ReturnsNine() {
        // NaturalParseTests.Parse_GivenSingleDigit: "9" parses to Natural(9).
        let value = Nat::from_decimal("9").unwrap();
        assert_eq!(value, Nat::from_u64(9));
        assert_eq!(value.to_decimal(), "9");
    }

    #[test]
    fn from_decimal_GivenThreeDigitLiteral_ReturnsNineHundredNinetyNine() {
        // NaturalParseTests.TryParse_GivenValidString: "999" parses to Natural(999).
        let value = Nat::from_decimal("999").unwrap();
        assert_eq!(value, Nat::from_u64(999));
        assert_eq!(value.to_decimal(), "999");
    }

    #[test]
    fn from_decimal_GivenFiveRoundTripLiterals_ReturnsOriginal() {
        // NaturalParseTests.Parse_GivenRoundTrip rows: "1", "42", "12345",
        // "9999999999999999999", "18446744073709551615".
        let literals = [
            "1",
            "42",
            "12345",
            "9999999999999999999",
            "18446744073709551615",
        ];
        for literal in literals {
            assert_eq!(Nat::from_decimal(literal).unwrap().to_decimal(), literal);
        }
    }

    #[test]
    fn clone_GivenNonZero_PreservesValue() {
        // NaturalConstructorTests.CopyConstructor_GivenNonZero_ProducesEqualValue.
        let original = Nat::from_u64(98_765);
        let copy = original.clone();
        assert_eq!(copy.to_decimal(), "98765");
        assert_eq!(copy, original);
    }

    #[test]
    fn clone_GivenZero_IsZero() {
        // NaturalConstructorTests.CopyConstructor_GivenZero_ProducesZero.
        let copy = Nat::zero().clone();
        assert!(copy.is_zero());
    }

    #[test]
    fn clone_GivenValue_IsIndependent() {
        // NaturalConstructorTests.CopyConstructor_ProducesIndependentInstance:
        // rebinding the copy to 99999 leaves the original at 12345.
        let original = Nat::from_u64(12_345);
        let copy = original.clone();
        let rebound = Nat::from_u64(99_999);
        assert_eq!(original.to_decimal(), "12345");
        assert_eq!(copy.to_decimal(), "12345");
        assert_eq!(rebound.to_decimal(), "99999");
    }

    #[test]
    fn hash_GivenEquivalentDecimalLiterals_IsEqual() {
        // NaturalDecimalCacheTests.GetHashCode_GivenEqualValues_AreEqual:
        // "000123456789" and "123456789" are equal and hash equal.
        let padded = Nat::from_decimal("000123456789").unwrap();
        let canonical = Nat::from_decimal("123456789").unwrap();
        assert_eq!(padded, canonical);
        let mut first = DefaultHasher::new();
        padded.hash(&mut first);
        let mut second = DefaultHasher::new();
        canonical.hash(&mut second);
        assert_eq!(first.finish(), second.finish());
    }

    #[test]
    fn mul_pow10_GivenSeven_AppendsSevenZeros() {
        // NaturalBinaryLimbTests.ShiftLeftDecimal_GivenK:
        // "123456789" shifted by 7 == "1234567890000000".
        let value = Nat::from_decimal("123456789").unwrap();
        assert_eq!(value.mul_pow10(7).to_decimal(), "1234567890000000");
    }

    #[test]
    fn parse_then_format_GivenLargeLiteral_RoundTrips() {
        let literal = "314159265358979323846264338327950288419716939937510";
        let value = Nat::from_decimal(literal).unwrap();
        assert_eq!(value.to_decimal(), literal);
    }
}
