# Phase 44 · Pruning padded transforms

[Lean lemmas](../proofs/incremental/Pruned.lean) · [Forward kernel](../lovelace-nat/src/ntt/pruned.rs) · [Partitioned stages](../lovelace-nat/src/ntt/partition.rs) · [Phase 43](transform-basis.md)

For a million decimal digits per operand, six-CPU multiplication fell from 18.76 to 12.89 ms. GMP took 12.40 ms and FLINT took 11.53 ms. A single CPU still favored both native libraries by a wide margin. Across eight deliberately selected sizes, the geometric mean of the speedups over Phase 43 was 1.20× on one CPU and 1.19× on six. These are ratios of medians on one shared machine.

## What can be omitted

The transform still uses a power-of-two grid and materializes every frequency. This is partial truncation. It removes specific work at the input and output boundaries. It leaves the middle stages and the number of pointwise products unchanged.

Write N = 4q for the transform length and m for the input digit count. After bit reversal, a four-word block reads from indices j, 2q+j, q+j and 3q+j, where j is the reversal of the block index in log₂ q bits. If m ≤ 2q the second and fourth reads are necessarily zero. For the two remaining reduced digits a and b, and the forward fourth root w, the first two stages give

$$[a+b,\;a+bw,\;a-b,\;a-bw]\pmod p.$$

With z equal to bw modulo p, Rust writes a+b, a+z, a+p−b and a+p−z. They stay below 2p, within the [lazy butterfly bound](lazy-butterfly.md). When q+j is out of bounds all four words equal a. A single pass replaces zero filling, the permutation and the two stages. At most q variable twists remain in place of 4q dense butterfly iterations. This count concerns the first two stages only. Some dense twists equal one. The threshold is N ≥ 32 and m ≤ N/2, evaluated separately for each operand. Longer or tiny inputs retain the dense forward path.

The four-word blocks have disjoint destinations. The current kernel appends them in order within each forward worker. Independent prime and operand workers can run concurrently. The existing one, two or four partitions start at width eight after the seed is complete, then join before the cross-partition stages. Stage numbering and the global reduction checkpoint are unchanged. No additional threads launch for seeding.

For an ordinary product with digit lengths x and y, only k = x+y−1 coefficients can contribute. In the final inverse stage, with h = N/2, all low outputs and k−h high outputs are required. Later high stores, subtractions and final scaling are omitted. Each corresponding twist still contributes to the low output. The cyclic product retains the full inverse because high terms wrap around. The prepared high-product path uses the optimized forward kernel but retains its existing inverse.

Lean checks the bit-reversed addresses, equality of dense and pruned two-stage blocks modulo p, range bounds, disjoint writes, ordered splitting, convolution support and scaling of an inverse prefix. These are local proofs. Rust differential tests cover their integration, including all three primes, quarter and half boundaries, forced partitions, and the 2¹⁸-point reduction checkpoint.

## Equal-size multiplication

Median milliseconds over 15 rounds after one excluded round. Wins count paired rounds against Phase 43. The order rotates among five engines. Decimal inputs were generated independently of RustLace with seed offset 65. Each size uses one fixed pair. The changing-input experiment below tests repeatability.

| CPUs | Digits each | Phase 43 | Phase 44 | GMP | FLINT | num-bigint | Speedup | Wins |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300,000 | 9.368 | 7.737 | 2.917 | 2.814 | 14.672 | 1.211× | 14/15 |
| 1 | 320,000 | 10.280 | 8.514 | 3.350 | 3.236 | 16.304 | 1.207× | 15/15 |
| 1 | 400,000 | 13.286 | 11.083 | 4.187 | 4.063 | 22.535 | 1.199× | 15/15 |
| 1 | 500,000 | 19.723 | 16.047 | 5.700 | 5.698 | 31.169 | 1.229× | 14/15 |
| 1 | 640,000 | 22.541 | 18.459 | 7.946 | 7.364 | 46.926 | 1.221× | 14/15 |
| 1 | 700,000 | 21.319 | 17.889 | 7.351 | 8.005 | 51.807 | 1.192× | 15/15 |
| 1 | 800,000 | 30.799 | 26.204 | 9.418 | 8.793 | 64.657 | 1.175× | 14/15 |
| 1 | 1,000,000 | 43.706 | 36.601 | 12.690 | 11.813 | 90.079 | 1.194× | 13/15 |
| 6 | 300,000 | 3.833 | 3.415 | 3.210 | 3.140 | 15.285 | 1.122× | 12/15 |
| 6 | 320,000 | 4.062 | 3.919 | 3.366 | 3.286 | 17.425 | 1.036× | 11/15 |
| 6 | 400,000 | 6.325 | 5.622 | 4.353 | 4.298 | 23.271 | 1.125× | 12/15 |
| 6 | 500,000 | 6.687 | 5.657 | 5.920 | 5.948 | 31.990 | 1.182× | 13/15 |
| 6 | 640,000 | 11.126 | 7.499 | 7.994 | 7.648 | 49.893 | 1.484× | 12/15 |
| 6 | 700,000 | 10.391 | 9.462 | 8.272 | 9.195 | 62.926 | 1.098× | 12/15 |
| 6 | 800,000 | 13.317 | 12.278 | 9.261 | 8.460 | 62.630 | 1.085× | 11/15 |
| 6 | 1,000,000 | 18.758 | 12.891 | 12.404 | 11.527 | 88.231 | 1.455× | 13/15 |

## Changing operands and the forward-only control

The following times are first / warm medians in milliseconds. Each size used six new processes per CPU budget. Each ran eleven products with a new pair of generated limb vectors each time. There are six first observations and sixty warm observations per cell. Sizes are in 64-bit limbs. The control keeps the fused forward path and requests a complete inverse. Order rotates across the three builds. All output limbs were compared after timing.

| CPUs | Limbs | Phase 43 | Forward only | Phase 44 |
|---:|---:|---:|---:|---:|
| 1 | 15,625 | 13.396 / 9.618 | 11.850 / 8.202 | 12.094 / 8.003 |
| 1 | 16,610 | 14.784 / 11.092 | 13.841 / 9.078 | 12.007 / 9.179 |
| 1 | 20,800 | 22.639 / 15.250 | 19.317 / 12.968 | 17.443 / 12.661 |
| 1 | 48,000 × 8,000 | 36.199 / 24.534 | 28.606 / 23.023 | 29.246 / 22.738 |
| 1 | 52,000 | 59.474 / 47.594 | 53.262 / 40.350 | 54.039 / 40.116 |
| 6 | 15,625 | 8.868 / 3.385 | 4.403 / 3.114 | 4.507 / 3.070 |
| 6 | 16,610 | 7.559 / 4.155 | 5.027 / 3.613 | 5.716 / 3.647 |
| 6 | 20,800 | 13.092 / 6.282 | 8.404 / 5.844 | 8.464 / 5.819 |
| 6 | 48,000 × 8,000 | 13.879 / 7.389 | 9.848 / 6.531 | 10.450 / 7.097 |
| 6 | 52,000 | 31.903 / 13.672 | 17.987 / 12.465 | 18.622 / 12.611 |

The forward-only control captured most of the warm improvement. Inverse pruning helped slightly in four out of five single-CPU shapes and two out of five six-CPU shapes. At 48,000 × 8,000 limbs on six CPUs the full version took 7.10 ms against 6.53 ms for forward-only. The combined path beat Phase 43 across the ten warm comparisons. The six-CPU million-digit fixed-input speedup shrank from 1.46× to 1.08× at the nearby 52,000-limb changing-input size.

## Prepared division

Median milliseconds with a 2n-digit dividend and n-digit divisor. Five fresh RustLace plan pairs each ran six calls on the same input. Warm times exclude the first call of each plan. The last two columns are separate Phase 44 medians. The three external libraries perform ordinary quotient and remainder operations. Seed offset 64 was shared across CPU budgets.

| CPUs | Divisor digits | Phase 43 warm | Phase 44 warm | GMP | FLINT | num-bigint | Setup | First |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 40,000 | 2.026 | 1.832 | 0.721 | 0.663 | 1.975 | 5.208 | 2.796 |
| 1 | 100,000 | 4.706 | 4.195 | 2.258 | 2.199 | 8.257 | 33.320 | 5.722 |
| 1 | 300,000 | 10.127 | 9.592 | 8.245 | 7.971 | 38.681 | 53.922 | 14.402 |
| 1 | 1,000,000 | 44.389 | 41.909 | 34.780 | 33.600 | 252.291 | 298.227 | 66.375 |
| 6 | 40,000 | 1.407 | 1.276 | 0.747 | 0.713 | 2.002 | 5.040 | 1.998 |
| 6 | 100,000 | 2.664 | 2.490 | 2.406 | 2.374 | 8.588 | 36.756 | 3.967 |
| 6 | 300,000 | 5.300 | 4.681 | 8.570 | 8.188 | 40.353 | 43.258 | 5.598 |
| 6 | 1,000,000 | 15.802 | 13.711 | 32.369 | 32.404 | 246.169 | 162.877 | 22.794 |

At one million divisor digits on six CPUs, warm Phase 44 was 2.36× as fast as ordinary GMP. The first call after setup was slightly slower than Phase 43 (22.79 versus 22.37 ms). Including plan creation, Phase 44 won four of five six-call trials against Phase 43. At the measured medians the estimate for beating GMP is about ten divisions per plan, from 162.88 + 22.79 + (k−1) × 13.71 < k × 32.37. This extrapolates beyond the six measured calls. On one CPU even the warm path trails GMP.

## Reproduction and scope

[Multiplication summary](pruned-multiplication.csv) · [Six-CPU division](pruned-division-six.csv) · [One-CPU division](pruned-division-one.csv). CSV timing columns use nanoseconds. Baseline 7f6c307977211c7e5afddbfa72410dd4e17e9bbe. Shared AMD EPYC 9V74 running Linux x86-64, CPUs 1 or 1–6, matching RustLace thread budget, rustc 1.100.1 with optimization and default target. GMP 6.3.0 and FLINT 3.6.0 from python-flint 0.9.0, num-bigint 0.5.1. FLINT can delegate to GMP. Affinity limits do not guarantee equal CPU usage. Parsing is excluded. Native output buffers are reused. The full native outputs were checked against num-bigint before each fixed-input series. Timed Rust outputs were checked after each call.

Lean 4.33.1 checked 13 lemmas with warnings treated as errors. The arithmetic release suite passed 305 tests. The workspace excluding desktop passed 5,663 tests with two timing experiments ignored. The 730 rational oracle cases and 236 corpus cases passed. The 10,000-digit square root digest matched Phase 43 for both thread settings.
