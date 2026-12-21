# Phase 16 · Bounded exploration of cofactor history

[Phase 15](adaptive-groups.md) sped up rotating writes, disjoint pairs
and shrinking groups. Its history lookup also ran on streams where the
outside factors kept changing and no saved cofactor could be reused.

## Policy

The [history selector](../lovelace-symbolics/src/cache/plan/product/history.rs)
starts each product with 32 probes. A validated restoration keeps the
balance. Every other probe spends one, including a decision to widen.
A stale snapshot exhausts the balance immediately. At exhaustion the
evaluator frees the history and skips the next 480 eligible opportunities,
then tries again. A full refresh clears cached values and preserves this
counter. Each newly compiled plan has its own initial allowance.

An opportunity is a sparse uncovered update to a product of 5–64
occurrences with a nonzero answer, subject to the phase 15 zero-exit
rule. Ordinary covered hits and zero shortcuts do not advance the
counter. During fallback the evaluator still maintains the current
group, handles zeros and can narrow a group. It bypasses the historical
lookup, admission and widening decision. Stable singleton hits return
directly. Only disjoint alternating masks use separate partial products,
since overlap can force both sides to refresh.

[Eleven Lean theorems](../proofs/incremental/README.md#phase-16-bounded-history-probes)
bound probes without a restoration by 30 plus one per 16 nonrestoring
opportunities, rounded down. This bound holds for every prefix per
product. The initial burst can cover all 32 early misses. A workload
that changes just after fallback begins may wait 480 eligible updates
for the next trial. The probe bound leaves routing, arithmetic costs
and the choice of the 32/480 parameters to measurement.

## Reproduction

Use sibling worktrees of main (`4ddd4f5`), phase 14 (`d09cd5c`) and
phase 15 (`b461602`). From the phase 16 checkout run

```sh
lean -DwarningAsError=true proofs/incremental/BoundedPolicy.lean
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase14 ../phase15
```

The four release binaries use the same [48-case driver](../tools/cache-bench.rs)
with Rust 1.100.1, thin LTO and one codegen unit on Linux x86-64,
AMD EPYC 9V74, CPU 8. Each series rotates the order for 12 runs per
revision, checking sampled result signatures. The driver doubles batches
until they take at least 15 ms. Product cases on main use substitution
on expanded expressions. The other three revisions use compiled plans.
Use phase 15 to isolate this change and phase 14 to assess the net effect
of both adaptive policies.

Some build and test jobs ran on separate cores during measurement.
Shared host load and code layout can affect these timings. The selector,
singleton path and split restriction were benchmarked together, so the
measurements do not isolate their individual contributions.

## Verification

An untimed run evaluated 1,025 consecutive inputs in each of the 17
product cases. All 17,425 results matched fresh graph evaluation.
Rotation restored 1,004 historical cofactors in 1,024 updates. Drift
restored none. A separate regression test cycles single writes through
ten positions with changing outside values. It checks a fresh fold at
each step and observes 63 probes and 961 skips in 1,024 updates. Another
test verifies recovery when a drifting stream changes to rotating values.
The synthetic worst-case test runs 2,048 opportunities with repeated
cache resets and checks the prefix bound after every step.

## Timings

Times are median nanoseconds per operation in series A. Each ratio
pair gives series A and B respectively, dividing the baseline time by
phase 16 time. Values above one favor phase 16. Small differences and
changes of direction across series warrant caution.

### Product workloads

| Case | Main | Phase 14 | Phase 15 | Phase 16 | vs main A / B | vs 14 A / B | vs 15 A / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| product-one | 205115.0 | 1420.5 | 1886.5 | 1930.0 | 106.277 / 114.818 | 0.736 / 1.002 | 0.977 / 0.979 |
| product-two | 221591.0 | 2449.5 | 2980.0 | 3176.0 | 69.77 / 75.021 | 0.771 / 1.053 | 0.938 / 1.014 |
| product-tie | 182954.5 | 3785.5 | 3942.5 | 4099.5 | 44.628 / 52.92 | 0.923 / 1.085 | 0.962 / 1.004 |
| product-dense | 158825.5 | 8872.0 | 9875.5 | 10358.5 | 15.333 / 24.327 | 0.856 / 1.201 | 0.953 / 1.046 |
| product-fraction | 204392.5 | 2339.0 | 2444.5 | 2465.0 | 82.918 / 93.763 | 0.949 / 1.071 | 0.992 / 1.113 |
| product-zero-held | 160234.5 | 1038.0 | 1258.0 | 1193.5 | 134.256 / 170.615 | 0.87 / 1.029 | 1.054 / 0.987 |
| product-zero-cross | 90851.0 | 1254.0 | 1365.5 | 1393.5 | 65.196 / 90.828 | 0.9 / 1.216 | 0.98 / 1.199 |
| product-zeros | 152903.5 | 1681.5 | 1526.5 | 1780.5 | 85.877 / 123.315 | 0.944 / 0.979 | 0.857 / 1.086 |
| product-rotate | 188933.0 | 5248.5 | 3009.5 | 3109.0 | 60.77 / 85.293 | 1.688 / 2.071 | 0.968 / 1.33 |
| product-hidden | 165083.0 | 2092.0 | 1719.5 | 1737.5 | 95.012 / 129.255 | 1.204 / 1.203 | 0.99 / 1.219 |
| product-rare | 214917.5 | 1123.0 | 1170.0 | 1224.5 | 175.514 / 190.626 | 0.917 / 1.045 | 0.955 / 0.967 |
| product-wave | 159847.5 | 1451.5 | 1258.5 | 1575.0 | 101.49 / 138.875 | 0.922 / 1.165 | 0.799 / 0.79 |
| product-pairs | 234676.5 | 2928.0 | 2565.5 | 3180.0 | 73.798 / 65.287 | 0.921 / 1.057 | 0.807 / 1.091 |
| product-overlap | 222048.5 | 4734.5 | 4123.5 | 5374.5 | 41.315 / 50.345 | 0.881 / 1.158 | 0.767 / 1.094 |
| product-disjoint | 215733.5 | 7756.5 | 4423.0 | 5793.5 | 37.237 / 40.067 | 1.339 / 1.399 | 0.763 / 0.991 |
| product-shrink | 236702.5 | 6138.0 | 2515.5 | 2729.0 | 86.736 / 82.849 | 2.249 / 2.562 | 0.922 / 1.088 |
| product-drift | 210964.0 | 4480.0 | 4396.0 | 4714.5 | 44.748 / 49.198 | 0.95 / 1.016 | 0.932 / 0.947 |

### Other workloads

| Case | Main | Phase 14 | Phase 15 | Phase 16 | vs main A / B | vs 14 A / B | vs 15 A / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| diff-expanded | 2040486.5 | 14537.0 | 12008.5 | 16851.5 | 121.086 / 149.858 | 0.863 / 1.004 | 0.713 / 1.068 |
| diff-shared | 8379854.5 | 111878.0 | 101116.0 | 96081.0 | 87.217 / 75.914 | 1.164 / 1.058 | 1.052 / 1.063 |
| subs-shared | 6583519.5 | 24510.0 | 19343.0 | 19898.5 | 330.855 / 257.579 | 1.232 / 1.044 | 0.972 / 1.047 |
| changing-shared | 6526814.5 | 1018121.0 | 850878.0 | 953754.0 | 6.843 / 7.312 | 1.067 / 1.02 | 0.892 / 1.027 |
| evaluate-expanded | 755758.5 | 35382.0 | 35935.5 | 35553.0 | 21.257 / 17.879 | 0.995 / 1.183 | 1.011 / 1.169 |
| evaluate-even | 356400.5 | 28681.5 | 26448.0 | 34206.0 | 10.419 / 11.817 | 0.838 / 1.199 | 0.773 / 1.139 |
| evaluate-derivative | 23363.5 | 9563.0 | 9031.0 | 9173.0 | 2.547 / 2.243 | 1.043 / 1.125 | 0.985 / 1.122 |
| second-derivative | 427525.5 | 21039.0 | 16890.0 | 18556.5 | 23.039 / 20.197 | 1.134 / 1.086 | 0.91 / 1.086 |
| warm-diff | 140417.0 | 8250.5 | 7680.5 | 8377.5 | 16.761 / 13.476 | 0.985 / 0.987 | 0.917 / 0.968 |
| warm-expand | 1523250.5 | 22059.5 | 17845.0 | 17814.0 | 85.509 / 63.3 | 1.238 / 0.941 | 1.002 / 0.983 |
| shared-expansion | 5470837.5 | 60244.5 | 51359.5 | 62191.5 | 87.968 / 63.571 | 0.969 / 1.017 | 0.826 / 1.015 |
| mixed-stream | 239828.5 | 144862.5 | 120242.0 | 131922.5 | 1.818 / 1.533 | 1.098 / 1.035 | 0.911 / 1.029 |
| warm-subs | 32338.5 | 5933.0 | 7061.0 | 5798.5 | 5.577 / 3.073 | 1.023 / 0.865 | 1.218 / 1.077 |
| warm-jacobian | 1272434.0 | 81580.5 | 82845.0 | 82512.0 | 15.421 / 9.539 | 0.989 / 0.805 | 1.004 / 1.044 |
| unrelated | 126320.5 | 8759.0 | 8404.5 | 9470.0 | 13.339 / 11.989 | 0.925 / 0.848 | 0.887 / 0.905 |
| changing-replacement | 10722.5 | 9195.0 | 8883.5 | 12457.5 | 0.861 / 1.012 | 0.738 / 0.821 | 0.713 / 0.969 |
| large-independent | 36766.5 | 26542.5 | 26408.0 | 29080.5 | 1.264 / 1.13 | 0.913 / 0.817 | 0.908 / 1.073 |
| changing-input | 196499.0 | 135955.0 | 123053.5 | 141437.5 | 1.389 / 1.137 | 0.961 / 0.933 | 0.87 / 1.063 |
| unique-diff | 15739.0 | 16055.5 | 13778.0 | 16826.5 | 0.935 / 1.014 | 0.954 / 1.016 | 0.819 / 1.008 |
| cold-cse | 240503.5 | 240664.0 | 181623.0 | 212322.0 | 1.133 / 1.015 | 1.133 / 1.036 | 0.855 / 1.013 |
| cold-expand-cse | 5836537.0 | 2244686.0 | 2119311.5 | 2424319.0 | 2.407 / 1.642 | 0.926 / 0.945 | 0.874 / 0.965 |
| warm-hessian | 234259.5 | 22073.5 | 25352.0 | 26677.5 | 8.781 / 8.013 | 0.827 / 0.972 | 0.95 / 0.956 |
| cold-single | 106508.0 | 90152.0 | 94753.0 | 107109.5 | 0.994 / 1.014 | 0.842 / 1.036 | 0.885 / 1.008 |
| numeric | 2559.0 | 2010.0 | 2211.5 | 2239.5 | 1.143 / 1.041 | 0.898 / 1.039 | 0.987 / 1.013 |
| api-one | 140883.0 | 2452.5 | 2482.0 | 2591.0 | 54.374 / 60.672 | 0.947 / 1.033 | 0.958 / 0.91 |
| api-both | 163541.0 | 31770.5 | 30736.0 | 33958.0 | 4.816 / 4.518 | 0.936 / 1.09 | 0.905 / 0.989 |
| api-alternating | 147699.0 | 17232.5 | 19099.5 | 16803.0 | 8.79 / 7.641 | 1.026 / 1.061 | 1.137 / 0.96 |
| api-blocks | 143028.5 | 17133.5 | 19189.5 | 16389.0 | 8.727 / 6.371 | 1.045 / 1.086 | 1.171 / 1.016 |
| api-repeat | 151661.0 | 358.5 | 278.0 | 298.0 | 508.93 / 462.106 | 1.203 / 1.005 | 0.933 / 1.165 |
| api-short | 188190.5 | 36368.0 | 46951.5 | 35191.5 | 5.348 / 4.354 | 1.033 / 0.995 | 1.334 / 1.085 |
| api-heavy-only | 182132.0 | 38004.0 | 37293.0 | 33264.5 | 5.475 / 4.225 | 1.142 / 0.94 | 1.121 / 0.979 |

## Interpretation

Phase 16 bounded unsuccessful probes. The two timing series do not
establish a speedup over phase 15. On drifting factors the time rose
by 7.2% and 5.6% respectively despite the reduction in history work.
The wave case took 25% and 27% longer. No product case beat phase 15
in both series. A reduction in lookup count alone is insufficient to
recommend enabling the new policy by default.

| Baseline | Faster cases A / B out of 48 | Median ratio A / B across 48 | Median ratio A / B across 17 products |
|---|---:|---:|---:|
| Main | 45 / 48 | 22.148 / 22.262 | 73.798 / 85.293 |
| Phase 14 | 18 / 35 | 0.952 / 1.036 | 0.922 / 1.085 |
| Phase 15 | 10 / 32 | 0.936 / 1.022 | 0.953 / 1.046 |

These are medians of individual case ratios with equal weight per case.
The direction of the median comparison changed between series against
both earlier product policies. The gains over phase 14 on shrinking
groups (2.25× and 2.56×), rotating values (1.69× and 2.07×) and
disjoint pairs (1.34× and 1.40×) persisted. Phase 15 already showed
gains on all three. The comparison with main includes the earlier
transition to compiled execution.
