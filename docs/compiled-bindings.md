# Phase 19 · Compiled bindings and sparse input updates

[Phase 18](incremental-costs.md) tracked changed product positions,
but the caller still supplied every name on every evaluation. With a
complete permutation of 64 names the old path made 4,096 name comparisons
before accounting for arithmetic. Reusing a validated layout reduces
that count to 64. Callers that already know which inputs changed can
also skip visiting the other values.

## Choosing an API

| EvaluationPlan method | Caller supplies | Binding work after setup |
|---|---|---|
| evaluate | Complete named bindings | O(n) for a repeated permutation |
| evaluate_ordered | Exactly n values in plan order | O(n) without name comparisons |
| evaluate_changes | k assignments by plan index | O(k) expected with a retained baseline |

The bounds count binding operations. They exclude rational sizes,
downstream graph evaluation, and the cost of finding changes upstream.
The [binding code](../lovelace-symbolics/src/cache/plan/bindings.rs)
and the [plan](../lovelace-symbolics/src/cache/plan.rs) use one shared
evaluation and cleanup path.

Named calls preserve the previous contract. Missing inputs and duplicate
names, including unused ones, return None. Distinct extra names remain
valid. A changed order or extra names trigger validation, with a small
linear search for at most four arguments and a temporary hash map
otherwise. A complete cached permutation costs one stored index per
input. Values and caller string references are never held in that map
between calls.

For a fixed stream resolve names once. In this example the graph has
exactly two inputs, x and y. Plan-local indices are stable across state
resets. Resolve them again on a different plan.

```rust
use lovelace_symbolics::{Rat, cache::Graph};

fn example(graph: &Graph) -> Option<Rat> {
    let mut plan = graph.compile()?;
    if plan.input_names().len() != 2 { return None; }
    let x = plan.input_index("x")?;
    let y = plan.input_index("y")?;
    let a = Rat::from_i64(2);
    let b = Rat::from_i64(3);
    let c = Rat::from_i64(5);
    let mut values = [&a; 2];
    values[y] = &b;
    plan.evaluate_ordered(&values)?;
    values[x] = &c;
    if plan.can_apply_changes() {
        plan.evaluate_changes(&[(x, &c)])
    } else {
        plan.evaluate_ordered(&values)
    }
}
```

Use input_names to enumerate the whole order. input_index is a linear
setup lookup. A sparse batch sets absolute values, with unchanged
positions omitted. The caller must include every change. An empty batch
reads the retained result. Indices below 64 use a bit mask for duplicate
detection. Higher indices use a temporary set. An uninitialized plan,
duplicate or invalid index, wrong ordered length, cancellation or
evaluation failure requires a complete refresh. Unlike the old early
return for duplicate names or cancellation, these errors also clear the
numeric baseline. The existing 8,192-limb retention limit can discard
state after returning a valid result. Check can_apply_changes before
sending another partial update.

The [Lean results](../proofs/incremental/README.md#phase-19-compiled-bindings-and-change-driven-evaluation)
characterize exact state reconstruction and amortized cost. For example,
omitting a changed factor behind a zero may preserve today's output and
still corrupt a later one. Matching a single answer is insufficient.

## Validation and reproduction

An untimed check ran 1,025 consecutive inputs in each of 37 streams.
Each of the named, ordered and sparse paths matched fresh graph
evaluation on all 37,925 calls. The sparse check reconstructed changes
from successive vectors and submitted them in reverse index order.
That reconstruction was outside the timed experiment.

Use main at `4ddd4f5` and phase 18 at `4655618` in sibling worktrees.
Run from this checkout with CPU 8 available.

```sh
cargo test -p lovelace-symbolics cache::plan
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase18
```

The [driver](../tools/cache-bench.rs) keeps 60 existing workloads and
adds eight. On the new ordered and sparse cases, phase 19 resolves the
layout and establishes its baseline before timing. Timed calls include
constructing the submitted batch. The sparse producer knows which index
changed. Dense submits all 64 indices. Reverse repeatedly supplies all
64 named bindings in reverse order. The ordered and single-change cases
at width 64 have the same logical inputs as product-steady64. Main
performs substitutions on expanded products. Phase 18 uses complete
named evaluation for all product cases. The comparison with
phase 18 isolates this phase. The old product rows use the same API on both.

Two series each use nine rotating release runs per revision on Linux
x86-64, AMD EPYC 9V74, CPU 8, Rust 1.100.1, thin LTO and one codegen
unit. Batches double until they last at least 15 ms. Each case checks
13 sampled result signatures across revisions. Other jobs ran on
separate cores during some measurements. Shared host load and code
layout can affect timing.

## Short streams including plan setup

The [short-stream driver](../tools/binding-stream.rs) compiles a fresh
plan for every stream, including the first complete named evaluation,
all further calls and dropping the plan. A pre-existing graph and the
input data are outside the timer. The first of n factors changes and
the rest equal one. On phase 19 the sparse variant resolves one index
and uses it after initialization. Phase 18 runs the named baseline in
both columns, timed separately. Results are median nanoseconds for an
entire stream, from nine runs per revision in alternating order on CPU 5.
The driver doubles batches to at least 8 ms. It was built with rustc
2024 edition, optimization, thin LTO and one codegen unit, linking each
release library and passing `--cfg bindings` only for phase 19.

| Inputs | Calls | 18 named | 19 named | Ratio | 18 named repeat | 19 sparse | Ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 1 | 10347 | 12161 | 0.85× | 8883 | 10020 | 0.89× |
| 10 | 2 | 11719 | 11490 | 1.02× | 12412 | 11508 | 1.08× |
| 10 | 4 | 20530 | 13429 | 1.53× | 17199 | 15594 | 1.10× |
| 10 | 8 | 24096 | 25910 | 0.93× | 25409 | 24180 | 1.05× |
| 10 | 32 | 71287 | 60810 | 1.17× | 71768 | 53314 | 1.35× |
| 64 | 1 | 100821 | 75840 | 1.33× | 99262 | 90570 | 1.10× |
| 64 | 2 | 120172 | 96121 | 1.25× | 97504 | 94305 | 1.03× |
| 64 | 4 | 120324 | 72300 | 1.66× | 141787 | 69540 | 2.04× |
| 64 | 8 | 202414 | 92516 | 2.19× | 223883 | 95812 | 2.34× |
| 64 | 32 | 551607 | 145568 | 3.79× | 645186 | 130763 | 4.93× |

At 64 inputs the sparse stream was 2.04× faster by four calls and
4.93× faster over 32 calls. At ten inputs, a single call was slower
and gains varied with stream length. Even the two baseline samples
differed. These observations do not give a universal crossover point.

## Timings

Times are medians in nanoseconds per operation. Each pair gives series
A and B respectively. Ratios divide baseline time by phase 19 time.
A value above one favors phase 19.

### New binding cases

| Case | Main A / B | Phase 18 A / B | Phase 19 A / B | vs main A / B | vs phase 18 A / B |
|---|---:|---:|---:|---:|---:|
| binding-ordered10 | 171651 / 171172 | 2064 / 1616 | 1320 / 1056 | 130.039 / 162.095 | 1.564 / 1.53 |
| binding-sparse10 | 165943 / 155313 | 1997 / 1470 | 1369 / 932 | 121.215 / 166.645 | 1.459 / 1.577 |
| binding-ordered32 | 5062734 / 3857747 | 4689 / 4685 | 2004 / 1326 | 2526.314 / 2909.311 | 2.34 / 3.533 |
| binding-sparse32 | 4548788 / 3807060 | 4760 / 4897 | 989 / 956 | 4599.381 / 3982.28 | 4.813 / 5.122 |
| binding-ordered64 | 28195126 / 26406745 | 17333 / 16162 | 2017 / 2020 | 13978.744 / 13072.646 | 8.593 / 8.001 |
| binding-sparse64 | 28406449 / 27942358 | 17622 / 15922 | 1028 / 1025 | 27632.732 / 27260.837 | 17.142 / 15.534 |
| binding-dense64 | 28373073 / 27460073 | 78290 / 60236 | 48261 / 49409 | 587.909 / 555.771 | 1.622 / 1.219 |
| binding-reverse64 | 32013481 / 29681933 | 17323 / 14813 | 2291 / 2223 | 13973.584 / 13352.197 | 7.561 / 6.664 |

### Earlier product cases

| Case | Main A / B | Phase 18 A / B | Phase 19 A / B | vs main A / B | vs phase 18 A / B |
|---|---:|---:|---:|---:|---:|
| product-one | 165776 / 159177 | 1518 / 1385 | 1084 / 1135 | 152.93 / 140.244 | 1.4 / 1.22 |
| product-two | 171000 / 171756 | 2958 / 2076 | 1836 / 1978 | 93.137 / 86.833 | 1.611 / 1.05 |
| product-tie | 188416 / 160913 | 4015 / 2810 | 2555 / 2599 | 73.744 / 61.913 | 1.571 / 1.081 |
| product-dense | 186213 / 160166 | 10141 / 7340 | 7078 / 7234 | 26.309 / 22.141 | 1.433 / 1.015 |
| product-fraction | 176429 / 169619 | 2419 / 1874 | 2079 / 1840 | 84.862 / 92.184 | 1.164 / 1.018 |
| product-zero-held | 195874 / 160854 | 1197 / 922 | 809 / 694 | 242.119 / 231.778 | 1.48 / 1.329 |
| product-zero-cross | 95986 / 83405 | 1514 / 1069 | 1178 / 800 | 81.482 / 104.256 | 1.285 / 1.336 |
| product-zeros | 190599 / 166746 | 1986 / 1510 | 1112 / 1147 | 171.402 / 145.376 | 1.786 / 1.316 |
| product-rotate | 160491 / 156308 | 3223 / 2637 | 2065 / 2108 | 77.72 / 74.15 | 1.561 / 1.251 |
| product-hidden | 160883 / 162586 | 2075 / 1487 | 1152 / 1181 | 139.655 / 137.668 | 1.801 / 1.259 |
| product-rare | 176786 / 160891 | 1281 / 987 | 695 / 680 | 254.368 / 236.604 | 1.843 / 1.451 |
| product-wave | 157746 / 162439 | 1399 / 1193 | 900 / 998 | 175.273 / 162.765 | 1.554 / 1.195 |
| product-pairs | 169405 / 174218 | 2439 / 2552 | 2116 / 2263 | 80.059 / 76.985 | 1.153 / 1.128 |
| product-overlap | 170728 / 184960 | 3911 / 3744 | 3476 / 4081 | 49.116 / 45.322 | 1.125 / 0.917 |
| product-disjoint | 203152 / 171740 | 5206 / 4279 | 3990 / 4256 | 50.915 / 40.352 | 1.305 / 1.005 |
| product-shrink | 170915 / 185385 | 2403 / 2475 | 1935 / 1931 | 88.328 / 96.005 | 1.242 / 1.282 |
| product-drift | 178644 / 179277 | 4597 / 3831 | 4226 / 3526 | 42.273 / 50.844 | 1.088 / 1.087 |
| product-mobile32 | 171754 / 184897 | 5227 / 4081 | 3961 / 4844 | 43.361 / 38.17 | 1.32 / 0.842 |
| product-mobile256 | 171291 / 169903 | 4486 / 4359 | 4978 / 4168 | 34.41 / 40.764 | 0.901 / 1.046 |
| product-mobile1024 | 187864 / 166399 | 6257 / 4791 | 6467 / 4501 | 29.05 / 36.969 | 0.968 / 1.064 |
| product-mobile8192 | 203056 / 196816 | 8222 / 8305 | 10944 / 7525 | 18.554 / 26.155 | 0.751 / 1.104 |
| product-ratio512 | 167354 / 169796 | 9436 / 9152 | 10622 / 8745 | 15.755 / 19.416 | 0.888 / 1.047 |
| product-cancel512 | 216614 / 186031 | 8301 / 8557 | 7930 / 8682 | 27.316 / 21.427 | 1.047 / 0.986 |
| product-retained256 | 163473 / 169571 | 7590 / 6887 | 8648 / 6588 | 18.903 / 25.739 | 0.878 / 1.045 |
| product-retained1024 | 181206 / 170476 | 13223 / 9831 | 12690 / 9652 | 14.279 / 17.662 | 1.042 / 1.019 |
| product-stable1024 | 173632 / 165920 | 1867 / 1635 | 1585 / 1229 | 109.547 / 135.004 | 1.178 / 1.33 |

### Wide product cases

| Case | Main A / B | Phase 18 A / B | Phase 19 A / B | vs main A / B | vs phase 18 A / B |
|---|---:|---:|---:|---:|---:|
| product-drift32 | 4292187 / 3784571 | 9003 / 6783 | 4091 / 3994 | 1049.178 / 947.564 | 2.201 / 1.698 |
| product-drift64 | 27210085 / 26834503 | 20937 / 17381 | 4700 / 5608 | 5789.38 / 4785.04 | 4.455 / 3.099 |
| product-steady64 | 26533391 / 26809946 | 15591 / 15237 | 2241 / 2169 | 11839.978 / 12360.51 | 6.957 / 7.025 |

### Other cases

| Case | Main A / B | Phase 18 A / B | Phase 19 A / B | vs main A / B | vs phase 18 A / B |
|---|---:|---:|---:|---:|---:|
| diff-expanded | 1670531 / 1899423 | 12018 / 11160 | 13357 / 12470 | 125.068 / 152.319 | 0.9 / 0.895 |
| diff-shared | 8016460 / 6601272 | 80406 / 82440 | 93656 / 81639 | 85.595 / 80.859 | 0.859 / 1.01 |
| subs-shared | 4702315 / 4884776 | 23513 / 19429 | 26337 / 19206 | 178.544 / 254.336 | 0.893 / 1.012 |
| changing-shared | 5538866 / 5226640 | 947909 / 768159 | 985940 / 958056 | 5.618 / 5.455 | 0.961 / 0.802 |
| evaluate-expanded | 631963 / 538689 | 34082 / 33460 | 33486 / 36267 | 18.872 / 14.853 | 1.018 / 0.923 |
| evaluate-even | 357289 / 308610 | 28889 / 24663 | 32613 / 24486 | 10.955 / 12.604 | 0.886 / 1.007 |
| evaluate-derivative | 23064 / 22003 | 10148 / 8480 | 9487 / 8426 | 2.431 / 2.611 | 1.07 / 1.006 |
| second-derivative | 358153 / 308205 | 23172 / 16438 | 22047 / 16708 | 16.245 / 18.447 | 1.051 / 0.984 |
| warm-diff | 124363 / 101210 | 8557 / 7361 | 8419 / 7599 | 14.772 / 13.319 | 1.016 / 0.969 |
| warm-expand | 1182762 / 1234946 | 22416 / 18595 | 25490 / 18498 | 46.401 / 66.761 | 0.879 / 1.005 |
| shared-expansion | 3944919 / 3876216 | 53235 / 66547 | 72595 / 57873 | 54.341 / 66.978 | 0.733 / 1.15 |
| mixed-stream | 206344 / 208651 | 126125 / 127145 | 125563 / 112717 | 1.643 / 1.851 | 1.004 / 1.128 |
| warm-subs | 24381 / 24950 | 8386 / 5604 | 5925 / 5966 | 4.115 / 4.182 | 1.415 / 0.939 |
| warm-jacobian | 984691 / 961279 | 110826 / 86945 | 78629 / 80892 | 12.523 / 11.883 | 1.409 / 1.075 |
| unrelated | 110707 / 102851 | 7683 / 8009 | 7389 / 7568 | 14.983 / 13.59 | 1.04 / 1.058 |
| changing-replacement | 9402 / 10212 | 12227 / 8648 | 8679 / 9393 | 1.083 / 1.087 | 1.409 / 0.921 |
| large-independent | 33104 / 30546 | 26252 / 24142 | 24230 / 24719 | 1.366 / 1.236 | 1.083 / 0.977 |
| changing-input | 155871 / 158852 | 144008 / 110321 | 160104 / 109653 | 0.974 / 1.449 | 0.899 / 1.006 |
| unique-diff | 12017 / 12628 | 17426 / 11998 | 11403 / 11826 | 1.054 / 1.068 | 1.528 / 1.015 |
| cold-cse | 165667 / 178237 | 238322 / 167989 | 186963 / 175426 | 0.886 / 1.016 | 1.275 / 0.958 |
| cold-expand-cse | 6118484 / 4322716 | 2491326 / 1800933 | 1711847 / 1737765 | 3.574 / 2.488 | 1.455 / 1.036 |
| warm-hessian | 243172 / 187508 | 24893 / 17896 | 20486 / 20976 | 11.87 / 8.939 | 1.215 / 0.853 |
| cold-single | 107906 / 79812 | 93300 / 79316 | 74518 / 85376 | 1.448 / 0.935 | 1.252 / 0.929 |
| numeric | 2816 / 2021 | 1911 / 1917 | 1974 / 2856 | 1.427 / 0.708 | 0.968 / 0.671 |
| api-one | 141514 / 135521 | 2542 / 2201 | 2189 / 2425 | 64.648 / 55.885 | 1.161 / 0.908 |
| api-both | 133925 / 130147 | 35185 / 31220 | 30875 / 30794 | 4.338 / 4.226 | 1.14 / 1.014 |
| api-alternating | 171659 / 132588 | 16651 / 17254 | 17669 / 16849 | 9.715 / 7.869 | 0.942 / 1.024 |
| api-blocks | 142963 / 127886 | 20409 / 16273 | 22449 / 16100 | 6.368 / 7.943 | 0.909 / 1.011 |
| api-repeat | 132804 / 127707 | 336 / 277 | 271 / 262 | 490.052 / 487.431 | 1.24 / 1.057 |
| api-short | 146902 / 124417 | 36266 / 33075 | 43131 / 35972 | 3.406 / 3.459 | 0.841 / 0.919 |
| api-heavy-only | 129187 / 131317 | 34333 / 31185 | 33929 / 32481 | 3.808 / 4.043 | 1.012 / 0.96 |

## Interpretation

With one change among 64 inputs, the named path improved 6.96× and
7.03× over phase 18, ordered input improved 8.59× and 8.00×, and sparse
assignment improved 17.14× and 15.53×. Within phase 19 the median times
for these equivalent calls were 2.24 / 2.17 microseconds named,
2.02 / 2.02 ordered and 1.03 / 1.03 sparse. Sparse thus roughly halved
the time again relative to ordered input. Updating all 64 inputs
reduced the gain over phase 18 to 1.62× and 1.22×.

| Comparison | Cases faster A / B | Median ratio A / B |
|---|---:|---:|
| All 68 vs main | 66 / 66 | 44.88 / 43.04 |
| All 68 vs phase 18 | 51 / 50 | 1.197 / 1.046 |
| Original 60 vs phase 18 | 43 / 42 | 1.147 / 1.019 |

Case ratios are equally weighted. The large ratios against main include
all prior optimizations. All eight added cases beat phase 18 in both
series. Some older workloads regressed. The short API case took 19%
and 9% longer and expanded differentiation took 11% and 12% longer.
The benchmark does not establish the cause of each timing change.
For callers with a full vector already in hand, measuring the cost of
finding changes is important before choosing sparse updates.
