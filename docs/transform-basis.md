# Phase 43 · Choosing a transform basis for each product

[Lean bounds](../proofs/incremental/TransformBasis.lean) · [Rust planner](../lovelace-nat/src/ntt/basis.rs) · [Phase 42](reciprocal.md)

The strongest improvement came from crossing a power-of-two boundary. For two 320,000-digit integers, 33-bit digits cut the transform from 131,072 points to 65,536. On six CPUs the median time fell from 7.98 to 3.89 ms. At 300,000 digits the existing grid already uses 65,536 points and the measured time rose from 3.53 to 4.00 ms. Sizes were chosen deliberately to sample different decisions. They do not estimate the average gain on a population of applications.

## Decision rule

The public representation remains little-endian 64-bit limbs. For nonzero bit lengths A and B, let $x=\lceil A/w\rceil$ and $y=\lceil B/w\rceil$. A common radix $2^w$ fits N points if $x+y\le N+1$. Reconstruction of any coefficient in the entire integer interval from zero to the worst-case envelope requires

$$\min(x,y)(2^w-1)^2 < M,$$

where M is the product of the selected pairwise coprime moduli. Equality fails because 0 and M have equal residues. The envelope is attained by unrestricted full digits at maximal overlap. Partial leading digits or sparse data can make this test conservative. The interval theorem concerns recovery from the combined residue. The existing CRT implementation supplies that residue.

For a fixed width compare the envelope with 1,004,535,809, then its product with 998,244,353, then the product of both with 469,762,049. The first strict success gives the minimum number from this family for interval recovery. At width 32 even one full digit product exceeds the pair. At widths 21 and 22 the pair allows 228,004 and 57,001 overlapping products respectively. The triple allows 99,751 at width 36.

Start at $\lceil(A+B)/(N+1)\rceil$ and advance until both digit counts fit. Increasing the width by one can at most halve the overlap and at least doubles the per-term cap. Lean proves that the envelope never decreases, so testing the first fitting width suffices. A width above 44 cannot pass even with one full term. The largest trial intermediate fits in 128 bits. The packer emits digits while propagating carry with a separate 128-bit buffer containing fewer than 64 pending bits before each insertion.

The planner considers ordinary products with at least 8,192 baseline points. It tries three primes at half length, then two at the original length, then keeps the original 32-bit grid. Three half-length transforms cost less than two full-length transforms under a prime-count times N times log₂ N model. This ordering omits memory traffic, carry packing and thread scheduling. It gives no universal optimum for elapsed time. The original high and cyclic calculations keep their fixed offsets. The new paths use serial packing and the existing parallel transform implementation.

Unequal digit weights cannot be assigned by a single ordinary convolution index. The two terms at (1,0) and (0,1) share an output index but demand different weights. This leaves weighted or multi-pass encodings open. The Lean file establishes arithmetic and cost lemmas. It does not verify the Rust implementation.

## Multiplication

Median milliseconds per equal-size product. Each process used one excluded initialization round followed by 15 timed rounds with rotating order. Wins count paired rounds faster than Phase 42. Ratio is Phase 42 time divided by Phase 43 time. Inputs came from a separate generator with seed offset 55. The 300k, 500k and million-digit rows retain the original grid, so changes there should be treated as controls.

| CPUs | Digits each | Phase 42 | P43 | GMP | FLINT | num-bigint | Ratio | Wins |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300,000 | 8.995 | 9.620 | 2.928 | 2.814 | 14.527 | 0.935× | 4/15 |
| 1 | 320,000 | 19.717 | 9.795 | 3.106 | 2.990 | 15.790 | 2.013× | 15/15 |
| 1 | 400,000 | 19.614 | 13.764 | 4.529 | 4.348 | 23.525 | 1.425× | 15/15 |
| 1 | 500,000 | 21.767 | 21.360 | 5.994 | 6.185 | 33.448 | 1.019× | 10/15 |
| 1 | 640,000 | 47.249 | 22.648 | 7.424 | 7.181 | 48.787 | 2.086× | 15/15 |
| 1 | 700,000 | 46.740 | 23.066 | 7.958 | 8.136 | 53.713 | 2.026× | 15/15 |
| 1 | 800,000 | 47.728 | 32.056 | 9.789 | 8.998 | 70.462 | 1.489× | 15/15 |
| 1 | 1,000,000 | 47.244 | 46.801 | 12.693 | 11.976 | 96.205 | 1.009× | 9/15 |
| 6 | 300,000 | 3.533 | 4.004 | 3.126 | 2.946 | 15.139 | 0.882× | 2/15 |
| 6 | 320,000 | 7.984 | 3.892 | 3.098 | 3.000 | 15.396 | 2.052× | 14/15 |
| 6 | 400,000 | 6.538 | 6.245 | 4.191 | 4.138 | 21.851 | 1.047× | 9/15 |
| 6 | 500,000 | 6.221 | 6.371 | 5.625 | 5.477 | 29.980 | 0.976× | 6/15 |
| 6 | 640,000 | 12.716 | 7.923 | 7.785 | 6.776 | 45.164 | 1.605× | 15/15 |
| 6 | 700,000 | 15.210 | 7.979 | 7.807 | 7.664 | 50.404 | 1.906× | 15/15 |
| 6 | 800,000 | 13.832 | 13.109 | 9.205 | 9.011 | 64.309 | 1.055× | 11/15 |
| 6 | 1,000,000 | 15.264 | 13.062 | 11.641 | 11.707 | 87.499 | 1.169× | 14/15 |

## Two 41-bit primes

An experimental build replaced only ordinary Phase 42 products with 32-bit digits modulo 2,198,912,106,497 and 2,199,000,186,881. The driver checks primality by trial division and verifies the required power-of-two root order and CRT inverse. Lean bounds the product range and the floor reciprocal error. Each twist stores a root and a 64-bit floor factor. A single subtraction corrects the residue. At maximum table size this needs almost 16 MiB of additional persistent tables if both families are retained.

With serial additive costs, two wide passes win when twice the wide cost plus any extra overhead is below three narrow passes. A six-CPU run can instead execute three narrow primes concurrently. This experiment compares against Phase 42 on separate inputs with seed offset 56. The prototype remains outside the default implementation.

| CPUs | Digits each | Phase 42 | Wide | GMP | FLINT | num-bigint | Ratio | Wins |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300,000 | 8.885 | 7.419 | 2.806 | 2.786 | 13.815 | 1.198× | 15/15 |
| 1 | 640,000 | 40.763 | 33.477 | 7.292 | 6.470 | 42.082 | 1.218× | 14/15 |
| 1 | 800,000 | 43.525 | 35.610 | 8.712 | 7.954 | 60.973 | 1.222× | 15/15 |
| 1 | 1,000,000 | 43.362 | 34.978 | 11.965 | 11.370 | 88.328 | 1.240× | 15/15 |
| 6 | 300,000 | 4.679 | 4.616 | 3.232 | 3.416 | 17.051 | 1.014× | 7/15 |
| 6 | 640,000 | 14.242 | 15.408 | 8.249 | 7.265 | 48.014 | 0.924× | 6/15 |
| 6 | 800,000 | 14.411 | 15.802 | 9.048 | 8.357 | 63.073 | 0.912× | 7/15 |
| 6 | 1,000,000 | 13.504 | 15.699 | 12.022 | 11.520 | 91.540 | 0.860× | 6/15 |

## Prepared division control

[Summary in ns](transform-basis-division.csv). Median warm milliseconds on six CPUs with a 2n-digit dividend and n-digit divisor. For each size five fresh pairs of plans divided the same input six times each, with rotating engine order. The warm columns use calls two through six. Setup and first call are separate Phase 43 medians. GMP, FLINT and num-bigint perform ordinary division. Input seed offset 54.

| Divisor digits | Phase 42 warm | Phase 43 warm | GMP | FLINT | num-bigint | Phase 43 setup | Phase 43 first |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 40,000 | 1.323 | 1.399 | 0.710 | 0.693 | 1.991 | 5.413 | 2.272 |
| 100,000 | 2.720 | 2.718 | 2.206 | 2.144 | 8.101 | 32.623 | 3.642 |
| 300,000 | 4.531 | 4.411 | 8.020 | 8.195 | 40.267 | 44.671 | 6.839 |
| 1,000,000 | 15.818 | 15.172 | 35.439 | 35.105 | 259.515 | 191.745 | 32.437 |

At a million digits Phase 42 took 198.968 ms to prepare and 28.908 ms for the first call. Including preparation, Phase 43 won three out of five six-call sequences against Phase 42. The small warm differences provide little evidence for a new division speedup. Prepared division still needs enough reuse to cover setup.

## Measurement conditions

Baseline 19e651a3575485f9e1515aefa847b438f51ac933. Shared Linux x86-64 AMD EPYC 9V74, optimized rustc 1.100.1, default target. GMP 6.3.0 and FLINT 3.6.0 via python-flint 0.9.0, num-bigint 0.5.1. FLINT may delegate to GMP. CPU counts denote process affinity and RustLace worker budget, with no promise of equal CPU consumption. Native libraries reuse output buffers. Decimal conversion is excluded. Full Rust results were compared against num-bigint outside timing. Native results were checked in full before the fixed-input trials. The timings are machine-specific.

## Fresh processes with changing operands

Independent generated 64-bit limbs, six seeds per size and CPU budget. Each new process ran one initial product and ten further products with new operands each time. Temporary builds exposed the existing limb constructor so decimal conversion could not warm the tables. Order rotated across the three implementations and all output limbs were compared. Each cell shows median first / warm milliseconds.

| CPUs | Limbs each | Phase 42 | Phase 43 | Wide control |
|---:|---:|---:|---:|---:|
| 1 | 15,625 | 13.484 / 9.619 | 13.507 / 9.615 | 11.534 / 8.045 |
| 1 | 16,610 | 26.133 / 19.537 | 13.404 / 10.053 | 24.593 / 16.356 |
| 1 | 20,800 | 26.859 / 20.280 | 18.712 / 13.836 | 23.869 / 16.713 |
| 1 | 52,000 | 57.577 / 44.256 | 58.278 / 44.436 | 49.118 / 35.948 |
| 6 | 15,625 | 7.877 / 3.498 | 7.689 / 3.415 | 8.458 / 3.714 |
| 6 | 16,610 | 16.653 / 5.879 | 7.288 / 3.775 | 20.287 / 7.009 |
| 6 | 20,800 | 15.964 / 6.937 | 10.890 / 7.116 | 14.575 / 7.499 |
| 6 | 52,000 | 30.241 / 13.051 | 29.836 / 12.844 | 31.471 / 16.355 |

The shorter grid won on both budgets. Dropping one narrow prime at 20,800 limbs improved single-CPU latency but slightly lost on six CPUs after initialization. Neither large fixed-input swing on the unchanged grid replicated at the nearby limb sizes. The strongest case for a future wide-prime kernel is single-worker fallback when neither adaptive narrow choice fits. Its additional cache footprint and six-CPU losses argue against enabling it unconditionally.
