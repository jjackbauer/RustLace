# Proof-Guided Performance Engineering

## An iterative method for algorithmic optimization with AI, Lean and native benchmarks

[RustLace Papers](README.md) · Working paper 3 · 21 December 2026

### Abstract

When three positions in a ten-factor product changed repeatedly, the first incremental product implementation took 6.347 µs per call, slightly longer than its predecessor. The next implementation cached the product of the seven stable positions. In a new paired comparison, latency fell from 6.539 to 2.609 µs. When changes spread across nine positions behind a zero, the same implementation recorded no reuse and ran more slowly in both series.

This retrospective follows fourteen phases of AI-assisted work on RustLace, a Rust engine for exact and symbolic computation. It asks how a formal argument can change the next engineering decision. We trace three kinds of evidence through the session. A proof identifies information an evaluator can discard. A cost comparison states when discarding work should pay. A benchmark tests the resulting implementation under a particular distribution of changes. The most useful discrepancies identify a missing variable, such as the lifetime of a stable group of operands.

### 1. The unit of study

The unit of analysis is a decision between two ways to compute the same result. For each decision we reconstruct the available information, the operations it permits us to omit, the costs that remain and an input on which the proposed improvement could fail. The [experimental snapshot](https://github.com/jjackbauer/RustLace/tree/d09cd5c50740e4a07187743871801313f2a019d9) ends at Phase 14. The timings come from its archived comparisons. We performed no new timing runs for this paper.

The engineer set the sequence of questions, requested comparisons with prior versions and challenged the grounds for proposed optimizations. The AI assistant helped formulate conjectures, develop Lean proofs, implement Rust changes and interpret measurements. The early phases explored several designs. After graph execution, the engineer explicitly asked which recommendations had proofs. Subsequent requests paired a break-even argument with a native implementation and a comparison against the preceding phase.

This sequence supplies evidence about specific design choices. It leaves open whether the same engineer could have found them as quickly without Lean. Section 7 proposes an experiment to measure that effect.

---

## 2. From decimal digits to expression graphs

### Phases 1–4. What does the caller need?

The [arithmetic experiments](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/selective-arithmetic.md) indexed recurring remainders, jumped directly to a fractional window, prepared a reciprocal for repeated division and read selected quotient digits. Each removes different work. A reciprocal moves work into setup. A window jumps to the starting remainder. A selective reader can ignore input positions whose values cannot change the requested output.

For 1/10007 the full-period case fell from 316.16 to 4.23 ms. Reading 16 digits after offset 100,000 took 370 ns against 17.85 ms. That unusually large gap reflects a baseline that materializes powers of ten to compute the starting remainder. Other direct jumps could avoid this cost too.

For the tens digit of a nonnegative integer quotient by 125, the answer is the last decimal digit of floor(A / 1250). Removing the units digit of A preserves the answer, and adding 100,000 advances floor(A / 1250) by 80. Only decimal positions 1 through 4, counting from zero, can matter. The [first paper](query-complexity.md) treats the general query problem. The [second](optimization-discovery.md) examines its implementation.

| Operation | Baseline ns | Candidate ns | Ratio |
|---|---:|---:|---:|
| Tens, 125, prepared | 1,001 | 15 | 66.73× |
| Tens, 125, automatic | 968 | 98 | 9.88× |
| Tens, 99, prepared | 1,066 | 5,031 | 0.21× |
| Tens, 99, automatic | 992 | 951 | 1.04× |
| 3,000-digit divisor, warm | 127,428 | 67,216 | 1.90× |
| 3,000-digit divisor, cold | 136,191 | 222,513 | 0.61× |

Table 1. Baseline time divided by candidate time. The prepared reader has access to decimal digits. Automatic dispatch includes planning with both representations already cached. The rows cannot isolate planning cost. Warm division reuses setup. Cold division includes it.

### Phase 5. Move the decision earlier

The [precision experiment](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/lazy-precision.md) moved the request for a short decimal into the evaluation of eligible pure expressions. For evalf(1/10007,12), the reported median fell from 363.343 µs in Phase 4 to 15.582 µs in Phase 5. The short request bypassed construction of a long intermediate. Assigning a value before requesting the shorter display can already have incurred the full cost.

The three comparisons suggest a practical question for the next optimization. At the point where the engine learns what it needs, which expenses has it already paid?

---

## 3. Reuse depends on the workload

### Phases 6–7. Structural information

[Dependency analysis](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/symbolic-interaction.md) exposed free names and their occurrences. For Boolean functions of two groups of inputs, interaction rank measures the remaining coupling after removing terms local to either group. Phase 7 recognized independent pairs and chose between sparse elimination and packed tables for eligible cases. On the five-bit dot product the new path took 1,917 ns against 1,494 ns for Phase 6. On seven bits it took 2,056 ns against 2,144 ns. The seven-pair product, where the evaluator recognized a closed form, fell from 1,688,710 to 744 ns. The benefits depended on expression shape.

A later Lean result clarifies why rank alone cannot guide execution. Any function of the left input alone has interaction width zero, even if evaluating it is expensive. The update-width theorem relates two representations of Boolean differences. It supplies no price for computing their features. The rational evaluator consequently has a separate criterion for propagating changes.

### Phases 8–10. What should survive a call?

[Phase 8](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/symbolic-cache.md) reused pure symbolic transformations and common subexpressions after evaluating arguments. Phase 9 usually waited for a second observation of a key before retaining its result. This protected resident results from streams of unique requests. It also retained directed acyclic graphs so repeated subexpressions could share a node. Phase 10 let consumers walk those graphs directly.

| Change and workload | Previous ns | New ns | Ratio |
|---|---:|---:|---:|
| 7 to 8, warm derivative | 118,850 | 8,951 | 13.28× |
| 8 to 9, unique derivatives | 14,701 | 11,853 | 1.24× |
| 9 to 10, warm derivative | 8,194 | 7,800 | 1.05× |
| 9 to 10, cold single call | 78,738 | 79,113 | 0.995× |

Table 2. Selected paired medians from separate series. The last ratio is approximately 0.995. Changes in the same workload across series preclude treating these times as one continuous run.

A cached final answer can make a benchmark insensitive to the graph beneath it. Changing a replacement value while holding the expression fixed gives a more discriminating test. The consumer must do new work, but shared structure remains available. The next question was whether the engine could also retain intermediate numeric values when only some inputs changed.

---

## 4. When does skipping work pay?

### Phase 11. A semantic test for propagation

Consider x + (y + 1)⁸. A change to x leaves the power intact. Even a changed input to a gate may leave its result unchanged, as when 3 becomes −3 under squaring. The [compiled plan](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/incremental-evaluation.md) stores intermediate values in registers and compares exact results before scheduling consumers.

The [Lean model](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/proofs/incremental/README.md) assumes pure gates, valid cached results, sufficient operand lists, topological order and unique destinations for its propagation theorem. A gate with unchanged final operands and a valid cached result would leave its destination unchanged. Later gates cannot overwrite its operands. Applying this argument along the program justifies skipping such gates. It covers successful evaluations under those hypotheses. Rust allocation, cancellation and resource failures remain separate obligations.

Changing only x took 7,633 ns against 30,481 ns for Phase 10. Changing both inputs took 32,400 ns against 32,243 ns. The latter comparison shows how little margin remained once most arithmetic had to run.

### Phase 12. Count the cost of deciding

Let F count a full pass and S the scheduled gates, charging each gate one visit plus its operand count. Let H represent extra incremental work in the same units and B the setup premium over the full strategy. Summing the per-update differences yields the strict saving condition proved in [Adaptive.lean](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/proofs/incremental/Adaptive.lean).

> B + Σ H(i) < Σ (F(i) − S(i))

The partition makes the accounting explicit. The Rust estimate of one extra unit per scheduled gate plus one per update is a modeling choice. Forecast error, selection costs and occasional probes can all affect the policy. A dense pass can win even when skipping some gates is correct.

[Phase 12](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/adaptive-execution.md) also repaired sums by subtracting old terms and adding replacements. Sparse x updates fell from 7,728 to 2,139 ns, with a repeat speedup of 3.36×. An exploratory scheduler-only build took 7,953 ns against 7,798 ns. That single comparison weakens an explanation based entirely on scheduling. A factorial experiment would be needed to separate the two changes and their interaction.

The next target was multiplication. Repair by division introduces a question that subtraction avoids. What survives when the old factor is zero?

---

## 5. A zero changes the information problem

### Phase 13. Recovering a product

Both 0 × 3 and 0 × 5 have total zero. Replacing the first factor by 1 must return different answers. Any repair function receiving just the old total and the old and new values of the changed factor sees identical arguments. This counterexample rules out an entire family of implementations.

The [first product plan](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/incremental-products.md) scanned current factors, short-circuited a zero at the product gate and reused a cofactor for one changing position. A cofactor is the product of the remaining positions. If the old total is nonzero, exact division can recover it. Otherwise a miss requires reading the remaining factors. Child operations still run under the engine’s normal error and cancellation rules.

For k changed occurrences in a nonzero product of n factors, let D and M price a division and a multiplication, with H for tracking. Dividing out old factors and multiplying in replacements beats a fresh fold under the following condition.

> k(D + M) + H < (n − 1)M

With D = 2, M = 1 and H = 0, three changes among ten factors give a tie. The measured time rose from 6,090 to 6,347 ns. One changing factor fell from 6,136 to 1,335 ns. The tie gives no allowance for tracking and says nothing about how operand length affects division.

### What must an evaluator remember?

The engineer next asked for a stronger proof. The [extended classification](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/proofs/incremental/product-information.md) fixes independently writable rational positions and allows up to k indexed writes of new values, including no writes. The evaluator has no access to the original vector. Let Z be its set of zero positions, z its size and R the product of its nonzero entries.

| Initial condition | Distinctions required for all allowed writes |
|---|---|
| z > k | All such vectors share a state. A zero must survive. |
| z = k | Retain Z and R. Clearing zeros consumes every write. |
| z < k | Distinguish the full vector. A spare write can expose a factor. |

For example, (0, 2, 6) and (0, 3, 4) agree under every single write. Set the first and second entries to 1 and the results become 6 and 4. When registers supply true old values, the interface changes. A zero count and R suffice for arbitrary valid updates. That sufficiency still leaves a choice about when to maintain R.

---

## 6. Caching the stable part of a product

### Phase 14. A different way to spend the same information

RustLace already holds current operands in registers. It can update the zero count, remember which positions changed and postpone arithmetic while a zero survives. For a group of a positions, the product outside the group stays valid until an outside position changes. Such a change invalidates the cofactor even when the visible answer remains zero. The [group proof](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/proofs/incremental/GroupedProducts.lean) treats each affected occurrence separately.

Let B pay for setup, H for tracking per call and M for one multiplication. Over r nonzero and z zero answers, both strategies can short-circuit zeros. With a proper group, reuse wins under the model exactly when

> B + (r + z)H < r(n − 1 − a)M.

For ten factors and a recurring group of three, every nonzero hit saves six multiplications. Rust builds a cofactor only when 2a ≤ n − 1. This heuristic targets a reduction of at least half the multiplication count on reuse. It cannot predict how long the group will last.

| Stream | Hits | Zeros | P13 ns | P14 ns | Ratio | Repeat |
|---|---:|---:|---:|---:|---:|---:|
| one | 255 | 0 | 1445 | 1300 | 1.112× | 1.019× |
| two | 255 | 0 | 4016 | 1968 | 2.041× | 1.938× |
| tie | 255 | 0 | 6539 | 2609 | 2.506× | 2.375× |
| dense | 0 | 0 | 6938 | 6812 | 1.018× | 1.006× |
| fraction | 255 | 0 | 1860 | 1687 | 1.103× | 1.062× |
| zero-held | 0 | 256 | 892 | 949 | 0.94× | 1.023× |
| zero-cross | 127 | 128 | 1092 | 1038 | 1.052× | 1.113× |
| zeros | 63 | 192 | 2198 | 1332 | 1.65× | 1.761× |
| rotate | 0 | 0 | 3702 | 4085 | 0.906× | 1.053× |
| hidden | 127 | 128 | 3729 | 1552 | 2.403× | 2.64× |
| rare | 7 | 248 | 1120 | 944 | 1.186× | 1.151× |
| wave | 0 | 240 | 1322 | 1426 | 0.927× | 0.975× |
| pairs | 255 | 0 | 4505 | 2304 | 1.955× | 1.988× |

Table 3. All thirteen [product streams](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/grouped-products.md). Names omit the product- prefix. Hits and zero shortcuts cover 256 calls after initialization in a separate trace. Ratios compare Phase 13 with Phase 14 in two series. A ratio above one favors Phase 14.

---

## 7. What the experiment can establish

### A further analysis of the traces

Group the rows of Table 3 by whether a cached cofactor was ever reused. All nine streams with a hit improved in both series. Of the four with no hits, dense improved slightly twice, zero-held and rotate changed direction, and wave regressed twice. Wave changed nine positions over time with 240 zero shortcuts. Hidden changed the first position while the last alternated through zero. It recorded 127 hits and improved 2.40× and 2.64×.

This split is descriptive and was selected after observing the data. Hit counts depend on the algorithm. They cannot establish that forcing a hit would help. A more useful prospective test is to hold the zero frequency and number of changes per call fixed, then vary the number of calls before the group moves. For a stable group lasting L calls with nonzero fraction p, divide the inequality in Section 6 by L. The net saving per call before setup is g = p(n − 1 − a)M − H. For g > 0, break-even requires L > B / g for a strict win. For g ≤ 0, longer reuse alone cannot help. This is an algebraic prediction under fixed costs.

### Measurement and threats to validity

The final comparison used Linux x86-64, an AMD EPYC 9V74 pinned to logical CPU 8, Rust 1.100.1 release, thin LTO and one code generation unit. In each of two series the harness rotated revisions over nine runs and doubled batches to at least 15 ms. It compared 13 sampled signatures per case. A separate trace compared all 257 calls on each product stream with fresh graph evaluation. These checks cover specific executions. They leave the correspondence between Rust and the Lean model open.

Main performs successive substitutions on a tree. Phases 13 and 14 use compiled plans with admission and compilation outside the timed loop. On the three-position stream, main gives a 59.73× ratio while the adjacent revision gives 2.51×. Only the latter comparison holds the compiled interface fixed. The mixed Engine stream also took 15.7% and 7.5% longer. Its cause remains unresolved.

### A controlled follow-up

Randomly assign independent sessions on matched tasks to benchmark feedback alone, Lean cost reasoning with timings withheld until submission, or both with iterative feedback. Fix the starting code, model, time and compute budgets. Require every arm to record predicted wins and losses before evaluation. Use hidden workloads, identical correctness checks and repeated runs on the same hosts. Score failures as baseline fallbacks, report engineering time and compare paired log speedups and prediction errors across tasks. This would test the value of the workflow itself.

---

## 8. Related work and conclusions

### Incremental computation

Liu’s [Efficiency by Incrementalization](https://www3.cs.stonybrook.edu/~liu/papers/IncEff-HOSC00.pdf) (2000) describes deriving an update from prior results and inexpensive auxiliary information. Ley-Wild, Acar and Fluet’s [A Cost Semantics for Self-Adjusting Computation](https://home.ttic.edu/~pl/sa-sml/popl09.pdf) (POPL 2009) gives a formal account of change propagation using trace distance. Ahmad, Kennedy, Koch and Nikolic’s [DBToaster](https://arxiv.org/abs/1207.0137) (2012) chooses intermediate views for incremental maintenance and evaluates the resulting system. The cofactor decision shares the same economic question. How much maintenance can subsequent reuse repay?

### Machine-checked algorithm design

Lehre’s [Agentic Algorithm Design](https://arxiv.org/abs/2610.35595) (2026) uses Lean to filter agent proposals and prove expected runtime bounds without comparing candidate algorithms empirically. Tyurin, Pham, Khrulkov and Oseledets’ [LongTails](https://arxiv.org/abs/2611.13872) (2026) searches for improved oracle-complexity bounds. Both illustrate how a formal target can guide discovery. RustLace also asks whether native costs preserve the predicted ordering.

Firsov’s [Order Maintenance in Worst-Case Constant Time, Verified](https://arxiv.org/abs/2610.38616) (2026) connects Lean proofs to counted machine instructions and separately examines a native implementation. Shyamsunder’s [Formal Performance and Compile Time Guarantees for Compiler Optimization Heuristics](https://arxiv.org/abs/2608.20137) (2026) uses Rocq to verify improvement and convergence under an inlining cost model. These precedents make the narrower contribution of this case clear. We document the successive changes to an existing evaluator and the negative measurements that constrain their interpretation. The 2026 works are cited in their arXiv versions.

### Reproduction and conclusion

Use the [proof guide](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/proofs/incremental/README.md) with Lean 4.33.1 and the linked phase reports for their individual baselines. For Table 3, check out [Phase 14](https://github.com/jjackbauer/RustLace/tree/d09cd5c50740e4a07187743871801313f2a019d9) beside main at 4ddd4f5 in ../baseline and Phase 13 at 3a04c84 in ../phase13. From Phase 14 run the [benchmark driver](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/tools/bench-symbolic.py) as follows.

> taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase13

The strongest result of the session is a change in the engineering question. A zero makes the old product insufficient. Registers restore access to the missing information. The remaining decision is how long the unchanged factors will stay unchanged. That lifetime is measurable, and it is the next variable an adaptive policy should try to predict.
