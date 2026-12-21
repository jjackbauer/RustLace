# Reusing symbolic work

An engine can now reuse `diff`, `subs` and `expand` results within one
expression and across later evaluations. Jacobians and Hessians share the
derivative cache, including across rows. The interpreter still evaluates
every argument, checks arity and types, and runs user functions and output
operations each time. Reuse only starts once a pure transformation has
received its values.

For example, let `f=(x+y+z)^4` and `g=sin(f)+cos(f)+exp(f)` for symbolic
x, y and z. The three functions share the same expansion of f. The first
`expand(g)` can reuse that work even in a fresh engine. Subsequent calls
can also reuse the complete result if it fits the cache.

## Dependencies and lifetime

Keys contain the operation, the complete evaluated input tree and the
relevant arguments. Reassigning an unrelated script variable leaves a
result usable. Changing the input tree or differentiation variable changes
the key. Script variables hold values, so reassigning x does not retroactively
rewrite an expression stored earlier in f.

For substitution the lookup checks which branches contain the target.
For instance, changing k in `subs((y+z)^4+x^3,x,k)` preserves the result
for the first summand. The second needs the new replacement. This test
includes formal derivative arguments because substitution traverses them.
Free-symbol discovery follows different binding rules.

Each engine has 128 slots allocated on demand. A hash selects one slot,
and a hit requires full structural equality. Cancellation is checked before
lookup and before storing a computed result.

The Rust API exposes `lovelace_symbolics::cache::SymbolicCache` for direct use.
Hosts can call `Engine::clear_symbolic_cache()` without changing variables
or the engine revision. Existing standalone symbolic functions continue to
work without persistent state. No entries are shared between engines or
written to disk.

## Phase 10 · Executing directly on a graph

Consider `subs(expand(g),x,k)`. Once the engine has admitted the expansion,
it reads that immutable graph directly. It substitutes k in the shared
expansion of f once during the walk. All three functions use that result.
The next k gets its own walk. If the same consumer recurs, a second
observation can also admit its complete answer.

The interpreter recognizes `diff` or `subs` consuming a cached `expand`,
`diff` or `subs` call with named symbolic inputs. For standalone calls it can read
hits without first copying the named expression. Standalone substitutions
with a variable replacement use ordinary dispatch to avoid a second cache
probe when that value changes. Variables
are looked up in the current scope each time. Replacements on this path
may be symbolic or integer bindings, or nonnegative integer literals
that fit i64. Calls with user-defined functions, an active progress sink,
unsupported arguments or a cache miss use ordinary dispatch.

The symbolic walk memoizes shared non-leaf nodes for one transformation.
It shares the tree kernel's product, power and unary chain rules. It still
builds owned expressions for the public result, factors needed in a
derivative and syntax-sensitive operations such as formal derivatives and
piecewise guards. Expansion itself still uses the existing kernel on a miss.

Each producer entry can retain one additional consumer answer. Reuse
requires the same live graph root, variable, operation and replacement
value. The extra answer has its own 256-unit allowance for parameters
and graph storage, with the same 2,048-unit traversal cap as phase 9.
Eviction releases the entry and its consumer together.

### Rust API

`SymbolicCache::expanded_graph`, `derivative_graph` and `substituted_graph`
return an optional immutable `Graph` handle for an admitted result.
`diff_graph` and `substitute_graph` accept that handle. Hosts can hold it
through eviction or an engine cache clear. The nodes remain live until
the last owner releases them. Use `Graph::expression()` for an owned tree.

`Graph::evaluate` accepts bindings such as `&[("x", &a), ("y", &b)]` where
a and b are exact rationals. It evaluates sums, products and nonnegative
integer powers directly on the graph. It returns `None` for missing or
duplicate bindings, unsupported nodes, power limits or cancellation.
Numeric substitution uses this evaluator when all symbols are bound by
one replacement. Partial substitutions keep symbolic terms.

For recurring numeric inputs, [phase 11](incremental-evaluation.md) adds
`Graph::compile()` and incremental execution for admitted polynomials.

[Phase 12](adaptive-execution.md) chooses the execution mode on each update
and reuses cached totals for sparsely changing sums.

[Phase 13](incremental-products.md) updates long products and handles changes
to and from zero factors.

[Phase 14](grouped-products.md) reuses unchanged factors across updates
to a group of product positions, including changes behind a zero.

[Phase 15](adaptive-groups.md) resizes recurring groups and validates
older cofactors against the current values of the other factors.

[Phase 16](bounded-policy.md) limits unsuccessful history probes and
periodically retries after falling back to ordinary group updates.

[Phase 17](limb-costs.md) uses operand widths to choose how to recover
the unchanged product on eligible misses.

[Phase 18](incremental-costs.md) maintains the same cost estimates
from changed operand positions.

[Phase 19](compiled-bindings.md) reuses validated name layouts and adds
ordered vectors and sparse updates to compiled evaluation plans.

### Phase 10 benchmark

Use separate worktrees of main at `4bb7f31` and phase 9 at `fd67fe8`.
From the phase 10 checkout run the following on Linux with CPU 8 available.

```sh
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase9
```

The [driver](../tools/cache-bench.rs) uses identical Engine calls on each
checkout. It checks five sampled result signatures per workload, including
typed display and tree structure with both lazy numeric representations
populated. Times are median nanoseconds per operation over nine rotating
release runs on an AMD EPYC 9V74, Rust 1.100.1, thin LTO, one codegen unit.
Timed batches double until they take at least 15 ms. The final column
reports an independent repeat of all nine runs. Ratios above one favor
phase 10.

| New workload | Script | Input pattern |
|---|---|---|
| diff-expanded | `diff(expand(f),x)` | Fixed |
| diff-shared | `diff(expand(g),x)` | Fixed |
| subs-shared | `subs(expand(g),x,y)` | Fixed |
| changing-shared | `subs(expand(g),x,k)` | New k each call |
| evaluate-expanded | `subs(expand(u),x,k)` | New k each call |
| evaluate-derivative | `subs(diff(u,x),x,k)` | New k each call |
| second-derivative | `diff(diff(g,x),y)` | Fixed |

Here `u=(x+1)^8`. Fixed cases measure warm reuse including consumer
answers. Changing cases include a host variable write and fresh execution
on the retained graph. The remaining controls use the phase 8 and 9
definitions below.

| Workload | Main (ns) | Phase 9 (ns) | Phase 10 (ns) | vs main | vs phase 9 | Repeat vs phase 9 |
|---|---:|---:|---:|---:|---:|---:|
| diff-expanded | 1,619,761 | 21,555 | 11,366 | 142.509× | 1.896× | 2.004× |
| diff-shared | 6,581,510 | 3,181,518 | 80,092 | 82.174× | 39.723× | 32.194× |
| subs-shared | 4,594,198 | 802,752 | 17,936 | 256.144× | 44.756× | 38.857× |
| changing-shared | 5,788,657 | 1,681,802 | 758,344 | 7.633× | 2.218× | 2.173× |
| evaluate-expanded | 537,177 | 61,698 | 34,755 | 15.456× | 1.775× | 1.69× |
| evaluate-derivative | 20,518 | 13,932 | 8,683 | 2.363× | 1.605× | 1.572× |
| second-derivative | 315,934 | 21,314 | 16,209 | 19.491× | 1.315× | 1.274× |
| warm-diff | 96,253 | 8,194 | 7,800 | 12.34× | 1.051× | 1.18× |
| warm-expand | 1,202,326 | 17,062 | 17,247 | 69.712× | 0.989× | 0.981× |
| shared-expansion | 4,059,247 | 52,371 | 51,903 | 78.208× | 1.009× | 0.989× |
| mixed-stream | 201,565 | 105,634 | 105,217 | 1.916× | 1.004× | 1.043× |
| warm-subs | 24,265 | 7,764 | 5,483 | 4.425× | 1.416× | 1.352× |
| warm-jacobian | 913,488 | 77,087 | 79,419 | 11.502× | 0.971× | 0.976× |
| unrelated | 96,343 | 8,599 | 7,400 | 13.019× | 1.162× | 1.114× |
| changing-replacement | 9,640 | 9,009 | 8,404 | 1.147× | 1.072× | 1.109× |
| large-independent | 31,147 | 24,744 | 24,109 | 1.292× | 1.026× | 0.993× |
| changing-input | 133,591 | 119,318 | 109,025 | 1.225× | 1.094× | 1.075× |
| unique-diff | 11,618 | 16,744 | 11,487 | 1.011× | 1.458× | 1.06× |
| cold-cse | 168,718 | 176,901 | 158,680 | 1.063× | 1.115× | 1.153× |
| cold-expand-cse | 4,057,669 | 1,856,889 | 1,790,808 | 2.266× | 1.037× | 1.069× |
| warm-hessian | 161,331 | 17,878 | 17,607 | 9.163× | 1.015× | 1.029× |
| cold-single | 72,132 | 78,738 | 79,113 | 0.912× | 0.995× | 0.945× |
| numeric | 1,928 | 1,992 | 1,852 | 1.041× | 1.076× | 1.038× |

For fixed shared substitution the first round measured 17.94 µs, down
from 802.75 µs on phase 9. That gain includes reusing the final answer.
When k changed on every call, the shared substitution took 758.34 µs
instead of 1,681.80 µs. Both rounds showed a speedup above 2.1× in
that case. Exact evaluation of the expanded univariate polynomial was
1.69–1.78× faster than phase 9 across the two rounds.

The warm Jacobian control took roughly 2–3% longer than phase 9 in both
rounds. Standalone warm expansion was 1–2% slower. This change targets
chained symbolic calls. Small differences on the shared host and cases
where the two rounds disagree should be interpreted cautiously.

## Phase 9 · Adaptive admission and persistent expression DAGs

The first request for an ordinary key records a fingerprint in a 256-slot
history. A second observation before that history slot is overwritten
qualifies the result for storage. A stream of unique keys can change the
history without displacing resident results. Two kinds of subexpression
can use an empty slot immediately because they can be useful within one
walk or across changing replacements. They are nested powers during
differentiation or expansion, and substitution branches that contain no
occurrence of the target. For a new, unadmitted derivative or substitution
costing at most eight input units, evaluation bypasses recursive cache lookups.

Admitted inputs, replacements and results are immutable directed acyclic
graphs (DAGs). A per-engine index finds equal subtrees, checks their complete
structure, then shares them through reference-counted pointers. Different
cache entries can own the same branch. Removing one root leaves the others
valid. The index holds weak references and clears at 4,096 entries. Clearing
the index can reduce future sharing but leaves live results intact.

The public interpreter result still uses an owned `Expr` tree. Phase 9
reconstructs one on every hit. Phase 10 can skip reconstruction between
eligible operations while preserving argument order and numeric kinds. This costs time even when no symbolic arithmetic runs. Graphs survive
across evaluations in one engine until eviction or an explicit cache clear.
They are never serialized.

### Storage limits

Each entry has 256 units. Charge the input and relevant parameters as trees,
then charge the result once per distinct node plus one unit per repeated
edge. Each node costs one unit plus an extra unit per complete 32 bytes of
text or four numeric limbs. A depth above 32 edges or a result exceeding
2,048 units before sharing prevents admission. These limits bound the work
of packing a result. Actual byte usage also includes pointers and index space.

For the expanded g above, the output has **277 tree occurrences, 34 distinct
nodes and a storage charge of 79 units**. Phase 8 could only cache parts of
this expansion. Phase 9 can retain the entire result. Reproduce these counts
with `cargo test -p lovelace-symbolics shared_expansion_fits -- --nocapture`.
The node counts do not measure heap savings.

### Phase 9 historical benchmark

Use worktrees at main `4bb7f31` and phase 8 `cb50f45`. Run the following
from phase 9 at `fd67fe8` on Linux with logical CPU 8 available.

```sh
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase8
```

Each column is the median of nine rotating release runs in nanoseconds on
an AMD EPYC 9V74, with Rust 1.100.1, thin LTO and one codegen unit. The
[driver](../tools/cache-bench.rs) doubles batches to at least 15 ms.
For five samples per case it hashes the typed display and exact debug
structure, including child order and array dimensions. The debug structure
includes lazy natural-number fields. Both limb and decimal forms are
populated on sampled values outside the timed region so their initialization
history cannot change the comparison.

`shared-expansion` repeatedly expands g. Each `mixed-stream` operation
performs eight new derivatives of `(x+k)^3` with fresh k values, then one
recurring `diff(g,x)`. The other workloads follow the phase 8 definitions
below. Ratios above one favor phase 9.

| Workload | Main (ns) | Phase 8 (ns) | Phase 9 (ns) | vs main | vs phase 8 |
|---|---:|---:|---:|---:|---:|
| warm-diff | 105,741 | 8,982 | 8,738 | 12.101× | 1.028× |
| warm-expand | 1,188,980 | 17,112 | 16,843 | 70.592× | 1.016× |
| shared-expansion | 4,028,584 | 489,528 | 52,351 | 76.953× | 9.351× |
| mixed-stream | 210,859 | 130,031 | 105,892 | 1.991× | 1.228× |
| warm-subs | 23,018 | 7,458 | 7,593 | 3.031× | 0.982× |
| warm-jacobian | 965,409 | 82,006 | 82,200 | 11.745× | 0.998× |
| unrelated | 99,741 | 9,033 | 8,879 | 11.233× | 1.017× |
| changing-replacement | 9,608 | 11,350 | 8,687 | 1.106× | 1.307× |
| large-independent | 30,903 | 30,203 | 24,228 | 1.276× | 1.247× |
| changing-input | 138,411 | 135,212 | 110,374 | 1.254× | 1.225× |
| unique-diff | 12,512 | 14,701 | 11,853 | 1.056× | 1.24× |
| cold-cse | 167,315 | 171,590 | 162,293 | 1.031× | 1.057× |
| cold-expand-cse | 3,994,343 | 1,808,263 | 1,877,767 | 2.127× | 0.963× |
| warm-hessian | 160,263 | 17,902 | 17,136 | 9.352× | 1.045× |
| cold-single | 79,602 | 79,830 | 79,350 | 1.003× | 1.006× |
| numeric | 1,865 | 1,848 | 1,945 | 0.959× | 0.95× |

Repeated expansion of g took 52.35 µs, down from 489.53 µs on phase 8.
A stream of unique derivatives took 19.4% less time per call. Changing
the substitution value took 23.5% less time. The mixed workload took
18.6% less time. These improvements are workload-specific.

Cold shared expansion took 3.8% longer than phase 8. Repeated substitution
took 1.8% longer and the numeric control took 5.2% longer. The control
does not enter this cache. Small differences varied between runs on this
shared host, so the medians alone cannot establish their cause.

## Phase 8 historical benchmark

Use clean worktrees of main at `4bb7f31` and phase 7 at `8db6ca1`. From
the phase 8 checkout at `cb50f45`, run the following command on a Linux machine with
logical CPU 8 available.

```sh
taskset -c 8 python tools/bench-symbolic.py --cache ../baseline ../phase7
```

The harness builds the same [driver](../tools/cache-bench.rs) against
all three checkouts with release optimization, thin LTO and one codegen
unit. It checks hashes of five result samples per case before timing.
The table gives median nanoseconds per operation across nine rotating runs
on an AMD EPYC 9V74 with Rust 1.100.1. Each timed batch doubles until it
takes at least 15 ms. Ratios above one favor phase 8.

Warm cases reuse one engine. Cold cases include a fresh engine and the
same script setup on every iteration. The Jacobian has three copies of g
and three variables. The Hessian uses f. The changing cases include a host
write of a new integer k each time. The small replacement case uses the substitution above. The larger one
uses `subs(g+t^3,t,k)` with a fourth symbol t. The unrelated case writes k and computes
`diff(g,x)`. The changing input is `diff(g+x*k,x)`, and the unique derivative
is `diff((x+k)^3,x)`. The numeric control evaluates `17+25`.

| Workload | Main (ns) | Phase 7 (ns) | Phase 8 (ns) | vs main | vs phase 7 |
|---|---:|---:|---:|---:|---:|
| warm-diff | 102,096 | 118,850 | 8,951 | 11.406× | 13.278× |
| warm-expand | 1,243,414 | 1,156,016 | 17,012 | 73.09× | 67.953× |
| warm-subs | 22,881 | 26,046 | 6,987 | 3.275× | 3.728× |
| warm-jacobian | 931,191 | 930,314 | 77,278 | 12.05× | 12.039× |
| unrelated | 99,883 | 98,340 | 8,322 | 12.002× | 11.817× |
| changing-replacement | 9,628 | 9,631 | 10,586 | 0.91× | 0.91× |
| large-independent | 31,293 | 31,510 | 29,607 | 1.057× | 1.064× |
| changing-input | 140,243 | 152,066 | 133,322 | 1.052× | 1.141× |
| unique-diff | 12,026 | 11,949 | 13,240 | 0.908× | 0.902× |
| cold-cse | 165,160 | 176,192 | 175,648 | 0.94× | 1.003× |
| cold-expand-cse | 4,254,140 | 4,038,005 | 1,907,150 | 2.231× | 2.117× |
| warm-hessian | 179,641 | 126,534 | 17,371 | 10.341× | 7.284× |
| cold-single | 78,262 | 77,950 | 77,637 | 1.008× | 1.004× |
| numeric | 1,900 | 1,919 | 1,921 | 0.989× | 0.999× |

The strongest gains come from reusing complete results. Fresh expansion of
g also runs 2.12× faster than phase 7 because the three functions share f.
Fresh differentiation of g stayed close to phase 7. For a changing
replacement the small expression took about 10% longer. The larger
independent subtree gave a modest 6% speedup. Unique derivatives cost
about 11% more than phase 7. Hashing, comparing and retaining trees can
cost more than recomputing a cheap expression. These medians describe
one host, and small differences varied between runs.
