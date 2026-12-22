# Phase 29 — When does selecting a representation pay?

[Proofs](../proofs/incremental/Selection.lean) · [Rust API](../lovelace-symbolics/src/cache/plan/selection.rs) · [Final measurements](selection.csv) · [Previous phase](lifting.md)

On a mix of 47 finite streams, choosing a representation once per stream took 22.190 ms in total. Phase 28 took 51.382 ms with ordered evaluation and 23.154 ms with lifting. Choosing the fastest measured Phase 28 path for each case in hindsight took 22.015 ms. The selector came within 0.8% of that reference on this mix.

## What Lean proves

For direct cost B(n) = b₀ + n b₁ and alternative cost L(n) = l₀ + n l₁ with extra dispatch cost h, suppose l₀ + h ≥ b₀. Switching pays exactly when

$$
n (b_1-l_1) > l_0 + h - b_0.
$$

A forecast can be wrong. If absolute forecast errors are bounded by eᵦ and eₗ, a predicted saving above eᵦ + eₗ + h certifies an actual gain. Choosing the cheaper estimate incurs at most eᵦ + eₗ + h excess over the cheaper actual path. This is conditional. We have no universal error bound for native timings.

The portfolio theorem covers heterogeneous streams. For each stream let m be the lower of its two actual path costs. Add dispatch cost and the selected path's excess over m. **Selection beats both fixed policies exactly when that total is less than each fixed policy's aggregate excess over m.** A workload on which a single strategy always wins offers no such opportunity with nonnegative overhead. The theorem compares two policies at a time. The empirical hindsight column also includes sparse execution where available.

The 20 Lean theorems include the decision inequalities, the aggregate identity, the paired rule and exact scaled output using Phase 28's sequence proofs. They prove optimality for the stated cost proxy and semantic agreement under the theorems' hypotheses. Rust scheduling, allocation, cancellation and timing require separate tests.

## Implementation

The caller supplies an affine grid and a finite horizon. A plan chooses once at construction. The old APIs retain their behavior.

```rust
use lovelace_symbolics::{Rat, cache::Graph};

fn thirds(graph: &Graph, count: usize) -> Option<Vec<Rat>> {
    let zero = Rat::zero();
    let step = Rat::one().div(&Rat::from_i64(3))?;
    let axes = [(&zero, &step)];
    let mut stream = graph.compile()?.adaptive_grid(&axes, count)?;
    (0..count).map(|_| stream.next_value()).collect()
}
```

- For degree bound d the revised model charges S(d) = 96(d+1) + d(d+1) + 128 units for construction. This counts d+1 samples, two units per triangle subtraction and a fixed conversion allowance. Estimated direct and lifted costs per sample are 96 and 32 units. The guard is n > floor(S(d)/64). Ties stay direct.
- If direct execution is selected, use evaluate_changes after the initial complete binding when n > 1 and twice the moving input count plus one is below the input count. Otherwise use evaluate_ordered. The existing evaluator can still reuse unchanged registers in both cases. Sparse mode rebinds fully after a state eviction.
- For P/Q use numerator.adaptive_quotient(axes, denominator, other_axes, count). Pass the resulting pair to next_quotient. The joint guard requires enough samples for both seed sets and n > floor((S(a)+S(b))/128) for degrees a and b. Two lifted rows stay factored until one final normalization. Zero divisors consume one point and report an error, including at 0/0. An independently selected pair remains supported.
- If lifting declines, direct evaluation restarts at the original coordinates. The Phase 28 degree and seed limits still apply. Cancellation during iteration ends the finite stream. Lifted execution omits per-sample power preflight after seeding. Keep ordinary execution for irregular input or strict per-sample budget checks.

The coefficients are engineering estimates informed by pilot measurements. They use dimensionless units. The model does not inspect changing limb widths, predict cancellations, or retune while a stream runs. It requires a known length.

## How the policy changed

1. The [35-case pilot](selection-pilot.csv) lifted only for n > 2(d+1)+4. Degree 7 at step 1/5 and length 20 took 155,384 ns while Phase 28 lifting took 96,785 ns. The revised model charges the quadratic triangle explicitly while allowing more savings per emitted sample.
2. The [43-case trial](selection-independent.csv) added eight cases. For degrees 11 and 3 at step 1/7 over 20 samples, independent selection mixed direct and lifted execution. It cost 316,711 ns versus 219,781 ns for lifting both. The joint rule lets the two rows share the decision.
3. The final suite retained both quotient policies in one executable and added four new quotient cases. On those four, joint selection took 1.309 ms versus 1.436 ms independently, winning three. Across all ten quotients it took 4.238 ms versus 4.546 ms, winning seven. On the original 11/3 case the joint path took 253,347 ns versus 316,886 ns independently and 223,825 ns with forced Phase 28 lifting. The joint rule recovered part of the loss. Earlier cases informed the model. Only the last four cases were new to this round.

## Benchmarks

Times below sum the nine-run median for each complete stream, once per case. Ratios divide the baseline total by the adaptive total. The geometric mean weights per-case ratios equally. Wins count strictly lower adaptive medians, including small differences within noise.

| Baseline | Total ms | Ratio | Geometric mean | Adaptive wins |
|---|---:|---:|---:|---:|
| main, public eval_at | 328.048 | 14.78× | 11.97× | 47/47 |
| main, extract coefficients once and reuse Horner | 117.883 | 5.31× | 4.18× | 47/47 |
| Phase 28, ordered | 51.382 | 2.32× | 1.68× | 41/47 |
| Phase 28, lifted | 23.154 | 1.04× | 1.26× | 29/47 |
| Phase 28, best measured path per case | 22.015 | 0.99× | 0.99× | 23/47 |
| Phase 29, adaptive | 22.190 | 1.00× | 1.00× | — |

The main comparison includes all earlier engine improvements. Only the Phase 28 comparison helps isolate selection. Phase 28 required the caller to choose. Its hindsight result is a reference calculated from separate observations. The small aggregate gain over always lifting is workload-dependent. Summing raw timings by repetition index gave a lifted-to-adaptive ratio above one in seven of nine repetitions, ranging from 0.60 to 1.61. These are noisy shared-host timings. No universal speedup or statistical significance is claimed.

| Example, step 1/3 unless specified | Ordered ns | Lifted ns | Adaptive ns |
|---|---:|---:|---:|
| Degree 32, 4 outputs | 28,995 | 473,922 | 30,639 |
| Degree 32, 32 outputs | 400,326 | 659,767 | 389,060 |
| Degree 32, 512 outputs | 6,156,043 | 2,835,164 | 2,831,294 |
| Degree 27, 60 outputs, step 1/5 | 1,153,399 | 891,849 | 1,043,105 |
| Degree 8, 32 inputs, 12 outputs | 125,030 | 118,078 | 112,642 |

The last row's Phase 28 sparse path took 109,652 ns. At degree 27, both the selector and the forced path use lifting, yet measured times differ by 17%. The result alone does not identify a cause.

## Reproduction

The [driver](../tools/selection.rs) compiles against three revisions. The [runner](../tools/selection.py) checks every emitted rational against Python Fraction before timing. It rotates method order across nine repetitions, doubling batches to at least 4 ms and reporting integer nanoseconds per stream. Each stream starts at zero with step 1/b and evaluates xᵈ + x + w. For width w = 32 the graph contains 31 additional fixed inputs equal to one. Main receives their constant sum because eval_at is univariate. Quotients divide by xᑫ + x + 1. Expression construction and graph admission are outside timing. Plan compilation, dispatch, seeding, input advancement and output materialization are inside. Main's eval_at rebuilds coefficients at each point. The second main control uses poly_coeffs once per stream. The standalone main baselines use the main revision's own rational arithmetic.

Linux x86-64, AMD EPYC 9V74, Rust 1.100.1, Lean 4.33.1. Run from the Phase 29 checkout using separate worktrees and default Cargo target directories. The historical CSVs preserve the superseded models. The commands reproduce the final policy.

```bash
git worktree add --detach ../main29 4ddd4f57e8ce0ded4f5f2099c7883e5568003ee1
git worktree add --detach ../p28 ed7fe4c9169afb4bf18be24a327fcb3b5d23c1be
(cd proofs/incremental && lean -o Foundations.olean Foundations.lean && LEAN_PATH=. lean -o Lifting.olean Lifting.lean && LEAN_PATH=. lean Selection.lean)
cargo test --workspace --exclude lovelace-desktop
cargo run --release -p lovelace-corpus
python tools/selection.py ../main29 ../p28 . > target/selection.csv
python tools/selection_summary.py target/selection.csv
```

The recorded run passed all 5,632 non-desktop workspace tests and 236 corpus cases. Lean checked 20 new theorems. Formatting, Clippy with warnings denied for lovelace-symbolics, architecture checks and agent contract checks passed.

[Phase 30 mathematics](online-selection.md) studies unknown stopping times, sample retention and bounds on the cost of conversion.
