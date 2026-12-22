# Phase 45 · Truncated transforms with a known coefficient tail

[Lean proof](../proofs/incremental/Truncated.lean) · [Rust transform](../lovelace-nat/src/ntt/truncated.rs) · [Planner](../lovelace-nat/src/ntt/basis.rs) · [Phase 44](pruned-transforms.md)

At 900,000 digits per operand, a full product used 166,097 of 262,144 frequency products per prime. On one CPU this cut median time from 34.77 to 24.11 ms. On six CPUs it fell from 11.52 to 9.72 ms. The same strategy was close to break-even at 500,000 digits on six CPUs. Truncation changes which digit width is useful and whether it pays to skip a transform subtree.

## Inverting a partial spectrum

For x and y input digits, let k = x+y−1. Every coefficient at index k or above is zero before carry propagation. On a power-of-two grid of N ≥ k points, a decimation-in-frequency transform emits frequencies in bit-reversed order. Compute the first k of them, multiply just those pairs, and supply zeros as the known time-domain suffix. The implementation still allocates N slots per vector.

At a node of width 2h each pair a,b gives a sum s = a+b and a twisted difference t = w(a−b) in the residue field. The first child needs min(k,h) frequencies and the second needs max(0,k−h). A zero budget skips the entire second subtree.

* If k ≤ h, all second-half time values b are known. Construct the missing sum tail from known pairs, invert only the first child, and subtract b for the first k outputs.
* If k > h, invert the entire sum child. Write r = k−h. For j ≥ r the known b gives a = s−b and the missing right time value w(a−b). Now the first r right frequencies and the reconstructed suffix determine the right child. Untwist those r differences and compute both halves by modular division by two.

The inverse has a real dependency between children. Prime workers and the two independent forward evaluations can run concurrently. Complete inverse subtrees use the existing partition scheduler. A partial right inverse waits for the left result. The forward DIF butterfly maintains residues below 2p. A last untwisted pair can reach almost 4p, and the product of two such representatives still fits a 64-bit word for all three primes. CRT packing and the public 64-bit limb representation are unchanged.

## Minimum information and partial intervals

Lean proves the recursive reconstruction and uniqueness results for arbitrary depth and known suffix under explicit butterfly inverse laws. Its generic lower bound is conditional on the cardinality inequality for injective encoding. For unrestricted k coefficients over a field of p elements there are pᵏ possible vectors. Fewer than k field samples cannot distinguish them. This does not claim every such vector arises from a particular pair of integer operands.

For a fixed decoder and coefficient interval, a sample is indispensable if two inputs differing only there can yield different outputs. The minimum theorem proves sufficiency of keeping exactly these coordinates by replacing the other coordinates one at a time. For linear interpolation the column test reduces this to nonzero unit responses on the requested interval. This is a minimum among a fixed set of independently variable samples. It does not optimize over arbitrary alternate measurements or count machine instructions.

A useful exception to the full-product requirement occurs for h < k < 2h. The interval [k−h,h) can be recovered using just the first h samples because its paired values are already known. On a 16-point grid with k = 11, the interval [3,8) depends on precisely slots 0 through 7. Either endpoint coefficient, 0 or 10, needs all 11 slots. An independent Python calculation built the Lagrange response columns, checked them at every selected node, and recorded 1,872 interval requests over all three primes and grids of 4 through 128 points. Each nonempty middle interval used exactly h slots in that sample. The Rust path computes all k coefficients. This interval result is for coefficients before carry propagation.

## Why routing matters

The first prototype forced truncation at 8,192 points or more on the old digit widths. It lost seven of eight six-CPU comparisons. At 400,000 digits it took 6.99 ms against 5.72 ms. The revised kernel discards dead time tails, specializes the final root of one, and partitions complete inverse subtrees.

The planner gives existing shorter-grid and two-prime choices priority. For an ordinary three-prime fallback with at least 32,768 points it searches downward for the widest common safe digit width using the Phase 43 bound. It enables truncation only when k ≤ 3N/4. The size and occupancy cutoffs are empirical. Cyclic products lack the required zero tail and the specialized prepared high product keeps its own fixed layout.

## Multiplication measurements

[Summary in ns](truncated-multiplication.csv). Median milliseconds over 15 rotating rounds after an excluded initialization round. Wins count paired rounds against Phase 44. The new path activates at 455k, 500k, 900k and 1M digits with 36-bit digits. Other sizes are controls using existing arithmetic. The fixed sets deliberately sample boundaries, and timing variations on unchanged paths should temper small differences.

| CPUs | Digits each | Phase 44 | Phase 45 | GMP | FLINT | num-bigint | Speedup | Wins |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300,000 | 7.889 | 7.909 | 2.971 | 2.974 | 14.587 | 0.997× | 8/15 |
| 1 | 320,000 | 8.332 | 8.451 | 3.135 | 3.174 | 16.468 | 0.986× | 8/15 |
| 1 | 400,000 | 11.447 | 11.766 | 4.308 | 4.135 | 22.888 | 0.973× | 7/15 |
| 1 | 455,000 | 16.926 | 12.837 | 4.557 | 4.638 | 28.214 | 1.319× | 14/15 |
| 1 | 500,000 | 15.608 | 12.468 | 5.727 | 5.653 | 30.561 | 1.252× | 15/15 |
| 1 | 640,000 | 19.232 | 20.052 | 7.932 | 8.577 | 50.612 | 0.959× | 7/15 |
| 1 | 700,000 | 18.950 | 18.118 | 7.270 | 8.046 | 50.798 | 1.046× | 12/15 |
| 1 | 800,000 | 27.586 | 28.713 | 9.819 | 8.744 | 69.745 | 0.961× | 5/15 |
| 1 | 900,000 | 34.765 | 24.111 | 8.507 | 9.036 | 74.650 | 1.442× | 15/15 |
| 1 | 1,000,000 | 35.893 | 26.313 | 12.460 | 12.217 | 93.269 | 1.364× | 14/15 |
| 6 | 300,000 | 3.490 | 3.826 | 2.909 | 2.949 | 14.627 | 0.912× | 6/15 |
| 6 | 320,000 | 3.383 | 3.465 | 3.208 | 3.167 | 16.775 | 0.976× | 7/15 |
| 6 | 400,000 | 5.874 | 5.871 | 4.357 | 4.315 | 23.161 | 1.001× | 8/15 |
| 6 | 455,000 | 5.749 | 5.036 | 4.427 | 4.220 | 27.571 | 1.142× | 11/15 |
| 6 | 500,000 | 5.582 | 5.555 | 5.864 | 5.898 | 31.986 | 1.005× | 8/15 |
| 6 | 640,000 | 7.267 | 7.612 | 7.933 | 8.256 | 46.290 | 0.955× | 9/15 |
| 6 | 700,000 | 6.645 | 6.817 | 7.627 | 8.130 | 51.925 | 0.975× | 4/15 |
| 6 | 800,000 | 12.407 | 12.056 | 9.336 | 8.677 | 64.703 | 1.029× | 10/15 |
| 6 | 900,000 | 11.521 | 9.717 | 8.538 | 9.826 | 74.108 | 1.186× | 14/15 |
| 6 | 1,000,000 | 11.625 | 10.912 | 12.055 | 10.302 | 89.082 | 1.065× | 11/15 |

## Changing operands and the same-width control

The following times are first / warm medians in milliseconds. Each size used six new processes per CPU budget. Each ran eleven products with a new pair of generated limb vectors each time. There are six first observations and sixty warm observations per cell. Sizes are in 64-bit limbs. The control uses the same digit width and full grid with the Phase 44 kernels. Order rotates across the three builds. All output limbs were compared after timing.

| CPUs | Limbs | Phase 44 | Dense | Phase 45 |
|---:|---:|---:|---:|---:|
| 1 | 15,625 | 12.027 / 8.128 | 11.702 / 8.001 | 12.153 / 7.977 |
| 1 | 23,600 | 27.790 / 17.109 | 25.678 / 17.141 | 18.906 / 12.377 |
| 1 | 26,000 | 23.773 / 17.179 | 25.820 / 17.797 | 20.722 / 14.142 |
| 1 | 46,000 × 6,400 | 26.298 / 18.393 | 26.402 / 18.525 | 20.388 / 13.048 |
| 1 | 47,000 | 52.626 / 38.251 | 53.465 / 39.896 | 39.230 / 27.297 |
| 1 | 52,000 | 51.461 / 37.698 | 51.461 / 39.199 | 41.790 / 28.715 |
| 6 | 15,625 | 5.135 / 3.119 | 5.199 / 3.113 | 4.244 / 3.107 |
| 6 | 23,600 | 12.928 / 5.701 | 10.905 / 6.427 | 13.287 / 5.026 |
| 6 | 26,000 | 7.690 / 5.573 | 9.473 / 6.166 | 8.473 / 5.445 |
| 6 | 46,000 × 6,400 | 9.509 / 6.019 | 10.317 / 6.573 | 7.223 / 5.287 |
| 6 | 47,000 | 16.746 / 11.598 | 19.644 / 12.860 | 17.966 / 9.649 |
| 6 | 52,000 | 16.719 / 11.657 | 16.901 / 13.284 | 16.673 / 10.722 |

The 15,625-limb case is an unchanged control. The other five shapes all had lower warm medians with truncation than with either comparison build, including the unequal operands. On six CPUs the first call lost to Phase 44 at 23,600, 26,000 and 47,000 limbs. These results support a throughput improvement with variable startup cost.

## Prepared division

Median milliseconds with a 2n-digit dividend and n-digit divisor. Five fresh RustLace plan pairs each ran six calls on the same input. Warm times exclude the first call of each plan. The last two columns are separate Phase 45 medians. The three external libraries perform ordinary quotient and remainder operations. Seed offset 74 was shared across CPU budgets.

| CPUs | Divisor digits | Phase 44 warm | Phase 45 warm | GMP | FLINT | num-bigint | Setup | First |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 40,000 | 1.870 | 1.957 | 0.772 | 0.752 | 2.160 | 5.422 | 2.781 |
| 1 | 100,000 | 4.048 | 4.012 | 2.352 | 2.278 | 8.189 | 33.240 | 5.854 |
| 1 | 300,000 | 9.309 | 9.238 | 8.141 | 8.076 | 38.809 | 54.618 | 14.314 |
| 1 | 1,000,000 | 40.635 | 39.540 | 32.604 | 33.911 | 248.056 | 232.022 | 63.193 |
| 6 | 40,000 | 1.314 | 1.307 | 0.707 | 0.698 | 1.904 | 5.576 | 1.729 |
| 6 | 100,000 | 2.702 | 2.628 | 2.313 | 2.270 | 8.227 | 33.001 | 3.704 |
| 6 | 300,000 | 4.211 | 4.012 | 8.163 | 8.322 | 39.550 | 40.227 | 5.042 |
| 6 | 1,000,000 | 14.977 | 14.875 | 35.422 | 35.741 | 256.909 | 173.016 | 22.705 |

[One CPU](truncated-division-one.csv) · [Six CPUs](truncated-division-six.csv). At a million divisor digits on six CPUs the warm median changed by only 0.7%. Preparation fell from 196.09 to 173.02 ms. Including setup, Phase 45 won three of five six-call trials against Phase 44. The warm advantage over ordinary GMP depends on amortizing preparation. On one CPU GMP and FLINT still led.

## Scope and validation

Baseline a37a82162d2fe8a29e4271f7f34ba42d2d2754fb. Shared AMD EPYC 9V74, Linux x86-64, rustc 1.100.1 optimized with default target. CPU 1 or affinity 1–6 with matching RustLace budget. Affinity does not imply equal use. GMP 6.3.0 and FLINT 3.6.0 from python-flint 0.9.0 and num-bigint 0.5.1. FLINT can delegate to GMP. Multiplication seed offsets were 75 for the initial prototype and 76 for the selected implementation. Native buffers were reused. Parsing and correctness comparisons were outside timing. Native results were checked in full before the fixed series and timed Rust results after every call.

Lean 4.33.1 checked 17 theorems with warnings treated as errors. This establishes the abstract inverse and local arithmetic bounds under the stated hypotheses. The proof does not cover Rust code generation, the primality of the existing moduli or the empirical scheduling threshold. Rust tests compare every prefix on grids up to 128 with a full transform, inject nonzero time tails, and check direct convolution and maximal-limb products.

The arithmetic release suite passed 308 tests. The non-desktop workspace passed 5,666 tests with two timing experiments ignored. All 730 oracle cases, 236 corpus cases and 21 architecture gate scenarios passed. The square-root digest matched Phase 44 at both thread settings.
