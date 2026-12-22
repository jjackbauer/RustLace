# Phase 32 · How short can a difference triangle be?

[Phase 31](reversible-selection.md) · [Construction and exact bound](../proofs/incremental/Triangle.lean) · [Unrestricted lower bound](../proofs/incremental/Minors.lean) · [Propagation](../proofs/incremental/Shortcut.lean)

**The triangle is optimal in order of growth for the full register model.** With reads restricted to earlier registers it is also exactly shortest. In the full model a constant-factor improvement remains open. I found no shorter conversion.

## The problem

Let $x_0,\ldots,x_d$ be integer samples under a common scale, newest first. Register $i$ must end with

$$
y_i=\sum_{j=0}^i(-1)^j\binom{i}{j}x_j.
$$

The formal target uses the equivalent recursion $D_0(i)=x_i$, $D_{k+1}(i)=D_k(i)-D_k(i+1)$ and $y_i=D_i(0)$. We track coefficient rows, so equality holds for every input. One edit replaces register $i$ by $x_i+x_j$, $x_i-x_j$ or $x_j-x_i$ using current contents and $i\ne j$. There are exactly $d+1$ active registers. No scratch space, free signs or permutations, scaling, branching or fused edits. Every edit is reversible. These costs count arithmetic edits independently of bit width.

Write $T(d)=d(d+1)/2$ and let $L(d)$ be the shortest unrestricted length. The machine-checked inequalities are

$$
T(\lfloor d/2\rfloor)\le L(d)\le T(d).
$$

| Degree | Unrestricted lower bound from even rows | Triangle and exact earlier-read cost |
|---:|---:|---:|
| 4 | 3 | 10 |
| 8 | 10 | 36 |
| 16 | 36 | 136 |
| 32 | 136 | 528 |
| 64 | 528 | 2,080 |

The lower bound approaches one quarter of the upper bound. The table gives no evidence that a fourfold speedup is attainable. A route through any number of intermediate bases is still a sequence of edits, so it obeys the same bound.

## Why the triangle is exactly shortest with earlier reads

In sweep $k=0,\ldots,d-1$, visit $i=d,\ldots,k+1$ in decreasing order and set $x_i\gets x_{i-1}-x_i$. The completed prefix contains the required answers. The remainder consists of successive windows of the same difference order. Lean constructs the path in `trianglePrefix` and `upper`.

With $j<i$ on every read, the coefficient matrix $A$ stays lower triangular with diagonal entries of magnitude one. Consider

$$
W(A)=\sum_{i=1}^d |A_{i,i-1}|.
$$

Only the immediately preceding register can contribute to the coefficient being counted, and its contribution has magnitude one. Reversing the subtraction can also negate the existing coefficient, which preserves its magnitude. Thus a single edit increases $W$ by at most one. The identity starts at zero. Row $i$ of the target has coefficient $(-1)^{i-1}i$ immediately below the diagonal. This forces $T(d)$ edits (`optimalDown`).

It follows that every segment of a shortest triangle is a shortest earlier-read route between its endpoints (`segment`). Even a nonadjacent earlier read wastes an edit relative to this bound. Any strict improvement must temporarily introduce a dependency on a later sample. The first such read creates an above-diagonal coefficient of magnitude one.

The potential fails in the full model. For example, add register 0 twice into register 2, then add register 2 into register 1. The last edit raises $W$ from zero to two.

## A lower bound that survives arbitrary intermediate bases

Fix the first $m+1$ columns and consider the largest absolute determinant obtained by selecting $m+1$ rows. Initially it is one. Each edit affects at most one row of any minor with distinct row indices. By multilinearity its new determinant is a signed sum of two old determinants. A repeated row contributes zero. Thus after $n$ edits every such determinant is at most $2^n$ in magnitude (`minorBound`).

The full target determinant has magnitude one. The useful information is in a **smaller minor**. Choose rows $0,s,2s,\ldots,ms$ with $ms\le d$. The absolute determinant is exactly $s^{T(m)}$. For $s=2$ and $m=3$ the witness is

$$
\left|\det\begin{pmatrix}
1&0&0&0\\
1&-2&1&0\\
1&-4&6&-4\\
1&-6&15&-20
\end{pmatrix}\right|=64.
$$

To see the general identity, view row $r$ as the coefficients of $(1-z)^r$. Subtract consecutive sampled rows, working bottom up. Each difference introduces a factor $(1-z)^s-1$, whose leading term is $-sz$. After $k$ rounds, the first remaining column therefore has constant coefficient $(-s)^k$. Elimination and expansion along that column give the successive factors $1,-s,(-s)^2,\ldots,(-s)^m$.

Lean proves this directly from the difference recurrence (`leading`, `eliminate`, `detStep`, `volume`). The elimination is a determinant calculation on a selected submatrix. It does not supply a faster register conversion.

Combining the bounds yields $s^{T(m)}\le 2^n$ for every admissible stride (`strideBound`). Choosing stride two gives `lower`. In particular, even a completely different integer basis cannot yield a subquadratic conversion under these rules.

## If a shortcut exists, it propagates

Suppose a degree-$d$ program saves $q$ edits. At degree $d+1$, use one descending sweep to produce

$$
(x_0,\;x_0-x_1,\;x_1-x_2,\ldots,x_d-x_{d+1}).
$$

Freeze register zero. Apply the hypothetical program on the remaining registers with indices shifted by one. Differences of the difference stream give precisely the missing outputs. The sweep costs $d+1=T(d+1)-T(d)$, so the saving is at least $q$. Lean proves this for every larger degree in `propagate`. This preserves an **absolute** saving. It does not establish a repeated percentage gain.

## Finite checks outside Lean

I also searched both directions in the unrestricted model. At degree 3 no program of length at most 5 was found, and at degree 4 none of length at most 9 was found. The triangles attain 6 and 10. These are separate computational checks, outside the theorem audit.

To reproduce the exclusion, let $P$ be the target matrix. Form breadth-first layers of distinct products of allowed row edits starting at the identity. Store all layers through radius $r$ and test for an intersection with products through radius $r+1$ applied to $P$. Every shorter path must intersect by reversibility. The search can use arithmetic modulo 256, since any integer solution reduces to a modular one.

| Degree | Stored radius | New matrices by depth, including the identity | Opposite radius |
|---:|---:|---|---:|
| 3 | 2 | 1, 36, 880 | 3 |
| 4 | 4 | 1, 60, 2,345, 73,840, 1,990,480 | 5 |

The remaining question is whether temporary later-register dependencies can repay their creation and removal. A counterexample at one degree would settle all larger degrees by propagation. The determinant argument limits the possible savings but leaves this question open.

## Verification

From `proofs/incremental` with Lean 4.33.1 and the standard library, run

```sh
set -e
export LEAN_PATH=.
for m in Triangle Minors Shortcut; do
  lean -DwarningAsError=true -o "$m.olean" "$m.lean"
done
```

The 44 theorem declarations were checked with `#print axioms`. Only standard Lean axioms appeared. No Rust changes or benchmarks are part of this phase.

## Rust follow-up · Testing an intermediate representation

[Grid seeding](../lovelace-symbolics/src/cache/plan/lifting.rs) · [Exact checks and timing harness](../lovelace-symbolics/src/cache/plan/lifting/triangle.rs)

The default remains the descending triangle. The experimental paths below run in tests. The engine stores samples from oldest to newest and computes forward differences. On the same numeric vector the order-$k$ output is $(-1)^k$ times the Phase 32 target. A change of subtraction direction is available at unit cost. A single sign change to a stored register is not free.

**Later-register detour.** On the last three samples perform five edits, reading the current values at every step.

1. $a\gets a-b$
2. $c\gets c+a$
3. $a\gets a+b$
4. $c\gets c-b$
5. $b\gets b-a$

This yields $(a,b-a,c-2b+a)$ in terms of the original samples. Prepend each remaining earlier sample by sweeping upwards through the suffix, subtracting the just-updated predecessor. This costs $T(d)+2$ edits for $d\ge 2$. The detour changes both the intermediate values and traversal order. It tests whether these changes compensate for the extra edits in elapsed time. A single route cannot establish unrestricted optimality.

**Constant-order shortcut.** Before each sweep, compare every active value with the first, stopping at the first mismatch. If all agree, retain one copy and skip the remaining sweeps. The next order is identically zero, and all later orders stay zero. Keep the usual trailing-zero normalization. If effective degree $r<d$, the shortcut saves $T(d-r)$ subtractions before charging comparisons. For a quadratic with declared bound 256 this leaves 511 of 32,896 subtractions. Comparisons and input-dependent branching fall outside the fixed straight-line model.

**Correctness.** The tests compare all three paths with signed binomial dot products on 144 rows across 24 degree bounds through 256. Cases include powers, alternating wide integers, quadratics, constants, zeros and a final sample that breaks a constant prefix. Another test checks scale, row and 100 exact rational outputs on a cancelled degree-32 expression with step $1/3$.

**Measurements.** Linux x86-64, AMD EPYC 9V74, rustc 1.100.1, release profile. Each cell gives the median of five process medians in nanoseconds per conversion or setup. Inside each process the harness rotates order, discards a warm-up and takes nine conversion or ten setup measurements. Conversion excludes input cloning and checks the result outside timing. Setup includes degree analysis, seed evaluation, scaling, conversion and grid disposal. Plans are built before timing. The measured baseline uses the original loop in the same binary. Ratios are baseline time divided by candidate time. Small differences can be noise on a shared host.

### Conversion alone

| Bound | Samples | Baseline | Detour | Early stop | Detour ratio | Early ratio |
|---:|---|---:|---:|---:|---:|---:|
| 2 | power | 172 | 247 | 182 | 0.70× | 0.95× |
| 2 | wide | 535 | 842 | 544 | 0.64× | 0.98× |
| 2 | quadratic | 161 | 225 | 169 | 0.72× | 0.95× |
| 2 | constant | 323 | 478 | 46 | 0.68× | 7.02× |
| 8 | power | 3,693 | 3,783 | 3,886 | 0.98× | 0.95× |
| 8 | wide | 5,884 | 6,451 | 5,964 | 0.91× | 0.99× |
| 8 | quadratic | 2,465 | 2,747 | 1,374 | 0.90× | 1.79× |
| 8 | constant | 2,394 | 2,828 | 176 | 0.85× | 13.60× |
| 32 | power | 57,005 | 59,072 | 58,527 | 0.97× | 0.97× |
| 32 | wide | 89,209 | 89,035 | 86,117 | 1.00× | 1.04× |
| 32 | quadratic | 28,500 | 33,182 | 6,494 | 0.86× | 4.39× |
| 32 | constant | 27,104 | 30,716 | 707 | 0.88× | 38.34× |
| 128 | power | 1,280,099 | 1,345,857 | 1,261,240 | 0.95× | 1.01× |
| 128 | wide | 1,307,229 | 1,394,240 | 1,321,531 | 0.94× | 0.99× |
| 128 | quadratic | 356,385 | 429,924 | 27,542 | 0.83× | 12.94× |
| 128 | constant | 352,769 | 426,068 | 2,864 | 0.83× | 123.17× |
| 256 | power | 7,234,964 | 7,530,628 | 7,330,178 | 0.96× | 0.99× |
| 256 | wide | 5,122,949 | 5,472,372 | 5,353,425 | 0.94× | 0.96× |
| 256 | quadratic | 1,539,858 | 1,790,543 | 55,012 | 0.86× | 27.99× |
| 256 | constant | 1,505,196 | 1,713,278 | 5,758 | 0.88× | 261.41× |

### Full grid setup

The full-degree expression is $x^d$. The cancelled case is $x^d-x^d+x^2$. Both start at zero with unit step.

| Bound | Expression | Baseline | Early stop | Early ratio |
|---:|---|---:|---:|---:|
| 8 | Full | 11,310 | 11,456 | 0.99× |
| 8 | Cancelled | 17,045 | 15,830 | 1.08× |
| 32 | Full | 92,924 | 93,425 | 0.99× |
| 32 | Cancelled | 88,422 | 68,923 | 1.28× |
| 128 | Full | 1,537,324 | 1,539,963 | 1.00× |
| 128 | Cancelled | 663,920 | 324,921 | 2.04× |
| 256 | Full | 8,762,103 | 8,799,385 | 1.00× |
| 256 | Cancelled | 2,282,200 | 806,449 | 2.83× |

**Decision.** Keep the baseline enabled. The detour showed no consistent benefit. Early termination helped when the bound greatly exceeded the actual degree. At bound 256 the quadratic conversion alone was about 28× faster, while setup of the cancelled expression improved 2.83×. Full-degree setup was within 1.3% of baseline at all four bounds. The prevalence of cancellation in real workloads remains unmeasured.

To reproduce from the repository root, run the timing command five times and take medians by column.

```sh
cargo test --release -p lovelace-symbolics
cargo test --release -p lovelace-symbolics triangle::compare -- --ignored --nocapture --test-threads=1
```
