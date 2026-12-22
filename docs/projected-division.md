# Phase 50 · Projecting the lower quotient block

[Lean proof](../proofs/incremental/Projection.lean) · [Division](../lovelace-nat/src/selective/project.rs) · [Transform kernel](../lovelace-nat/src/ntt/projection.rs) · [Phase 49](split-division.md) · [First calls](projected-division.csv) · [Repeated calls](projected-division-repeat.csv)

The upper remainder can be removed from the critical path. Phase 50 uses the reciprocal error to predict its contribution, combines two products before rounding, then recovers one exact residual. On nine CPUs this won 15 of 18 first calls with million-digit divisors. On six CPUs it lost all six pairs at that size. Phase 49 remains the default.

Set `LOVELACE_PROJECT_QUOTIENT=1` before the first eligible call to opt in. The choice is cached for the process. The ordinary division dispatch limits are unchanged. Use `LOVELACE_THREADS=9` to reproduce the nine-worker configuration on suitable hardware. The projection applies to one-off divisions. A persistent prepared divisor retains its separate algorithm.

## Derivation

Write B = 2⁶⁴. The divisor d has n limbs, the dividend X has n+p. As in Phase 49 let k = ⌊p/2⌋, h = ⌈p/2⌉+1, H = B^k, S = B^(n+h), t = B^(n−1) and J = B^(n−h−2). Take y from the Phase 48 rounded divisor prefix, so S = dy + E and 0 ≤ E < 3d. Write

- X = At + c with 0 ≤ c < t and A = aH + b with 0 ≤ b < H.
- U = ⌊ay/(S/t)⌋, the uncorrected upper quotient from Phase 49.
- E = Je + l with 0 ≤ l < J.
- W = S/(JH) and z = t/(JH). The scale z shifts the low product by two or three limbs.

The projected estimate is Q = ⌊(Ayz + Ue)/W⌋. Let f be the remainder of that division by W, and R = X−UHd. Algebra gives the exact identity

$$
XS = QdS + fJHd + cdy + RE + UlHd.
$$

Phase 49 bounds the raw upper remainder below 3d. Appending the low block gives R ≤ 4dH, a conservative bound. Also UJ ≤ d from JS ≤ d² and the upper input bound. Consequently RE + UlHd ≤ 13d²H ≤ dS. Each of the two other error terms is below dS. Therefore Qd ≤ X and X−Qd < 3d. Two increments suffice, and the existing cyclic residual is valid. Neither U nor R has to be corrected independently.

Lean checks the identity, slice ordering, alignment, size inequalities and correction bound under the stated hypotheses. The seed and upper estimate use the earlier [lift](../proofs/incremental/ReciprocalLift.lean) and [split](../proofs/incremental/SplitDivision.lean) bounds. These are proofs about integers. Rust indexing, scheduling and transforms are tested separately.

## Implementation and rejected variant

1. Construct the short seed. At budgets of nine or more, compute ay and E concurrently. The latter uses a cyclic residual when that shortens the grid.
2. Save the three forward transforms of y. With U available, transform bz, U and e independently. Add the two pointwise products before a single inverse per prime to recover bzy + Ue. The transform of y is reused. Different worker budgets change the number of simultaneous forwards.
3. Add the shifted high contribution ayHz, divide by W with a limb shift, and recover X−Qd. The final residual can reuse divisor transforms from E when the grids match.

The first prototype rounded the products separately and needed a bound of three increments. It lost 13 of 18 pilot pairs. A combined inverse removes a rounding loss and a transform pass. The final implementation specializes the reduction for each prime and skips reconstruction past the last potentially nonzero coefficient.

The grid is the next power of two covering 4h+16 base-2³² digits. The lengths in limbs are at most h for a, h+2 for y, h+1 for bz, h for U and h+3 for e. Each fused coefficient has at most twice the sum of the limb counts of bz and U in digit products. In the dispatched range h ≤ 32,770. The Lean word bound covers 131,100 such products and the sum of two modular products before reduction. Saved y spectra occupy 3N eight-byte words at N points, or 3 MiB at 131,072 points, in addition to the divisor cache and temporary vectors.

## Measurements

Shared Linux x86-64 AMD EPYC 9V74, Rust 1.100.1, -O and one codegen unit per RustLace library. The CPU masks were 1, 1–6 and 0–8 with matching thread settings. Each fresh process ran all six comparisons in rotating order. The n-digit positive divisor and 2n-digit dividend begin with 5 and 7. Seeds 150–155 cover all sizes. Seeds 156–167 add twelve nine-CPU million-digit pairs. Phase 49 is 231d448. Its ordinary and prepared paths share a library in each process. Phase 50 includes the full one-off seed cost. The prepared comparator includes creating a fresh Phase 49 plan and one division.

GMP 6.3.0, FLINT 3.6.0 and num-bigint 0.5.1 use ordinary quotient and remainder APIs. The native libraries come from python-flint 0.9.0 and FLINT may delegate to GMP. Inputs are converted before timing through GMP export and temporary RustLace limb constructors. All quotients and remainders were parity-verified against num-bigint outside timing. Medians in milliseconds are per engine. Speedup is the median paired Phase 49 ordinary / Phase 50 ratio. Ratios above one favor projection.

| CPUs | Digits | P49 | P49 plan | P50 | GMP | FLINT | num-bigint | Speedup | Wins vs P49 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|150,000|12.83|13.17|12.76|3.72|3.66|13.51|1.027×|3/6|
|1|460,000|45.68|53.29|55.19|13.84|13.06|77.13|0.816×|0/6|
|1|900,000|92.34|111.59|108.32|26.59|24.66|211.03|0.85×|1/6|
|1|1,000,000|89.80|120.56|110.14|31.92|31.41|246.66|0.855×|0/6|
|6|150,000|9.43|9.33|8.79|3.78|3.75|15.06|1.038×|3/6|
|6|460,000|24.34|24.75|25.50|13.24|13.71|80.65|0.989×|2/6|
|6|900,000|42.46|48.88|52.12|24.21|25.32|214.26|0.812×|0/6|
|6|1,000,000|45.76|51.71|60.42|33.76|35.80|235.80|0.751×|0/6|
|9|150,000|8.11|9.40|8.44|3.82|3.63|14.19|1.014×|3/6|
|9|460,000|22.73|26.63|20.69|13.74|13.25|76.22|1.131×|4/6|
|9|900,000|45.00|52.15|39.70|24.38|25.37|216.57|1.19×|4/6|
|9|1,000,000|46.11|62.36|43.59|35.99|33.98|248.10|1.112×|15/18|

For one million digits on nine CPUs, the first six pairs gave 1.145× with five wins. The twelve additional pairs gave 1.099× with ten wins. Wall times were higher in that second group. The pooled 1.112× paired ratio differs from the ratio of independent medians. Phase 50 beat GMP in one of the eighteen pairs and FLINT in none.

Three additional processes (seeds 168–170) repeated six calls each on nine CPUs at one million digits. Excluding the first round gave 15 correlated observations. Each division built a fresh seed and native buffers could be reused. Median times were 42.02 ms for Phase 49, 38.31 for projection, 33.47 for GMP, 34.08 for FLINT and 267.03 for num-bigint. The paired speedup was 1.064× with 11 wins. These exploratory measurements do not establish a portable crossover.

## Checks

Lean 4.33.1 checked 15 theorems with warnings treated as errors and no sorryAx dependencies. Both default and opt-in release suites passed 324 natural-number tests. The new tests cover uneven splits against Knuth division, zero seed error, empty low digits, cyclic recovery and inputs around exact multiples.
The non-desktop workspace passed 5,682 tests with two ignored. The rational oracle matched all 730 cases.
