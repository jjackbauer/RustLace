# Phase 8 · Reusing symbolic work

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
and a hit requires full structural equality. Collisions evict older entries.
Each retained entry has a combined allowance of 256 units for its input,
parameters and result. Each node costs one unit, with extra charges for
groups of 32 bytes of text or four numeric limbs. Trees deeper than 32
edges bypass retention. These are admission limits, not a byte guarantee.
Cancellation is checked before lookup and before storing a computed result.

The Rust API exposes `lovelace_symbolics::cache::SymbolicCache` for direct use.
Hosts can call `Engine::clear_symbolic_cache()` without changing variables
or the engine revision. Existing standalone symbolic functions continue to
work without persistent state. No entries are shared between engines or
written to disk.

## Benchmark

Use clean worktrees of main at `4bb7f31` and phase 7 at `8db6ca1`. From
the phase 8 checkout, run the following command on a Linux machine with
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
