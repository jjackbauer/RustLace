# Reversible selection and the smallest exact migration graph

[Unknown horizons](online-selection.md) · [Information](../proofs/incremental/Information.lean) · [Basis changes](../proofs/incremental/Basis.lean) · [Arbitrary schedules](../proofs/incremental/Itinerary.lean) · [Graph theorem](../proofs/incremental/Geodesic.lean) · [Quadratic example](../proofs/incremental/Quadratic.lean) · [Online bounds](../proofs/incremental/Reversible.lean)

**Algebra determines which conversions preserve information. A cost model determines which direct edges are indispensable.** With the same four algebraically equivalent quadratic states, one arithmetic model requires six directed edges and another requires twelve. Both graphs are provably the smallest possible for their respective costs.

The results below concern exact mathematical models. No runtime changes, benchmark observations or performance forecasts are part of this study.

## 1. The information order

Fix a semantic state space S and representations a and b. Use their reachable images, so invalid encodings impose no requirements. A deterministic converter M with M(a(s)) = b(s) exists exactly when

$$
\forall s,t\in S,\quad a(s)=a(t)\implies b(s)=b(t).
$$

This is inclusion of the two equivalence relations induced by the encodings. Necessity follows by applying M. For sufficiency, choose any preimage and encode it with b. The implication guarantees the result is independent of the choice. This existence proof uses classical choice. It supplies neither a computational procedure nor a bound on work. The polynomial maps below are explicit.

Mutual inclusion gives reversibility. Every exact path with fixed endpoints has the same action on reachable states. A round trip acts as the identity. Grouping encodings by equal equivalence relations gives a partial order of information classes. That quotient is useful for correctness, but merging equivalent implementations would erase their distinct service costs.

For a deterministic state transition and output, consider the map from a state to its entire future output trace. Every encoding that determines the current output and its own successor determines this trace. The trace itself determines its successor by shifting. Thus future behavior supplies a canonical information requirement for a fixed stream. A different workload allowing new input assignments needs a correspondingly richer notion of behavior.

A lossy encoding can be repaired by side information precisely when that side information separates each pair of colliding states whose target values differ. The quotient alone loses the distinction between (1,1) and (2,2). The same quotient stream can be sufficient for output and insufficient for later independent changes to its two factors. A compiler would also have to preserve any required pole or failure behavior.

Lean results include Migration.factorization, unique, compose, roundTrip, natural, repair, sufficient and traceClosed.

## 2. The polynomial representations really are reversible

Assume an exact rational stream with constant d-th forward difference, with grid and degree bound fixed. At the same sample position consider three encodings.

| Representation | Retained state |
|---|---|
| W | Chronological window of d+1 rational values |
| Q | Right edge of the difference triangle, in rationals |
| Z | Positive common denominator D and d+1 integer row entries |

W determines Q by adjacent subtraction. To invert, recursively reconstruct the sequence of differences from the tail of Q. Starting with the latest output, subtract the differences in reverse order. Each inverse operation recovers an earlier output. In fact, this finite basis change is invertible for arbitrary rational windows, independent of the polynomial assumption.

There is also an integral invariant. A scale clearing the values clears their differences. A scale clearing the difference row clears the reconstructed values because the inverse uses only subtraction. Together with the earlier window theorem this gives

$$
\operatorname{lcm}_k\,\operatorname{den}(Q_k)
=\operatorname{lcm}_{i=0}^{d}\,\operatorname{den}(f(s+i))=D.
$$

Consequently, Q determines the minimal integer lift without recovering W first. The reverse conversion divides by D. Dropping D destroys reversibility even when every lift is minimal. The constant streams 1 and 1/2 both give the one-entry integer row [1].

**Arbitrary schedules.** Start at W covering indices s through s+d. Interleave any finite number of conversions and sample advances. If exactly k events advance the stream, the recovered output is f(s+d+k), regardless of the other events. The proof includes the integer recurrence and decoding. It uses full rows. A trimmed representation would need a convention for reconstructing its missing zeros.

This class describes a known affine slice. A general symbolic graph with arbitrary future input edits usually contains more information than a window on one slice. For example, x and x+y agree along y=0 and disagree at y=1. Recovering the original graph would require extra information.

Lean results include Basis.invert, rowScale, unpackPack, tickExact and cycle, plus Itinerary.arbitrary, observation and metadata.

## 3. Deriving the least cost-preserving graph

Work within one reversible class. Fix the named representations. Let δ(i,j) be the minimum work needed for an exact conversion using specified primitive operations. Assume the minima exist, δ(i,i)=0, distinct states have positive integer distances and directed triangle inequalities hold. Symmetry is unnecessary.

A sound graph may offer any edges with charges at least δ. A complete graph realizes every δ exactly by some route. The unique least sound complete graph by edge inclusion has precisely the edges

$$
i\to j\quad\Longleftrightarrow\quad
i\ne j\quad\land\quad
\forall k\notin\{i,j\},\;\delta(i,j)<\delta(i,k)+\delta(k,j),
$$

each charged δ(i,j).

**Necessity.** Any cheapest path through another named state would contradict strict inequality. The direct edge is forced.

**Sufficiency.** If strictness fails, triangle inequality gives equality through some k. Both subdistances are strictly smaller positive integers. Strong induction constructs an exact-cost route from forced edges alone.

**Across entire workloads.** Fix the representation serving each request and its nonnegative service charge. Every sound complete graph attains the same minimum total, the sum of service charges and consecutive directed distances. Optimizing that common expression over service-state schedules therefore gives the same offline optimum. This requires additive path-independent charges and no extra service events during a migration.

The theorem does not select the best set of representations to invent or allow arbitrary new auxiliary vertices in the graph. Unnamed temporary values can still be used inside a conversion if they are accounted for in δ. Zero-cost aliases and history-dependent prices require additional modeling. The theorem also needs a realizable distance table. Algebraic equivalence alone cannot supply one.

Lean results include Network.noShortcut, mandatory, enough, least and workload.

## 4. A graph obtained from the arithmetic itself

Use three full integer registers under a fixed common scale. Let a,b,c be the newest, middle and oldest scaled samples. One primitive replaces one register x using a distinct register y by x+y, x−y or y−x. The other two registers are unchanged. Every primitive is reversible and costs one. Register permutation, fused operations and extra storage are outside this model.

| Stage | Register contents |
|---|---|
| W, samples | (a, b, c) |
| U, older difference | (a, b, b−c) |
| V, both differences | (a, a−b, b−c) |
| R, right edge | (a, a−b, (a−b)−(b−c)) |

Each transition in this diagram costs one in either direction.

```mermaid
flowchart LR
    W["W · Samples"] <--> U["U · Older difference"]
    U <--> V["V · Both differences"]
    V <--> R["R · Right edge"]
```

The exact distance matrix follows.

| From / to | W | U | V | R |
|---|---:|---:|---:|---:|
| W | 0 | 1 | 2 | 3 |
| U | 1 | 0 | 1 | 2 |
| V | 2 | 1 | 0 | 1 |
| R | 3 | 2 | 1 | 0 |

The lower bound allows intermediate register triples outside these four stages. Evaluate an arbitrary program on (0,1,0). Its destination for the right edge must be (0,−1,−2). No one-edit neighbor of the start is a one-edit neighbor of the finish. Assign level zero to the start, three to the finish, one to the other neighbors of the start and two to everything else. Each edit changes level by at most one. The four named stages have levels 0,1,2,3 on the same witness. This single potential certifies every entry of the matrix. Explicit edits attain the lower bounds.

Under a different convention where any distinct pair can be converted in a single unit, all twelve directed edges become indispensable. The information relation is identical. This is a counterexample to deriving a unique cost-optimal graph from algebra alone.

Lean results include Quadratic.inverse, allPairs, separate, lip, minimum, exactlyAdjacent, optimal and differentCosts.

## 5. Repeated changes of representation

Now restrict the service choices to two exact representations A and B. They may be connected by cheapest paths in the larger graph. Begin in A. Let F be the cost from A to B and R the reverse cost. Each request reveals both nonnegative integer service costs a,b before choosing. The horizon and later prices are unknown. There is no required terminal state.

Let u,v denote the cheapest offline prefix costs ending ready in A and B. Initialize (u,v)=(0,F). The exact recurrence is

$$
u'=\min(u+a,v+b+R),\qquad v'=\min(v+b,u+a+F).
$$

The optimum with a free endpoint is min(u′,v′). Lean proves both a lower bound over permitted plans and attainment. The online policy uses the previous pair and the current request.

| Current state | Switch condition before serving |
|---|---|
| A | v + b + R ≤ u + a |
| B | u + a + F ≤ v + b |

For online bill C, the invariant is C+2F ≤ u+2v in A and C+F+R ≤ 2u+v in B. The prefix costs also satisfy u ≤ v+R and v ≤ u+F. Combining them gives

$$
C\le 3\,\mathrm{OPT}+\max(0,R-F).
$$

The bound holds for arbitrarily many switches and arbitrary finite task sequences. In particular, equal directional costs give a pure factor of three. A smaller uniform deterministic factor is impossible even with an additive constant that may depend on the chosen symmetric price. This lower bound ranges over price instances.

For the lower bound, charge one unit in the algorithm's prior state and zero in the other. With price m, n tasks and s switches the bill is C=n+(m−1)s. Staying fixed in either state gives 2 OPT ≤ n+m. Following the opposite state gives OPT ≤ m(s+1). Therefore 3 OPT ≤ C+s+2m and ms ≤ C. Increasing m and then the horizon defeats any proposed ratio below three. The formal adversary constructs a sequence against each deterministic history-dependent policy.

**Asymmetry has a real cost.** No pure multiplicative constant works uniformly over all directed prices. For any integer target L, take F=1 and R=(L+1)². Offer tasks (1,0). If the policy stays in A for L+1 requests, offline can pay one. If it moves to B earlier, a subsequent task (0,R) forces it to pay R to return or serve. Staying in A would have cost at most L+1. The proof establishes the impossibility of a uniform pure factor. It does not establish that the additive term above is minimal.

This differs from the earlier 5/3 guarantee. That proof assumed one irreversible switch and restricted prices with a common-work floor. Here the comparator can reverse too, and the task prices can alternate freely. The two-state guarantee does not extend automatically to four service states. If only W and R serve requests in Section 4, then F=R=3 and the two-state theorem applies exactly.

Lean results include Online.optimum, preserve, competitive, symmetric, tight and noPureRatio.

## 6. Verification and scope

The six modules contain 64 new theorem declarations. Lean 4.33.1 accepted all six with warnings treated as errors. A declaration-by-declaration axiom audit found only standard Lean axioms. The work is mathematical. It does not modify executable Rust, claim an empirical speedup or establish publication priority.

From the repository root, check the dependencies and proofs in this order.

```bash
cd proofs/incremental
export LEAN_PATH=.
for module in Foundations Lifting Window Information Basis Itinerary Geodesic Quadratic Reversible; do
    lean -DwarningAsError=true -o "$module.olean" "$module.lean" || exit 1
done
```

The symmetric competitive ratio belongs to the classical theory of [metrical task systems](https://www.cs.huji.ac.il/~nati/PAPERS/bls_online.pdf). The graph question is related to [distance matrix realizability](https://ntrl.ntis.gov/NTRL/dashboard/searchResults/titleDetail/AD614559.xhtml). The fixed vertices and positive directed prices above specify the optimization problem being proved here.

The open mathematical problem for the engine is to derive similarly sharp arithmetic distances for arbitrary degree under a realistic primitive set. In particular, a single addition can have very different costs at different widths. Treating width or retained auxiliary information as part of the state may change both the graph and the competitive analysis.

[Phase 32 investigates the minimum conversion cost for arbitrary degree.](triangle.md)
