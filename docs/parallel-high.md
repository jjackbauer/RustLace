# Phase 38 · One handoff per prime for prepared division

[Lean](../proofs/incremental/ParallelHigh.lean) · [Rust](../lovelace-nat/src/ntt/high.rs) · [Raw comparisons](parallel-high.csv) · [Driver](../tools/parallel-high.py)

[Phase 37](divisor-reuse.md) already ran three prime jobs concurrently. Inside each job, the high product ran two forward transforms and then two inverse transforms in sequence. With at least six workers and 32,768 or more points, each job now uses a pair of workers. The change applies to the quotient estimate in prepared division. Reciprocal setup, cyclic recovery, CRT reconstruction and correction rules are unchanged.

## What has to move?

Split the changing operand and fixed reciprocal at weight $T$. Then

$$ (L+TH)(A+TB)=LA+T(LB+HA+T HB). $$

Phase 36 established when the low product $LA$ can be omitted. For each prime consider the remaining products in the transform domain, where multiplication is pointwise.

| Worker | Before exchange | After exchange |
|---|---|---|
| Low | Transform L and multiply by B | Receive HA, add it to LB and invert the sum |
| High | Transform H and form HA and HB | Send HA once and immediately invert HB |

The high worker moves ownership of one vector through a capacity-one channel. It never waits for the low worker to finish its forward transform. The three extra temporary vectors total 24 bytes per transform point, or 3 MiB for 131,072 points. The fixed spectra remain read-only. The outer join waits for both results.

Lean proves that this schedule supplies exactly the original inputs to both inverse transforms. It also gives a counterexample to sharing only HB. If B vanishes at a frequency and A is one, HB loses all information about H while HA preserves it. On the unrestricted family A = 1, B = 0, L = 0, any exact one-way encoding must distinguish every H vector. This injectivity statement leaves open compression on the narrower family of actual padded reciprocal spectra. It gives no byte lower bound for this Rust implementation.

## How much scheduling overhead can we afford?

Let $a,b$ be the low and high costs through the handoff, and $c,d$ their respective remaining work. Model additional overhead by a single nonnegative cost $e$. The two-worker completion time before overhead is

$$ S=\max(\max(a,b)+c,b+d). $$

Lean proves that $S+e<a+b+c+d$ exactly when

$$ e<\min(\min(a,b)+d,a+c). $$

A barrier after both initial tasks would cost an additional $\min((a-b)_+,(d-c)_+)$ in this model. The advantage is zero if the high worker arrives last or has the shorter tail. Across three primes, each job can also spend its slack relative to the slowest original job. All three new completion times must beat that old maximum for a strict improvement in the stage.

These statements assume the indicated work costs, available workers and valid forward transforms. Rust ownership, scoped joins and tests address execution safety. Lean does not certify the runtime scheduler, the channel implementation or the empirical cutoff. The nine theorems passed Lean 4.33.1 with only standard axioms.

## Measurements

We first allowed pairs at 8,192 points. Across three exploratory seeds the median paired speedups were 1.32× at 40,000 digits and 1.28× at 100,000. A fourth seed on the shared host gave 0.94× and 0.83×. The final cutoff retains the previous schedule for both sizes. For the final run we used fresh seeds 9–11 on six CPUs and seed 9 for controls on one and three CPUs.

| CPUs | Divisor digits | Phase 37 ms | Phase 38 ms | Speedup | Phase 38 wins |
|---:|---:|---:|---:|---:|---:|
| 6 | 40,000 | 3.59 | 3.36 | 1.047× | 17/27 |
| 6 | 100,000 | 6.31 | 6.09 | 0.975× | 10/27 |
| 6 | 180,000 | 13.43 | 9.94 | 1.345× | 26/27 |
| 6 | 300,000 | 15.00 | 11.11 | 1.366× | 27/27 |
| 6 | 500,000 | 29.60 | 22.42 | 1.405× | 25/27 |
| 6 | 1,000,000 | 59.93 | 42.73 | 1.389× | 27/27 |
| 3 | 300,000 | 15.17 | 15.35 | 0.960× | 3/9 |
| 3 | 1,000,000 | 64.05 | 59.85 | 1.085× | 7/9 |
| 1 | 300,000 | 29.94 | 30.44 | 0.982× | 4/9 |
| 1 | 1,000,000 | 147.17 | 145.14 | 1.016× | 6/9 |

The split won 105 of 108 six-CPU pairs at 180,000 digits and above. At a million digits median latency fell by 28.7%. The smaller widths and one- and three-CPU rows use the previous schedule. Variation there illustrates the noise level. On the matched million-digit seed 9, Phase 38 medians of 145.14 ms on one CPU and 41.32 ms on six give 3.51× scaling on this host.

For each divisor, the initial dividend has twice as many digits. The paired driver subtracts floor(N/113) successively to generate nine dividends, warms both plans, alternates revision order and checks every pair of complete quotient and remainder results. Timed batches last at least 3 ms. Setup and decimal parsing are excluded. The two time columns are independent medians and speedup is the median of individual ratios. Host contention affects results. These measurements cover latency of a single prepared division, with no claim about concurrent requests or one-off plan construction.

Linux x86-64 AMD EPYC 9V74, rustc 1.100.1, CPU affinity 1 through the selected budget, default NTT threshold. Baseline fcf9904dffba01179e39e3fcf1cc264874badaea. Run from the research checkout with a fresh worktree path and Python 3.12.

```sh
lean -DwarningAsError=true proofs/incremental/ParallelHigh.lean
git worktree add --detach ../phase37 fcf9904dffba01179e39e3fcf1cc264874badaea
python tools/parallel-high.py ../phase37 > paired.csv
LOVELACE_THREADS=6 cargo test --release -p lovelace-nat ntt::high
LOVELACE_THREADS=1 cargo test --release -p lovelace-nat ntt::high
```
