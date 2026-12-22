# Phase 47 · One inverse per prime for wider prepared divisions

[Lean results](../proofs/incremental/BlockFusion.lean) · [Rust implementation](../lovelace-nat/src/ntt/blocks.rs) · [Phase 46](selective-window.md)

Quotient and remainder are exact. The preliminary quotient is error-bounded. Cross-engine checks are parity-verified on the tested inputs. Timings are measurements on one host.

The first idea was to move the low cuts independently. For a single omitted rectangle with limb cuts a+b < w, the retained products can only be shifted by min(a,b). At 32 bits per digit their common length is at least 4w − 2⌊(w−1)/2⌋ − 1. The balanced cut already reaches that bound. Asymmetry alone cannot extend Phase 46 on this grid.

## A common origin for several products

Let B = 2⁶⁴, t be the weight of the leading divisor limb, D ≥ 2t, n < tBʷ, x = ⌊n/t⌋ and v = ⌊tBʷ/D⌋. Choose m blocks with capacity b = ⌈w/m⌉ and write x as a sum of blocks xᵢ shifted by ib limbs. Put s = B^(w−b−1) and R = B^b. Form

- Vᵢ = ⌊v B^(ib) / s⌋, implemented by appending mb+1−w zero limbs at the low end of v and dropping (m−1−i)b low limbs.
- U = Σ xᵢ Vᵢ. By linearity, all products share a single inverse transform per prime.
- q = ⌊U/(RB)⌋. Each discarded term is xᵢ times a remainder below s. Hence xv = sU + L with 0 ≤ L ≤ msR. For m ≤ 4, twice this bound is below Bʷ.

Lean proves the aggregate error bound from local inequalities and proves in `combinedBound` that the scaled identity and bound imply qD ≤ n and n−qD < 3D. The existing two corrections suffice. Estimates may differ from Phase 46 before correction. The proof covers the arithmetic model. Rust indexing, transforms and scheduling are tested separately.

For fixed m and digit width d, `smallest` shows that the least feasible uniform block capacity minimizes both padded length and the coefficient bound. This is a restricted optimum. Let A(z) = ⌈64z/d⌉. Require both

- A(b) + A(mb+1) − 1 ≤ N on the original N-point grid.
- m A(b) (2^d−1)² strictly below the product of the three primes.

We try two blocks first and scan d from 38 down to 32. Each coefficient contains at most m A(b) products. A sum of up to four pointwise products of canonical residues fits in u64 before reduction. Reconstruction starts at a shared digit and limb boundary with at least one guard limb. An incoming carry is bounded by m A(b) (2^d−1) by induction. Whenever that carry could reach the quotient, replay from coefficient zero.

## Scheduling and memory

Keep Phase 46 when it already fuses, the grid has fewer than 32,768 points or no permitted candidate fits. Under equal forward cost f, inverse cost v and extra overhead e, serial three-block fusion beats two forwards and two inverses exactly when f+e < v. Two workers per prime need two forward waves for three blocks. With three workers they need one wave, but the old two inverses could also run concurrently. Neither algebra nor worker count guarantees a speedup.

A pilot with changing dividends (seed 90) measured a median paired speedup of 1.054× on one CPU and 0.964× on six at one million digits. Four blocks at 1.08 million gave 0.987× and 0.914× respectively. We dropped four blocks. Three blocks require at least 131,072 points and a single worker. The lazy cache holds 3mN reciprocal words. For N = 131,072 this costs 6 MiB for two blocks or 9 MiB for three, excluding allocator overhead, shared tables, temporary space and the separate cyclic divisor cache.

| Divisor digits | w | N | First fitting m | d | Length |
|---:|---:|---:|---:|---:|---:|
|230,000|11,939|32,768|2|37|30,981|
|300,000|15,573|32,768|none through 4|–|–|
|460,000|23,877|65,536|2|36|63,676|
|640,000|33,220|131,072|already fused|–|–|
|900,000|46,716|131,072|2|36|124,578|
|950,000|49,311|131,072|3|36|116,887|
|1,000,000|51,906|131,072|3|36|123,039|
|1,080,000|56,059|131,072|4 disabled|36|124,579|

## Independent measurements

Linux x86-64 on a shared AMD EPYC 9V74, Rust 1.100.1 with -O and one codegen unit for each RustLace library. CPU affinity 1, 1–6 or 0–8 with matching LOVELACE_THREADS. Positive decimal inputs have a 2n-digit dividend and n-digit divisor with leading digits 7 and 5. Timings exclude generation, parsing and verification. Phase 46 is de893b2. The comparison is prepared RustLace versus ordinary quotient and remainder calls in GMP 6.3, FLINT 3.6 (python-flint 0.9.0 libraries) and num-bigint 0.5.1. Native calls reuse output buffers. FLINT may delegate to GMP. Native results were checked in full against num-bigint before timing and every timed Rust result checked afterward.

Fixed inputs use seed 94, five fresh plans and six calls per plan with rotating engine order. Warm times below are medians in milliseconds across calls 2–6 (25 observations). The CSVs include setup, first use and cumulative win counts across five rounds for each prefix of one to six calls. Unchanged routes are noise controls.

[One CPU](block-fusion-one.csv) · [Six CPUs](block-fusion-six.csv) · [Nine CPUs](block-fusion-nine.csv)

| CPUs | Digits | Blocks | P46 | P47 | GMP | FLINT | num-bigint | P46/P47 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|230,000|2|8.13|6.62|5.61|5.76|26.09|1.228×|
|1|300,000|old|8.44|8.57|7.77|7.68|37.01|0.984×|
|1|460,000|2|18.83|15.04|13.09|13.04|76.98|1.251×|
|1|640,000|old|31.72|31.80|19.29|18.67|127.08|0.998×|
|1|900,000|2|38.64|31.53|24.08|23.81|210.97|1.226×|
|1|950,000|3|38.55|35.85|29.92|29.46|227.99|1.075×|
|1|1,000,000|3|42.32|37.98|33.76|33.92|250.78|1.114×|
|1|1,080,000|old|43.12|42.07|37.99|36.95|282.84|1.025×|
|6|230,000|2|3.70|3.34|5.84|5.77|26.63|1.105×|
|6|300,000|old|3.75|3.51|7.82|8.02|37.87|1.068×|
|6|460,000|2|9.48|7.08|13.89|13.43|79.69|1.339×|
|6|640,000|old|13.79|12.63|21.21|21.25|141.48|1.092×|
|6|900,000|2|15.49|13.60|25.72|25.80|213.40|1.139×|
|6|950,000|old|15.96|15.32|32.57|32.16|245.56|1.042×|
|6|1,000,000|old|14.85|14.06|35.80|36.16|255.72|1.056×|
|6|1,080,000|old|17.17|15.97|36.48|34.94|276.34|1.076×|
|9|900,000|2|19.68|13.89|27.90|26.43|237.97|1.416×|
|9|950,000|old|13.74|13.57|31.66|31.62|234.58|1.013×|
|9|1,000,000|old|15.30|15.22|34.44|34.21|254.09|1.005×|
|9|1,080,000|old|17.22|15.11|37.55|37.19|284.08|1.14×|

## Changing dividends

Each seed generates a fresh divisor and dividend. After warmup the driver subtracts one fixed step (the original dividend divided by 113 and rounded down) between calls. It alternates the order of the two implementations, doubles each batch until it reaches 3 ms and compares quotient and remainder in full. Seeds 96–98 give 27 paired measurements per cell. Seed 91 was used for tuning. Each cell gives the median of paired P46/P47 ratios and the count of P47 wins. Related dividends within a seed are correlated.

| Digits | One CPU | Six CPUs | Nine CPUs |
|---:|---:|---:|---:|
|230,000|1.218× (26/27)|1.032× (14/27)|1.082× (17/27)|
|460,000|1.255× (26/27)|1.124× (17/27)|1.079× (20/27)|
|900,000|1.263× (25/27)|1.125× (22/27)|1.087× (21/27)|
|950,000|1.096× (24/27)|1.006× (15/27)|1.018× (15/27)|
|1,000,000|1.105× (22/27)|0.947× (8/27)|1.006× (14/27)|

## Interpretation

The three-block nine-CPU candidate took 15 of 27 pairs at each of 950,000 and 1,000,000 digits, with a 1.004× median ratio at both sizes. That was too little to justify 3 MiB more cache. The one- and six-CPU timings used that candidate build, whose selected paths on those budgets are unchanged. After removing parallel three-block dispatch and simplifying the two-worker join, we rebuilt and repeated the nine-CPU measurements. The kit preserves both versions. These are exploratory comparisons with no claim of statistical significance. Controls show substantial host noise, including a 1.056× fixed-input ratio and a 0.947× paired ratio for the same unchanged six-CPU million-digit route.

The strongest serial results occur where two blocks fit. At 900,000 digits, 25 of 27 pairs improved. At one million digits the serial three-block route took 22 of 27, but even warm serial RustLace still trails GMP and FLINT on the fixed input. Across sizes, warm parallel results include the benefits of reuse and multiple CPUs. They do not establish superiority for one-off arithmetic or equal single-core throughput.

## Setup and reuse

A separate seed (95) tests three fresh plans per size on nine CPUs with 40 calls per plan, rotating through prepared RustLace, GMP and FLINT. A crossover is the earliest cumulative count ahead through call 40, including plan construction and lazy cache initialization. Ordinary RustLace division is timed separately. Each row lists runs in execution order. Times are milliseconds.

| Digits | Setup | First use | Ordinary RustLace | Ahead of GMP from call | Ahead of FLINT from call |
|---:|---:|---:|---:|---:|---:|
|900,000|173.7, 162.8, 166.0|19.9, 21.2, 18.7|174.6, 207.7, 187.3|17, 19, 15|16, 27, 14|
|1,000,000|227.7, 198.1, 202.4|20.1, 43.1, 18.9|246.1, 218.9, 261.5|12, 10, 10|13, 7, 12|

At 900,000 digits the two-block path was ahead of both libraries by call 27 in all three runs. At one million digits the parallel control was ahead by call 13. These are observed crossovers within the 40-call horizon. Scheduling noise and input shape can move them substantially.

## Verification

Lean 4.33.1 checked 21 theorems with warnings treated as errors and no sorryAx dependencies. New Rust tests exercise planning, omitted products against schoolbook multiplication, an ambiguous carry requiring replay and repeated division around an exact multiple. The release natural-number suite passed 314 tests. The workspace excluding desktop passed 5,672 with two ignored. All 730 rational oracle cases and 236 corpus cases passed. The 10,000-digit square-root digest matched Phase 46 with both one and default workers.
