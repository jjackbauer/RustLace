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

The interpreter and public Rust APIs still use owned `Expr` trees. A hit
reconstructs a tree from the graph, preserving argument order and numeric
kinds. This costs time even when no symbolic arithmetic runs. Graphs survive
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

### Phase 9 benchmark

Use worktrees at main `4bb7f31` and phase 8 `cb50f45`. Run the following
from phase 9 on Linux with logical CPU 8 available.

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
