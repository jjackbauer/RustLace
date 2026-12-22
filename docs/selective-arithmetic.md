# Selective arithmetic

Use `digit(1, -1000000, 97)` for the millionth fractional digit of 1/97. The exact answer is 5.
Use `digits(1, -1, 6, 97)` for the exact text `010309`. Passing both integers avoids a
precision-limited intermediate. The sign is ignored. A positive position counts left from
the units place and a negative position counts right. A window always proceeds to the right.

[Phase 35 measurements](cyclic-division.md) cover cyclic remainder recovery for wide prepared divisors.

[Phase 36](high-product.md) bounds the omitted low product and measures the cost of caching reciprocal transforms.
[Phase 37](divisor-reuse.md) measures reuse of the divisor transforms in cyclic remainder recovery.
[Phase 38](parallel-high.md) splits the prepared high product across two workers per prime.
[Phase 39](carry-blocks.md) proves and measures parallel carry transfer during CRT packing.
[Phase 40](partitions.md) partitions each transform by residue class before the final merge.
[Phase 41](lazy-butterfly.md) bounds unreduced butterfly values and measures shared root-power tables.
[Phase 42](reciprocal.md) proves when precomputed multipliers give exact remainders without correction.
[Phase 43](transform-basis.md) selects the digit width and prime count for ordinary products.
[Phase 44](pruned-transforms.md) prunes zero inputs and unused inverse outputs in exact transforms.
[Phase 45](truncated-transforms.md) evaluates a frequency prefix and reconstructs from a known coefficient suffix.
[Phase 46](selective-window.md) derives interval sample requirements and certifies high-product carries.
[Phase 47](block-fusion.md) aligns multiple reciprocal products on one transform grid.
[Phase 48](reciprocal-lift.md) constructs exact reciprocals from rounded prefixes and certifies the last correction.
[Phase 49](split-division.md) uses a half-precision reciprocal across two blocks for one-off division.
[Phase 50](projected-division.md) projects the lower block before resolving the upper remainder. Enable with `LOVELACE_PROJECT_QUOTIENT=1` for experiments.
[Phase 51](worker-frontier.md) derives worker and storage bounds, then shares one forward transform across two products.
[Phase 52](dense-tiles.md) derives the hardware limits of fused transform stages and measures dense quartets.

## Which path to use

| Request | Implementation | Cost to consider |
|---|---|---|
| Render a recurring decimal | `Real::from_fraction` promotes the first 32 remainders to a hash index. | Expected linear lookup work at fixed denominator width, with one stored key per distinct remainder. The precision check still precedes cycle detection. |
| Read a fractional window | `Nat::fractional_digits` jumps to the starting remainder by repeated squaring and then streams digits. | Logarithmic in the offset plus linear in the window length, counting arithmetic operations. Single-limb denominators use two-limb products. |
| Divide repeatedly | `PreparedDivisor` stores a reciprocal for a specified maximum limb width. | Setup costs one division. Use ordinary division for small divisors and one-off requests. |
| Read a quotient digit | `QuotientDigitPlan` reads a stable source from high to low. `Nat::quotient_digit` handles decimal dispatch. | A minimal number of input reads can still cost more than dividing a number already held in binary. |

The computation cap applies to conversion to Real. Exact digit requests use the supplied
window length, independent of display precision. The interpreter checks cancellation at
entry and during output. One modular jump and individual kernel operations run to completion.
The digit iterator pads terminating decimals with zeros. Take a finite number of items.

## Exactness and read bounds

The reciprocal is the integer part of B^w / D with B = 2^64. For an input below B^w,
rounding down costs less than one quotient unit. Ignoring the lowest m − 1 input limbs
for an m-limb divisor costs less than one more. For wide operands with a leading divisor limb of at least two, the high-product path
discards a low block product worth less than half a unit. In that case the discarded input
limbs also cost less than half a unit. Both paths underestimate by at most two.
The remainder recovers the lost units. Inputs above the prepared width and single-limb
divisors use the existing divider.

For input width N, base b, output position i and K = D × b^i, the result is always zero
when K ≥ b^N. Otherwise a weight W = b^j matters exactly when bW does not divide K and
bK does not divide W. This gives a contiguous interval. The planner strips trailing base
zeros from D and tests divisibility by successive powers of b without constructing K.
Its minimum applies to exact deterministic queries on all padded inputs. The worst case
reads the entire interval. A zero prefix remainder can save the last read when the
reduced divisor has multiple digits.

```rust
use lovelace_nat::{Nat, PreparedDivisor, QuotientDigitPlan};

let d = Nat::from_u64(125);
let plan = QuotientDigitPlan::new(10, 8, &d, 1).unwrap();
assert_eq!(plan.required(), 1..5);
let digits = b"87654321"; // 12,345,678 with units first
assert_eq!(plan.evaluate(|i| Some(u64::from(digits[i] - b'0'))), Some(6));

let divisor = Nat::from_decimal(&"7".repeat(3000)).unwrap();
let a = Nat::from_decimal(&"9".repeat(6000)).unwrap();
let prepared = PreparedDivisor::new(&divisor, a.limb_count()).unwrap();
assert_eq!(prepared.div_rem(&a), a.div_rem(&divisor).unwrap());
```

## Reproduce the comparison

Run these commands from the feature checkout with the baseline commit available locally.

```sh
git worktree add --detach ../rustlace-base 4bb7f313342c044708b7061131161dd7b7d2ceb1
python tools/bench-selective.py ../rustlace-base
git worktree remove ../rustlace-base
```

The driver builds two temporary Rust programs against the respective checkouts.
Seven paired runs alternate order. Each observation doubles the batch size until it
takes at least 15 ms. The table reports median nanoseconds per operation. The ratio
is baseline time divided by branch time. Values above one favor the branch. Output
digests must agree across both programs and every run. Timings are local observations
on Linux x86-64, AMD EPYC 9V74, Rust 1.100.1, release with thin LTO.

- Period cases measure conversion and rendering of 1/D at the indicated cap. The digest
  includes period start, length and exactness.
- Window cases read 16 digits of 1/10007 after the indicated offset. The baseline has no
  direct window API. It uses scaled integer division to obtain the starting remainder,
  then scales the remainder for the requested window. The comparison measures the cost
  of materializing powers of ten. Other algorithms can also jump directly.
- Division uses a dividend twice as long as the indicated decimal divisor length. Warm
  reuses a prepared divisor. Cold includes setup. Both produce quotient and remainder.
- Tens cases use a 1,000-digit dividend. The baseline uses a pre-parsed Nat and extracts
  the tens digit by remainder. Plan uses preexisting decimal bytes and excludes setup.
  Auto uses a Nat with both representations cached and includes dispatch and planning.
  Division by 125 needs four decimal reads at worst. Division by 99 needs 999.

## Results on 21 December 2026

The benchmark processes ran on logical CPU 8. All 18 digests matched. Exact output checks
also covered the 234 release corpus cases. The Linux workspace run excluding the desktop
passed 5,560 tests. These are Rust tests. The Lean results supplied the mathematical
specifications and do not certify this Rust implementation.

| Case | Baseline ns | Branch ns | Ratio | Output digest |
|---|---:|---:|---:|---|
| period-7-30 | 7,986 | 8,572 | 0.932× | `bfd6c41740c8c8fb` |
| period-97-96 | 67,098 | 46,997 | 1.428× | `278f39762371826a` |
| period-97-97 | 61,305 | 42,729 | 1.435× | `92d6b3c2f6317ed7` |
| period-10007-5000 | 78,332,461 | 2,138,338 | 36.632× | `9bd2d7b98e779289` |
| period-10007-10007 | 316,163,373 | 4,226,365 | 74.807× | `9a0b36ac5f6942ad` |
| window-10 | 741 | 311 | 2.383× | `000caa852a7333c4` |
| window-1000 | 4,582 | 329 | 13.927× | `fd6c3f29d0dc737e` |
| window-100000 | 17,854,549 | 370 | 48255.538× | `5780fa34a408dc32` |
| divide-100-warm | 407 | 494 | 0.824× | `f7970f4d5c607a9a` |
| divide-100-cold | 409 | 986 | 0.415× | `f7970f4d5c607a9a` |
| divide-1000-warm | 5,417 | 9,171 | 0.591× | `0b867f10d4db7ede` |
| divide-1000-cold | 5,336 | 14,915 | 0.358× | `0b867f10d4db7ede` |
| divide-3000-warm | 127,428 | 67,216 | 1.896× | `1ef2bba0150670b0` |
| divide-3000-cold | 136,191 | 222,513 | 0.612× | `1ef2bba0150670b0` |
| tens-125-plan | 1,001 | 15 | 66.733× | `6634b0bda4fe8a7b` |
| tens-125-auto | 968 | 98 | 9.878× | `6634b0bda4fe8a7b` |
| tens-99-plan | 1,066 | 5,031 | 0.212× | `a4d31070d122b816` |
| tens-99-auto | 992 | 951 | 1.043× | `a4d31070d122b816` |

Long periods benefit from indexing. Sparse digit reads benefit most when the input is
already available as decimal digits. The dense 99 example explains why the automatic
path keeps ordinary limb division for dense inputs with a binary representation.
Prepared division remains opt-in. Reusing the reciprocal helped for the 3,000-digit
divisor in this sample. Preparing it for a single call cost more than ordinary division
at all three sizes. Measure representative inputs before choosing a strategy.
