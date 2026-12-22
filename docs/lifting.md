# Phase 28 — Finding the smallest denominator for a polynomial stream

[Previous experiments](foundations.md) · [Proofs](../proofs/incremental/Lifting.lean) · [Implementation](../lovelace-symbolics/src/cache/plan/lifting.rs) · [Benchmark](../tools/lifting.rs) · [Grid data](lifting.csv) · [Quartic data](lifting-quartic.csv)

For the earlier quartic P(x) = 3x⁴ + 2x³ + 7x + 1 at x = i/3, the previous prototype scaled by 81. The new evaluator derives 27. Multiplication by 27 gives the integer polynomial i⁴ + 2i³ + 63i + 27. At i = 2 the numerator is 185, coprime to 27, so no smaller positive scale works. The same evaluator handles multivariable polynomial graphs over exact rationals along any fixed affine grid.

## Exact result

Write f(i) for the graph evaluated at inputs xⱼ(i) = aⱼ + i hⱼ for nonnegative integer i. Assume the graph gives a degree bound d. Write den for the positive denominator in reduced form. Then

$$
D = \operatorname{lcm}_{0\le i\le d} \operatorname{den}(f(i)),
\qquad D\mid c \iff \forall i\ge0,\; c f(i)\in\mathbb Z
$$

for every natural c. Thus D is the smallest positive common scale for the entire infinite stream. The degree bound is essential. A single sample of i/2 at zero would suggest scale one.

The graph propagates degree zero for constants and fixed inputs, one for moving inputs, maximum for sums, sum for products and multiplication by the exponent for powers. The discrete product rule uses a shifted factor, Δ(fg)(i) = Δf(i)g(i+1) + f(i)Δg(i). These rules ensure that the d-th difference is constant. If c clears the first d+1 samples it clears the first d differences. Induction on degree and repeated addition extend integrality to every sample. The converse follows by restricting to the prefix.

Lean verifies these closure laws, the minimum scale, the initial difference triangle, its future outputs and the quotient identity. The proofs are over mathematical sequences. Rust's register traversal, in-place loops, trailing-zero trimming, cancellation and allocation behavior are tested separately. The proofs make no claim of historical novelty or elapsed-time guarantees.

## Using the API

Given a cached graph with one input, a caller can obtain 128 exact samples spaced by thirds as follows.

```rust
use lovelace_symbolics::{Rat, cache::Graph};

fn samples(g: &Graph) -> Option<Vec<Rat>> {
    let step = Rat::one().div(&Rat::from_i64(3))?;
    let mut grid = g.compile()?.lift_grid(&[(&Rat::zero(), &step)])?;
    (0..128).map(|_| grid.next_value()).collect()
}
```

Pass one origin and stride pair per input in input_names order. The plan is consumed. Setup evaluates d+1 points, lifts the reduced numerators by D divided by each denominator, and forms the difference triangle with d(d+1)/2 integer subtractions. Only one row is retained. Each subsequent advance uses at most d integer additions, with normalization at output. A zero high difference removes one addition per step when all higher differences also vanish. Integer widths still grow with the sample index.

For P/Q, construct two streams over the same intended sample index. Use numerator.next_quotient(&mut denominator). If P = A/S and Q = B/T the result is AT/(SB). A zero B yields a division error and advances both streams, including at 0/0. Cancellation returns None without advancing. This covers quotients of polynomial plans. It does not automatically rewrite nested divisions or cancel poles.

The mathematical degree is unrestricted. This opt-in implementation declines any node bound above 256, seed numerator magnitude or common scale above 65,536 bits, failed seed evaluation, cancellation or axis count mismatch. The seed checks occur after individual evaluations. They do not bound every intermediate. Subsequent additions use arbitrary precision without the ordinary evaluator's per-power preflight. Keep ordinary evaluation when enforcing those per-sample refusal semantics, when inputs are irregular or when setup would dominate.

## Measurements

Observed ratios of median whole-stream times, rounded to two decimals. Each row uses f(x) = xᵈ + x + 1, starting at zero. The quotient row divides the degree-eight polynomial by the degree-four one. Both paths compile the retained graph and generate every canonical output. The ordinary path advances the inputs and calls evaluate_ordered. The new path includes seed evaluation, scale discovery and triangle construction.

| Degree | Step | Scale bits | 4 samples | 32 | 128 | 512 |
|---|---|---:|---:|---:|---:|---:|
| 4 | 1/3 | 7 | 0.54× | 2.88× | 4.29× | 5.06× |
| 8 | 1 | 1 | 0.27× | 1.30× | 2.20× | 2.71× |
| 8 | 1/3 | 13 | 0.28× | 1.85× | 3.37× | 4.11× |
| 8 | 1/65537 | 129 | 0.27× | 1.75× | 2.32× | 2.42× |
| 16 | 1/3 | 26 | 0.14× | 1.13× | 2.30× | 3.14× |
| 32 | 1/3 | 51 | 0.06× | 0.63× | 1.59× | 2.23× |
| 8 / 4 | 1/3 | 13 for numerator | 0.39× | 2.38× | 3.46× | 3.48× |

Lifting lost every four-sample comparison. At degree 32, four requested outputs cost 452,476 ns versus 26,594 ns because setup alone evaluated 33 samples. At degree eight, widening the scale from 13 to 129 bits cut the 512-sample gain from 4.11× to 2.42×. No automatic selection threshold was enabled.

### Same quartic as the earlier experiment

Median microseconds for the entire stream at step 1/3. The last column compares the earlier scaled integer implementation with the new general path. Horner and the specialization have the formula built in. Graph compilation is included for the two general paths.

| Samples | Horner | Specialized scale 81 | Ordinary plan | Lifted scale 27 | Ordinary / lifted | Specialized / lifted |
|---:|---:|---:|---:|---:|---:|---:|
| 4 | 12.54 | 25.74 | 31.44 | 50.47 | 0.62× | 0.51× |
| 16 | 59.80 | 38.08 | 141.35 | 58.74 | 2.41× | 0.65× |
| 128 | 503.60 | 148.71 | 1145.91 | 152.21 | 7.53× | 0.98× |
| 512 | 2028.11 | 530.97 | 4666.09 | 466.17 | 10.01× | 1.14× |

The 512-sample comparison against Horner was 4.35×. Timings cannot isolate the effect of a smaller scale from the other implementation differences. The comparison with the specialized prototype changes sign with length.

## Reproduction

Linux x86-64, AMD EPYC 9V74, Rust 1.100.1, Lean 4.33.1. The main suite alternates order over nine paired runs per case. The quartic rotates four implementations over twelve runs. Each measurement doubles batches from one to at least 6 ms and reports integer nanoseconds per stream. Shared host, no CPU affinity. Every main-suite output is checked against the ordinary plan before timing. The quartic driver checks every lifted sample against Horner and the specialization's final result at each length. Reported medians are estimates for these inputs.

```bash
(cd proofs/incremental && lean -o Foundations.olean Foundations.lean && LEAN_PATH=. lean Lifting.lean)
cargo test --workspace --exclude lovelace-desktop
cargo run --release -p lovelace-corpus
build_driver() {
    local checkout="$1" output="$2" release="$1/target/release"
    (cd "$checkout" && cargo build --release -p lovelace-symbolics) || return 1
    local paths=("-L" "dependency=$release/deps")
    while read -r dir; do paths+=("-L" "dependency=$dir"); done < <(find "$release/build" -name out)
    rustc --edition=2024 -O tools/lifting.rs "${paths[@]}" \
      --extern "lovelace_symbolics=$release/liblovelace_symbolics.rlib" -o "$output"
}
build_driver . ./target/lifting
./target/lifting > target/lifting.csv
./target/lifting quartic > target/lifting-quartic.csv
```

[Phase 29 — Adaptive representation selection](selection.md) compares finite streams against both execution paths.
