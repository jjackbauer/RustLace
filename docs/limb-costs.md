# Phase 17 · Limb-weighted cofactor updates

A product can lose its cached cofactor when the set of changed factors
moves. If the old product is nonzero, two routes recover the product of
the unchanged factors. Divide out the old changed values, or multiply
the retained factors together. Both routes finish with the same active
factors. Phase 16 selected division when three times the changed count
was less than the number of factors minus one.

## Cost model

The [Lean development](../proofs/incremental/README.md#phase-17-limb-weighted-arithmetic)
proves the decision threshold in a model of rational arithmetic.
Width is the combined count of numerator and denominator limbs in base
2⁶⁴. Start with the old product width for division or zero for a rebuild.
At each operand add the running width times that operand's width to
the score, then increase the running width by that operand's width.

The [Rust selector](../lovelace-symbolics/src/cache/plan/product/limbs.rs)
charges 256 additional units per arithmetic call. It doubles the
division score including that charge. The first retained value is a
clone and carries no multiplication charge. With n product occurrences,
the challenger must beat the incumbent by more than 2n score units.
The scan and both sums use constant additional space. Limits of 64
occurrences and 8,192 limbs per value keep the scores below 2⁴⁰.

The selector runs only on eligible cofactor misses. It preserves the
previous choice when every width is below eight limbs or an upper
limit is exceeded. A zero old result or a group containing extra
unchanged factors still excludes division. Repeated occurrences are
priced individually. Cached hits continue to bypass the comparison.
The switch changes neither the rational kernel nor its API.

## Calibration and negative results

An initial experiment used the same scan with zero fixed call charge.
The table shows phase 16 time divided by pilot time across two series.
The three rows below changed route in the pilot.

| Case | Pilot A | Pilot B | Pilot decision |
|---|---:|---:|---|
| Mobile 1024 | 0.513× | 0.858× | Rebuild |
| Ratio 512 | 0.670× | 0.931× | Rebuild |
| Retained 256 | 1.122× | 1.321× | Divide |

In the first two cases the pilot replaced two divisions with seven
multiplications. A single short multiplication still incurs fixed
costs, including rational construction. For example, with old width
18, removed widths 18 and 2, and eight retained widths of 2, the pure
scores are 792 for division and 112 for rebuilding. After adding 256
per weighted call these become 1,816 and 1,904. The new rule keeps
division here. The proof checks this reversal.

The fixed charge was chosen after observing the pilot. It is a
heuristic, as are the division multiplier, small-input cutoff and
switching margin. The new mobile 8192 and retained 1024 cases were
added after this choice. An input-size bound alone cannot predict
GCD cost, cancellation, allocation or elapsed time.

## Verification and reproduction

The [driver](../tools/cache-bench.rs) retains all 48 earlier cases
and adds nine product streams. In their names b refers to the exponent
in W = 2ᵇ + 1. Mobile moves W and leaves changing small values behind.
Ratio moves W/2ᵇ. Cancel moves W with 1/W held at the last position.
Retained changes three of five small positions per step while keeping
five copies of W fixed. Stable keeps W fixed and changes one small
factor. Large operands are constructed outside the timed region.

An untimed comparison ran 1,025 consecutive calls for each of the 26
product cases on both revisions. All 26,650 outputs per revision
matched fresh graph evaluation. Only the following three cases changed
the observed number of product patches. None of these three traces
had a cofactor hit or zero shortcut, so a patch here is a division update.

| Case | Phase 16 divisions by group | Phase 17 divisions by group |
|---|---:|---:|
| Mobile 8192 | 1,024 | 0 |
| Retained 256 | 0 | 1,024 |
| Retained 1024 | 0 | 1,024 |

Counts exclude initialization and record one update per group, even
when the update divides out several factors.

Use sibling worktrees of main (`4ddd4f5`) and phase 16 (`3dd7d81`).
Run from the phase 17 checkout with CPU 8 available.

```sh
lean -DwarningAsError=true proofs/incremental/LimbCosts.lean
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase16
```

Two series each used nine rotating runs per revision on Linux x86-64,
AMD EPYC 9V74, Rust 1.100.1, thin LTO and one codegen unit. Each case
checks 13 sampled result signatures and doubles batches until at least
15 ms elapse. Other jobs ran on separate cores during part of testing.
Shared host load and code layout can affect timings. Main substitutes
into expanded expressions for products. Both later revisions use
compiled plans, making phase 16 the relevant comparison for this change.

## Timings

Times are medians in nanoseconds per operation. Each pair gives series
A and B respectively. Ratios divide baseline time by phase 17 time.
A value above one favors phase 17.

### New width cases

| Case | Main A / B | Phase 16 A / B | Phase 17 A / B | vs main A / B | vs phase 16 A / B |
|---|---:|---:|---:|---:|---:|
| product-mobile32 | 234580 / 175422 | 5686 / 4168 | 5985 / 4226 | 39.195 / 41.51 | 0.95 / 0.986 |
| product-mobile256 | 226702 / 168936 | 6138 / 5132 | 5749 / 4679 | 39.433 / 36.105 | 1.068 / 1.097 |
| product-mobile1024 | 234207 / 171733 | 4912 / 5301 | 5796 / 4642 | 40.408 / 36.995 | 0.847 / 1.142 |
| product-mobile8192 | 258425 / 200564 | 16535 / 17057 | 10010 / 7800 | 25.817 / 25.713 | 1.652 / 2.187 |
| product-ratio512 | 236345 / 191433 | 11873 / 10309 | 8412 / 8832 | 28.096 / 21.675 | 1.411 / 1.167 |
| product-cancel512 | 186565 / 169174 | 11316 / 9371 | 12144 / 8686 | 15.363 / 19.477 | 0.932 / 1.079 |
| product-retained256 | 204747 / 154217 | 10591 / 8152 | 8228 / 7045 | 24.884 / 21.89 | 1.287 / 1.157 |
| product-retained1024 | 211767 / 175065 | 13866 / 10911 | 14233 / 9656 | 14.879 / 18.13 | 0.974 / 1.13 |
| product-stable1024 | 225875 / 163785 | 1777 / 1851 | 2293 / 1544 | 98.506 / 106.078 | 0.775 / 1.199 |

### Earlier product cases

| Case | Main A / B | Phase 16 A / B | Phase 17 A / B | vs main A / B | vs phase 16 A / B |
|---|---:|---:|---:|---:|---:|
| product-one | 158247 / 175483 | 2004 / 1451 | 2031 / 1809 | 77.916 / 97.006 | 0.987 / 0.802 |
| product-two | 166863 / 188690 | 3060 / 2279 | 3165 / 2200 | 52.721 / 85.768 | 0.967 / 1.036 |
| product-tie | 156606 / 209601 | 3183 / 2981 | 4211 / 3261 | 37.19 / 64.275 | 0.756 / 0.914 |
| product-dense | 166059 / 171712 | 8636 / 7491 | 11138 / 7504 | 14.909 / 22.883 | 0.775 / 0.998 |
| product-fraction | 185341 / 172322 | 2572 / 1854 | 2557 / 1992 | 72.484 / 86.507 | 1.006 / 0.931 |
| product-zero-held | 172121 / 162593 | 1286 / 961 | 1255 / 1014 | 137.148 / 160.348 | 1.025 / 0.948 |
| product-zero-cross | 85256 / 83527 | 1558 / 1120 | 1586 / 1138 | 53.755 / 73.398 | 0.982 / 0.984 |
| product-zeros | 186407 / 155326 | 1759 / 1400 | 2033 / 1365 | 91.691 / 113.792 | 0.865 / 1.026 |
| product-rotate | 165617 / 166630 | 3430 / 2513 | 3412 / 2399 | 48.54 / 69.458 | 1.005 / 1.048 |
| product-hidden | 162153 / 165501 | 2175 / 1553 | 2087 / 1609 | 77.697 / 102.86 | 1.042 / 0.965 |
| product-rare | 224603 / 193937 | 1083 / 1049 | 1087 / 987 | 206.626 / 196.491 | 0.996 / 1.063 |
| product-wave | 224051 / 167233 | 1228 / 1227 | 1602 / 1297 | 139.857 / 128.938 | 0.767 / 0.946 |
| product-pairs | 193779 / 178718 | 3488 / 2946 | 3388 / 2767 | 57.196 / 64.589 | 1.03 / 1.065 |
| product-overlap | 196270 / 193301 | 5603 / 3956 | 5609 / 4262 | 34.992 / 45.355 | 0.999 / 0.928 |
| product-disjoint | 167785 / 176812 | 6441 / 4729 | 5970 / 4908 | 28.105 / 36.025 | 1.079 / 0.964 |
| product-shrink | 179490 / 233388 | 3145 / 2463 | 3313 / 2248 | 54.177 / 103.82 | 0.949 / 1.096 |
| product-drift | 242254 / 200989 | 3861 / 3781 | 4620 / 4450 | 52.436 / 45.166 | 0.836 / 0.85 |

### Other cases

| Case | Main A / B | Phase 16 A / B | Phase 17 A / B | vs main A / B | vs phase 16 A / B |
|---|---:|---:|---:|---:|---:|
| diff-expanded | 2382798 / 1758323 | 13478 / 12953 | 17110 / 12871 | 139.263 / 136.611 | 0.788 / 1.006 |
| diff-shared | 8158589 / 7041705 | 96856 / 93923 | 117933 / 94372 | 69.18 / 74.616 | 0.821 / 0.995 |
| subs-shared | 5860877 / 5686370 | 19555 / 20391 | 23419 / 26225 | 250.262 / 216.83 | 0.835 / 0.778 |
| changing-shared | 6576243 / 5556786 | 1213085 / 891289 | 1129462 / 972202 | 5.822 / 5.716 | 1.074 / 0.917 |
| evaluate-expanded | 569365 / 540231 | 36079 / 35175 | 49923 / 33146 | 11.405 / 16.299 | 0.723 / 1.061 |
| evaluate-even | 391160 / 306101 | 25959 / 24987 | 37768 / 29398 | 10.357 / 10.412 | 0.687 / 0.85 |
| evaluate-derivative | 30190 / 22226 | 9731 / 9341 | 13549 / 11132 | 2.228 / 1.997 | 0.718 / 0.839 |
| second-derivative | 419007 / 346044 | 19136 / 17092 | 22829 / 17954 | 18.354 / 19.274 | 0.838 / 0.952 |
| warm-diff | 141325 / 107765 | 8886 / 8036 | 8685 / 7787 | 16.272 / 13.839 | 1.023 / 1.032 |
| warm-expand | 1632560 / 1279913 | 17928 / 17665 | 18660 / 18107 | 87.49 / 70.686 | 0.961 / 0.976 |
| shared-expansion | 4150431 / 4071757 | 58540 / 61556 | 56384 / 53656 | 73.61 / 75.886 | 1.038 / 1.147 |
| mixed-stream | 232283 / 234633 | 156090 / 125110 | 151318 / 118641 | 1.535 / 1.978 | 1.032 / 1.055 |
| warm-subs | 33570 / 33977 | 8456 / 6820 | 6162 / 5600 | 5.448 / 6.067 | 1.372 / 1.218 |
| warm-jacobian | 1289605 / 991766 | 113063 / 106884 | 106827 / 109462 | 12.072 / 9.06 | 1.058 / 0.976 |
| unrelated | 143145 / 119779 | 11219 / 9956 | 10539 / 7667 | 13.582 / 15.623 | 1.065 / 1.299 |
| changing-replacement | 13705 / 11523 | 12344 / 9557 | 11450 / 9234 | 1.197 / 1.248 | 1.078 / 1.035 |
| large-independent | 31893 / 35157 | 32188 / 34418 | 35198 / 24979 | 0.906 / 1.407 | 0.914 / 1.378 |
| changing-input | 146107 / 165606 | 162737 / 130325 | 162137 / 117531 | 0.901 / 1.409 | 1.004 / 1.109 |
| unique-diff | 12293 / 13813 | 17409 / 13231 | 17026 / 13348 | 0.722 / 1.035 | 1.022 / 0.991 |
| cold-cse | 171406 / 228259 | 238767 / 185292 | 238236 / 183790 | 0.719 / 1.242 | 1.002 / 1.008 |
| cold-expand-cse | 4070862 / 4933001 | 2496648 / 2293754 | 2522477 / 1942424 | 1.614 / 2.54 | 0.99 / 1.181 |
| warm-hessian | 178480 / 176187 | 26350 / 22477 | 20414 / 19978 | 8.743 / 8.819 | 1.291 / 1.125 |
| cold-single | 83212 / 83673 | 96776 / 105054 | 99331 / 79149 | 0.838 / 1.057 | 0.974 / 1.327 |
| numeric | 2041 / 2059 | 2243 / 2384 | 2826 / 2034 | 0.722 / 1.012 | 0.794 / 1.172 |
| api-one | 152170 / 154178 | 2848 / 2305 | 3458 / 2444 | 44.005 / 63.084 | 0.824 / 0.943 |
| api-both | 180759 / 155868 | 47998 / 37468 | 37186 / 40677 | 4.861 / 3.832 | 1.291 / 0.921 |
| api-alternating | 189395 / 177369 | 24188 / 16942 | 20682 / 21645 | 9.157 / 8.194 | 1.17 / 0.783 |
| api-blocks | 144413 / 132531 | 23087 / 17721 | 21507 / 20920 | 6.715 / 6.335 | 1.073 / 0.847 |
| api-repeat | 126596 / 136269 | 371 / 289 | 341 / 321 | 371.249 / 424.514 | 1.088 / 0.9 |
| api-short | 124132 / 132391 | 47292 / 35441 | 50949 / 33767 | 2.436 / 3.921 | 0.928 / 1.05 |
| api-heavy-only | 133220 / 131330 | 43326 / 33242 | 46594 / 31190 | 2.859 / 4.211 | 0.93 / 1.066 |

## Interpretation

Of the three cases with a measured change of route, two improved in
both series. Mobile 8192 took 10.01 and 7.80 microseconds in phase 17,
down from 16.54 and 17.06 in phase 16. Retained 256 improved by factors
of 1.29 and 1.16. Retained 1024 was mixed at 0.97 and 1.13.
Timing changes on cases with identical patch counts, including Ratio
512, cannot be credited to a change of route.

| Comparison | Cases faster A / B | Median ratio A / B |
|---|---:|---:|
| All 57 vs main | 51 / 57 | 25.817 / 22.883 |
| All 57 vs phase 16 | 26 / 31 | 0.990 / 1.026 |
| Earlier 48 vs phase 16 | 22 / 23 | 0.993 / 0.997 |
| Nine new cases vs phase 16 | 4 / 8 | 0.974 / 1.142 |

Medians weight each case equally. All 26 product cases beat main in
both series. The much smaller comparison with phase 16 is the relevant
measure of the selector. Drift took 20% and 18% longer, and the tie
case took 32% and 9% longer. The extra scan is a possible cost on
misses even when the choice stays unchanged. Other workloads varied
substantially too. The evidence supports targeted gains and does not
establish a general speedup.
