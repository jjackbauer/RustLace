# Phase 14 · Reusing unchanged factors in products

Suppose a ten-factor product changes at positions 1, 2 and 3. A fresh
fold needs nine multiplications. Multiplying the other seven factors
once and retaining their product reduces each subsequent nonzero update
inside the group to three multiplications. If any factor is zero, its
position can change again before the next nonzero answer is needed.

[Phase 13](incremental-products.md) retained a cofactor for one position.
[The product evaluator](../lovelace-symbolics/src/cache/plan/product.rs)
now tracks a group of positions for each product of at least five factors.
The existing compiled-plan API enables it automatically.

## How the evaluator chooses

1. A full pass counts zero occurrences and discards the previous group.
   Incremental passes subtract one for each changed occurrence that was
   zero and add one for each new zero. Repeated register uses count
   separately. The earlier arithmetic gates still execute as required.
2. A positive count resolves the product immediately. The plan remembers
   the positions touched while the answer stays zero. The current values
   remain in registers. It does no arithmetic to maintain a hidden product.
3. If all changes are within a cached group, a nonzero answer needs only
   the cached cofactor times the group's current values. A change outside
   the group invalidates the cofactor even if the visible result stays
   zero. During a zero interval the group can grow to cover such writes.
4. On a miss, the plan builds a cofactor only when twice the group size
   is at most n − 1. This targets at least half the multiplications saved
   on reuse. For a nonzero old product and 3k < n − 1, where k counts
   changed occurrences, it divides out the old factors. Otherwise it
   partitions a fresh fold. Larger groups use a normal fold.

The [eight Lean results](../proofs/incremental/README.md#phase-14-grouped-product-reuse)
cover exact products, the zero-count update, safe division and the cost
of reuse. The choice of how large a group to retain is a heuristic.
The code scans the operands to find changes and keeps a membership flag
per occurrence. The existing 8,192-limb retention limit includes the
cofactor. An invalidated plan clears the count, membership and cofactor.

## Reproduction

From phase 14 use sibling checkouts of main (`4ddd4f5`) and phase 13
with the proof extension (`3a04c84`). The latter has the same Rust code
as `8fd777c`. Select an available CPU on your machine.

```sh
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase13
```

The [driver](../tools/cache-bench.rs) keeps all 40 earlier cases and
adds four ten-factor streams. Each product stream starts from the
expanded product of ten distinct symbols. Main applies successive
substitutions to the tree. Phases 13 and 14 use compiled plans with
admission and compilation outside the timed loop. The phase 13 comparison
isolates the new changes. Main also differs in its representation.

## Checking which path ran

In a separate trace, every result matched fresh graph evaluation on
13 streams of 257 calls each. The table counts the 256 calls following
initialization. A hit means `last_cofactor_hits()` recorded reuse of an
already available cofactor. A zero shortcut requires no multiplication
at that gate. Other calls can build a cofactor or execute a fresh fold.

| Stream | Change pattern | Hits | Zero shortcuts |
|---|---|---:|---:|
| product-one | First factor | 255 | 0 |
| product-two | First two factors | 255 | 0 |
| product-tie | First three factors | 255 | 0 |
| product-dense | All ten factors | 0 | 0 |
| product-fraction | One negative fraction | 255 | 0 |
| product-zero-held | First changes while last remains zero | 0 | 256 |
| product-zero-cross | One factor alternates zero and nonzero | 127 | 128 |
| product-zeros | First changes while last two cycle through zeros | 63 | 192 |
| product-rotate | Restore one factor and change the next | 0 | 0 |
| product-hidden | First changes while last alternates zero and nonzero | 127 | 128 |
| product-rare | First changes while last is nonzero every 32 calls | 7 | 248 |
| product-wave | Rotate across nine positions while last is nonzero every 16 calls | 0 | 240 |
| product-pairs | One integer and one negative fraction change | 255 | 0 |

## Timings

Two series each used nine rotating runs per revision on Linux x86-64,
AMD EPYC 9V74, CPU 8, Rust 1.100.1 release, thin LTO and one codegen unit.
Batches double until at least 15 ms elapse. Each case compares 13 sampled
signatures across revisions. Times are median nanoseconds per call.
Ratios divide baseline time by phase 14 time. The final column repeats the
phase 13 comparison in the second series. Small differences may be noise.

### Product workloads

| Case | Main ns | Phase 13 ns | Phase 14 ns | vs main | vs phase 13 | Repeat vs phase 13 |
|---|---:|---:|---:|---:|---:|---:|
| product-one | 162694 | 1445 | 1300 | 125.149× | 1.112× | 1.019× |
| product-two | 161554 | 4016 | 1968 | 82.09× | 2.041× | 1.938× |
| product-tie | 155831 | 6539 | 2609 | 59.728× | 2.506× | 2.375× |
| product-dense | 155460 | 6938 | 6812 | 22.821× | 1.018× | 1.006× |
| product-fraction | 163726 | 1860 | 1687 | 97.052× | 1.103× | 1.062× |
| product-zero-held | 155377 | 892 | 949 | 163.727× | 0.94× | 1.023× |
| product-zero-cross | 82659 | 1092 | 1038 | 79.633× | 1.052× | 1.113× |
| product-zeros | 162373 | 2198 | 1332 | 121.902× | 1.65× | 1.761× |
| product-rotate | 152549 | 3702 | 4085 | 37.344× | 0.906× | 1.053× |
| product-hidden | 147957 | 3729 | 1552 | 95.333× | 2.403× | 2.64× |
| product-rare | 145776 | 1120 | 944 | 154.424× | 1.186× | 1.151× |
| product-wave | 149102 | 1322 | 1426 | 104.56× | 0.927× | 0.975× |
| product-pairs | 162304 | 4505 | 2304 | 70.444× | 1.955× | 1.988× |

### Earlier workloads

| Case | Main ns | Phase 13 ns | Phase 14 ns | vs main | vs phase 13 | Repeat vs phase 13 |
|---|---:|---:|---:|---:|---:|---:|
| diff-expanded | 1600159 | 12103 | 11545 | 138.602× | 1.048× | 0.982× |
| diff-shared | 6477267 | 87409 | 83369 | 77.694× | 1.048× | 0.926× |
| subs-shared | 4570435 | 19285 | 18509 | 246.93× | 1.042× | 1.019× |
| changing-shared | 5385062 | 855129 | 813521 | 6.619× | 1.051× | 1.021× |
| evaluate-expanded | 534476 | 35660 | 34265 | 15.598× | 1.041× | 1.041× |
| evaluate-even | 304651 | 24321 | 23665 | 12.873× | 1.028× | 0.978× |
| evaluate-derivative | 19611 | 9135 | 8839 | 2.219× | 1.033× | 0.97× |
| second-derivative | 304323 | 16767 | 17094 | 17.803× | 0.981× | 1.025× |
| warm-diff | 98127 | 7461 | 7499 | 13.085× | 0.995× | 0.981× |
| warm-expand | 1158686 | 17286 | 16904 | 68.545× | 1.023× | 0.98× |
| shared-expansion | 4276099 | 49925 | 54504 | 78.455× | 0.916× | 1.013× |
| mixed-stream | 208737 | 108609 | 125628 | 1.662× | 0.865× | 0.93× |
| warm-subs | 22745 | 5884 | 5714 | 3.981× | 1.03× | 0.913× |
| warm-jacobian | 967624 | 86588 | 85965 | 11.256× | 1.007× | 1.08× |
| unrelated | 102846 | 7609 | 7644 | 13.454× | 0.995× | 1.016× |
| changing-replacement | 9866 | 8763 | 8261 | 1.194× | 1.061× | 1.004× |
| large-independent | 31593 | 23742 | 23120 | 1.366× | 1.027× | 1.034× |
| changing-input | 148946 | 115149 | 108376 | 1.374× | 1.062× | 0.951× |
| unique-diff | 12169 | 12205 | 11904 | 1.022× | 1.025× | 1.033× |
| cold-cse | 170345 | 174203 | 173248 | 0.983× | 1.006× | 1.042× |
| cold-expand-cse | 4333434 | 1699403 | 1885195 | 2.299× | 0.901× | 0.976× |
| warm-hessian | 161476 | 18061 | 18318 | 8.815× | 0.986× | 0.949× |
| cold-single | 92039 | 73306 | 77697 | 1.185× | 0.943× | 0.959× |
| numeric | 2013 | 1988 | 1916 | 1.051× | 1.038× | 0.989× |
| api-one | 140696 | 2281 | 2307 | 60.987× | 0.989× | 0.95× |
| api-both | 133819 | 32188 | 32084 | 4.171× | 1.003× | 0.957× |
| api-alternating | 154831 | 17263 | 16010 | 9.671× | 1.078× | 0.988× |
| api-blocks | 136018 | 18303 | 15934 | 8.536× | 1.149× | 1.032× |
| api-repeat | 142345 | 271 | 287 | 495.976× | 0.944× | 0.985× |
| api-short | 140068 | 32220 | 32747 | 4.277× | 0.984× | 0.994× |
| api-heavy-only | 135323 | 30309 | 31772 | 4.259× | 0.954× | 1.02× |

## Interpretation

The strongest repeatable improvements came from recurring groups of
positions. Three changing factors fell from 6.539 to 2.609 µs and from
6.304 to 2.654 µs. The alternating zero with a changing first factor
improved by 2.40× and 2.64×. Reusing the same two positions helped even
when one operand was fractional. Dense updates stayed close to phase 13.

When the changing positions spread across nine factors behind a zero,
product-wave took 7.9% and 2.6% longer. The extra tracking earned no
cofactor hits. The rotating case took 10.3% longer on the first series
and 5.0% less time on repeat. Among earlier Engine workloads,
mixed-stream took 15.7% and 7.5% longer. The measurements do not establish
a cause for those Engine differences. The sparse product gains apply to
the compiled API workloads measured here.
