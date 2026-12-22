# Phase 42 · Exact modular multiplication by a fixed root

[Lean proof](../proofs/incremental/Reciprocal.lean) · [Rust implementation](../lovelace-nat/src/ntt/partition.rs) · [Phase 41](lazy-butterfly.md)

Warm million-digit division fell from 18.09 to 13.54 ms with six CPUs and from 61.05 to 46.93 ms with one. The comparison libraries still lead on one CPU. The new kernel uses the existing lazy range to replace each cached root with one unsigned 64-bit factor. No corrections are needed for the odd product or inverse scaling.

## Why the low word suffices

Let $B=2^{64}$ and $0≤w<p$. For every fixed multiplier w store

$$ c=\lceil Bw/p\rceil,\qquad e=cp-Bw,\qquad 0≤e<p. $$

For a variable input x, write $xc=Bq+u$ with $0≤u<B$. Then

$$ Bxw+xe=Bqp+up. $$

When $xe<B$, dividing both sides by B and taking floors gives $xw=qp+\lfloor up/B\rfloor$. Since $u<B$, the last term is below p. Uniqueness of quotient and remainder gives

$$ q=\lfloor xw/p\rfloor,\qquad xw\bmod p=\lfloor ((xc)\bmod B)p/B\rfloor. $$

Lean also proves the converse for simultaneous correctness of both formulas. The production loop only needs the second formula. Rust computes u with wrapping multiplication, then takes the high word of the 128-bit product up. The low-word wrap is intentional.

Phase 41 guarantees $x<18p$. The largest prime is 1,004,535,809, so $xe<18p^2<2^{64}$. This is why the 17-stage lazy window and global checkpoint remain in place. For the same largest p, $w=447316785$ and $x=19p-1$, the low-word formula returns 557,219,025 instead of 557,219,024. This is a counterexample to expanding the interval for arbitrary multipliers. It makes no reachability claim for a particular butterfly.

The root factor replaces the original root in the table. All three primes, both directions and widths through $2^{18}$ require 12 MiB minus 48 bytes of retained payload, up from just under 6 MiB. Metadata and prepared-divisor caches are separate. Tables initialize on demand and persist for the process lifetime. The inverse scale is computed once per transform. Larger root tables remain temporary.

## Narrow comparison and instruction selection

For the 32-bit control let $D=2^{32}$, $f=\lfloor Dw/p\rfloor$, $q=\lfloor xf/D\rfloor$. With $x<D$, Lean proves $0≤xw-qp<2p$. One subtraction suffices to canonicalize, and at $x=p,w=1$ it is necessary. The benchmark loop defers that correction. It keeps inputs below $4p<D$ by reducing the even input below $2p$ at each stage. The resulting odd residue fits in 32 bits and can be recovered by wrapping the two low-word products. This control keeps the surrounding 64-bit storage and packs f and w in one word.

[Portable controls](reciprocal-generic.csv) · [Native controls](reciprocal-native.csv). Median single-transform ms, one CPU, 24 rotating rounds after six initialization rounds for each size. Every output was checked against Phase 41. Roots only retains the old inverse scaling. The native build uses the host instruction set. These controls force the stage functions out of line for inspection.

| Target | Points | Phase 41 | Roots only | Narrow | Phase 42 |
|---|---:|---:|---:|---:|---:|
| Default | 8,192 | 0.1064 | 0.0783 | 0.0788 | 0.0771 |
| Default | 32,768 | 0.6166 | 0.4760 | 0.5154 | 0.4257 |
| Default | 131,072 | 2.6521 | 2.0340 | 2.2975 | 2.0281 |
| Default | 262,144 | 5.9668 | 4.9360 | 5.0107 | 4.6633 |
| Native | 8,192 | 0.0657 | 0.0448 | 0.0524 | 0.0439 |
| Native | 32,768 | 0.3308 | 0.2508 | 0.3395 | 0.2459 |
| Native | 131,072 | 1.6531 | 1.4160 | 1.3583 | 1.3253 |
| Native | 262,144 | 3.5244 | 2.7652 | 2.9790 | 2.9148 |

The narrow control generated packed multiplies (pmuludq on the default target and vpmuludq on the native target). The default Phase 42 loop used packed instructions for part of the low product and scalar mulq for the high word. Despite the narrower loop's SIMD instructions, Phase 42 had the lower median at every tested size on both targets. Most of the gain came from replacing root multiplication. At the largest native size the roots-only control led Phase 42. The full division and multiplication comparisons below use the default target.

## Exact division with remainder

[Six-CPU summary](reciprocal-joint-summary.csv) · [One-CPU summary](reciprocal-one-summary.csv)

Fixed inputs with twice as many dividend digits as divisor digits. The times are median ms over 25 warm observations from five fresh RustLace plan pairs. Each pair ran six divisions with rotating engine order, excluding the first per plan from the table. Native output buffers were reused. GMP, FLINT and num-bigint ran ordinary division. CPU count is process affinity and the RustLace worker budget. It does not imply equal CPU consumption.

| CPUs | Divisor digits | Phase 41 | Phase 42 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 40,000 | 1.36 | 1.09 | 0.69 | 0.66 | 1.90 |
| 6 | 100,000 | 2.78 | 2.40 | 2.14 | 2.13 | 8.06 |
| 6 | 300,000 | 4.80 | 4.07 | 8.01 | 8.18 | 38.55 |
| 6 | 1,000,000 | 18.09 | 13.54 | 32.32 | 32.03 | 235.11 |
| 1 | 1,000,000 | 61.05 | 46.93 | 35.52 | 34.49 | 267.78 |

The million-digit plan on six CPUs took a median 168.02 ms to build and its first division took 25.12 ms. On one CPU, construction took 331.04 ms and the first call took 76.91 ms. Each number is a separate median. Later plans can reuse the process-wide tables.

### Changing dividends

[Paired raw data](reciprocal-final.csv). Each of three seeds supplied one divisor and nine changing dividends generated by successively subtracting floor(N/113) from N. Both plans were primed. Six CPUs, alternating revision order and batches of at least 3 ms. Phase 42 won 115 of 135 pairs. Speedups are median paired ratios.

| Divisor digits | Phase 41 ms | Phase 42 ms | Speedup | Wins |
|---:|---:|---:|---:|---:|
| 40,000 | 1.589 | 1.287 | 1.265× | 24/27 |
| 100,000 | 3.553 | 3.028 | 1.145× | 19/27 |
| 300,000 | 4.748 | 3.957 | 1.196× | 22/27 |
| 500,000 | 9.342 | 7.587 | 1.232× | 26/27 |
| 1,000,000 | 17.939 | 14.064 | 1.285× | 24/27 |

### Preparation included

[Raw cumulative trials](reciprocal-pay.csv). Three new plans in one process, each with 40 repetitions of the same two-million-digit dividend and million-digit divisor. The crossover is the first call count at which cumulative Phase 42 latency including plan construction leads through the end of that trial. Results are specific to this workload.

| Trial | Setup ms | First division ms | Crossover vs GMP | Crossover vs FLINT | Phase 42 total ms | GMP total ms | FLINT total ms |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 275.33 | 38.33 | 14 | 17 | 1,095.47 | 1,507.71 | 1,482.12 |
| 2 | 196.06 | 22.28 | 11 | 10 | 854.20 | 1,408.70 | 1,456.85 |
| 3 | 201.82 | 27.77 | 10 | 11 | 896.70 | 1,459.57 | 1,389.20 |

A separate ordinary RustLace division after each trial took 195.48, 194.75 and 212.41 ms. One-off division remains substantially slower than GMP or FLINT.

## Equal-width multiplication

[Raw timings](reciprocal-multiply.csv). Median ms over 15 rotating rounds after warmup, without prepared operands.

| CPUs | Digits each | Phase 41 | Phase 42 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 300,000 | 4.74 | 3.55 | 3.51 | 3.13 | 15.59 |
| 6 | 500,000 | 8.89 | 6.45 | 5.90 | 5.92 | 33.59 |
| 6 | 1,000,000 | 19.84 | 13.98 | 12.71 | 11.82 | 89.20 |
| 1 | 300,000 | 12.75 | 9.80 | 3.09 | 3.05 | 15.90 |
| 1 | 500,000 | 25.62 | 20.20 | 6.02 | 5.73 | 31.92 |
| 1 | 1,000,000 | 56.92 | 43.19 | 12.25 | 10.88 | 87.18 |

## Verification and environment

Baseline 496e549ebea0a26676e1423eb3c023a46dfcfc7d. Shared Linux x86-64 AMD EPYC 9V74, CPU 1 or CPUs 1–6, optimized rustc 1.100.1 with default target unless marked native. GMP 6.3.0 and FLINT 3.6.0 from python-flint 0.9.0, num-bigint 0.5.1. FLINT can delegate to GMP. All full outputs checked outside timing. Decimal conversion excluded. Seeds 41–43 for changing inputs, 44 for fixed division, 45 for multiplication and 36 for cumulative trials. CSV timing units are nanoseconds.

Lean 4.33.1 checked 13 theorems with only standard axioms. They cover the arithmetic model. Rust tests independently check exact products, quotient estimates, the failure outside the interval, cache access, partition joins and round trips.

```sh
lean -DwarningAsError=true proofs/incremental/Reciprocal.lean
cargo test --release -p lovelace-nat ntt::partition
cargo test --workspace --exclude lovelace-desktop
```
