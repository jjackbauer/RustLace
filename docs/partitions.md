# Phase 40 · Partitioning NTT work by residue class

[Lean](../proofs/incremental/Partitions.lean) · [Implementation](../lovelace-nat/src/ntt/partition.rs) · [Phase 39](carry-blocks.md)

With six CPUs and a reused million-digit divisor, the median time for division with remainder fell from 46.03 to 32.31 ms. On one CPU it fell from 143.13 to 110.28 ms. These results combine a scheduling change and a faster serial loop. The comparison with GMP depends heavily on the worker budget and on amortizing preparation.

## Finding a useful split

The old loop considered spawning workers only when the current stage width exceeded $2^{20}$. At the largest legal transform of $2^{21}$ points the only such stage contains a single block. That path could never recruit a second worker. The existing parallelism came from processing distinct primes, operands and high-product terms.

For $N=2^d$ and $2^k$ workers, bit reversal already separates the input into contiguous regions of width $W=N/2^k$. The high k bits of the reversed index are the reversed low k bits of the original index. Two regions therefore hold the even and odd inputs. Four regions hold the classes 0, 2, 1, 3 modulo four. No additional permutation or scratch buffer is needed.

The algebra is the usual radix-two decimation. For each evaluation point z, including powers of the inverse root,

$$ \sum_{i=0}^{2m-1} a_i z^i = \sum_{j=0}^{m-1} a_{2j}(z^2)^j + z\sum_{j=0}^{m-1} a_{2j+1}(z^2)^j. $$

Every butterfly through width W stays in one region. Its index within the butterfly block is unchanged, so it uses the same root power. Stage order within a region is preserved. Each worker runs all its local stages before a single join. The caller runs the last k merge stages and performs any inverse scaling once. The very next stage after W crosses region boundaries. Even the zeroth output depends on every class, as a unit impulse anywhere contributes one to the sum.

Lean 4.33.1 checked twelve theorems with only standard axioms. They cover the index decomposition, stage locality and first crossing, exchanging the loop order for independent stages, decimation, the impulse example and the scheduler model. They do not certify the Rust implementation, machine arithmetic or measured timings. Rust tests compare forced 1/2/4-way transforms with direct evaluation for small sizes and with a serial transform and inverse round trip for larger sizes across all three primes.

## Choosing a partition count

Assume a full stage costs 4t, work scales evenly during the local stages and each additional helper costs e. Bit reversal and inverse scaling are shared costs. With d stages the modeled times are

| Regions | Local stages | Merge stages | Modeled time |
|---:|---:|---:|---:|
| 1 | d | 0 | 4dt |
| 2 | d − 1 | 1 | 2(d + 1)t + e |
| 4 | d − 2 | 2 | (d + 6)t + 3e |

Two beat one when $2t+e<2dt$. Four beat two when $4t+2e<dt$. Lean proves the resulting decision rule attains the minimum over the feasible candidates, with ties going to fewer workers. The model ignores cache effects, load imbalance and variation in stage cost. Its optimality is limited to these assumptions and these three choices.

Rust takes t = N and an empirical e = 262,144 in normalized units. This selects two regions from 16,384 points and four from 65,536 when workers permit. Available workers per transform are the configured budget divided by three for a single transform per prime, or by six when reserving capacity for paired operands and high products. The high-product path uses that conservative reservation even while filling its cache. On six CPUs only the three-lane phases can split further. Four-way splitting was tested directly on one transform. The full engine was benchmarked with one and six CPUs.

## Separating the serial and parallel changes

Rust dispatches once to a loop specialized for each prime. The butterfly now operates on zipped disjoint half slices. This lets the compiler see a constant modulus. The table measures complete batches of three simultaneous prime transforms on six CPUs, alternating forward and inverse directions. Medians in milliseconds over 18 rounds, checked against Phase 39. [Raw transforms](partitions-micro.csv)

| Points | Phase 39 | Phase 40, one region per prime | Phase 40, two regions per prime |
|---:|---:|---:|---:|
| 8,192 | 0.532 | 0.471 | 0.541 |
| 16,384 | 0.935 | 0.719 | 0.592 |
| 32,768 | 2.181 | 1.737 | 1.182 |
| 65,536 | 4.368 | 3.612 | 2.242 |
| 131,072 | 9.894 | 7.729 | 4.781 |
| 262,144 | 19.549 | 15.117 | 9.910 |

The 8,192-point row shows why small jobs stay serial within each prime. With one isolated 262,144-point transform, one, two and four regions took 13.09, 8.54 and 6.25 ms respectively.

## Division with remainder

[Six-CPU results](partitions-joint-summary.csv) · [One-CPU results](partitions-one-summary.csv)

Fixed input with twice as many dividend digits as divisor digits. Times are median milliseconds for 25 warm calls per engine. Five fresh plan pairs, six divisions each, excluding the first division from each pair. Engine order rotated. RustLace reused prepared divisors. GMP, FLINT and num-bigint ran ordinary division. The CPUs column gives process affinity and the RustLace worker budget.

| CPUs | Divisor digits | Phase 39 | Phase 40 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 40,000 | 2.94 | 2.23 | 0.72 | 0.65 | 1.94 |
| 6 | 100,000 | 6.40 | 5.21 | 2.30 | 2.15 | 8.44 |
| 6 | 300,000 | 10.57 | 8.20 | 8.17 | 7.82 | 40.68 |
| 6 | 1,000,000 | 46.03 | 32.31 | 31.68 | 31.06 | 237.86 |
| 1 | 1,000,000 | 143.13 | 110.28 | 32.13 | 32.64 | 247.75 |

At a million digits, building a Phase 40 plan took 265.02 ms on six CPUs and its first division took 54.63 ms. The small gap to GMP after warmup cannot establish parity on a shared machine. On one CPU the warmed plan still took 3.43 times as long as GMP.

### Changing dividends

[Paired trials](partitions-final.csv) · [Partitioning control](partitions-ablate.csv)

We also varied the dividend by subtracting floor(N/113) successively from N. Three seeded divisors per size, nine dividend pairs each, alternating revision order on six CPUs. Both plans were primed. Each batch lasted at least 3 ms. The statistic is the median paired speedup, Phase 39 time divided by Phase 40 time.

| Digits | Paired speedup | Phase 40 wins |
|---:|---:|---:|
| 40,000 | 1.282× | 24/27 |
| 100,000 | 1.199× | 23/27 |
| 300,000 | 1.334× | 26/27 |
| 500,000 | 1.319× | 24/27 |
| 1,000,000 | 1.394× | 27/27 |

To isolate the partitioning change, we compared two Phase 40 builds on the same seeds, limiting the control to one region per transform while retaining outer parallelism and prime specialization. Partitioning won 20 of 27 pairs at 100,000 digits (1.098×), 22 at 300,000 (1.120×) and 21 at one million (1.186×). At a million digits the two medians were 39.86 and 32.09 ms. This control ran separately from the revision comparison. Its ratios should not be multiplied by the single-core gains.

## Ordinary equal-width multiplication

[Raw multiplication measurements](partitions-multiply.csv). Median ms over 15 rotating rounds after one warmup.

| CPUs | Digits each | Phase 39 | Phase 40 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|
| 6 | 300,000 | 10.18 | 7.15 | 3.11 | 2.95 | 14.67 |
| 6 | 500,000 | 20.25 | 13.53 | 5.62 | 5.44 | 30.41 |
| 6 | 1,000,000 | 43.53 | 28.75 | 12.30 | 11.82 | 86.52 |
| 1 | 300,000 | 32.54 | 25.44 | 3.37 | 3.05 | 14.34 |
| 1 | 500,000 | 71.14 | 55.72 | 6.51 | 6.06 | 32.07 |
| 1 | 1,000,000 | 155.31 | 117.16 | 14.56 | 12.38 | 89.77 |

## Verification and environment

[Phase 39 baseline](https://github.com/jjackbauer/RustLace/commit/4d6ce198ac4cd14bf4665b2445c9ae3aa467477f). Shared AMD EPYC 9V74, Linux x86-64, CPU 1 or CPUs 1–6, rustc 1.100.1 optimized builds, GCC 14.2. GMP 6.3.0 and FLINT 3.6.0 linked directly from python-flint 0.9.0, num-bigint 0.5.1. Native outputs were reused. FLINT may delegate to GMP. All full results were compared outside timing. Input conversion was excluded. Seeds 18–20 for changing inputs, 21 for fixed division, 22 for multiplication. CSV timings are nanoseconds.

```sh
lean -DwarningAsError=true proofs/incremental/Partitions.lean
cargo test --release -p lovelace-nat ntt::partition
cargo test --workspace --exclude lovelace-desktop
```
