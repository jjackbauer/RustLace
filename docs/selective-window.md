# Phase 46 · Which samples determine a coefficient interval?

[Lean results](../proofs/incremental/SelectiveWindow.lean) · [High product](../lovelace-nat/src/ntt/high.rs) · [Guard and fusion](../lovelace-nat/src/ntt/window.rs) · [Phase 45](truncated-transforms.md)

In prepared division the retained high product includes the leading coefficient. For an unrestricted polynomial on the selected interpolation grid, that coefficient needs every sample. This ruled out a proposed frequency shortcut. Two other savings remained. Combine the two inverse transforms when the shifted product fits, and skip low Chinese remainder reconstruction whenever a guard limb certifies the carry.

## An interval formula

Fix k distinct nonzero nodes in a field, a polynomial of degree below k and an inclusive interval [l,r] of its coefficients. Write

$$M(X)=\prod_{j<k}(X-a_j)=\sum_d m_d X^d,\qquad S_l(a)=\sum_{d=0}^l m_d a^d.$$

**Sample j can be dropped exactly when** $S_l(a_j)=0$ **and** $m_{l+1}=\dots=m_r=0$. The second test is shared by every node. If any interior coefficient is nonzero, the entire sample set is necessary.

To see this, write $(a_j-X)Q_j=M$. The Lagrange column is a nonzero scalar multiple of $Q_j$. The coefficient recurrence telescopes to $S_l(a_j)=a_j^{l+1}[X^l]Q_j$. Once a response coefficient is zero, the next one vanishes exactly when the corresponding node-polynomial coefficient does. Every column with a nonzero response on the interval is necessary because a unit change at just that node changes the answer. The remaining zero columns contribute nothing. The theorem concerns independently variable coordinates on a fixed grid. It gives no lower bound over alternate grids, constrained products or algorithms reading the original operands.

For a bit-reversed prefix of roots, group the k nodes by decreasing set bits b of k. Each aligned group of b nodes is a coset of the b-th roots and contributes a factor $X^b-u_b$, with $u_b$ the b-th power of the first node of the group. The remaining factors have degree below b. Their two shifted supports are disjoint, so $m_d$ is nonzero precisely at submasks of k. For $M=(X^b-u)R$, the prefix at a is $-u S_l^R(a)$ for l below b and $a^b S_{l-b}^R(a)-uR(a)$ otherwise. Precompute full suffix products and only one partial branch remains per set bit.

The independent checker expanded products omitting one node at a time. It compared supports for all 1,073,277 inclusive intervals across the three production primes and grids of 2 through 128 points, with N/2 < k ≤ N. There were 208,467 strict subsets and no disagreements. For k = 11 on 16 points, indices 3 through 7 need eight samples. A window containing index 10 needs all eleven because every response column has nonzero leading coefficient. This analysis is before carry propagation.

## Applying the result to division

Let w be the plan width in 64-bit limbs, j = floor((w−1)/2), and S = 2^(64j). Write the changing top dividend as L+SH and the reciprocal as A+SB. The [Phase 36 estimate](high-product.md) omits LA. After factoring out S the retained value is

$$LB+HA+SHB=LB+H(A+SB).$$

In base 2³² the shifted expression needs at most 4w−2j−1 coefficients. When that fits the existing grid, cache the whole reciprocal and its high part in place of the two original halves. Each prime now needs two pointwise products and one inverse instead of three products and two inverses. The number of cached spectra is unchanged. Otherwise the previous two-inverse schedule remains and the two residue windows are added before reconstruction. The grid choice is immutable for a plan.

The desired output starts at digit 2(w−j). Begin two digits earlier. With b = 2³², each retained coefficient is bounded by 2w(b−1)² because its terms lie on a single digit-product diagonal. Induction bounds the carry from every omitted prefix by C = 2w(b−1). Let G denote the low 64 bits of the retained window evaluated with zero incoming carry. Its higher limbs are invariant for every incoming carry from zero through C exactly when

$$G+C < 2^{64}.$$

On success, reconstruct 2w+1 digits including the guard and discard the guard limb. Otherwise the original residues are intact for full reconstruction. The quotient estimate is identical to Phase 45, with the same two-correction bound. Tests exercise ambiguous guards on either side of the fusion cutoff and compare maximal and random products with schoolbook arithmetic.

## Prepared division measurements

[One CPU](window-one.csv) · [Six CPUs](window-six.csv). Median milliseconds for a 2n-digit dividend and n-digit divisor. The first five timing columns use 25 warm calls, five per plan after one initial call. The final two columns are separate Phase 46 medians over five plans. The external libraries performed ordinary quotient and remainder operations.

| CPUs | Divisor digits | Phase 45 | Phase 46 | GMP | FLINT | num-bigint | Setup | First |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 40,000 | 2.091 | 1.471 | 0.718 | 0.725 | 2.005 | 5.626 | 2.424 |
| 1 | 100,000 | 4.263 | 3.323 | 2.438 | 2.289 | 8.660 | 34.296 | 5.540 |
| 1 | 180,000 | 8.735 | 7.069 | 4.253 | 4.084 | 20.465 | 108.932 | 10.484 |
| 1 | 300,000 | 8.701 | 8.319 | 7.520 | 7.610 | 36.731 | 53.227 | 12.194 |
| 1 | 640,000 | 38.035 | 29.982 | 17.970 | 17.714 | 122.411 | 127.956 | 50.836 |
| 1 | 1,000,000 | 41.972 | 39.355 | 33.838 | 32.969 | 249.366 | 238.158 | 59.169 |
| 6 | 40,000 | 1.232 | 1.091 | 0.692 | 0.698 | 1.954 | 6.000 | 1.664 |
| 6 | 100,000 | 2.306 | 1.846 | 2.163 | 2.130 | 7.840 | 34.481 | 2.554 |
| 6 | 180,000 | 3.912 | 3.456 | 4.147 | 4.094 | 19.871 | 110.870 | 7.061 |
| 6 | 300,000 | 4.382 | 3.994 | 7.885 | 7.772 | 39.008 | 41.478 | 6.331 |
| 6 | 640,000 | 13.663 | 11.140 | 19.301 | 19.360 | 128.814 | 107.765 | 20.106 |
| 6 | 1,000,000 | 14.285 | 12.795 | 32.756 | 33.239 | 242.633 | 162.109 | 23.434 |

At a million divisor digits on six CPUs Phase 46 took 12.79 ms warm against 14.29 ms for Phase 45. The first call after setup was slower at 23.43 versus 22.31 ms. Including construction, Phase 46 won four of five six-call sequences against Phase 45. On one CPU even warm RustLace trailed GMP and FLINT at all six sizes.

## Changing-input check

Three seed pairs per size, each generating nine related dividends by repeated subtraction of a fixed step. Times are separate medians in milliseconds. Speedup is the median of the 27 paired ratios, so it can disagree with the ratio of medians. Wins count faster Phase 46 pairs. Each timed batch doubled in length until reaching 3 ms, and the implementation order alternated.

| CPUs | Digits | Phase 45 | Phase 46 | Paired speedup | Wins |
|---:|---:|---:|---:|---:|---:|
| 1 | 40,000 | 1.750 | 1.453 | 1.206× | 23/27 |
| 1 | 100,000 | 3.821 | 3.155 | 1.217× | 27/27 |
| 1 | 180,000 | 8.359 | 6.809 | 1.266× | 27/27 |
| 1 | 300,000 | 8.779 | 8.522 | 1.051× | 19/27 |
| 1 | 640,000 | 39.618 | 32.951 | 1.247× | 27/27 |
| 1 | 1,000,000 | 39.675 | 38.722 | 1.016× | 18/27 |
| 6 | 40,000 | 1.534 | 1.187 | 1.205× | 22/27 |
| 6 | 100,000 | 2.409 | 2.264 | 1.030× | 17/27 |
| 6 | 180,000 | 4.324 | 4.857 | 1.096× | 17/27 |
| 6 | 300,000 | 4.557 | 4.464 | 1.036× | 17/27 |
| 6 | 640,000 | 21.648 | 17.231 | 1.280× | 25/27 |
| 6 | 1,000,000 | 13.841 | 13.519 | 1.037× | 16/27 |

At 180,000 digits on six CPUs the standalone Phase 46 median was worse even though it won 17 of 27 pairs. At one million the six-CPU median paired speedup was only 1.037×. The 640,000-digit case gave the most consistent large gain with 25 of 27 wins and 1.280× median paired speedup on six CPUs.

## Separating the two changes

A temporary build disabled the combined inverse and retained selective CRT reconstruction. For each of two fresh seeds the driver used nine changing dividends per size. Median paired speedups for enabling fusion were 1.287×, 1.272× and 1.274× on one CPU at 100k, 180k and 640k respectively. On six CPUs the corresponding ratios were 1.059×, 1.066× and 1.159×. At 300k and one million digits the combined product would exceed the grid, so only the reconstruction change applies.

## Including preparation

A separate six-CPU trial used one fixed two-million-digit dividend and million-digit divisor. Each plan was built from scratch in the same process. The sustained lead is the first cumulative call count including setup at which RustLace stayed ahead through call 40. Native output storage was reused. The variation is substantial, and later plans can reuse process-wide tables.

| Plan | Setup ms | First ms | Ahead of GMP from | Ahead of FLINT from | Total Phase 46 ms | GMP ms | FLINT ms |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 276.82 | 24.88 | 16 | 15 | 933.26 | 1472.66 | 1452.95 |
| 2 | 185.13 | 42.85 | 12 | 8 | 957.22 | 1523.74 | 1636.44 |
| 3 | 151.85 | 16.05 | 7 | 4 | 708.32 | 1351.69 | 1416.59 |

## Measurement and verification

Baseline 18d86adb92bad95d3553b322ee06efae504ad622. Shared Linux x86-64 AMD EPYC 9V74, optimized rustc 1.100.1 default target, CPU 1 or CPUs 1–6 and matching RustLace budget. Affinity does not imply equal core use. GMP 6.3.0 and FLINT 3.6.0 via python-flint 0.9.0, num-bigint 0.5.1. FLINT can delegate to GMP. Times exclude decimal conversion and correctness checks. The five-engine comparison rotated order, checked full native results before each fixed series, and compared timed Rust results against num-bigint. Paired runs checked both quotient and remainder across versions. Seed offsets 81–83 varied dividends, 84 supplied the fixed series, 85 measured cumulative cost and 86–87 isolated fusion.

Lean 4.33.1 checked 17 theorems with warnings treated as errors. The proof covers the abstract support criterion under the stated algebraic laws, carry bounds, guard criterion, fusion identity and index bounds. The grid factorization argument and the Rust implementation were checked separately. The release arithmetic suite passed 310 tests. The workspace excluding desktop passed 5,668 with two timing experiments ignored. All 730 oracle cases, 236 corpus cases and 21 architecture gate scenarios passed. The 10,000-digit square-root digest agreed with Phase 45 on both thread settings.
