# Exact Query Complexity of Individual Quotient Digits in Positional Arithmetic

[RustLace Papers](README.md) · Working paper 1 · 21 December 2026

## Abstract

How many input digits must a reader inspect to return one digit of an integer quotient?
For a fixed divisor and a padded dividend we characterize every essential position by
two divisibility tests and a range check. We prove that each correct deterministic
decision tree has a path reading all these positions. The proof orders the remaining
positions by distance on a cycle and preserves that order under partial assignments.
We also characterize when a shorter path exists and when two prefixes admit a common
state. All arithmetic and query counts in this paper are exact.

## 1. Model and main result

Fix integers $b\ge2$, $N,i\ge0$ and $D>0$. A dividend $A$ ranges over
$0\le A<b^N$, including leading zeros. Position zero denotes units. A probe of
$j<N$ reveals $\lfloor A/b^j\rfloor\bmod b$. The reader knows the parameters
and may choose the next position from previous answers. Repeated probes count.
Internal computation and preprocessing independent of $A$ are free.

Put $K=Db^i$ and $P=bK$. The requested digit is

$$
f(A)=\left\lfloor\frac{\lfloor A/D\rfloor}{b^i}\right\rfloor\bmod b
=\left\lfloor\frac{A}{K}\right\rfloor\bmod b.
$$

The second equality follows by writing $A=D(b^i q+s)+r$ with
$0\le s<b^i$ and $0\le r<D$. The remainder $Ds+r$ is strictly below $K$.
Thus each period consists of $b$ consecutively labelled blocks of length $K$.

**Theorem 1.** Define

$$
S=\{j:0\le j<N,\ K<b^N,\ b^{j+1}\nmid K,\ P\nmid b^j\}.
$$

Every correct deterministic tree $T$ has an input on which it probes every member
of $S$. A fixed reader achieves the matching bound. With $q_T(A)$ the path length,

$$
\min_T\max_{A<b^N}q_T(A)=|S|.
$$

The hard input may depend on the tree. The result covers composite bases and
divisors sharing factors with the base. It gives no bound on the cost of fetching a
digit from a different representation.

## 2. Individual witnesses and the upper bound

A position is *essential* if two inputs differing only there give different outputs.
Let $W=b^j$. If $K\ge b^N$, every answer is zero. If $bW\mid K$, changing
position $j$ stays within an aligned interval of length $bW$ contained in one block.
If $P\mid W$, every change moves by whole periods.

Conversely, suppose $j\in S$. We construct witnesses in two cases.

**Case $W\le K$.** Write $K=p bW+tW+u$ with $0\le t<b$ and $0\le u<W$.
When $t>0$, the pair $K-W,K$ differs only at $j$ and straddles the first boundary.
When $t=0$, we have $u>0$. Then $K-1$ has digit zero at $j$, so adding $W$
changes only that digit and stays within the width. The new value lies in
$[K,2K)$.

**Case $W>K$.** Write $W=hK+v$ with $0\le v<K$. If $b\nmid h$, use $0,W$.
Otherwise $v>0$ since $P\nmid W$. Use $K-1,K-1+W$. Both are below
$2W\le b^N$ and their block indices are $0,h+1$, which differ modulo $b$.

This proves essentiality exactly. Resetting every inessential position to zero,
one at a time, preserves the answer. Reading $S$ therefore suffices. Any fixed
reader omitting a member misses a witness pair. The remaining difficulty is that
different pairs might force reads on different branches. For example, a selector
bit choosing between two data bits makes all three essential, yet two reads suffice.

## 3. One path forcing every essential read

After a transcript the feasible inputs form a product of fixed and free digits.
Call a free digit *live* when a witness pair still exists inside that product.
Define the shorter circular displacement

$$
\delta(W)=\min(W\bmod P,\ P-(W\bmod P)).
$$

**Lemma (dominance).** If a free digit is live, every free digit of at least
its circular displacement is live.

**Proof.** Suppose the larger step is silent. Fix all other digits and choose
two adjacent settings for each of the two free digits. The four residues form a
rectangle under addition modulo $P$. Orient its rows and columns independently
so the horizontal displacement is $d$ and the vertical one is $e$, with
$0\le e\le d\le P/2$.

The first row's endpoints have the same label by silence. Each label occupies
one interval of $K$ residues, of span $K-1<P/2$. Hence the shorter arc connecting
those endpoints stays in that interval. The start of the second row lies on this
arc because $e\le d$. Silence gives its other endpoint the same label. Both
vertical edges preserve the answer. Chaining adjacent settings proves the smaller
digit silent, a contradiction. This also covers ties and zero displacement.

**Adversary.** Initially every member of $S$ is live. Answer repeated probes
consistently. For a fresh probe, remove its position from the remaining required
set if present. If the set is now empty, choose any legal answer. Otherwise take
a remaining position of minimum displacement and a witness pair for it before
answering. Both witnesses agree at the probed position. Give their common answer.
That pair survives and dominance keeps all other remaining members live.

A correct leaf cannot contain a live digit. Following these choices to a leaf
and completing the free digits gives a single legal input forcing every required
probe. Together with Section 2 this proves Theorem 1.

## 4. Early termination

Write $D=r b^m$ where $b\nmid r$, and put $g=b^{m+i}$, so $K=rg$.

**Theorem 2.** Some correct tree of worst-case depth $|S|$ has a path shorter
than $|S|$ exactly when $K<b^N$ and $r\ge b$.

**Proof.** Under these conditions the position of weight $g$ belongs to $S$.
Read the other required positions first. If they are all zero, reset irrelevant
digits to zero conceptually. The unknown contribution is at most $(b-1)g<K$,
so zero is certain. Otherwise read the last digit. Theorem 1 guarantees optimality.

Conversely, a constant target has depth zero. For a nonconstant target a short
path leaves some required position unread. Fix the remaining digits and vary
that position through all $b$ settings. The resulting residues share one label,
hence fit in a single interval of span $K-1$. Each adjacent signed difference in
that interval is the same representative of $W$ modulo $P$, since the span is
less than half the period. Thus $(b-1)\delta(W)<K$. Every required $W$ is a
multiple of $g$ (smaller weights have $bW\mid K$), and $P\nmid W$. Therefore
$\delta(W)\ge g$, impossible for $r\le b-1$.

For $b=2,N=2,D=3,i=0$ the outputs in order are $0,0,0,1$. Reading the high
bit first gives path lengths $1,1,2,2$. Worst-case depth is two and the uniform
mean is $3/2$. The theorem makes no distributional optimality claim.

## 5. What a prefix must retain

At a fixed cut with $k$ digits left, let $H=b^k$ and $x=pH$ for prefix $p$.
The possible continuations are $x+z$ for $0\le z<H$. Define

$$
\sigma(x)=(f(x),\min(H,K-(x\bmod K))).
$$

**Theorem 3.** Two prefixes have identical answers on every common suffix
exactly when their signatures coincide.

**Proof.** The empty-value suffix $z=0$ tests the first component. If the
second components differ, the smaller is below $H$. Taking it as the suffix
advances one label while the other stays fixed. Conversely, if both distances
are capped at $H$, neither prefix changes label within the suffix range.
Equal uncapped distances give equal remainders modulo $K$. Together with equal
labels this means equal residues modulo $P$, so every continuation agrees.

Consequently the number of distinct reachable signatures is the minimum number
of deterministic states at that cut. A different signature requires a different
state, and equal signatures permit identical future behavior. This counts
distinguishable states, leaving representation size and transition cost open.

## 6. Predictions and reproducibility

For decimal tens at width eight the tests give the following exact values.

| Divisor | Essential positions | Worst-case reads | Shorter path possible |
|---:|---|---:|---|
| 10 | 2 | 1 | No |
| 125 | 1 through 4 | 4 | Yes |
| 99 | 1 through 7 | 7 | Yes |
| 300 | 2 through 7 | 6 | No |

For 125, $P=12500$ divides $10^5$. For 99 the period contains a factor of 11,
so no power of ten removes the upper positions. The [engineering study](optimization-discovery.md)
examines what happens when this gap grows with input width.

The archived Lean 4.33.1 development uses the namespace Lovelace.Proofs.
The table identifies the declarations behind the arguments. The historical
audit records the Lean axioms used. This article supplies direct proofs and
a separate finite check. The Lean project and its audit log are outside this
repository, so the finite check cannot reproduce the kernel audit.

| Claim | Lean declarations |
|---|---|
| Support | Information.quotient_mask |
| Circular ordering | Cyclic.rectangle, Dominance.dominance |
| Worst case | Evasion.no_adaptive_savings, Evasion.hard_input |
| Early exit | Evasion.shortcut_divisor |
| Prefix equivalence | State.summary_iff, State.encoding_iff |

Run [the checker](check.py) as described on the [Papers page](README.md).
It solves finite games by recursively trying each possible next digit and all
its answers. It separately compares suffix rows with signatures. Testing $K$
directly covers all factorizations with the same target function.

## 7. Relation to earlier work

The model uses deterministic decision-tree complexity as surveyed by
[Buhrman and de Wolf (2002)](https://doi.org/10.1016/S0304-3975(01)00144-X).
The proof exploits equally spaced cyclic blocks, a property missing from the
selector example. [Lemire, Bartlett and Kaser (2021)](https://arxiv.org/abs/2012.12369)
study bounds for computing division by constants using multiplication.
Their cost question concerns arithmetic parameters. Here an arbitrarily
expensive calculation following the last probe is free. The results are
presented without a priority claim.
