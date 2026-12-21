# Phase 12 · Adaptive execution of exact polynomials

A compiled plan now makes two decisions. It can process a queue of
affected gates or scan the whole plan in topological order. Within an
incremental pass it can also repair a cached sum by replacing the terms
that changed. Existing calls to `EvaluationPlan::evaluate` and the
engine's [numeric substitution path](incremental-evaluation.md) use these
decisions automatically. The rational kernel and symbolic fallback are
unchanged.

## Decisions

1. The initial evaluation fills all registers. A repeated binding set
   needs no arithmetic. A change of sign keeps the queue path available
   for pruning at even powers. Plans with over 64 input slots always
   use the queue after initialization.
2. For smaller plans the changed input positions form a 64-bit mask.
   The first incremental pass for a mask measures one visit plus the
   number of operands per executed arithmetic gate. The estimate adds
   one scheduling unit per executed gate and one per update. If the
   estimate reaches full work, the next seven eligible updates with
   that mask can scan the plan directly, avoiding the heap and
   intermediate equality checks. The next incremental pass samples
   again. Four entries are retained in rotation. A pass that repaired
   a sum cannot train a dense prediction because the gate count misses
   its internal savings.
3. During incremental execution, a sum of n terms with k changed
   occurrences uses the old total when 2k < n − 1. Each changed
   occurrence subtracts its old value and adds its new one. Otherwise
   the plan folds all terms. Repeated edges count separately. The
   topological order ensures each changed slot is written once.
   For graphs with an eligible sum, the plan temporarily holds old
   values until the update ends, including on errors. This increases
   peak storage. The phase 11 retention limit still applies after use.

For example, in the expanded polynomial x + (y + 1)⁸, changing only x
still visits the ten-term sum. Replacing x needs two arithmetic calls
instead of nine. Changing y affects many terms and typically calls for
a complete sum. The public counters `last_evaluated()`,
`last_full_pass()` and `last_patched_sums()` distinguish these cases.

[Lean proofs and assumptions](../proofs/incremental/README.md#phase-12-break-even-analysis)
cover the cost model, scheduling choice and exact sum identity. These
results give conditions for savings. They do not certify Rust execution
time, the predictor's weights or the optimal sampling interval.

## Reproduction

Run the following from the phase 12 checkout with sibling worktrees
at main (`4ddd4f5`) and phase 11 (`2fa9fa0`). Use an available CPU on
the host. The measurements used CPU 8.

```sh
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase11
```

The [benchmark](../tools/cache-bench.rs) compares 24 Engine workloads
and seven direct API workloads. Each revision uses the same input generators.
For the direct API cases main substitutes x then y in the expanded tree.
Phase 11 and phase 12 use compiled plans. The comparison with phase 11
isolates the combined effect of the adaptive changes. Main also differs
in representation and evaluation strategy.

| Direct workload | Inputs to x + (y + 1)⁸ |
|---|---|
| api-one | Change x while y stays at 7 |
| api-heavy-only | Change y while x stays at 2 |
| api-both | Change both inputs |
| api-alternating | Change x every call and y every second call |
| api-blocks | Alternate blocks of 32 dense and 32 sparse updates |
| api-repeat | Hold both inputs fixed |
| api-short | Change both and recompile each plan every third call |

Graph admission and initial compilation occur outside the timed loop.
The short-stream case includes recompilation from the retained graph.
Main keeps its expanded tree. Each case checks 13 sampled signatures
including values surrounding mode transitions. These samples supplement
the equality tests. They do not check every timed iteration.

Each series uses nine runs in rotating revision order on Linux x86-64,
AMD EPYC 9V74, Rust 1.100.1, release with thin LTO and one codegen unit.
Batches double until at least 15 ms elapse. Times are median nanoseconds
per call. Ratios divide baseline time by phase 12 time. The last column
repeats the phase 11 comparison in a second series. Small differences
and reversals between series should be treated cautiously.

## Which path ran

A separate check compared every result with fresh `Graph::evaluate` calls.
Each stream used the same expanded ten-term polynomial, one initialization
and 256 updates with consecutive indices 1 through 256. All 1,285
comparisons matched. Counts exclude initialization.

| Stream | Full passes | Sum repairs | Zero-gate calls |
|---|---:|---:|---:|
| x only | 0 | 256 | 0 |
| Both | 224 | 0 | 0 |
| Alternating | 112 | 128 | 0 |
| Blocks | 112 | 128 | 0 |
| Repeated inputs | 0 | 0 | 256 |

## Timings

| Case | Main ns | Phase 11 ns | Phase 12 ns | vs main | vs phase 11 | Repeat vs phase 11 |
|---|---:|---:|---:|---:|---:|---:|
| diff-expanded | 1609127 | 11705 | 12718 | 126.524× | 0.92× | 0.989× |
| diff-shared | 6854121 | 84251 | 83087 | 82.493× | 1.014× | 0.985× |
| subs-shared | 4613461 | 18595 | 19024 | 242.507× | 0.977× | 1.018× |
| changing-shared | 5590446 | 818577 | 796444 | 7.019× | 1.028× | 0.952× |
| evaluate-expanded | 542307 | 34047 | 34475 | 15.73× | 0.988× | 0.886× |
| evaluate-even | 313602 | 24061 | 25162 | 12.463× | 0.956× | 0.911× |
| evaluate-derivative | 20446 | 8580 | 8466 | 2.415× | 1.013× | 1.066× |
| second-derivative | 316965 | 16433 | 16189 | 19.579× | 1.015× | 0.971× |
| warm-diff | 101138 | 7591 | 7412 | 13.645× | 1.024× | 0.958× |
| warm-expand | 1184553 | 17828 | 16873 | 70.204× | 1.057× | 1.01× |
| shared-expansion | 4096545 | 51725 | 60720 | 67.466× | 0.852× | 0.956× |
| mixed-stream | 200499 | 105467 | 118778 | 1.688× | 0.888× | 0.983× |
| warm-subs | 23334 | 5842 | 5486 | 4.253× | 1.065× | 1.097× |
| warm-jacobian | 884006 | 77555 | 74681 | 11.837× | 1.038× | 1.009× |
| unrelated | 95830 | 7749 | 7615 | 12.584× | 1.018× | 1.073× |
| changing-replacement | 9352 | 9011 | 8664 | 1.079× | 1.04× | 1.041× |
| large-independent | 31429 | 24398 | 23494 | 1.338× | 1.038× | 0.974× |
| changing-input | 138550 | 113514 | 114587 | 1.209× | 0.991× | 0.995× |
| unique-diff | 12531 | 11644 | 11809 | 1.061× | 0.986× | 1.0× |
| cold-cse | 177758 | 167321 | 166979 | 1.065× | 1.002× | 0.994× |
| cold-expand-cse | 4074023 | 1806236 | 1724464 | 2.362× | 1.047× | 0.966× |
| warm-hessian | 163341 | 18888 | 17829 | 9.162× | 1.059× | 1.008× |
| cold-single | 74750 | 81201 | 75912 | 0.985× | 1.07× | 1.008× |
| numeric | 1957 | 1945 | 1859 | 1.053× | 1.046× | 0.986× |
| api-one | 128642 | 7728 | 2139 | 60.141× | 3.613× | 3.364× |
| api-both | 123881 | 31009 | 30543 | 4.056× | 1.015× | 0.965× |
| api-alternating | 129630 | 19002 | 16784 | 7.723× | 1.132× | 1.115× |
| api-blocks | 130070 | 18002 | 16850 | 7.719× | 1.068× | 1.109× |
| api-repeat | 124420 | 264 | 278 | 447.554× | 0.95× | 0.985× |
| api-short | 129821 | 32427 | 32897 | 3.946× | 0.986× | 1.006× |
| api-heavy-only | 127881 | 31203 | 30360 | 4.212× | 1.028× | 1.0× |

## Interpretation

Sparse x updates took 2.139 and 2.243 µs, down from 7.728 and 7.546 µs.
Both mixed input patterns improved in both series. Changing y alone
gave little benefit. Dense and short streams reversed direction between
runs. The main advantage was avoiding arithmetic inside a scheduled sum.
An exploratory build with only the scheduler change measured 7.953 µs
on api-one versus 7.798 µs on phase 11. That single exploratory run
does not establish the independent effect of scheduling.

The engine benchmarks show tradeoffs. Evaluating the even polynomial
took 4.6% and 9.7% longer than phase 11. The expanded polynomial took
1.3% and 12.9% longer. Shared expansion took 17.4% and 4.6% longer.
Some operations vary even outside compiled execution. The measurements
do not isolate the cause of each regression. The sparse API speedup
should not be generalized to arbitrary symbolic scripts.
