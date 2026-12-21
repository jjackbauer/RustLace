# Phase 15 · Adaptive product groups and cofactor caching

A compiled product now changes which factors it recomputes in response
to the recent pattern of writes. [Phase 14](grouped-products.md) retained
one cofactor, the product of factors outside the group. This works well
when the same factors change every time. Alternating groups can displace
each other, and keeping a large group can waste multiplications after
the stream settles on a smaller one.

## Decisions and safeguards

[The evaluator](../lovelace-symbolics/src/cache/plan/product.rs) keeps
phase 14's zero counts and grouped fold. Adaptive choices apply to
products with 5 through 64 operand occurrences. Larger products use the
previous grouping strategy. Each bit of a mask identifies an occurrence,
so repeated uses of one register can set several bits.

* **Shrink.** When two eligible updates use the same strict subset,
  multiply the other active factors into the stable cofactor. This
  partitions the work of the current call and reduces later work.
* **Widen.** On a recurring A, B, A pattern of eligible misses, consider
  the union of the two groups. The union must still save at least half
  the multiplications of a fresh fold. Estimate a miss with k changes
  as min(n − 1, 3k) for n factors. Charge a partitioned fold now and
  one tracking unit per reuse. Widen only if the predicted cost over
  this call and two further cycles beats the corresponding five misses.
  A split caches the left and right partial products separately so an
  unchanged side can be reused. A zero, an outside write, a shrink or a
  full pass discards the split.
* **Restore.** The [history](../lovelace-symbolics/src/cache/plan/product/history.rs)
  remembers 16 eligible misses. When a mask repeats, it can save the
  cofactor and an exact copy of its ordered outside operands. Admission
  requires a positive estimated margin after charging one unit to
  validate a hit. A later lookup checks all outside rational values
  before restoring that cofactor. Matching the mask alone never suffices.
  A failed comparison clears that product's saved entries and pauses
  snapshot use for 128 eligible misses. This limits repeated copying
  when the same positions recur with different values.

The history holds at most 16 snapshots per product with rotating
replacement. All histories in one plan share a 2,048-limb payload limit
inside the existing 8,192-limb post-evaluation retention limit. The
limits count numeric payloads. Indexing structures and temporary
allocations use additional memory. A full sweep clears history and a
failed update invalidates partially updated state. No new dependency
or change to the exact rational kernel is required.

[The Lean proofs](../proofs/incremental/README.md#phase-15-adaptive-groups-and-cofactor-caching)
give exact conditions under stated costs. The two-cycle forecast,
16-entry window, cooldown and cost weights are heuristics. A positive
per-hit margin alone does not ensure enough future hits to recover
setup. The public counters `last_regrouped_products()` and
`last_restored_cofactors()` expose the choices for each call.

## Validation

In an untimed trace, each of 17 product streams ran for 1,025 calls.
All 17,425 outputs matched a fresh graph evaluation. Counts below exclude
initialization. A restoration is a hit on an older snapshot and is
included in the cofactor hit column. A regroup is a widening or narrowing.

| Stream | Cofactor hits | Restorations | Regroups | Zero shortcuts |
|---|---:|---:|---:|---:|
| Rotating positions | 1,004 | 1,004 | 0 | 0 |
| Rotating behind zero | 46 | 46 | 0 | 960 |
| Alternating overlapping pairs | 1,021 | 0 | 1 | 0 |
| Alternating disjoint pairs | 1,021 | 0 | 1 | 0 |
| Four positions then one | 1,021 | 30 | 31 | 0 |
| Drifting outside values | 0 | 0 | 0 | 0 |

## Reproduction

Use sibling worktrees of main (`4ddd4f5`) and phase 14 (`d09cd5c`).
Run from this checkout on a host with CPU 8 available.

```sh
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase14
```

The [driver](../tools/cache-bench.rs) retains all 44 earlier workloads.
Four new cases test ten-factor products. The overlapping and disjoint
cases alternate pairs while holding the other values, using fractional
inputs. In product-shrink one factor changes every call and three more
change every 32 calls. In product-drift one position changes at a time,
cycling through ten positions without restoring the previous factors.
The earlier product-rotate case restores the previous position first.

For products, main applies ten substitutions to an expanded expression.
Phases 14 and 15 use the same compiled API after graph admission and
compilation. Compare with phase 14 to isolate the new policy. The main
comparison includes all prior changes in execution strategy.

Each series ran nine rotating release runs per revision on Linux x86-64,
AMD EPYC 9V74, CPU 8, Rust 1.100.1, thin LTO and one codegen unit.
Batches double until at least 15 ms elapse. Each workload checks 13
sampled result signatures across revisions. Times are median nanoseconds
per operation. Ratios divide baseline time by phase 15 time. The final
column repeats the phase 14 comparison in an independent series.
Small differences can reflect timing noise.

### Product workloads

| Case | Main ns | Phase 14 ns | Phase 15 ns | vs main | vs phase 14 | Repeat vs phase 14 |
|---|---:|---:|---:|---:|---:|---:|
| product-one | 209695 | 1537 | 2002 | 104.743× | 0.768× | 1.012× |
| product-two | 220326 | 2172 | 3035 | 72.595× | 0.716× | 0.998× |
| product-tie | 180393 | 2861 | 3173 | 56.853× | 0.902× | 1.04× |
| product-dense | 194181 | 7658 | 7664 | 25.337× | 0.999× | 0.97× |
| product-fraction | 208436 | 1917 | 2474 | 84.251× | 0.775× | 0.85× |
| product-zero-held | 210046 | 1100 | 999 | 210.256× | 1.101× | 0.879× |
| product-zero-cross | 98280 | 1445 | 1210 | 81.223× | 1.194× | 0.891× |
| product-zeros | 195334 | 1439 | 1854 | 105.358× | 0.776× | 0.939× |
| product-rotate | 214308 | 5281 | 3529 | 60.728× | 1.496× | 1.539× |
| product-hidden | 194895 | 1772 | 1685 | 115.665× | 1.052× | 0.877× |
| product-rare | 216301 | 1104 | 1135 | 190.574× | 0.973× | 0.843× |
| product-wave | 179274 | 1393 | 1439 | 124.582× | 0.968× | 1.063× |
| product-pairs | 191844 | 2517 | 2604 | 73.673× | 0.967× | 0.979× |
| product-overlap | 191657 | 3831 | 4153 | 46.149× | 0.922× | 0.963× |
| product-disjoint | 195986 | 6243 | 4872 | 40.227× | 1.281× | 1.438× |
| product-shrink | 178357 | 5443 | 2589 | 68.89× | 2.102× | 2.197× |
| product-drift | 197449 | 3650 | 4114 | 47.994× | 0.887× | 0.933× |

### Earlier workloads

| Case | Main ns | Phase 14 ns | Phase 15 ns | vs main | vs phase 14 | Repeat vs phase 14 |
|---|---:|---:|---:|---:|---:|---:|
| diff-expanded | 1714783 | 14416 | 11405 | 150.354× | 1.264× | 1.097× |
| diff-shared | 9627854 | 102739 | 81495 | 118.14× | 1.261× | 0.957× |
| subs-shared | 4953593 | 25148 | 21071 | 235.091× | 1.193× | 0.99× |
| changing-shared | 6512043 | 959259 | 940022 | 6.928× | 1.02× | 0.917× |
| evaluate-expanded | 735122 | 37230 | 39193 | 18.756× | 0.95× | 0.964× |
| evaluate-even | 372156 | 33736 | 24390 | 15.259× | 1.383× | 1.001× |
| evaluate-derivative | 29645 | 10052 | 12623 | 2.348× | 0.796× | 0.975× |
| second-derivative | 396095 | 19288 | 23764 | 16.668× | 0.812× | 0.931× |
| warm-diff | 115602 | 7918 | 9708 | 11.908× | 0.816× | 0.999× |
| warm-expand | 1287966 | 22105 | 23947 | 53.784× | 0.923× | 0.974× |
| shared-expansion | 4566538 | 60529 | 67004 | 68.153× | 0.903× | 0.969× |
| mixed-stream | 265396 | 138607 | 155715 | 1.704× | 0.89× | 0.913× |
| warm-subs | 26860 | 6047 | 8243 | 3.259× | 0.734× | 0.911× |
| warm-jacobian | 1293733 | 94980 | 106250 | 12.176× | 0.894× | 0.979× |
| unrelated | 127916 | 8872 | 10754 | 11.895× | 0.825× | 0.949× |
| changing-replacement | 13899 | 9443 | 11112 | 1.251× | 0.85× | 0.99× |
| large-independent | 37077 | 25571 | 35270 | 1.051× | 0.725× | 0.957× |
| changing-input | 179924 | 125444 | 133058 | 1.352× | 0.943× | 1.024× |
| unique-diff | 17452 | 13419 | 14699 | 1.187× | 0.913× | 0.963× |
| cold-cse | 209488 | 234801 | 236873 | 0.884× | 0.991× | 0.928× |
| cold-expand-cse | 4163703 | 2004586 | 2327309 | 1.789× | 0.861× | 0.831× |
| warm-hessian | 186100 | 20665 | 26166 | 7.112× | 0.79× | 0.969× |
| cold-single | 108521 | 100537 | 103624 | 1.047× | 0.97× | 0.919× |
| numeric | 2346 | 2040 | 2836 | 0.827× | 0.719× | 1.021× |
| api-one | 167252 | 2470 | 3162 | 52.894× | 0.781× | 0.997× |
| api-both | 182421 | 35299 | 43512 | 4.192× | 0.811× | 1.035× |
| api-alternating | 166008 | 18271 | 23610 | 7.031× | 0.774× | 0.93× |
| api-blocks | 164501 | 19813 | 18051 | 9.113× | 1.098× | 1.052× |
| api-repeat | 179066 | 340 | 364 | 491.94× | 0.934× | 1.048× |
| api-short | 178299 | 36040 | 45369 | 3.93× | 0.794× | 0.967× |
| api-heavy-only | 183235 | 32550 | 40505 | 4.524× | 0.804× | 1.075× |

## Interpretation

Phase 15 beat phase 14 in both series on three of the 17 product
workloads. Shrinking from four positions to one gave 2.10× and 2.20×,
rotating positions gave 1.50× and 1.54×, and alternating disjoint
pairs gave 1.28× and 1.44×. Overlapping pairs also widened successfully
but took 4–8% longer. Reuse counts alone do not establish a time saving.

Drift took 7–13% longer with no successful restorations. The fractional
case took 18–29% longer and the multiple-zero case took 6–29% longer.
The median of the 17 per-case speed ratios against phase 14 was 0.968×
and 0.970×. Across all 48 cases it was 0.908× and 0.970×. Several
unrelated workloads also varied substantially between runs. These
medians weight cases equally and cannot predict a particular application.

Phase 15 beat main on 46 of 48 cases in each series, including every
product. Cold CSE was slower in both. Most of the advantage over main
comes from earlier phases. Keep this policy experimental until the added
cost on stable and drifting workloads is better controlled.
