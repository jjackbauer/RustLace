# Phase 33 · Limb access and division dispatch

[Arithmetic medians in ns](limb-dispatch.csv) · [Width sweep driver](../tools/limb-widths.rs) · [Division implementation](../lovelace-nat/src/bz.rs)

At one million decimal digits, addition took 45 µs instead of 257 µs. Dividing two million digits by one million took 848 ms instead of 2,467 ms. Both results include constructing the answer. Parsing and conversion to limbs were complete before timing.

## What changed

- Addition and subtraction fetch each limb slice once, copy the longer magnitude (the minuend for subtraction), and update the overlap in place. A carry or borrow visits the remaining limbs only until it clears. A final borrow reports underflow. Comparison, shifts, short division and schoolbook multiplication reuse slices as well.
- Long division borrows the normalized dividend buffer once. In base B, if the incoming carry is at most the quotient estimate q, multiplying one limb by q and adding the carry gives at most qB. At equality the low word is zero and cannot borrow. Otherwise the high word is below q, so adding a borrow still leaves a carry at most q.
- The former divider attempted Burnikel–Ziegler at 128 divisor limbs. Splits stopped at any odd width. For a divisor of n limbs the new divider chooses the smallest power of two k with 128k ≥ n, then rounds n up to a multiple of k. It shifts both inputs by the missing whole limbs plus the leading-zero count. If A = qD + r and 0 ≤ r < D, multiplying by the same positive factor preserves q and scales r by that factor. The remainder is shifted back before the existing reconstruction and range checks.
- Use long division directly for n below 10,240 or fewer than floor(n/4) extra dividend limbs. These are empirical choices. At 8,193 limbs the long-division probe took about 80 ms versus 116 ms for the padded path. At 15,572 limbs the ordering reversed at 302 ms and 143 ms. The width ratio is a heuristic for avoiding recursion on short quotients. This sweep does not establish a universal crossover.

## Independent arithmetic comparison

The baseline was e40c9d4de982cba2904e050ff073610e2b7a7c5c. Linux x86-64 AMD EPYC 9V74, CPU 2 affinity, Rust 1.100.1 release and GCC 14.2 -O3. Times below are milliseconds. Division returns both quotient and remainder. For division the stated size is the divisor length and the dividend is twice as long.

| Operation | Decimal digits | Previous | Phase 33 | GMP 6.3.0 | FLINT 3.6.0 | num-bigint 0.5.1 |
|---|---:|---:|---:|---:|---:|---:|
| Add | 1,000,000 | 0.257 | 0.045 | 0.020 | 0.021 | 0.034 |
| Subtract | 1,000,000 | 0.239 | 0.048 | 0.021 | 0.021 | 0.060 |
| Multiply | 1,000,000 | 145.82 | 143.95 | 12.24 | 11.60 | 88.36 |
| Divide | 10,000 | 1.056 | 0.416 | 0.093 | 0.092 | 0.211 |
| Divide | 100,000 | 56.14 | 37.67 | 2.40 | 2.36 | 8.20 |
| Divide | 300,000 | 185.64 | 146.60 | 8.86 | 8.82 | 38.05 |
| Divide | 1,000,000 | 2,467.46 | 847.84 | 32.25 | 32.29 | 248.68 |
| GCD | 10,000 | 108.78 | 32.07 | 0.523 | 0.533 | 5.58 |

The million-digit prepared division including preparation dropped from 2,754 to 1,138 ms. With a precomputed reciprocal the time rose from 285 to 296 ms. At 100 digits GCD rose from 48.5 to 66.3 µs. Small-input measurements need replication. The GCD algorithm itself remains Euclidean.

Five rounds per input, three seeded input sets through 300,000 digits and one at a million. Each batch doubled until at least 2 ms. The CSV reports medians of batch means. The native columns pool controls from both RustLace runs, with reusable outputs except GMP_fresh. FLINT uses GMP for large integers. The pure Rust comparator ran separately. Each driver checked complete outputs against GMP before timing. Shared host load varied during the runs. Differences of a few percent and the single subtraction win against num-bigint should be treated cautiously.

The CSV also includes exploratory selective requests. Window returns 16 digits of 1/d after skipping a million fractional places, small_window fixes d at 1,000,000,007 and digit reads the units of floor(a/100) with decimal text already available to RustLace. Empty cells indicate unmeasured cases. Speedup is previous time divided by new time.

## Reproduce the width sweep

Build the driver against each checkout using the same Rust compiler. The driver verifies division by reconstruction and the remainder bound and prints nanoseconds per call. The close case divides equal-width operands.

```sh
cargo build --release -p lovelace-nat
rustc -O --edition=2024 tools/limb-widths.rs --extern lovelace_nat=target/release/liblovelace_nat.rlib -o target/limb-widths
target/limb-widths 127 128 129 257 519 1024 2049 4095 4096 5191 8193 10239 10240 10241 15572
```
