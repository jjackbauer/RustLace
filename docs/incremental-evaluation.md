# Phase 11 · Incremental evaluation of exact polynomials

Use a compiled plan when repeatedly evaluating an admitted polynomial.
The plan owns its registers, so it survives eviction and a cache clear.
Each stream needs its own mutable plan. A single evaluation can still use
`Graph::evaluate`.

```rust
use lovelace_symbolics::{Expr, Rat, cache::SymbolicCache};

let f = Expr::add(Expr::sym("x"), Expr::pow(Expr::add(Expr::sym("y"), Expr::num(1)), Expr::num(8)));
let mut cache = SymbolicCache::default();
for _ in 0..3 { cache.expand(&f); }
let graph = cache.expanded_graph(&f).unwrap();
let mut plan = graph.compile().unwrap();
for x in 1..=3 {
    let result = plan.evaluate(&[("x", &Rat::from_i64(x)), ("y", &Rat::from_i64(4))]);
    assert_eq!(result, Some(Rat::from_i64(x + 390625)));
}
```

## Execution

The compiler assigns a register to each shared node in operand-first
order. It embeds nonnegative integer exponents in the instruction.
The first pass fills every register. Later calls compare the supplied
rationals and enqueue direct users of changed values. A min-heap orders
users by register index and a pending flag merges duplicate requests.
Every possible upstream change settles before a consumer runs. If a
new value equals the old one, no work flows from that register.
`last_evaluated()` counts arithmetic instructions, excluding input and
literal loads.

A warm update with k scheduled instructions visits their operands,
scans outgoing edges of changed values and pays O(k log(1+k)) heap work.
Binding validation uses pairwise duplicate checks and a linear lookup
per input. Numeric operations, equality and copies depend on operand size.
The plan preallocates the register array and queue. Rational values may
allocate internally. It clears working values after a failed update or
when total register payload exceeds 8,192 numerator and denominator limbs.
This limits retained working values after evaluation. It does not cap peak
arithmetic memory.

The engine automatically tries compilation on a recurring admitted
producer with a numeric substitution. The phase 10 answer cache still
handles repeated identical requests. Partial bindings and unsupported
operations retain symbolic fallback. Duplicate and missing bindings fail
through the direct API. Extra unique bindings are allowed.

The [Lean results](../proofs/incremental/README.md) justify skipping gates
under explicit assumptions. They also explain why interaction rank alone
cannot predict the speedup.

## Benchmark

With clean sibling worktrees for main (`4bb7f31`) and phase 10 (`9bd1d85`),
run from this checkout on a Linux host with CPU 8 available.

```sh
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase10
```

The [driver](../tools/cache-bench.rs) runs 24 identical Engine workloads
and two direct API comparisons. The latter evaluate the expanded
polynomial x + (y + 1)⁸. Main substitutes x then y into a tree, phase 10
uses Graph::evaluate and phase 11 reuses a plan. In api-one only x changes.
In api-both both variables change. The API comparisons exclude setup,
compilation and initial evaluation. The engine cases include interpreter
overhead. The evaluate-even case alternates signs in pairs for (x² + 1)⁶.

Times below are median nanoseconds per operation over nine rotating
runs per revision, pinned to CPU 8 on Linux x86-64, AMD EPYC 9V74,
Rust 1.100.1, release with thin LTO and one codegen unit. Each timed batch
doubles until it lasts at least 15 ms. Five sampled result signatures per
case must match across revisions. Speedup is baseline time divided by
phase 11 time. Small differences may reflect timing noise.

The last column gives the phase 10 comparison from a second independent
nine-run series. Both series matched all sampled signatures.

| Case | Main ns | Phase 10 ns | Phase 11 ns | vs main | vs phase 10 | Repeat vs phase 10 |
|---|---:|---:|---:|---:|---:|---:|
| diff-expanded | 1652926 | 12179 | 11963 | 138.17× | 1.018× | 1.026× |
| diff-shared | 6689276 | 86282 | 84441 | 79.218× | 1.022× | 1.022× |
| subs-shared | 4791775 | 19477 | 19840 | 241.521× | 0.982× | 0.977× |
| changing-shared | 5904508 | 842731 | 928908 | 6.356× | 0.907× | 0.942× |
| evaluate-expanded | 521134 | 35713 | 34123 | 15.272× | 1.047× | 1.081× |
| evaluate-even | 307412 | 30088 | 24134 | 12.738× | 1.247× | 1.266× |
| evaluate-derivative | 20296 | 9063 | 8796 | 2.307× | 1.03× | 0.981× |
| second-derivative | 321744 | 18295 | 16308 | 19.729× | 1.122× | 0.962× |
| warm-diff | 100023 | 8853 | 7411 | 13.497× | 1.195× | 1.016× |
| warm-expand | 1207440 | 20159 | 17190 | 70.241× | 1.173× | 0.952× |
| shared-expansion | 3977559 | 59265 | 49794 | 79.88× | 1.19× | 1.101× |
| mixed-stream | 200265 | 109349 | 106074 | 1.888× | 1.031× | 1.048× |
| warm-subs | 22931 | 5830 | 5538 | 4.141× | 1.053× | 1.02× |
| warm-jacobian | 928522 | 82849 | 80750 | 11.499× | 1.026× | 0.975× |
| unrelated | 98599 | 8412 | 7668 | 12.859× | 1.097× | 1.017× |
| changing-replacement | 9759 | 8789 | 8993 | 1.085× | 0.977× | 1.039× |
| large-independent | 31509 | 25937 | 29908 | 1.054× | 0.867× | 1.078× |
| changing-input | 143561 | 118451 | 127630 | 1.125× | 0.928× | 1.104× |
| unique-diff | 12206 | 12682 | 11771 | 1.037× | 1.077× | 1.064× |
| cold-cse | 174387 | 187911 | 175217 | 0.995× | 1.072× | 1.014× |
| cold-expand-cse | 4148639 | 1893712 | 1881943 | 2.204× | 1.006× | 1.009× |
| warm-hessian | 172587 | 18843 | 19827 | 8.705× | 0.95× | 1.056× |
| cold-single | 80774 | 77563 | 79312 | 1.018× | 0.978× | 1.014× |
| numeric | 1975 | 1920 | 1882 | 1.049× | 1.02× | 1.012× |
| api-one | 127665 | 30481 | 7633 | 16.725× | 3.993× | 4.009× |
| api-both | 128091 | 32243 | 32400 | 3.953× | 0.995× | 1.042× |

With y fixed, only the final addition needs to run after changing x.
This gave a reproducible fourfold gain over phase 10. Changing both
inputs left little work to skip. For evaluate-even, sign changes leave
the even powers unchanged, saving downstream multiplications and sums
on half the updates. Ordinary changing inputs gave smaller gains.

Partial substitution of the shared expression (changing-shared) took
10.2% and 6.1% longer than phase 10. That expression contains functions
outside the polynomial compiler and still runs the symbolic path.
These timings do not establish a cause. The large-independent result
reversed direction on repeat. Neither series measures the break-even
point for compilation on short streams.
