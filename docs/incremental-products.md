# Phase 13 · Incremental products with zero factors

A compiled exact polynomial can reuse a long product when a few of its
factors change. [EvaluationPlan](../lovelace-symbolics/src/cache/plan.rs)
selects the [product update](../lovelace-symbolics/src/cache/plan/product.rs)
for multiplication nodes with at least five operands. Smaller products
keep the ordinary fold. The public evaluation API and the exact rational
kernel are unchanged.

## Execution

1. Inspect the current factor values and count changed occurrences. If
   any factor is zero, return zero immediately after this scan. All input
   gates still follow normal evaluation and cancellation rules. A zero
   cannot hide an unsupported power or a failed child.
2. When only one occurrence changes, reuse the product of the other
   factors, called the cofactor. A valid cofactor gives the answer with
   one multiplication. On a miss with a nonzero old total, divide the
   total by the old factor to obtain the cofactor.
3. After the last zero disappears, an available cofactor works normally.
   On a miss, calculate the remaining product from current factors and
   multiply by the replacement. A recovery pass cannot trigger the
   [phase 12 scheduler](adaptive-execution.md) to train a dense prediction.
4. For multiple changes and a nonzero old total, use exact division and
   multiplication once per changed occurrence if 3k < n − 1. Here k
   counts changed occurrences and n counts all operands. A repeated
   reference counts each time. Ties, dense changes and recovery without
   a usable old total take a fresh fold. Full passes also fold from
   scratch unless a zero resolves the product.

A product caches at most one cofactor. Any change outside its excluded
position invalidates it, even if the total is still zero. A full sweep
discards the cofactor. The combined register and cofactor payload shares
the 8,192-limb retention limit. Failed updates discard partially written
state. Old operand values live only for the current update. Scanning and
temporary values cost time and memory even when fewer multiplications run.

The [17 Lean results](../proofs/incremental/README.md#phase-13-products)
give the algebraic justification and weighted cost conditions. Counting
one division as two multiplications is a heuristic. The proof covers
exact algebra and a cost model. It does not verify the Rust code or
predict machine timings.

The [information theorem](../proofs/incremental/product-information.md)
explains why access to previous register values changes the amount of
state an exact evaluator must retain.

## Validation and reproduction

Run the following from phase 13 with sibling worktrees at main
(`4ddd4f5`) and phase 12 (`5f8f1b2`). Select an available CPU on your host.

```sh
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase12
```

The [driver](../tools/cache-bench.rs) keeps the 31 phase 12 cases and
adds nine direct API workloads on the expanded product of ten distinct
symbols. Fixed inputs start at 2 through 11. Changing integers cycle
from 13 to 109. Main uses ten successive substitutions on the expanded
tree. Phases 12 and 13 use the same compiled-plan API. These product
timings exclude graph admission and compilation. Comparing with phase
12 isolates the incremental product changes. The main comparison also
includes earlier changes to the execution strategy.

A separate trace checked all 2,313 outputs against fresh graph evaluation
on the nine streams. Counts below exclude the initial call and cover
256 updates per stream. Patches count cofactor reuse and guarded division.
Zero results count shortcuts. Full passes reflect the scheduler's choice.

| Stream | Input changes | Patches | Zero results | Full passes |
|---|---|---:|---:|---:|
| product-one | First factor | 256 | 0 | 0 |
| product-two | First two factors | 256 | 0 | 0 |
| product-tie | First three factors, estimated tie | 0 | 0 | 224 |
| product-dense | All ten factors | 0 | 0 | 224 |
| product-fraction | First factor cycles through negative fractions | 256 | 0 | 0 |
| product-zero-held | First changes, last remains zero | 0 | 256 | 0 |
| product-zero-cross | First alternates zero and nonzero | 127 | 128 | 0 |
| product-zeros | First changes, last two cycle through one, two, one and no zeros | 0 | 192 | 0 |
| product-rotate | Restore previous position and change the next | 256 | 0 | 0 |

The first nonzero update in product-zero-cross rebuilt the cofactor.
Subsequent nonzero updates reused it. In product-zeros, changing other
positions prevents reuse when the last zero disappears.

## Timings

Each series uses nine runs per revision in rotating order, pinned to
CPU 8 on Linux x86-64, AMD EPYC 9V74, Rust 1.100.1, release with thin
LTO and one codegen unit. Batches double until at least 15 ms elapse.
Each case checks 13 sampled result signatures across all revisions.
Times are median nanoseconds per operation. Ratios divide baseline time
by phase 13 time. The last column repeats the phase 12 comparison in a
second series. Small differences can reflect timing noise.

### Product workloads

| Case | Main ns | Phase 12 ns | Phase 13 ns | vs main | vs phase 12 | Repeat vs phase 12 |
|---|---:|---:|---:|---:|---:|---:|
| product-one | 158153 | 6136 | 1335 | 118.467× | 4.596× | 4.468× |
| product-two | 153963 | 6066 | 3857 | 39.918× | 1.573× | 1.5× |
| product-tie | 151717 | 6090 | 6347 | 23.904× | 0.96× | 0.98× |
| product-dense | 148949 | 6756 | 7182 | 20.739× | 0.941× | 0.955× |
| product-fraction | 166997 | 8977 | 1717 | 97.261× | 5.228× | 4.936× |
| product-zero-held | 155824 | 6337 | 907 | 171.802× | 6.987× | 6.192× |
| product-zero-cross | 81341 | 3759 | 1090 | 74.625× | 3.449× | 3.536× |
| product-zeros | 144073 | 5462 | 2222 | 64.839× | 2.458× | 2.346× |
| product-rotate | 151895 | 6565 | 3843 | 39.525× | 1.708× | 1.609× |

### Earlier workloads

| Case | Main ns | Phase 12 ns | Phase 13 ns | vs main | vs phase 12 | Repeat vs phase 12 |
|---|---:|---:|---:|---:|---:|---:|
| diff-expanded | 1618233 | 11548 | 12327 | 131.275× | 0.937× | 1.0× |
| diff-shared | 6691150 | 90863 | 87442 | 76.521× | 1.039× | 0.933× |
| subs-shared | 4522312 | 19250 | 19582 | 230.942× | 0.983× | 0.979× |
| changing-shared | 5317289 | 799396 | 780179 | 6.815× | 1.025× | 0.984× |
| evaluate-expanded | 546481 | 33276 | 33731 | 16.201× | 0.987× | 1.018× |
| evaluate-even | 287952 | 23952 | 23846 | 12.075× | 1.004× | 1.031× |
| evaluate-derivative | 19636 | 8554 | 8322 | 2.36× | 1.028× | 1.018× |
| second-derivative | 293255 | 17021 | 16668 | 17.594× | 1.021× | 0.995× |
| warm-diff | 91390 | 7522 | 7106 | 12.861× | 1.059× | 0.964× |
| warm-expand | 1116694 | 17269 | 17552 | 63.622× | 0.984× | 1.039× |
| shared-expansion | 3781733 | 51183 | 50186 | 75.354× | 1.02× | 1.029× |
| mixed-stream | 198044 | 108976 | 106117 | 1.866× | 1.027× | 0.988× |
| warm-subs | 23404 | 5642 | 5579 | 4.195× | 1.011× | 1.009× |
| warm-jacobian | 896756 | 78277 | 78088 | 11.484× | 1.002× | 1.005× |
| unrelated | 98655 | 7796 | 7670 | 12.862× | 1.016× | 1.002× |
| changing-replacement | 9806 | 8460 | 8641 | 1.135× | 0.979× | 0.981× |
| large-independent | 32098 | 25784 | 23696 | 1.355× | 1.088× | 1.004× |
| changing-input | 138086 | 110489 | 110882 | 1.245× | 0.996× | 0.988× |
| unique-diff | 13408 | 12611 | 12189 | 1.1× | 1.035× | 0.979× |
| cold-cse | 172252 | 164380 | 167469 | 1.029× | 0.982× | 0.977× |
| cold-expand-cse | 3992485 | 1725119 | 1889439 | 2.113× | 0.913× | 0.986× |
| warm-hessian | 161246 | 18071 | 17502 | 9.213× | 1.033× | 1.021× |
| cold-single | 81626 | 81289 | 77433 | 1.054× | 1.05× | 0.995× |
| numeric | 1913 | 1872 | 1962 | 0.975× | 0.954× | 0.996× |
| api-one | 139665 | 2202 | 2123 | 65.787× | 1.037× | 0.993× |
| api-both | 130679 | 30438 | 30132 | 4.337× | 1.01× | 1.005× |
| api-alternating | 134919 | 15999 | 17056 | 7.91× | 0.938× | 1.026× |
| api-blocks | 127942 | 16494 | 16091 | 7.951× | 1.025× | 0.999× |
| api-repeat | 134299 | 262 | 271 | 495.568× | 0.967× | 0.981× |
| api-short | 132691 | 31684 | 31702 | 4.186× | 0.999× | 1.003× |
| api-heavy-only | 131198 | 30584 | 30045 | 4.367× | 1.018× | 1.019× |

## Interpretation

A single changing integer factor took 1.335 and 1.341 µs per call,
down from 6.136 and 5.991 µs on phase 12. Repeated zero crossings
improved by 3.45× and 3.54×. The held-zero case benefits from testing
the last factor before doing the preceding multiplications. A zero at
the beginning of an ordinary fold can already make later work cheap.

The three-factor tie took 4.2% and 2.0% longer than phase 12. Changing
all ten factors took 6.3% and 4.8% longer. These workloads still pay
for tracking and scanning factors without saving product arithmetic.
The timings support reuse on sparse inputs. They do not establish
that the chosen division weight is optimal for other rational sizes,
that the threshold is the exact wall-clock crossover, or that typical
scripts have this distribution of product updates.
