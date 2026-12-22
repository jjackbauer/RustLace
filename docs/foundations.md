# Which exact operations can RustLace skip?

[Lean proofs](../proofs/incremental/Foundations.lean) · [Rust driver](../tools/foundations.rs) · [Raw observations](foundations.csv)

The largest gain came from a common case in the rational kernel. Even when both denominators were one, addition computed a least common denominator and multiplication checked for cross-cancellation. Skipping these steps improved all eight measured streams. Sparse edge tracking alone had mixed results.

## Changes in the engine

**Phase 20.** Each changed register already visits every outgoing edge in topological order. For a patchable sum, append its source index once per edge, retaining duplicates. Once all predecessors settle, subtract each old value and add its replacement. This uses O(k) notifications and visits for k changed occurrences, plus the existing scheduling work. Previously, sparse patches inspected n arguments twice. Keep the previous crossover rule, 2k < n − 1. Dense updates still fold all n terms. Buffers retain capacity up to the largest prior batch for each sum. Reset clears pending notifications. The proof assumes the recorded pairs cover exactly the changed occurrences. It proves permutation independence over exact rationals, without verifying Rust's scheduler.

**Phase 23.** For integer addition, subtraction and multiplication, construct the result with denominator one. For a reduced fraction a/b and integer k, the exact identity gcd(a + kb, b) = gcd(a, b) permits direct construction. Canonical form holds even at zero. The general fraction path and budget checks remain in place.

## What made the difference?

Observed medians in nanoseconds per update, rounded down within each timed batch. Speedups are rounded ratios of medians against Phase 19. These timings are machine-dependent estimates. Arithmetic outputs are exact.

| Stream | Phase 19 | Sparse only | Kernel only | Both | Gain |
|---|---:|---:|---:|---:|---:|
| Sum 8, one change | 2104 | 2062 | 536 | 541 | 3.89× |
| Sum 64, one | 2074 | 2279 | 572 | 564 | 3.68× |
| Sum 120, one | 2200 | 2235 | 634 | 516 | 4.26× |
| Sum 120, four | 7690 | 7859 | 1647 | 1553 | 4.95× |
| Sum 120, one fractional | 2477 | 2466 | 1296 | 1143 | 2.17× |
| Sum 64, all | 60612 | 57617 | 12162 | 12426 | 4.88× |
| Product 64, one | 795 | 838 | 332 | 361 | 2.20× |
| Product 120, one | 906 | 927 | 404 | 460 | 1.97× |

Once the kernel got cheaper, avoiding scans at width 120 reduced the one-change median from 634 to 516 ns. The combined build also ran slower than the kernel-only build on both products. No product uses a sum buffer here. Code layout, register size and shared-host noise remain possible causes. Keep the kernel commit independently selectable. Repeat on larger mixed traces before promoting the buffer change.

## Independent experiments

**Phase 21.** A balanced 64-leaf tree uses six exact multiplies per point update, including changes through zero. The proof establishes refresh correctness. For a perfect tree of height h, at most min(k, 2^j) ancestors at depth j need rebuilding. The separate Lean bound on this sum gives fewer than 2k + (h − p)k charges when p = ceil(log2 k), 1 ≤ k ≤ 2^h. The prototype implements one leaf per call. A production batch would need to deduplicate shared ancestors.

| Changed leaf | Compiled plan, ns | Tree, ns |
|---|---:|---:|
| Fixed | 371 | 786 |
| Rotating through 64 | 1256 | 787 |

The specialized tree skips general binding validation and scheduling. This comparison measures two interfaces. The plan's cached cofactor wins on repeated positions. Neither strategy dominates.

**Phase 24.** Evaluate P(x) = 3x⁴ + 2x³ + 7x + 1 on x = i·a/b starting at zero. The fourth difference is constant. Each next row takes four additions. Lean proves the recurrence for arbitrary stable rows and the quartic for every rational origin and stride. Direct rational differences lose on thirds. Scaling by b⁴ gives integral samples because b⁴P(u/b) = 3u⁴ + 2u³b + 7ub³ + b⁴. Differences commute with scaling. Keep the row in signed integers and normalize only the emitted results.

| Step | Samples | Horner, ns | Rational differences, ns | Scaled differences, ns |
|---|---:|---:|---:|---:|
| 1 | 4 | 4922 | 8686 | 9571 |
| 1 | 16 | 18677 | 12597 | 14324 |
| 1 | 128 | 146495 | 50106 | 61501 |
| 1/3 | 4 | 13526 | 43430 | 24693 |
| 1/3 | 16 | 63059 | 96769 | 37027 |
| 1/3 | 128 | 538868 | 613889 | 132195 |

These are whole-stream times including the five initial samples for differences. Every output is materialized. At 128 thirds, scaling was 4.08× faster than Horner. At four thirds it lost by 1.83×. The prototype assumes the specified quartic. Five samples alone cannot certify an unknown function's degree. Neither prototype is wired into automatic plan selection.

## What the remaining proofs cover

- **22.** For three factors with additive widths and schoolbook cross costs, the pairwise cross terms agree. Charging intermediate writes breaks the tie in favor of combining the smaller outside factor with the middle one. Cancellation can invalidate this width model.
- **25.** Any consumer of ax + by is invariant under changes satisfying a·Δx + b·Δy = 0. A compiler still needs evidence that it can check the condition more cheaply than evaluation.
- **26.** Proved a strict reuse threshold and a lower bound attained by independent cheaper choices. Shared dependencies and bounded memory require a different model.
- **27.** At most seven stale calls per mistake with per-call excess bounded by C imply at most 7mC excess for m mistakes. This conditional accounting result supplies neither a bound on m nor a sublinear regret guarantee.

## Reproduction

Linux x86-64, AMD EPYC 9V74, Rust 1.100.1, Lean 4.33.1. Nine runs per build with alternating forward and reverse build order. Each sample doubles a batch from 16 until elapsed time reaches 10 ms. No CPU pinning. The first table excludes graph setup, alternates one and two (one and one third for the fractional case), and uses the sparse API even for the dense batch. The driver checks both alternating answers. The tree check includes zeros and negative factors. Grid checks compare each prefix through 48 samples and the scaled result at every benchmark length. The prototype suite ran separately in fixed order. The CSV labels false and true denote Horner and rational differences.

From the research checkout, use the same driver across revisions. For sparse only, start at 7326ce5 and restore just lovelace-symbolics/src/cache/plan.rs from 7569cdf. The kernel-only revision is 99ae82d. Both changes are present at 7569cdf. Use a separate target directory per build. The shell below accepts a checkout and an output binary path.

```bash
lean proofs/incremental/Foundations.lean
cargo test -p lovelace-symbolics -p lovelace-rational
cargo run --release -p lovelace-corpus
build_driver() {
    local checkout="$1" output="$2" release="$1/target/release"
    (cd "$checkout" && cargo build --release -p lovelace-symbolics) || return 1
    local paths=("-L" "dependency=$release/deps")
    while read -r dir; do paths+=("-L" "dependency=$dir"); done < <(find "$release/build" -name out)
    rustc --edition=2024 -O tools/foundations.rs "${paths[@]}" \
      --extern "lovelace_symbolics=$release/liblovelace_symbolics.rlib" -o "$output"
}
build_driver . ./target/measure
./target/measure
./target/measure alternatives
```
