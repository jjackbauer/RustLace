# Phase 18 · Incremental cost statistics

[Phase 17](limb-costs.md) scanned all n operands on eligible cofactor
misses to choose between division and a rebuild. This version maintains
the same decision using the k changed operand occurrences.

## What changes

For each product of 5 through 64 occurrences, keep the sum of the
limb widths, the sum of pairwise width products and the count of widths
at least eight. At a full evaluation, collect them alongside the zero
count. On each update, summarize the old and new widths of changed
positions. Subtract the old group from the previous total, then add the
new group. The pair score needs a correction for pairs crossing the
partition. For example, widths 2, 3 and 5 give a pair score of 31.
Removing 5 subtracts 5 × (2 + 3), leaving 6. Replacing it with 7 adds
35 and gives 41.

The [Lean proofs](../proofs/incremental/README.md#phase-18-incremental-cost-statistics)
cover this identity, full traces and agreement with the old selector.
They assume accurate change notifications. The [compiled plan](../lovelace-symbolics/src/cache/plan.rs)
stores each position on the corresponding reverse dependency edge.
It sets that bit even when the consumer is already queued. Repeated
factors can therefore set several bits. Topological processing makes
the old and new register values available together. The
[product evaluator](../lovelace-symbolics/src/cache/plan/product.rs)
consumes the mask and maintains the summary before zero shortcuts,
cache hits and returns with unchanged output. Failed evaluations clear
partial state. A width above 8,192 is clamped for temporary statistics
because the existing retention limit discards that pass's numeric state
before reuse.

## Work and storage

| Operation | Phase 17 | Phase 18 |
|---|---|---|
| Full product initialization | O(n) | O(n) |
| Discover changed positions at a scheduled product | O(n) | O(k) using the edge mask |
| Maintain cost statistics on each incremental call | None | O(k) |
| Choose a route on an eligible miss | O(n) | O(1) |
| Visit old operands for division | O(n) | O(k) |
| Rebuild the retained product | O(n) | O(n) |

These bounds count metadata operations and operand visits at supported
widths. A mask uses one 64-bit word. Each product group also gains three
64-bit statistics. Each reverse edge in the plan gains one machine word
for its operand position, including edges to other operators. Wider
products retain the previous scan and count rule. Clearing membership,
checking saved snapshots, and evaluating active factors can still touch
the whole product. Input binding, scheduling and variable-cost arithmetic
are also outside the O(k) claim.

The break-even condition counts only scans phase 17 actually performed.
Repeated covered hits can have zero such scans while still generating
width maintenance. The benchmark includes the cost of that maintenance
and the other changes in the table together.

## Reproduction

Use main at `4ddd4f5` and phase 17 at `8b09e1c` in sibling worktrees.
Run from this checkout with CPU 8 available.

```sh
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase17
```

The [driver](../tools/cache-bench.rs) keeps 57 earlier cases and adds
drifting fractions at widths 32 and 64 plus a stable changing position
at width 64. Each series uses nine rotating runs per revision on CPU 8,
Linux x86-64, AMD EPYC 9V74, Rust 1.100.1, thin LTO and one codegen unit.
The driver compares 13 sampled result signatures per case and doubles
batches until at least 15 ms elapse. Other jobs ran on separate cores
during some measurements. Host load and code layout can affect timings.
Main substitutes into expanded expressions on product cases. Both later
versions use compiled plans. Compare with phase 17 for the new work.

In separate untimed runs, 1,025 consecutive calls in each of 29 product
streams matched fresh graph evaluation on each revision. Counts of
patches, zero shortcuts, full sweeps, cofactor hits, restorations and
regroupings agreed per stream. Unit tests independently scan previous
register values and recompute statistics to check incremental state,
including repeated edges at position 63 and width changes behind zero.

### Why the same width can give opposite results

In the consecutive 64-factor traces, each step changes one position.
Drift has 1,024 division updates without hits. Steady has one division
update followed by 1,023 hits. The table counts operand widths supplied
to the selector or maintained summary, excluding initialization, the
old result width, and the separate cost of updating register storage.

| Stream | Phase 17 scan widths | Phase 18 old and new widths |
|---|---:|---:|
| Drift 64 | 65,536 | 2,048 |
| Steady 64 | 64 | 2,048 |

This is a 32-fold decrease for drift and a 32-fold increase for steady.
It is an operation count derived from the traces. It is not a timing
ratio. For example, the binding path still checks duplicate names and
searches the supplied bindings for each input. With 64 distinct names
these two loops alone can dominate the product-local work.

## Timings

Times are medians in nanoseconds per operation. Each pair gives series
A and B respectively. Ratios divide baseline time by phase 18 time.
A value above one favors phase 18.

### New width cases

| Case | Main A / B | Phase 17 A / B | Phase 18 A / B | vs main A / B | vs phase 17 A / B |
|---|---:|---:|---:|---:|---:|
| product-drift32 | 3819095 / 3969684 | 7445 / 6760 | 6931 / 6706 | 551.016 / 591.96 | 1.074 / 1.008 |
| product-drift64 | 28472649 / 26947120 | 17331 / 16356 | 17025 / 16404 | 1672.402 / 1642.716 | 1.018 / 0.997 |
| product-steady64 | 27437885 / 26720951 | 13867 / 13719 | 16076 / 15042 | 1706.761 / 1776.423 | 0.863 / 0.912 |

### Earlier product cases

| Case | Main A / B | Phase 17 A / B | Phase 18 A / B | vs main A / B | vs phase 17 A / B |
|---|---:|---:|---:|---:|---:|
| product-one | 167039 / 146449 | 1437 / 1290 | 1758 / 1353 | 95.016 / 108.24 | 0.817 / 0.953 |
| product-two | 159091 / 156633 | 2132 / 2073 | 2514 / 2065 | 63.282 / 75.851 | 0.848 / 1.004 |
| product-tie | 188521 / 155513 | 3806 / 2688 | 3347 / 2748 | 56.325 / 56.591 | 1.137 / 0.978 |
| product-dense | 158609 / 147707 | 8369 / 7659 | 7984 / 7227 | 19.866 / 20.438 | 1.048 / 1.06 |
| product-fraction | 172512 / 163257 | 2221 / 1675 | 1912 / 1686 | 90.226 / 96.831 | 1.162 / 0.993 |
| product-zero-held | 204891 / 145861 | 1216 / 894 | 1009 / 917 | 203.063 / 159.063 | 1.205 / 0.975 |
| product-zero-cross | 91362 / 79872 | 1272 / 975 | 1075 / 1058 | 84.988 / 75.493 | 1.183 / 0.922 |
| product-zeros | 157975 / 180106 | 1308 / 1328 | 1383 / 1405 | 114.226 / 128.189 | 0.946 / 0.945 |
| product-rotate | 157911 / 159524 | 2271 / 2296 | 2320 / 2449 | 68.065 / 65.138 | 0.979 / 0.938 |
| product-hidden | 162038 / 163157 | 1372 / 1359 | 1527 / 1429 | 106.115 / 114.176 | 0.898 / 0.951 |
| product-rare | 156959 / 159822 | 1143 / 931 | 946 / 946 | 165.919 / 168.945 | 1.208 / 0.984 |
| product-wave | 147240 / 158559 | 1096 / 1061 | 1189 / 1124 | 123.835 / 141.067 | 0.922 / 0.944 |
| product-pairs | 165706 / 183755 | 2285 / 2281 | 2400 / 2410 | 69.044 / 76.247 | 0.952 / 0.946 |
| product-overlap | 173042 / 202044 | 5328 / 3512 | 3963 / 3776 | 43.664 / 53.507 | 1.344 / 0.93 |
| product-disjoint | 166429 / 160364 | 5766 / 4075 | 4885 / 4346 | 34.069 / 36.899 | 1.18 / 0.938 |
| product-shrink | 166461 / 155636 | 2647 / 2155 | 3142 / 2241 | 52.979 / 69.449 | 0.842 / 0.962 |
| product-drift | 175747 / 170532 | 4348 / 3503 | 5487 / 4066 | 32.03 / 41.941 | 0.792 / 0.862 |
| product-mobile32 | 180533 / 201876 | 4208 / 3797 | 6059 / 3970 | 29.796 / 50.85 | 0.695 / 0.956 |
| product-mobile256 | 179180 / 162060 | 4079 / 4168 | 4574 / 4279 | 39.174 / 37.873 | 0.892 / 0.974 |
| product-mobile1024 | 168780 / 162628 | 4274 / 4275 | 5545 / 4464 | 30.438 / 36.431 | 0.771 / 0.958 |
| product-mobile8192 | 181838 / 203988 | 7443 / 7516 | 8518 / 7504 | 21.347 / 27.184 | 0.874 / 1.002 |
| product-ratio512 | 194527 / 167280 | 8725 / 8074 | 9165 / 8213 | 21.225 / 20.368 | 0.952 / 0.983 |
| product-cancel512 | 162770 / 152192 | 8355 / 8006 | 9126 / 8292 | 17.836 / 18.354 | 0.916 / 0.966 |
| product-retained256 | 160773 / 149141 | 6775 / 6282 | 7236 / 6376 | 22.218 / 23.391 | 0.936 / 0.985 |
| product-retained1024 | 154120 / 153543 | 9541 / 8784 | 9297 / 8737 | 16.577 / 17.574 | 1.026 / 1.005 |
| product-stable1024 | 155531 / 146612 | 1452 / 1383 | 1435 / 1503 | 108.384 / 97.546 | 1.012 / 0.92 |

### Other cases

| Case | Main A / B | Phase 17 A / B | Phase 18 A / B | vs main A / B | vs phase 17 A / B |
|---|---:|---:|---:|---:|---:|
| diff-expanded | 1830852 / 1611336 | 12974 / 11700 | 15009 / 11116 | 121.984 / 144.956 | 0.864 / 1.053 |
| diff-shared | 6796434 / 7179706 | 100232 / 89328 | 117369 / 82067 | 57.907 / 87.486 | 0.854 / 1.088 |
| subs-shared | 4706982 / 4552423 | 20569 / 19480 | 19157 / 18245 | 245.706 / 249.516 | 1.074 / 1.068 |
| changing-shared | 5284135 / 5697661 | 787448 / 806280 | 1135371 / 797533 | 4.654 / 7.144 | 0.694 / 1.011 |
| evaluate-expanded | 545832 / 534232 | 33733 / 33021 | 42806 / 33884 | 12.751 / 15.766 | 0.788 / 0.975 |
| evaluate-even | 369775 / 319489 | 23900 / 23905 | 24771 / 24123 | 14.928 / 13.244 | 0.965 / 0.991 |
| evaluate-derivative | 26088 / 22249 | 8649 / 8238 | 8627 / 8861 | 3.024 / 2.511 | 1.003 / 0.93 |
| second-derivative | 336671 / 321601 | 16554 / 18621 | 18351 / 15985 | 18.346 / 20.119 | 0.902 / 1.165 |
| warm-diff | 119967 / 95618 | 7392 / 7455 | 8179 / 7425 | 14.668 / 12.878 | 0.904 / 1.004 |
| warm-expand | 1396950 / 1669765 | 17676 / 17042 | 18156 / 17096 | 76.942 / 97.67 | 0.974 / 0.997 |
| shared-expansion | 4342823 / 3820640 | 52666 / 47694 | 52432 / 50576 | 82.828 / 75.543 | 1.004 / 0.943 |
| mixed-stream | 253124 / 198470 | 110103 / 102272 | 118917 / 103404 | 2.129 / 1.919 | 0.926 / 0.989 |
| warm-subs | 31744 / 22746 | 6557 / 5733 | 7765 / 5499 | 4.088 / 4.136 | 0.844 / 1.043 |
| warm-jacobian | 1163977 / 896065 | 77198 / 82543 | 109149 / 76072 | 10.664 / 11.779 | 0.707 / 1.085 |
| unrelated | 99760 / 103679 | 7397 / 7658 | 10632 / 7434 | 9.383 / 13.947 | 0.696 / 1.03 |
| changing-replacement | 9707 / 10301 | 8877 / 8512 | 12184 / 8804 | 0.797 / 1.17 | 0.729 / 0.967 |
| large-independent | 32022 / 35212 | 22811 / 24088 | 34796 / 22861 | 0.92 / 1.54 | 0.656 / 1.054 |
| changing-input | 141342 / 135308 | 105263 / 107656 | 157961 / 111357 | 0.895 / 1.215 | 0.666 / 0.967 |
| unique-diff | 15224 / 12048 | 15478 / 11590 | 16825 / 11360 | 0.905 / 1.061 | 0.92 / 1.02 |
| cold-cse | 240907 / 167235 | 217723 / 170867 | 223111 / 159123 | 1.08 / 1.051 | 0.976 / 1.074 |
| cold-expand-cse | 3879502 / 3827127 | 1854951 / 1704944 | 2043762 / 1745861 | 1.898 / 2.192 | 0.908 / 0.977 |
| warm-hessian | 178448 / 152311 | 20523 / 17785 | 21026 / 19307 | 8.487 / 7.889 | 0.976 / 0.921 |
| cold-single | 93069 / 75781 | 106128 / 76872 | 101009 / 77742 | 0.921 / 0.975 | 1.051 / 0.989 |
| numeric | 2883 / 1845 | 2703 / 2064 | 2166 / 1945 | 1.331 / 0.949 | 1.248 / 1.061 |
| api-one | 151768 / 124915 | 2875 / 2190 | 2371 / 2234 | 64.01 / 55.915 | 1.213 / 0.98 |
| api-both | 132825 / 141379 | 32922 / 30442 | 32962 / 29898 | 4.03 / 4.729 | 0.999 / 1.018 |
| api-alternating | 142885 / 126532 | 21202 / 16411 | 20853 / 16682 | 6.852 / 7.585 | 1.017 / 0.984 |
| api-blocks | 187773 / 125307 | 15828 / 16971 | 25347 / 16023 | 7.408 / 7.82 | 0.624 / 1.059 |
| api-repeat | 186050 / 130806 | 269 / 273 | 346 / 255 | 537.717 / 512.965 | 0.777 / 1.071 |
| api-short | 166573 / 127256 | 31857 / 32892 | 35337 / 31961 | 4.714 / 3.982 | 0.902 / 1.029 |
| api-heavy-only | 135745 / 127328 | 31739 / 31105 | 37356 / 30105 | 3.634 / 4.229 | 0.85 / 1.033 |

## Interpretation

At width 64, drift reduced the selector's operand-width count by a
factor of 32. End-to-end time improved by 1.8% in A and rose by 0.3%
in B. Steady took 16% and 10% longer. At width 32, drift improved by
7% and 1%. At width 10, drift took 26% and 16% longer.

| Comparison | Faster cases A / B | Median ratio A / B |
|---|---:|---:|
| All 60 vs main | 55 / 58 | 26.01 / 31.81 |
| All 60 vs phase 17 | 19 / 23 | 0.924 / 0.985 |
| All 29 products vs phase 17 | 12 / 5 | 0.952 / 0.962 |

Ratios give equal weight to each workload. Only three product cases
beat phase 17 in both series. The large ratios over main include
the transition to compiled execution and should not be ascribed to
incremental statistics. These measurements favor retaining phase 17 as
the default. A useful follow-up would isolate the edge masks from eager
statistics maintenance and separately time binding lookup.
