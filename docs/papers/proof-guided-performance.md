# Proof-Guided Performance Engineering

## An iterative method for algorithmic optimization with AI, Lean and native benchmarks

[RustLace Papers](README.md) · Working paper 3 · 21 December 2026

### Abstract

On a 64-input stream, Phase 18 of RustLace cut the number of operand widths processed for arithmetic selection from 65,536 to 2,048. End-to-end time barely moved. Following the call back to the input interface exposed 4,096 name comparisons for every complete binding. Reusing a validated layout reduced that count to 64. The same stream ran 4.46× and 3.10× faster in two comparisons with Phase 18. When the caller supplied a single changed index on a steady stream, the gains reached 17.14× and 15.53×.

This retrospective traces nineteen phases of AI-assisted optimization in a Rust engine for exact and symbolic computation. Lean proofs identified information the evaluator could discard and costs it could avoid. Native measurements challenged the scope of those models. The most productive negative result redirected attention from arithmetic inside the graph to work performed before the graph ran.

### 1. The unit of study

The unit of analysis is a decision between two ways to compute the same result. For each decision we reconstruct the available information, the operations it permits us to omit, the costs that remain and an input on which the proposed improvement could fail. The [experimental snapshot](https://github.com/jjackbauer/RustLace/tree/7326ce5d2af0676f989cead835136f8f49e96e91) ends at Phase 19. Tables 1–6 draw on archived comparisons. Figure 1 adds a controlled rerun of Phases 11–19 for this paper.

The engineer set the sequence of questions, requested comparisons with prior versions and challenged the grounds for proposed optimizations. The AI assistant helped formulate conjectures, develop Lean proofs, implement Rust changes and interpret measurements. The early phases explored several designs. After graph execution, the engineer explicitly asked which recommendations had proofs. Subsequent requests paired a break-even argument with a native implementation and a comparison against the preceding phase.

We reconstruct the sequence from the engineer’s requests, revision history, proof modules and benchmark reports. Several commits contain proofs and code together. The record establishes the questions asked and the designs tested, but cannot date each insight within a commit. It leaves open whether the same engineer could have found them as quickly without Lean. Section 17 proposes an experiment to measure that effect.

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

> **[Figure 1](#15-speedup-by-optimization-phase) · Controlled rerun**
> The sparse sum improved, but the two 64-factor products still took 0.9% longer on Steady and 2.4% longer on Drift than in Phase 11. The first step up in the graph comes one phase later, when the evaluator can repair a product directly.

![Median microseconds per named call for phases 11 through 12. Steady 52.16, 52.61. Drift 87.24, 89.36.](phase-11-12.png)

---

## 5. A zero changes the information problem

### Phase 13. Recovering a product

Both 0 × 3 and 0 × 5 have total zero. Replacing the first factor by 1 must return different answers. Any repair function receiving just the old total and the old and new values of the changed factor sees identical arguments. This counterexample rules out an entire family of implementations.

The [first product plan](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/docs/incremental-products.md) scanned current factors, short-circuited a zero at the product gate and reused a cofactor for one changing position. A cofactor is the product of the remaining positions. If the old total is nonzero, exact division can recover it. Otherwise a miss requires reading the remaining factors. Child operations still run under the engine’s normal error and cancellation rules.

For k changed occurrences in a nonzero product of n factors, let D and M price a division and a multiplication, with H for tracking. Dividing out old factors and multiplying in replacements beats a fresh fold under the following condition.

> k(D + M) + H < (n − 1)M

With D = 2, M = 1 and H = 0, three changes among ten factors give a tie. The measured time rose from 6,090 to 6,347 ns. One changing factor fell from 6,136 to 1,335 ns. The tie gives no allowance for tracking and says nothing about how operand length affects division.

### What must an evaluator remember?

The engineer next asked for a stronger proof. This step left the Rust code unchanged. The [extended classification](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/proofs/incremental/product-information.md) fixes independently writable rational positions and allows up to k indexed writes of new values, including no writes. The evaluator has no access to the original vector. Let Z be its set of zero positions, z its size and R the product of its nonzero entries.

| Initial condition | Distinctions required for all allowed writes |
|---|---|
| z > k | All such vectors share a state. A zero must survive. |
| z = k | Retain Z and R. Clearing zeros consumes every write. |
| z < k | Distinguish the full vector. A spare write can expose a factor. |

For example, (0, 2, 6) and (0, 3, 4) agree under every single write. Set the first and second entries to 1 and the results become 6 and 4. When registers supply true old values, the interface changes. A zero count and R suffice for arbitrary valid updates. That sufficiency still leaves a choice about when to maintain R.

> **[Figure 1](#15-speedup-by-optimization-phase) · Controlled rerun**
> From Phase 12 to 13, median time fell by 72% on Steady and 81% on Drift. Both streams changed one factor per call and neither supplied a zero. The gain shows the value of product repair on nonzero inputs. The zero cases matter for correctness even though these timings never exercise them.

![Median microseconds per named call for phases 12 through 13. Steady 52.61, 14.81. Drift 89.36, 17.01.](phase-12-13.png)

---

## 6. Caching the stable part of a product

### Phase 14. Can the stronger theorem make the evaluator faster?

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

## 7. When reuse stops working

### A further analysis of the traces

Group the rows of Table 3 by whether a cached cofactor was ever reused. All nine streams with a hit improved in both series. Of the four with no hits, dense improved slightly twice, zero-held and rotate changed direction, and wave regressed twice. Wave changed nine positions over time with 240 zero shortcuts. Hidden changed the first position while the last alternated through zero. It recorded 127 hits and improved 2.40× and 2.64×.

This split is descriptive and was selected after observing the data. Hit counts depend on the algorithm. They cannot establish that forcing a hit would help. A more useful prospective test is to hold the zero frequency and number of changes per call fixed, then vary the number of calls before the group moves. For a stable group lasting L calls with nonzero fraction p, divide the inequality in Section 6 by L. The net saving per call before setup is g = p(n − 1 − a)M − H. For g > 0, break-even requires L > B / g for a strict win. For g ≤ 0, longer reuse alone cannot help. This is an algebraic prediction under fixed costs.

### Measurement and threats to validity

The Phase 14 comparison used Linux x86-64, an AMD EPYC 9V74 pinned to logical CPU 8, Rust 1.100.1 release, thin LTO and one code generation unit. In each of two series the harness rotated revisions over nine runs and doubled batches to at least 15 ms. It compared 13 sampled signatures per case. A separate trace compared all 257 calls on each product stream with fresh graph evaluation. These checks cover specific executions. They leave the correspondence between Rust and the Lean model open.

Main performs successive substitutions on a tree. Phases 13 and 14 use compiled plans with admission and compilation outside the timed loop. On the three-position stream, main gives a 59.73× ratio while the adjacent revision gives 2.51×. Only the latter comparison holds the compiled interface fixed. The mixed Engine stream also took 15.7% and 7.5% longer. Its cause remains unresolved.

### From a fixed group to a moving one

The request for Phase 15 asked for a proof of when adaptive grouping and cofactor caching pay, followed by implementation and comparisons with main and Phase 14. Rotation suggested two distinct explanations for a miss. The active positions might have moved permanently, or a previously useful pattern might return. Those cases justify different investments in stored state.

> **[Figure 1](#15-speedup-by-optimization-phase) · Controlled rerun**
> From Phase 13 to 14, Steady saved 0.83 µs per call and Drift saved 1.07 µs. Drift moves the write every time, so a repeated position cannot explain both gains. The timing alone cannot tell us how much credit to give the cofactor cache.

![Median microseconds per named call for phases 13 through 14. Steady 14.81, 13.98. Drift 17.01, 15.94.](phase-13-14.png)

---

## 8. Phase 15. Which past work is still valid?

### A limit on fixed groups

The [coverage theorem](https://github.com/jjackbauer/RustLace/blob/b461602fa30d11607ee52e36ff4ee74b9eeadef9/proofs/incremental/AdaptiveGroups.lean) asks when one outside product can stay fixed for every sequence of independently allowed writes. The active group must include every writable position. To see necessity, start with all ones and set an uncovered position to zero. The saved outside product is now wrong. Sufficiency follows from the stability result in Phase 14. This lower bound applies to a policy that fixes one cofactor. Correlated writes or a policy that revalidates old states change the problem.

### Three choices in the Rust evaluator

The [adaptive plan](https://github.com/jjackbauer/RustLace/blob/b461602fa30d11607ee52e36ff4ee74b9eeadef9/docs/adaptive-groups.md) can shrink a group after two visits to the same strict subset. Moving factors into the cofactor consumes the multiplications saved on that first narrow evaluation. Later repetitions can repay tracking. Conversely, after eligible misses on A, B, A the plan can widen to the union if the estimated saving over five calls warrants it. The forecast assumes two further cycles.

A third choice restores an older cofactor. A recurring set of positions is insufficient evidence because the values elsewhere may have drifted. Rust compares the ordered outside values exactly before restoring a snapshot. Equal outside values suffice even though different values could give an equal product. The implementation permits up to 16 snapshots per product within a shared payload budget.

### What the proof predicts

Write B for arithmetic on a miss, aM for arithmetic on a hit, V for validation, H for extra work per miss and S for setup. For p hits and q misses, the fixed-cost model requires

> S + qH < p(B − aM − V).

With a positive per-hit margin, dividing the left side by that margin and rounding down gives the largest insufficient hit count. One additional hit suffices. Neither the number of future hits nor the cost of comparing exact rationals follows from the theorem.

The [untimed traces](https://github.com/jjackbauer/RustLace/blob/b461602fa30d11607ee52e36ff4ee74b9eeadef9/docs/adaptive-groups.md) exposed the difference. Overlapping and disjoint pairs each recorded 1,021 cofactor hits in 1,024 updates and one regroup. Disjoint pairs improved by 1.28× and 1.44×. Overlapping pairs took 4–8% longer. Matching hit counts concealed different work inside a hit.

---

## 9. Phase 16. How much exploration is safe?

### A failed prediction becomes a new question

Rotation restored 1,004 saved cofactors in Phase 15. Drift restored none. In both streams the changing position moved, but only rotation restored the previous value. Drift took 7–13% longer than Phase 14. This suggested bounding how often the evaluator pays for an opportunity that never yields a restoration.

The [bounded policy](https://github.com/jjackbauer/RustLace/blob/3dd7d81e11580c455d408f4a64f60e9920a1dd1b/docs/bounded-policy.md) allows 32 probes per product. A validated restoration preserves the allowance. Every other probe spends one, including useful widening or admission. A stale snapshot exhausts it immediately. Exhaustion frees history and skips 480 eligible opportunities before retrying. Ordinary covered hits and zero shortcuts do not advance this clock. A workload that becomes favorable just after exhaustion can therefore wait a long time for the next trial.

### What is guaranteed for every prefix?

In the [Lean model](https://github.com/jjackbauer/RustLace/blob/3dd7d81e11580c455d408f4a64f60e9920a1dd1b/proofs/incremental/BoundedPolicy.lean), U counts probes without a restoration, F counts skipped opportunities and R counts validated restorations. The proof starts with 480 reserve units, charges 15 per nonrestoring probe and credits one per skip. Restorations leave the reserve unchanged. Nonnegative remaining reserve gives 15U ≤ 480 + F. Adding U on both sides and dividing by 16 yields the tight integer bound

> U ≤ 30 + floor((U + F) / 16).

The burst matters. All of the first 32 probes can miss. In a separate Rust regression test, 1,024 updates produced 63 probes and 961 skips. The bound permits 94 probes on that trace length. Another test checked every prefix through 2,048 opportunities with repeated cache resets.

### What would make the bound profitable?

Let N = U + F + R. Suppose each opportunity costs at most G in routing, each nonrestoring probe costs at most P extra and each restoration saves at least D net of its lookup. A sufficient condition for a strict gain over the modeled baseline is

> D R > G N + P (30 + floor((U + F) / 16)).

On drift, R is zero. The inequality cannot certify a gain. The theorem limits exposure to one cost. Whether the new selector beats Phase 15 is a separate empirical question.

> **[Figure 1](#15-speedup-by-optimization-phase) · Controlled rerun**
> Across Phases 14 to 16, median time fell 4.0% on Steady and 1.4% on Drift. The last step alone saved 304 ns on Steady but cost 24 ns on Drift. A cumulative gain can hide a small reversal when the changing position moves.

![Median microseconds per named call for phases 14 through 16. Steady 13.98, 13.73, 13.42. Drift 15.94, 15.70, 15.72.](phase-14-16.png)

---

## 10. Two tests of adaptation

| Product stream | 15 vs 14 A | 15 vs 14 B | 16 vs 15 A | 16 vs 15 B |
|---|---:|---:|---:|---:|
| one | 0.768 | 1.012 | 0.977 | 0.979 |
| two | 0.716 | 0.998 | 0.938 | 1.014 |
| tie | 0.902 | 1.040 | 0.962 | 1.004 |
| dense | 0.999 | 0.970 | 0.953 | 1.046 |
| fraction | 0.775 | 0.850 | 0.992 | 1.113 |
| zero-held | 1.101 | 0.879 | 1.054 | 0.987 |
| zero-cross | 1.194 | 0.891 | 0.980 | 1.199 |
| zeros | 0.776 | 0.939 | 0.857 | 1.086 |
| rotate | 1.496 | 1.539 | 0.968 | 1.330 |
| hidden | 1.052 | 0.877 | 0.990 | 1.219 |
| rare | 0.973 | 0.843 | 0.955 | 0.967 |
| wave | 0.968 | 1.063 | 0.799 | 0.790 |
| pairs | 0.967 | 0.979 | 0.807 | 1.091 |
| overlap | 0.922 | 0.963 | 0.767 | 1.094 |
| disjoint | 1.281 | 1.438 | 0.763 | 0.991 |
| shrink | 2.102 | 2.197 | 0.922 | 1.088 |
| drift | 0.887 | 0.933 | 0.932 | 0.947 |
| Median | 0.968 | 0.970 | 0.953 | 1.046 |

Table 4. Baseline median time divided by new median time for all 17 product streams in the [Phase 15](https://github.com/jjackbauer/RustLace/blob/b461602fa30d11607ee52e36ff4ee74b9eeadef9/docs/adaptive-groups.md) and [Phase 16](https://github.com/jjackbauer/RustLace/blob/3dd7d81e11580c455d408f4a64f60e9920a1dd1b/docs/bounded-policy.md) reports. A and B are separate series within each report. Values above one favor the new revision. Each pair used its own baseline measurements.

### Where the policy lost time

Only shrink, rotate and disjoint improved twice in Phase 15. Shrink went from four changing positions to one between periodic bursts. It gained 2.10× and 2.20×. Fraction took 18–29% longer. Across all 48 cases the two median ratios were 0.908 and 0.970. These medians give equal weight to every case.

No product improved twice against Phase 15 in the next experiment. Drift took 7.2% and 5.6% longer, and wave took 25% and 27% longer. Across all 48 cases the medians were 0.936 and 1.022. The measured advantage over main includes earlier changes to compiled execution. The evidence does not support enabling the Phase 16 policy by default.

Each series rotated nine runs per revision for Phase 15 and twelve for Phase 16 on the setup in Section 7. Each revision’s separate validation trace matched fresh evaluation on all 17,425 calls. Some Phase 16 jobs shared the host. The selector, singleton fast path and restriction of split products to disjoint masks changed together. These observations leave the cause of the slowdowns unresolved.

---

## 11. Phase 17. How expensive is one operation?

### The size of the numbers matters

Phase 16 limited the number of unsuccessful probes. It left open the cost of the arithmetic each probe might save. Consider a product whose previous value is nonzero. To recover the unchanged part, the evaluator can divide out the old values of the changed factors or multiply the retained factors together. Both routes then multiply in the new values. How should the evaluator price the two routes?

The [limb model](https://github.com/jjackbauer/RustLace/blob/8b09e1c00d78e434d8412b77612b497a379c76da/proofs/incremental/LimbCosts.lean) measures a rational by the number of 64-bit words in its numerator magnitude and denominator together. Charge a multiplication the product of the two input widths. Let the estimated running width grow by addition. For a starting width D and successive widths X, the resulting score has a useful closed form.

> sweep(D, X) = D S(X) + P(X)

Here S sums the widths and P sums their products over all unordered pairs of distinct positions. Cancellation can shrink the intermediates. Lean bounds the sum of actual width products under this growth assumption. Comparing two upper bounds alone cannot establish which computation finishes first.

### A failed prediction changes the price

The pilot charged twice the width score for division. On the moving 1,024 case it replaced two divisions with seven multiplications. The ratios against Phase 16 were 0.513 and 0.858. Several small calls could cost more than the model allowed. We added a fixed charge C per weighted call and chose C = 256 after observing the pilot.

For removed widths R and retained widths K, dividing wins in the revised model when the following inequality holds. F is the margin required to change a previous decision. The first retained value is copied, leaving one fewer multiplication.

> 2 [D S(R) + P(R) + C |R|] + F < P(K) + C (|K| − 1)

With D = 18, removed widths 18 and 2 and eight retained widths of 2, the scores change from 792 versus 112 to 1,816 versus 1,904. The revised rule keeps division. Lean verifies the reversal. The calibration remains empirical.

### What survived measurement?

In the [57-case comparison](https://github.com/jjackbauer/RustLace/blob/8b09e1c00d78e434d8412b77612b497a379c76da/docs/limb-costs.md), moving the factor (2^8192 + 1) favored rebuilding by 1.65× and 2.19×. Keeping five large factors fixed in the retained-256 case favored division by 1.29× and 1.16×. Across all cases the median ratios were 0.990 and 1.026. The new rule still scanned the operands to decide which work to avoid.

---

## 12. Phase 18. A cheaper decision, a flat result

### Maintaining the evidence for a choice

The phase 17 score suggested its own optimization. If A and B are disjoint sets of positions, the pairs crossing the partition contribute exactly S(A) S(B).

> P(A ∪ B) = P(A) + P(B) + S(A) S(B)

The evaluator can remove the old changed positions from the total, recover the retained score and add the new positions. Two sums alone miss a detail. Phase 17 also checks whether any operand reaches eight limbs. Widths (2, 6, 7) and (3, 4, 8) have equal sums and equal pair scores, yet only the second reaches eight. The [Lean counterexample](https://github.com/jjackbauer/RustLace/blob/465561891a697e0604520480b8b7cdda7d88a058/proofs/incremental/IncrementalCosts.lean) extends these triples to ten positions where the decisions differ. A count of wide operands preserves the distinction.

For products of 5 through 64 factors, the [implementation](https://github.com/jjackbauer/RustLace/blob/465561891a697e0604520480b8b7cdda7d88a058/lovelace-symbolics/src/cache/plan/product.rs) records each changed position in a mask as the graph schedules work. With k changed occurrences it updates the three statistics in O(k) and chooses a route in O(1). The proof assumes accurate notifications. The Rust tests check the mask against a full scan. Both revisions agreed with fresh evaluation on 29,725 calls each.

### The counterexample was in the timing

Each trace below changes one of 64 inputs per step. Drift moves the write across positions. Steady keeps writing to one position. Count the widths consumed by the selector or its maintained statistics over 1,024 updates, excluding initialization.

| Stream | Widths in 17 | Widths in 18 | 18 vs 17 A | 18 vs 17 B |
|---|---:|---:|---:|---:|
| Drift 64 | 65,536 | 2,048 | 1.018 | 0.997 |
| Steady 64 | 64 | 2,048 | 0.863 | 0.912 |

Table 5. [Phase 18 traces and paired timings](https://github.com/jjackbauer/RustLace/blob/465561891a697e0604520480b8b7cdda7d88a058/docs/incremental-costs.md). Ratios above one favor Phase 18. The counts follow from the trace and the algorithm. They measure only widths processed for this decision.

Drift needed 1,024 decisions. The 32-fold reduction in widths bought a 1.8% timing improvement in A and a 0.3% loss in B. Steady needed just one decision followed by 1,023 hits. Eager maintenance increased the count 32-fold and time rose 16% and 10%. Only three of 29 product cases improved in both series.

The steady result made sense under the maintenance model. Drift posed a different question. What did every call still do before the product evaluator learned that only one input had changed?

> **[Figure 1](#15-speedup-by-optimization-phase) · Controlled rerun**
> Unlike Table 5, the rerun favors Phase 18 over 17 on both streams. Phase 17 took 8.0% longer on Steady and 9.2% longer on Drift than Phase 16. Phase 18 recovered most of that loss, leaving both within 1.1% of Phase 16. The choice of baseline changes the interpretation from progress to recovery.

![Median microseconds per named call for phases 16 through 18. Steady 13.42, 14.50, 13.56. Drift 15.72, 17.17, 15.77.](phase-16-18.png)

---

## 13. Phase 19. Finding the quadratic cost

### Follow the call back to its inputs

The [Phase 18 report](https://github.com/jjackbauer/RustLace/blob/465561891a697e0604520480b8b7cdda7d88a058/docs/incremental-costs.md) flagged two loops outside the product code. Before executing the graph, the plan [checked each name against earlier names](https://github.com/jjackbauer/RustLace/blob/465561891a697e0604520480b8b7cdda7d88a058/lovelace-symbolics/src/cache/plan.rs#L225). It then [searched the supplied vector from the beginning](https://github.com/jjackbauer/RustLace/blob/465561891a697e0604520480b8b7cdda7d88a058/lovelace-symbolics/src/cache/plan.rs#L339) for every required input. Both loops ran even when a single position changed. This observation redirected the next experiment from product arithmetic to input binding.

For a complete permutation of n distinct inputs, validation compares every unordered pair once. The successful searches visit positions 1 through n in some order. Reordering the caller’s vector cannot change their sum.

> n(n − 1) / 2 + n(n + 1) / 2 = n²

At n = 64 that is 2,016 duplicate checks and 2,080 search comparisons. The [Lean proof](https://github.com/jjackbauer/RustLace/blob/7326ce5d2af0676f989cead835136f8f49e96e91/proofs/incremental/Bindings.lean) counts name comparisons. It assigns no time to comparing bytes. The count gave a testable hypothesis without requiring a cycle estimate.

### Three contracts for the same result

The [named API](https://github.com/jjackbauer/RustLace/blob/7326ce5d2af0676f989cead835136f8f49e96e91/lovelace-symbolics/src/cache/plan/bindings.rs) remembers where each required input appeared. On the next complete call, checking the name at each remembered position validates the permutation in 64 comparisons. A different order rebuilds the mapping. Extra names need a separate uniqueness check because a required-position check would miss duplicate extras.

An ordered vector in plan order removes name checks but still supplies every value. A sparse call instead supplies assignments to plan-local indices. The first complete evaluation establishes a baseline. A failed update or discarded state requires another complete evaluation.

Lean characterizes equality of the reconstructed input state. Every written value must match its target, and every omitted value must be unchanged. A changed factor hidden behind a zero explains why equality of today’s answer is too weak. When that zero clears, an omitted write can become visible. Combining reconstruction with the earlier propagation theorem gives equality with full execution under its scheduling and cache assumptions.

### When can sparse input pay?

For t calls with K assignments, setup I, complete binding cost B, fixed sparse cost H and cost U per assignment, the strict condition after canceling common work is

> I + K U < t (B − H).

If the producer must compare two complete vectors to discover the changes, that work belongs on the left. The sparse benchmark gives the producer the changed index directly.

---

## 14. What became faster?

### First hold the interface fixed

The strongest test of the binding hypothesis uses the original named API. On Steady 64 the caller still supplied all names and values. In series A, median time fell from 15.591 to 2.241 µs. In B it fell from 15.237 to 2.169 µs. Drift 64, the case that prompted the investigation, improved 4.46× and 3.10× with the same interface.

| Workload | P18 ns A | P19 ns A | Ratio A | Ratio B |
|---|---:|---:|---:|---:|
| Drift 64, named | 20,937 | 4,700 | 4.455 | 3.099 |
| Steady 64, named | 15,591 | 2,241 | 6.957 | 7.025 |
| Reverse 64, named | 17,323 | 2,291 | 7.561 | 6.664 |
| Ordered 10 | 2,064 | 1,320 | 1.564 | 1.530 |
| Ordered 32 | 4,689 | 2,004 | 2.340 | 3.533 |
| Ordered 64 | 17,333 | 2,017 | 8.593 | 8.001 |
| Sparse 10 | 1,997 | 1,369 | 1.459 | 1.577 |
| Sparse 32 | 4,760 | 989 | 4.813 | 5.122 |
| Sparse 64 | 17,622 | 1,028 | 17.142 | 15.534 |
| Dense 64 | 78,290 | 48,261 | 1.622 | 1.219 |

Table 6. [Paired medians](https://github.com/jjackbauer/RustLace/blob/7326ce5d2af0676f989cead835136f8f49e96e91/docs/compiled-bindings.md) for the two original 64-input streams and all eight added cases. Each row has its own Phase 18 named baseline. Ordered and sparse rows change one value. Dense submits all 64 assignments. The reverse row repeats a fixed reversed order. Setup is outside the timed loop.

### What does the new contract buy?

Within Phase 19, supplying one index instead of a full ordered vector roughly halved latency at 64 inputs. Against Phase 18’s named path the same sparse workload gained 17.14× and 15.53×. Including compilation of a plan from an existing graph and its initial binding, a [separate experiment](https://github.com/jjackbauer/RustLace/blob/7326ce5d2af0676f989cead835136f8f49e96e91/tools/binding-stream.rs) measured 2.04× over four calls and 4.93× over 32. A single call at ten inputs was slower.

Across the original 60 cases, median ratios were 1.147 and 1.019. The short API case took 19% and 9% longer. Expanded differentiation took 11% and 12% longer. Each input path matched fresh evaluation on 37,925 calls. The results support a binding bottleneck on wide streams. They leave its exact share of total time and the causes of individual regressions open.

> **[Figure 1](#15-speedup-by-optimization-phase) · Controlled rerun**
> Phase 19 saved almost the same time per named call on Steady (11.56 µs) and Drift (11.73 µs). Drift still took about twice as long afterward, which explains its smaller speedup. The similar savings fit the hypothesis of a shared input cost. They do not isolate the time spent binding names.

![Median microseconds per named call for phases 18 through 19. Steady 13.56, 2.00. Drift 15.77, 4.04.](phase-18-19.png)

---

## 15. Speedup by optimization phase

The earlier tables compare adjacent revisions, sometimes on different workloads. To put the iterations on one scale, we reran the same two products at every phase that offered the compiled plan interface. We kept the complete named call even at Phase 19. This design excludes the extra benefit of a producer that already knows the changed index.

![Speedup by phase relative to Phase 11. At Phase 19, Steady reaches 26.1× and Drift reaches 21.6×.](iteration-speedup.png)

Figure 1. For each workload, divide the Phase 11 median by the median at the indicated phase. Each median pools 18 runs. Steady changes the first factor. Drift changes one fractional factor at a time, moving through all 64 positions. Both axes are linear. [Run data](iteration-results.csv) and [Rust driver](iteration-bench.rs).

### Two visible changes

Phase 13 introduced incremental products. Speedups rose to 3.52× on Steady and 5.13× on Drift. From Phase 13 through Phase 18 they stayed within 3.52–3.89× and 5.08–5.56× respectively. The flat stretch is consistent with the concern raised by Table 5. This later rerun was unavailable when the binding loops were identified.

From Phase 18 to Phase 19 the Steady median fell from 13.56 to 2.00 µs and the Drift median from 15.77 to 4.04 µs. Those adjacent gains of 6.80× and 3.90× agree in direction with Table 6. The larger endpoint labels measure the gain over the original Phase 11 plan.

### Conditions of this rerun

Each process compiled plans outside timing, checked 128 warm-up inputs per stream against fresh graph evaluation and timed 4,096 further calls. Two sets of nine rounds rotated the phase order in opposite directions on CPU 8. The driver always ran Steady first. These are two selected workloads. The chart cannot establish a trend across the whole suite or isolate the contribution of any one code change.

---

## 16. Related work and the scope of the claim

### The closest precedent

Ye, Ghai, Qin, Song and Kong’s [Agentic Verified Optimization of Real-World Software](https://arxiv.org/abs/2610.30188) (2026) combines AI agents, Lean proofs and measured speedups. The agents found faster proved rewrites for 156 of 189 reference programs. Across 17 migrated applications, 92 proved rewrites sped up 47 of 51 scenarios. The proof relates an optimized function to its Lean implementation. Differential tests connect migrated programs to the original code.

This precedent rules out a broad priority claim for combining those instruments. RustLace asks a narrower question. How can a theorem about the state an evaluator must preserve or the costs it can avoid change the design of the next Rust experiment? Our proofs concern mathematical models. Tests and traces provide the evidence for the corresponding Rust paths. We have no end-to-end equivalence proof for those paths.

Fang et al.’s [LLM-VeriOpt](https://samainsworth.github.io/LLM-VeriOpt-CGO2026.pdf) (CGO 2026) uses Alive2 verification feedback to train a model for compiler optimization. In this case study the engineer revised the next question during one development session. We did not train a model.

### Incremental computation

Liu’s [Efficiency by Incrementalization](https://www3.cs.stonybrook.edu/~liu/papers/IncEff-HOSC00.pdf) (2000) describes deriving an update from prior results and inexpensive auxiliary information. Ley-Wild, Acar and Fluet’s [A Cost Semantics for Self-Adjusting Computation](https://home.ttic.edu/~pl/sa-sml/popl09.pdf) (POPL 2009) gives a formal account of change propagation using trace distance. Ahmad, Kennedy, Koch and Nikolic’s [DBToaster](https://arxiv.org/abs/1207.0137) (2012) chooses intermediate views for incremental maintenance and evaluates the resulting system. Kara et al.’s [F-IVM](https://link.springer.com/article/10.1007/s00778-023-00817-w) (2024) exploits factorization to maintain aggregates under updates. The cofactor decision shares the same economic question. How much maintenance can subsequent reuse repay?

### Machine-checked algorithm design

Lehre’s [Agentic Algorithm Design](https://arxiv.org/abs/2610.35595) (2026) uses Lean to filter agent proposals and prove expected runtime bounds without comparing candidate algorithms empirically. Tyurin, Pham, Khrulkov and Oseledets’ [LongTails](https://arxiv.org/abs/2611.13872) (2026) searches for improved oracle-complexity bounds. Both illustrate how a formal target can guide discovery. RustLace also asks whether native costs preserve the predicted ordering.

Firsov’s [Order Maintenance in Worst-Case Constant Time, Verified](https://arxiv.org/abs/2610.38616) (2026) connects Lean proofs to counted machine instructions and separately examines a native implementation. Shyamsunder’s [Formal Performance and Compile Time Guarantees for Compiler Optimization Heuristics](https://arxiv.org/abs/2608.20137) (2026) uses Rocq to verify improvement and convergence under an inlining cost model. The 2026 studies linked via arXiv are cited as preprints.

---

## 17. What the session establishes

### Evidence for discovery

Two questions changed the direction of the work. First the engineer asked what justified the graph optimizations. The resulting models ruled out interaction width alone as a predictor and distinguished a write supplying only a new value from one backed by registers containing old values. Those registers allowed the Rust evaluator to defer arithmetic through zeros.

Later, the discrepancy in Table 5 led us to inspect the binding loops. Code inspection identified the candidate bottleneck. Lean established the comparison count and the conditions for bypassing complete binding. Table 6 tested the prediction with the existing interface before changing what the caller supplied. This sequence is evidence of discovery within one session. It cannot establish how quickly an engineer would have reached the same design without Lean.

### A test of the stronger claim

Assign independent sessions on matched tasks to four groups. All receive the same benchmark feedback. The first uses ordinary AI-assisted engineering, the second adds explicit informal cost derivations, the third requires Lean correctness proofs, and the fourth requires both correctness and profitability proofs. Fix starting code, model, time and compute budgets. Record predictions before implementation and keep evaluation workloads hidden. Compare paired log speedups, regressions, prediction error and engineering time, treating failed submissions as baseline fallbacks. Comparing the second and fourth groups would test whether mechanization adds value beyond writing down the mathematics.

### Reproduction

The [proof guide](https://github.com/jjackbauer/RustLace/blob/7326ce5d2af0676f989cead835136f8f49e96e91/proofs/incremental/README.md) gives Lean 4.33.1 commands. Use main at 4ddd4f5 in ../baseline. For Table 3, run the [Phase 14 driver](https://github.com/jjackbauer/RustLace/blob/d09cd5c50740e4a07187743871801313f2a019d9/tools/bench-symbolic.py) with Phase 13 at 3a04c84 in ../phase13. In each subsequent checkout use its own driver and a sibling worktree of the preceding phase.

> taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase13

For Table 4, Phase 15 (b461602) takes ../phase14 (d09cd5c). Phase 16 (3dd7d81) takes both ../phase14 and ../phase15. For Sections 11–14 use Phase 17 (8b09e1c), Phase 18 (4655618) and [Phase 19](https://github.com/jjackbauer/RustLace/blob/7326ce5d2af0676f989cead835136f8f49e96e91/tools/bench-symbolic.py) (7326ce5), replacing ../phase13 with ../phase16, ../phase17 and ../phase18 respectively.

Phases 17–19 used the two-series protocol in Section 7 with nine rotating runs per revision. The separate short streams used CPU 5 and nine alternating runs per revision. Shared host load, code layout and workload selection limit generalization. The linked phase reports give the measurements for each workload. The ratios in different experiments should not be multiplied.
