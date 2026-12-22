# Phase 52 · Arithmetic that fits the machine

[Arithmetic proof](../proofs/incremental/Reciprocal.lean) · [Tile proof](../proofs/incremental/Tiles.lean) · [Model](../proofs/incremental/check_tiles.py) · [Rust](../lovelace-nat/src/ntt/partition.rs) · [Measurements](dense-tiles.csv) · [Phase 51](worker-frontier.md)

A dense four-point tile removes three of the first four general modular products and one complete intermediate read and write. In this experiment that mattered more than replacing a wide multiplication with narrow arithmetic. The engine still stores 64-bit limbs. Transform digits, residues and machine lanes are separate design choices.

## Which arithmetic can a word hold?

Let B = 2^64, c = ceil(Bw/p), cp = Bw + e, 0 ≤ e < p. For a lazy representative x let l = xc mod B. The existing reciprocal proof gives floor(xc/B) = floor(xw/p) when xe < B. Subtracting those quotient terms yields the exact identity

    l p = B (xw mod p) + xe.

Factor B = DS. Replace l by the next strictly larger multiple of D, even when l is itself divisible by D. This adds between 1 and D to l. Therefore whenever xe + Dp < B,

    floor((floor(l/D)+1)p / S) = xw mod p.

The interesting constraint is the width of the intermediate product. Over the entire low-word domain the largest product is Sp. It fits strictly below B exactly when p < D. For the two large primes D = 2^30 is the smallest legal power of two and maximizes the remaining error allowance among legal shifts. The third prime can use 2^29. This optimality concerns the sufficient error bound for this family of formulas.

With D = 2^30 and p ≤ 1,004,535,809 the inequality holds for x < 17p. That covers inputs to the 17 consecutive lazy stages. The scale after them can see x < 18p. For p = 1,004,535,809, x = 18,081,644,559 and w = 447,316,785 the approximation is one too large. Lean proves both the positive result and this counterexample. The witness rules out a blanket guarantee over arbitrary factors. It makes no claim about which inverse lengths realize that factor.

The trial used the top 34 bits of the wrapped low word and an ordinary 64-bit multiply. In the native binary both old and new loops already contained packed multiplies (vpmullq). The prefix variant by itself delivered paired ratios of 0.972–1.008 across five lengths. It stays test-only.

## Deriving a tile

In a dense binary transform tree of size T = 2^k each internal node has one unity factor. Writing U for unity positions and G for the remaining products gives

    U(0) = G(0) = 0
    U(k+1) = 2 U(k) + 1
    G(k+1) = 2 G(k) + 2^k − 1
    U(k) = T − 1
    G(k) = k T / 2 − T + 1.

Merging two already specialized T-point tiles saves one more general product and, if the intermediates stay local, 4T word transfers relative to a separate merge. The strict break-even point is extra shuffle, spill and correction cost below one product plus 4T transfers. This additive model counts logical transfers. Physical cache misses and overlapping execution require measurement.

For T = 4 and canonical inputs a,b,c,d in bit-reversed order, form A = a+b, B′ = a+p−b, C = (c+d) mod p by one conditional subtraction, and D′ = (c+p−d)w mod p. Write A+C, B′+D′, A+p−C, B′+p−D′. The theorem `quartet` proves equality to the original lazy representatives and all four bounds below 3p. Only D′ needs a general product. Each quartet reads and writes 64 total bytes of values instead of 128 across the two stages. The difference is 16 bytes per element, before twist loads.

The Rust loop starts only at stage width two on pieces of at least eight elements. This leaves a subsequent stage for any requested output pruning. Zero-pruned starts already begin at eight. Partition joins keep their existing checkpoint schedule and the final scale retains full precision.

## Hardware constraints and a falsifiable prediction

Assume one vector per input row, L lanes of eight bytes, R registers, t reserved temporaries and C local bytes. The modeled tile fits when T+t ≤ R and 8LT ≤ C. Lean proves feasible depths form an initial interval. For m equal tables of H bytes evenly spread across g cache domains each with A available bytes, the whole-table capacity condition is m ≤ g floor(A/H). No striping or competing residents are assumed. With common first construction a stored row breaks even strictly when a load costs less than regeneration and the initial store costs less than the cumulative difference across later uses.

Run `python proofs/incremental/check_tiles.py` to enumerate ordinary equal-length product candidates. The script checks transform order and the strict coefficient envelope ceil(bits/w)(2^w−1)^2 below the modulus product. It considers the first one, two or three primes and digit widths 2–44. It retains one representative per nondominated cost triple of vector product batches, logical bytes and generated roots for one dense transform per prime. It assumes vectorization across tiles, one stream of each later root row, and locally available fused constants. Packing, CRT, shuffles and partial cache residency are omitted. Division can require fixed layouts.

| Hypothetical resources at 3,321,929 bits per operand | Largest fitting tile | Retained strategies |
|---|---:|---|
| 32 registers, 8 lanes, 6 temporaries, 4 KiB local, one 4 MiB domain | 16 | Regenerate |
| Same with three independent domains | 16 | Regenerate or cache |
| 16 registers, 4 lanes, otherwise first row | 8 | Regenerate |

All three examples retain a 26-bit representative at 262,144 points with three primes. Each later root table at tile 16 needs 2,097,024 bytes. Three such tables exceed one 4 MiB budget. These budgets are examples, not measured cache topology. The next experiment should compare 8 and 16 against 4 and check spills. The largest feasible tile need not be fastest.

## Measurements

The baseline is 2ab6e28. Linux x86-64 on an AMD EPYC 9V74 VM, Rust 1.100.1, -O, one code generation unit per RustLace library. Native uses -Ctarget-cpu=native. Portable uses the compiler's default x86-64 target. Neither changes the prebuilt reference libraries. CPU budgets are logical CPUs with affinity 1, 1–6 or 0–8. Benchmarking compares elapsed times under the same affinity, without equalizing actual worker usage.

Each transform trial performs forward and inverse on the largest prime on CPU 2 with one worker, checking input recovery. Twenty paired batches alternate order after two warmups. Each batch averages max(1,65536/n) round trips. Entries are medians of paired Phase 51 time divided by candidate time. Each column uses a separate build and run.

| Points | Prefix only | Fusion + prefix | Selected fusion | Portable fusion |
|---:|---:|---:|---:|---:|
| 1,024 | 0.972 | 1.422 | 1.606 | 1.059 |
| 16,384 | 0.999 | 1.306 | 1.397 | 1.092 |
| 131,072 | 0.997 | 1.209 | 1.224 | 1.076 |
| 262,144 | 1.008 | 1.150 | 1.153 | 1.036 |
| 524,288 | 1.004 | 1.085 | 1.072 | 1.044 |

Independent seeded decimal inputs have 2n and n digits. Every default division includes reciprocal construction. Import and verification are outside timing. The harness rotates six engines, including a separate Phase 51 projected control reported in the CSV. GMP 6.3.0 and FLINT 3.6.0 come from python-flint 0.9.0. FLINT may call GMP. Both quotient and remainder from each engine are checked against num-bigint 0.5.1.

Native fresh processes use seeds 210–215 and a second cohort 222–227 at one million digits. The single-CPU and portable runs use only the second cohort. Repeated calls use seeds 216–221 with rounds two and three retained per seed. These are correlated observations. Tables and native output buffers can stay warm. No reciprocal survives a call.

| Build and calls | CPUs | n | Pairs | Phase 51 ms | Phase 52 ms | GMP ms | FLINT ms | num-bigint ms | Wins vs 51 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Native fresh | 1 | 1,000,000 | 6 | 58.14 | 59.76 | 33.49 | 34.14 | 274.54 | 3 |
| Native fresh | 6 | 460,000 | 6 | 24.94 | 22.54 | 14.89 | 14.81 | 83.91 | 4 |
| Native fresh | 6 | 1,000,000 | 12 | 37.80 | 36.92 | 34.51 | 36.73 | 271.82 | 9 |
| Native fresh | 9 | 460,000 | 6 | 20.02 | 19.25 | 15.18 | 14.79 | 81.14 | 3 |
| Native fresh | 9 | 1,000,000 | 12 | 36.33 | 35.62 | 36.09 | 34.52 | 261.45 | 8 |
| Portable fresh | 1 | 1,000,000 | 6 | 99.41 | 94.74 | 34.66 | 34.54 | 245.01 | 3 |
| Portable fresh | 6 | 1,000,000 | 6 | 47.65 | 52.45 | 37.81 | 34.21 | 272.00 | 2 |
| Portable fresh | 9 | 1,000,000 | 6 | 49.88 | 47.80 | 36.09 | 36.69 | 280.37 | 4 |
| Native repeated | 6 | 1,000,000 | 12 | 31.06 | 28.24 | 33.81 | 33.40 | 256.89 | 8 |
| Native repeated | 9 | 1,000,000 | 12 | 30.08 | 27.14 | 34.35 | 34.84 | 254.18 | 9 |

Elapsed columns use separate medians. The CSV also reports median paired ratios, which can differ from ratios of medians. At one million digits with nine logical CPUs the native implementation won 8/12 fresh pairs against Phase 51 and 8/12 against GMP. It won 11/12 repeated pairs against GMP and 12/12 against FLINT. At six CPUs in the portable build the paired Phase 51 ratio was 0.907, a regression despite faster isolated transforms. There is no single-worker victory over either native library. This is a small, variable VM sample with limited operand shapes.

The combined experimental kernel also looked strong on its first fresh native cohort, but won only 5/12 repeated six-CPU pairs against Phase 51. Its separate prefix-only transform test gave no consistent improvement. The selected implementation keeps the simpler fused arithmetic, with no architecture-specific dispatch.

## Verification

Lean 4.33.1 checked 19 theorems in Reciprocal and nine in Tiles with warnings treated as errors. None depend on sorryAx. The arithmetic statements cover the word formula and the fused quartet. The hardware results are conditional on the stated model. They do not verify compiler output or the entire Rust program.

The default natural-number release suite passed 327 tests and the same suite passed with projected division on six and nine workers. The non-desktop workspace passed 5,685 tests with two ignored. All 730 rational oracle cases and 21 architecture scenarios passed.
All 236 corpus cases passed. The default and single-worker square-root digests match Phase 51.
