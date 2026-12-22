# Phase 51 · How many workers can the arithmetic use?

[Lean](../proofs/incremental/Wavefront.lean) · [Schedule checker](../proofs/incremental/check_wavefront.py) · [Rust](../lovelace-nat/src/ntt/shared.rs) · [Phase 50](projected-division.md) · [Fresh calls](worker-frontier.csv) · [Repeated calls](worker-frontier-repeat.csv)

A single missing reuse opportunity changes the worker threshold in the projected division algorithm. The high product ay and the cyclic seed error S−dy both transform y. Linear and cyclic products have different output rules, but the same forward spectrum is valid when the length, radix, prime, root, input and ordering agree. Sharing saves one forward per prime. At three primes this moves the minimum number of workers for a six-wave schedule from twelve to nine in a unit-cost model.

## A deadline bound for transforms

Count one complete transform on one prime as a job. A wave is one unit of time on p identical workers. The model starts after seed construction. It treats carry reconstruction, local multiplication, worker launch and barriers as zero time and disallows splitting a job. The actual Rust implementation also uses internal transform parallelism. Consequently the model proves statements about the graph, not CPU timings.

There are m primes and r additional seed spectra, 0 ≤ r ≤ m. A dual grid needs r = m. A common grid needs r = 0. Within a channel the dependencies are as follows.

| Job | Operation | Must wait for | Downstream transforms on a longest path |
|---|---|---|---:|
| A, D, Y, optional T | Forward upper input, divisor and one or two seed spectra | Seed for Y and T | 5 |
| H, E | Inverse upper product and inverse error product | A and Y, D and T or Y | 4 |
| B | Forward shifted low input | Input only | 3 |
| U, L | Forward upper estimate and truncated error | All H or all E respectively | 3 |
| Z | Inverse fused lower product | B, Y, U and L | 2 |
| Q | Forward projected quotient | All Z | 1 |
| F | Inverse cyclic residual | Q and D | 0 |

If a job has d downstream transforms, a schedule of length t must issue it by wave t−d. Counting those jobs gives a family of necessary capacity inequalities. The Lean theorem `deadline` proves this counting step by induction for any legal profile of downstream depths. Two cuts suffice for this graph whenever p ≥ 2m.

$$
t\ge6,\qquad 3m+r\le(t-5)p,\qquad 8m+r\le(t-3)p.
$$

The first cut counts the jobs needed by H and E. The second includes every job except Z, Q and F. The total is 11m+r. A lower bound from total work alone misses the critical early deadlines.

The exact minimum in this model is

$$
T(m,r,p)=
\begin{cases}
6 & p\ge 3m+r,\\
7 & p<3m+r\text{ and }4p\ge 8m+r,\\
8 & \text{otherwise}.
\end{cases}
$$

For six waves put the first layer in wave one, H and E in wave two, U and L in wave three and fit B in the spare slots. For seven waves distribute the first layer across two waves, then put H and E in the third and U and L in the fourth. B can consume any free slot through wave four. Eight waves always suffice by dedicating a separate wave to B. The last three waves are Z, Q and F. Lean proves the capacity formulas and aggregate witnesses. The Python checker constructs labelled schedules, validates every edge and compares each makespan to an independently computed longest-path capacity bound for m from one through nine and p from 2m through 4m+1.

## Worker count versus storage

A, D and B do not depend on the seed. Suppose some of them complete before the seed is ready. Let a count early A and D transforms and b count early B transforms. Six waves are feasible exactly when the supply bounds hold and

$$
p\ge2m,\quad p+a\ge3m+r,\quad 3p+a+b\ge8m+r.
$$

The least early work is therefore

$$
K=\max(0,\ 3m+r-p,\ 8m+r-3p).
$$

An attaining choice is a = max(0,3m+r−p) and b = max(0,5m−2p). This gives a storage price for the shorter schedule. The table assumes 131,072 points at eight bytes each, so one early row occupies one MiB.

| Workers | Distinct grids, waves | Shared grid, waves | Early rows needed for six waves on shared grid | Extra live data at seed release |
|---:|---:|---:|---:|---:|
|6|8|7|6|6 MiB|
|7|7|7|3|3 MiB|
|8|7|7|1|1 MiB|
|9–11|7|6|0|0|
|12|6|6|0|0|

The early transforms require idle execution slots as well as storage. In a whole-row cache model with s available row slots, at least max(0,K−s) early rows must be read back if recomputation is forbidden. This excludes all other live arrays. It is neither a peak memory estimate nor a measurement of physical cache misses. Phase 51 does not move jobs into seed construction.

## The bandwidth limit

Let c be compute time per transform, and b be the time to move one transform's compulsory bytes at the entire group's sustained bandwidth. Use common time units. Under the fixed-wave roofline assumption each wave of j transforms costs W(j) = max(c,jb). Compare two **specific shared-grid schedules**, using 2m and 3m workers.

| Workers | Transforms per wave |
|---|---|
|2m|2m, 2m, 2m, 2m, m, m, m|
|3m|3m, 3m, 2m, m, m, m|

Both move the same modeled volume. Subtracting their times gives

$$
\Delta = 3W(2m)-2W(3m)=\min(c,\ 3\max(0,c-2mb)).
$$

For three primes, nine workers help only when c > 6b. If c ≥ 9b they can save one full compute wave. Between those limits, bandwidth reduces the benefit linearly. The differential synchronization and communication cost must be below Δ. This is an exact result for the stated cost model. It does not establish that the benchmark host is bandwidth-bound. These runs did not collect hardware counters.

A second effect concerns set conflicts. For a simple modulo-indexed cache with s sets and row stride a multiple of s lines, corresponding lines in every row map to the same set. Adding one line to the stride rotates the set index, making the first s row indices distinct at a fixed offset. Lean verifies both properties. Real indexing may be hashed. The Rust code does not assume this layout or apply padding.

## Implementation

The existing experimental switch `LOVELACE_PROJECT_QUOTIENT=1` selects projection. The default remains split division. The shared kernel requires at least six workers, an eligible cyclic product and matching transform grids. Otherwise projection retains its Phase 50 implementation.

On six workers, each prime starts the upper operand and seed in parallel, then overlaps the upper inverse with the divisor forward. The lower forward waits for a free lane. On nine workers, each prime starts all three forwards immediately. The low term consumes the saved seed after the high and error products have used it. Its unreduced product is combined with the correction before modular reduction. The divisor spectrum stays cached for the residual. Algebraic correctness follows from using the same deterministic forward transform and the modular addition identity. The Phase 50 error bound is unchanged.

## Independent measurements

Linux x86-64 AMD EPYC 9V74, Rust 1.100.1, -O and one code generation unit per RustLace library. Affinity 1–6 or 0–8 with matching LOVELACE_THREADS. These are logical CPUs. The machine offered nine at most, so the twelve-worker result is mathematical only.

Phase 50 is 9b09f62. Both versioned calls explicitly enable projection. Split uses the Phase 50 standard two-block kernel through a temporary driver adapter for the same eligible inputs. All three include their own seed costs. The external comparisons use GMP 6.3.0, FLINT 3.6.0 and num-bigint 0.5.1. FLINT may delegate to GMP. Decimal conversion and output verification are outside timing. Native outputs and both result components from each RustLace call were parity-verified against num-bigint.

Six seeded pairs per size and CPU budget (192–197) run in fresh processes with rotating order. A positive divisor has n decimal digits and its dividend has 2n. Entries are median elapsed milliseconds. Speedup is the median of paired Phase 50 / Phase 51 ratios.

| CPUs | Digits | Phase 50 | Phase 51 | Split | GMP | FLINT | num-bigint | Speedup | Wins vs 50 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|6|150,000|9.93|9.64|9.36|4.14|4.14|15.06|1.022×|3/6|
|6|460,000|27.36|23.45|22.38|14.28|14.17|82.53|1.15×|5/6|
|6|900,000|55.77|51.92|41.87|26.68|27.77|231.22|1.068×|5/6|
|6|1,000,000|51.68|46.72|40.61|34.95|32.94|248.53|1.121×|4/6|
|9|150,000|8.65|8.09|7.67|3.57|3.69|13.36|1.015×|4/6|
|9|460,000|19.69|20.26|19.06|13.12|13.41|73.67|0.977×|3/6|
|9|900,000|40.36|38.46|37.31|23.78|23.82|206.11|1.084×|5/6|
|9|1,000,000|44.75|38.71|38.97|34.44|32.89|243.81|1.201×|5/6|

For repeated calls, seeds 198–203 each run three rounds. Discarding the first leaves 12 correlated observations per CPU budget. Each call constructs its own reciprocal. Native output buffers and process tables may be reused.

| CPUs | Digits | Phase 50 | Phase 51 | Split | GMP | FLINT | num-bigint | Speedup | Wins vs 50 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|6|1,000,000|46.25|42.13|37.91|33.98|34.58|247.47|1.079×|10/12|
|9|1,000,000|40.93|37.27|43.49|32.91|33.05|247.18|1.092×|8/12|

Projection improved over Phase 50 in 34 of 48 fresh comparisons, but beat the default split path in only 13 of 48. At one million digits on nine CPUs, Phase 51 won three of six fresh calls against split and eight of twelve repeated calls. Small samples and host variation leave the crossover uncertain. The implementation stays experimental.

## Verification

Lean 4.33.1 checked 21 theorems with warnings treated as errors and no sorryAx dependencies. The graph checker is independent of the Rust dispatcher. The natural-number suite passed 326 release tests with the default settings and again with projection on six and nine workers. The non-desktop workspace passed 5,684 tests with two ignored. All 730 rational oracle cases, 236 corpus cases and 21 architecture scenarios passed. Single-worker and default square-root digests agree with Phase 50.
