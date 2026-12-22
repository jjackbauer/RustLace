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
