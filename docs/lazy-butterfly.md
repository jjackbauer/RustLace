# Phase 41 · Delayed reductions in a 64-bit NTT

[Lean proof](../proofs/incremental/LazyButterfly.lean) · [Rust kernel](../lovelace-nat/src/ntt/partition.rs) · [Phase 40](partitions.md)

On six CPUs, dividing a two-million-digit integer by a prepared million-digit divisor took 21.52 ms after warmup, down from 37.91 ms. The same workload with one CPU took 68.31 ms. Ordinary million-digit multiplication took 17.29 ms on six CPUs and 59.98 ms on one.

## The bound and its limit

In a radix-two butterfly let $p$ be one of the three primes, $w$ a canonical root power and $r=bw\bmod p$. Phase 41 stores

$$ a'=a+r,\qquad b'=a+p-r. $$

Both are nonnegative. They give the same residues as the eager sum and difference. If the input representatives are below $kp$, the outputs are below $(k+1)p$. The odd product is still reduced at every stage. Starting with canonical inputs gives a bound of $(d+1)p$ after d stages.

For the largest prime $P=1004535809$, $18P^2<2^{64}$. Therefore an input below $18p$ can be multiplied safely by any canonical root or inverse scale. The kernel allows 17 consecutive stages before a checkpoint. When the transform reaches stage 18, it first normalizes all representatives. The check uses global stage width so a partition join cannot restart the count. With at most 21 stages only one checkpoint is required. Forward output is reduced once at the end. Inverse output combines reduction with scaling.

### Why a checkpoint matters

Consider the length $2^{18}$ inverse transform of the impulse $(P-1,0,\ldots,0)$. The final frequency always follows the minus branch. Each right subtree represents zero modulo P, so the unnormalized path adds P at every stage. After 18 stages its value would be $19P-1$. The inverse length modulo P is 1,004,531,977. Their product is **19,172,678,500,454,691,490**, which exceeds the maximum unsigned 64-bit value. The Rust test checks the overflow with checked multiplication and runs the protected transform across two regions. Other schedules could reduce just before scaling.

Lean 4.33.1 verified 18 theorems using only standard axioms. The model covers the residue identities, representative growth, word bounds, recurrence on the minus path, scale witness, power sequence and table payload. The mapping of a particular input to the path, the Rust code and concurrent initialization are tested separately.

## Removing the root recurrence from the inner loop

Phase 40 multiplied the current root power by the stage root on each iteration of every block. Phase 41 generates those powers once per prime, direction and stage width. Each entry fits in 32 bits. Read-only vectors are shared across partitions and plans via OnceLock. The total retained payload through width $2^{18}$ is $6·4·(2^{18}-1)$ bytes, 24 bytes below 6 MiB. This excludes metadata and existing divisor caches. Larger stages use temporary vectors. Tables persist until process exit. A fresh prepared plan in the same process can benefit from previous root initialization.

### Single-transform controls

[Raw timings](lazy-ablate.csv). Forced single-worker transforms, median ms. Every result was checked against Phase 40. The first six rounds per size cover all prime and direction combinations and are excluded. The remaining 24 rotate four implementations. Intermediate controls were generated from the two revisions for this benchmark.

| Points | Phase 40 | Delayed only | Table only | Both |
|---:|---:|---:|---:|---:|
| 8,192 | 0.2520 | 0.2654 | 0.1242 | 0.1079 |
| 32,768 | 1.2887 | 1.3634 | 0.6610 | 0.5845 |
| 131,072 | 6.0598 | 6.3043 | 3.0623 | 2.7540 |
| 262,144 | 13.4383 | 13.6473 | 6.9355 | 6.7103 |

Delaying reductions alone was slower at every tested width. Removing the serial root recurrence accounted for most of the improvement. Once the table was available the delayed form reduced median latency by another 3.2% to 13.1% relative to the table-only loop. These measurements include bit reversal and final normalization.

## Exact quotient and remainder

[Six-CPU summary](lazy-joint-summary.csv) · [Single-CPU summary](lazy-one-summary.csv) · [Changing dividends](lazy-final.csv)

Each dividend has twice the divisor's digit count. The fixed-input table uses median milliseconds over five trials and five warm calls per trial, rotating all engines. RustLace reuses a prepared divisor. GMP, FLINT and num-bigint use ordinary division. CPU count denotes process affinity and the RustLace thread budget. Native output objects are reused. These are latency comparisons with different preparation and parallelism costs.

| CPUs | Divisor digits | Phase 40 | Phase 41 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 40,000 | 2.67 | 1.67 | 0.71 | 0.69 | 2.06 |
| 6 | 100,000 | 5.12 | 3.35 | 2.36 | 2.34 | 8.46 |
| 6 | 300,000 | 7.90 | 5.55 | 8.28 | 8.07 | 39.48 |
| 6 | 1,000,000 | 37.91 | 21.52 | 35.98 | 34.66 | 272.67 |
| 1 | 1,000,000 | 124.09 | 68.31 | 38.76 | 35.98 | 267.66 |

At one million digits Phase 41 plan construction alone took 228.31 ms on six CPUs. Its first division took 35.34 ms. These are separate medians. Single-core warm division remains slower than GMP and FLINT.

A second comparison alternated the revisions on nine changing dividends per seed and three seeds per size. The driver subtracts floor(N/113) successively from N. Both plans were primed and each timed batch lasted at least 3 ms. The speedup is the median paired ratio. Phase 41 won 131 of 135 pairs.

| Digits | Phase 40 ms | Phase 41 ms | Speedup | Wins |
|---:|---:|---:|---:|---:|
| 40,000 | 2.73 | 1.69 | 1.587× | 26/27 |
| 100,000 | 5.14 | 3.36 | 1.506× | 26/27 |
| 300,000 | 9.36 | 5.18 | 1.600× | 27/27 |
| 500,000 | 16.17 | 10.21 | 1.621× | 26/27 |
| 1,000,000 | 32.56 | 18.77 | 1.705× | 26/27 |

### When did preparation pay back?

[Raw cumulative trial inputs](lazy-pay.csv). A separate million-digit divisor on six CPUs, three fresh plans in one process and 40 repeated divisions each. Execution order rotates between Phase 41, GMP and FLINT. Each crossover is the first call count at which the total time including plan construction stays below that competitor through call 40. Repeating the same dividend measures steady reuse. The changing-dividend trial above only compares the two RustLace revisions.

| Trial | Setup ms | First call ms | Crossover vs GMP | Crossover vs FLINT | Phase 41 total ms | GMP total ms | FLINT total ms |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 297.97 | 38.35 | 28 | 19 | 1,373.40 | 1,447.03 | 1,637.35 |
| 2 | 241.74 | 34.54 | 24 | 30 | 1,476.12 | 1,789.93 | 1,637.89 |
| 3 | 406.28 | 65.78 | 24 | 26 | 1,389.28 | 1,654.03 | 1,598.67 |

Phase 41 led both libraries by call 30 in all three trials. This is a workload-specific observation. A separate ordinary RustLace division with no plan after each trial took 253.59, 399.09 and 233.04 ms respectively. One-off latency remains a weakness.

## Ordinary equal-width multiplication

[Raw timings](lazy-multiply.csv). Median ms over 15 rotating rounds after one warmup, with no prepared operand.

| CPUs | Digits each | Phase 40 | Phase 41 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 300,000 | 7.03 | 4.12 | 2.94 | 2.85 | 14.18 |
| 6 | 500,000 | 13.96 | 7.72 | 5.65 | 5.47 | 29.45 |
| 6 | 1,000,000 | 33.85 | 17.29 | 11.55 | 10.95 | 88.24 |
| 1 | 300,000 | 25.21 | 12.10 | 3.14 | 2.98 | 15.12 |
| 1 | 500,000 | 52.65 | 24.77 | 5.69 | 5.62 | 31.20 |
| 1 | 1,000,000 | 125.37 | 59.98 | 12.56 | 13.56 | 106.20 |

## Environment and checks

Baseline 55ec0874a9c1d8c849cdfa8b55c380920bf18ba5. Linux x86-64, shared AMD EPYC 9V74, CPU 1 or CPUs 1–6. Optimized rustc 1.100.1, GMP 6.3.0 and FLINT 3.6.0 from python-flint 0.9.0, num-bigint 0.5.1. FLINT may delegate to GMP. All results checked outside timed regions, conversion excluded. Seeds 31–33 for paired inputs, 34 for fixed division, 35 for multiplication and 36 for cumulative trials. CSV times are ns.

```sh
lean -DwarningAsError=true proofs/incremental/LazyButterfly.lean
cargo test --release -p lovelace-nat ntt::partition
cargo test --workspace --exclude lovelace-desktop
```
