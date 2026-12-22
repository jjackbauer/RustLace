# Phase 37 · Reusing the divisor in cyclic remainder recovery

[Lean proof](../proofs/incremental/DivisorReuse.lean) · [NTT implementation](../lovelace-nat/src/ntt.rs) · [Prepared division](../lovelace-nat/src/selective.rs) · [Five-way results](divisor-reuse.csv)

For a two-million-digit dividend and a million-digit divisor, warm division with remainder fell from 169.71 to 141.01 ms in the rotating comparison. Preparing a plan for just one division still costs much more than an ordinary division.

## When reuse pays

[Phase 36](high-product.md) reuses the reciprocal in the quotient estimate. Phase 37 reuses the original divisor in the subsequent cyclic product. For one immutable divisor and transform length, let M be the uncached cost, H the cost on a hit including lookup, and E the extra cost of filling and retaining the cache above an ordinary first call. Use consistent nonnegative integer units. For h hits after the first call, the totals are

$$ C_{36}=(h+1)M,\qquad C_{37}=M+E+hH. $$

Lean proves that if H is at least M there is no strict saving. Otherwise the first profitable **total call count** is

$$ 2+\left\lfloor\frac{E}{M-H}\right\rfloor. $$

The floor matters when savings exactly recover the cost. For several lengths, sum E + hH over active lengths and compare with the sum of hM. Common work cancels. These are conditional cost theorems. Variable system load, plan construction differences and cache pressure can change observed results. Rust fills lazily on the first eligible call without predicting future traffic.

For each prime, substituting a stored forward transform equal to the current divisor transform preserves the deterministic product and inverse result. The Rust plan owns one divisor and indexes the cache by point count and prime. OnceLock publishes each vector once and concurrent calls borrow it. Every compatible hit skips three forward transforms. When two forwards of durations a and b run concurrently, removing b ideally saves only max(a,b) − a. The retained vectors add 24 bytes per point, 3 MiB for the million-digit case and strictly under 6 MiB across all supported lengths per plan, excluding metadata and the existing reciprocal cache. Fallback calls allocate no new spectra. The Lean proofs assume valid stored values and do not verify the Rust implementation.

## One CPU, fixed inputs

Median milliseconds for a dividend with twice the divisor digit count. The last column divides Phase 36 time by Phase 37 time.

| Divisor digits | Warm 36 | Warm 37 | GMP | FLINT | num-bigint | Speedup |
|---:|---:|---:|---:|---:|---:|---:|
| 40,000 | 7.72 | 6.81 | 0.78 | 0.70 | 2.08 | 1.133× |
| 100,000 | 16.95 | 14.70 | 3.41 | 3.39 | 12.07 | 1.153× |
| 300,000 | 35.64 | 30.39 | 7.83 | 7.74 | 36.94 | 1.173× |
| 1,000,000 | 169.71 | 141.01 | 31.37 | 31.78 | 239.25 | 1.204× |

Each size ran in one process with five fresh pairs of plans. Construction order alternated and engine order rotated on each call. The first division fills the caches. The table uses calls two through six, 25 observations per engine on one seeded input. Native outputs are reused. GMP and FLINT use ordinary division, and FLINT can use GMP internally. All engines agreed on both full outputs. Conversion and comparison were outside the timer.

### How quickly did it pay back?

Times below are separate medians in ms. Wins count trials with lower cumulative Phase 37 time, out of five. The two-call column includes the first fill and excludes construction. The last column includes construction and six divisions.

| Digits | Build 36 | Build 37 | First 36 | First 37 | Two-call wins | Build + six wins |
|---:|---:|---:|---:|---:|---:|---:|
| 40,000 | 5.62 | 5.47 | 9.90 | 9.90 | 4 | 5 |
| 100,000 | 39.71 | 43.36 | 21.06 | 21.19 | 5 | 5 |
| 300,000 | 138.29 | 143.96 | 47.13 | 47.95 | 4 | 2 |
| 1,000,000 | 804.02 | 862.22 | 212.33 | 214.12 | 4 | 3 |

The second call recovered the incremental cost in 17 of 20 trials with plans already constructed. The construction algorithm is shared, yet its measured variance can dominate a short series. The CSV gives wins for every prefix from one to six. There is no reliable universal end-to-end crossover here.

## Changing dividends and controls

[Paired runs](divisor-reuse-pairs.csv) alternate revision order on nine dividends per size, starting at N and subtracting floor(N/113) each step. Both plans are primed. Values are median paired time ratios with batches of at least 3 ms.

| Digits | One CPU | Six CPUs | One-CPU wins | Six-CPU wins |
|---:|---:|---:|---:|---:|
| 40,000 | 1.162× | 1.133× | 9 | 8 |
| 100,000 | 1.216× | 1.081× | 9 | 7 |
| 300,000 | 1.167× | 1.041× | 9 | 8 |
| 1,000,000 | 1.176× | 1.081× | 9 | 7 |

Single-CPU ratios at 1,000, 10,000 and 39,450 digits were 0.994×, 0.997× and 0.997×. A separate mixed run cycled a 28,900-digit divisor through quotient widths of 1,506, 3,011 and 2,077 limbs. On nine returns per width the median ratios were 1.075× and 1.070× for the two cached lengths and 0.976× for the fallback. Each answer matched its constructed quotient and remainder.

The initial [separate-process suite](divisor-reuse-separate.csv) includes ordinary division and cold construction plus division. Three seeds per size, one at a million digits, five rounds per seed, minimum 2 ms batches. Warm ratios were 1.104×, 1.125×, 1.155× and **0.935×** at the four large widths. At a million digits Phase 37 took 182.17 ms versus 170.27 ms, and ordinary division also shifted from 900 to 1,019 ms. The rotating and changing-input comparisons reduce exposure to between-run drift. All measurements came from a shared host.

## Validation

Baseline ca8d76ae461fa405e214e53c0e6764e4415ff23d. Linux x86-64 AMD EPYC 9V74, CPU 2 or CPUs 1–6, rustc 1.100.1 optimized builds, GCC 14.2, GMP 6.3.0 and FLINT 3.6.0 from python-flint 0.9.0, num-bigint 0.5.1. CSV times are nanoseconds. Lean 4.33.1 checked ten theorems with only standard axioms. The tests cover concurrent fills, length changes, exact residual correction and fallback.

```sh
lean -DwarningAsError=true proofs/incremental/DivisorReuse.lean
cargo test --release -p lovelace-nat
cargo test --workspace --exclude lovelace-desktop
```
