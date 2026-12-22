# Phase 39 · Parallel carry propagation during CRT reconstruction

[Lean proofs](../proofs/incremental/CarryBlocks.lean) · [Rust](../lovelace-nat/src/ntt/carry.rs) · [Kernel data](carry-kernel.csv) · [Division summary](carry-division.csv) · [Paired data](carry-pairs.csv)

## From coefficients to a two-word summary

The NTT uses 32-bit digits even though Nat stores 64-bit limbs. Let $D=2^{32}$ and $B=D^2$. Each reconstructed coefficient is below $998244353·1004535809·469762049$. For any incoming carry $c<B$, the next carry $⌊(x+c)/D⌋$ is still strictly below $B-1$. Pairing adjacent steps emits one limb directly. A final odd coefficient is handled separately, since a single digit does not have enough radix to absorb an arbitrary incoming carry.

Take a block of at least two digits with place weight $W=D^n$. Write its unnormalized value as $qW+r$, with $0≤r<W$. Normalizing independently with zero input gives the limbs of $r$ and the outgoing carry $q$. With input $c$, the corrected limbs represent $(r+c)\bmod W$ and the new carry is

$$ F(c)=q+[c≥W-r]. $$

Only two results are possible because $c<B≤W$. A useful shortcut follows by writing $W=mB$ and $r=hB+l$. Overflow requires **all limbs above the lowest one to be all ones**, plus overflow in $l+c$. Rust stores the two-word summary $(q,x)$ with $x=l$ when the upper limbs are saturated and zero otherwise. Its effective threshold is $B-x$, including the unreachable threshold $B$.

For lower and upper summaries A and C the combined base is $F_C(q_A)$. The combined bias is $x_A$ exactly when $B-x_C=q_A+1$, and zero otherwise. In Rust that equality is a comparison of the upper bias with the bitwise complement of the lower base. This is ordered composition. Swapping blocks is generally invalid.

Lean 4.33.1 checked 14 theorems with only standard axioms. In particular, `exactCarry` connects sequential digit processing to integer division, `transfer` proves the summary agrees with that recurrence, `joinBlocks` handles concatenation, and `closed`, `associative` and `scan` justify regrouping valid summaries. This verifies the arithmetic model. Rust memory ownership, scheduling and translation to machine operations are covered separately by code review and tests.

## Implementation and limits

Each worker reconstructs and normalizes its own contiguous range into a disjoint output slice. It publishes a summary and corrects its words when it receives its incoming carry. The caller owns the lowest range and scans at most three additional summaries in order. Corrections can run concurrently, including when every word of a block overflows. The serial work between blocks is bounded by the worker count. Within a block, correction can still touch every limb. No per-limb prefix tree is built.

The dispatch takes the minimum of the thread budget, four workers and one worker per 16,384 complete output limbs (32,768 coefficients). Below two workers it packs directly without spawning. The first parallel case is 65,536 coefficients. This is an empirical choice. The new direct packer also removes the temporary vector of 32-bit digits. Both ordinary multiplication and prepared division use this code. The public API and reciprocal algorithms are unchanged.

## What improved in isolation?

Median microseconds for 21 rotating batches. Independent random residues cover the entire CRT range. Every output was compared with the Phase 38 digit-at-a-time packer. The speedup column isolates threading by dividing the new serial time by the dispatched time.

| Coefficients | Phase 38 | Direct serial | Phase 39 dispatched | Ratio |
|---:|---:|---:|---:|---:|
| 16,384 | 175.61 | 157.61 | 162.18 | 0.97× |
| 32,768 | 357.68 | 317.35 | 346.63 | 0.92× |
| 65,536 | 693.27 | 663.29 | 494.61 | 1.34× |
| 103,813 | 1,110.08 | 1,037.71 | 731.77 | 1.42× |
| 131,072 | 1,382.75 | 1,435.98 | 1,034.01 | 1.39× |
| 207,625 | 2,403.38 | 2,106.05 | 1,162.94 | 1.81× |
| 262,144 | 2,786.39 | 2,672.16 | 1,216.84 | 2.20× |

The first two rows exercise the same serial code twice. Differences there illustrate measurement noise. The kernel timings include reconstruction and allocation. They do not isolate the carry additions alone.

## Division with remainder

Median ms. Dividend length is twice the divisor digit count. Both RustLace versions use warmed prepared divisors. GMP, FLINT and num-bigint use ordinary division. The CPU column gives process affinity and the RustLace worker budget. Native output objects are reused. No explicit parallel implementation was added to the comparison libraries.

| CPUs | Divisor digits | Phase 38 | Phase 39 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 40,000 | 3.59 | 3.35 | 0.70 | 0.68 | 2.12 |
| 6 | 100,000 | 7.05 | 7.27 | 2.38 | 2.34 | 9.20 |
| 6 | 300,000 | 12.67 | 13.84 | 9.76 | 8.61 | 42.91 |
| 6 | 1,000,000 | 53.80 | 48.82 | 35.05 | 34.61 | 252.37 |
| 1 | 1,000,000 | 147.26 | 146.90 | 33.48 | 32.70 | 255.71 |

Each size uses seed 12, five fresh pairs of plans and six calls per plan with rotating engine order. Only the last five calls per plan enter the table. Setup is substantial. At one million digits on six CPUs, Phase 39 took a median 358.84 ms to construct and 75.82 ms for its first call. Plan construction is measured separately. Smaller prepared products through 300,000 digits stay below the parallel packing threshold on warm calls.

A second test used seeds 13–15 and nine changing dividends per divisor. The driver alternates revision order and checks complete outputs on every pair. Batched timings cover at least 3 ms. The statistic is the median paired ratio, Phase 38 time divided by Phase 39 time.

| Divisor digits | Six-CPU ratio | Phase 39 wins |
|---:|---:|---:|
| 100,000 | 1.048× | 16/27 |
| 300,000 | 0.992× | 12/27 |
| 500,000 | 0.978× | 12/27 |
| 1,000,000 | 1.029× | 17/27 |

The fixed million-digit gain of 1.10× fell to 1.03× on changing dividends. At 500,000 digits the paired median slightly favored Phase 38. These results support a kernel improvement and show how little of it may survive the rest of a division.

## Equal-width multiplication

Median ms over 15 rotating observations after warmup on seed 16. All inputs and products were checked outside timing. [Raw multiplication timings](carry-multiply.csv) and [single-CPU division](carry-one.csv) include every measured observation.

| CPUs | Digits each | Phase 38 | Phase 39 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300,000 | 31.69 | 32.03 | 3.07 | 3.08 | 14.34 |
| 1 | 500,000 | 69.75 | 69.88 | 5.80 | 5.60 | 30.20 |
| 1 | 1,000,000 | 146.87 | 152.65 | 12.24 | 11.32 | 87.46 |
| 6 | 300,000 | 10.81 | 11.92 | 3.30 | 3.32 | 16.10 |
| 6 | 500,000 | 20.93 | 21.32 | 5.82 | 5.82 | 31.48 |
| 6 | 1,000,000 | 54.46 | 44.72 | 12.31 | 11.28 | 94.71 |

On six CPUs the million-digit product improved by 1.22×, while the two smaller sizes were slower. On one CPU the million-digit product took 3.9% longer. This shared-host run supplies no evidence of a general serial speedup.

## Reproduction

Baseline [Phase 38](parallel-high.md) at ef90e170b86012885cd8ed7bc040c21a27c383fe. Shared Linux x86-64 AMD EPYC 9V74, CPUs 1–6 or CPU 1, optimized rustc 1.100.1, GCC 14.2, GMP 6.3.0 and FLINT 3.6.0 linked from python-flint 0.9.0, num-bigint 0.5.1. FLINT can delegate large integer work to GMP. The five-way drivers compared complete outputs outside the timed regions and excluded decimal conversion. CSV timing units are ns.

```sh
lean -DwarningAsError=true proofs/incremental/CarryBlocks.lean
cargo test --release -p lovelace-nat ntt::carry
cargo test --workspace --exclude lovelace-desktop
```
