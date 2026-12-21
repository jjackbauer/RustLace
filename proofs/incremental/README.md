# What incremental evaluation guarantees

Run `lean -DwarningAsError=true Incremental.lean` in this folder with Lean 4.33.1.
The [proofs](Incremental.lean) use only Std. The model describes pure gates
on a register file. Each gate reads a sufficient list of operands and
writes one destination. The new initial state has fresh inputs alongside
cached results from the previous evaluation.

## Correctness

* **skip** says that if the operands still agree with the old state and
  the cached answer occupies its slot, the instruction leaves the whole
  register file unchanged.
* **incremental** lifts this rule to a program. Mark changed inputs and
  close the marks forward over dependencies. A clean gate must have a
  valid cached value and clean operands. Induction shows that running just
  the marked gates yields the same state as a full pass.
* **propagate** permits a smaller schedule on a topologically ordered
  program with unique destinations. Each skipped gate must have unchanged
  final operand values. No later instruction writes these operands, so
  they already have their final values when the gate would run. The skip
  rule applies. For instance, a change from 3 to −3 requires checking the
  square but leaves its value 9 available to every consumer.
* **eliminate** characterizes permanent removal of a coordinate from a
  sufficient support. Changing it alone must preserve the result for
  every state. The proof changes that coordinate first and then applies
  locality. **essential** gives the converse obstruction from a single
  differing pair. A coincidence on one update cannot justify permanent
  removal.

## Cost and lower bound

**cost** counts one visit per scheduled instruction plus the lengths of
its operand lists. **bounded** ensures filtering never increases this sum.
For a schedule S this is exactly |S| plus its incoming edge count, with
repeated operands counted separately. Discovery, binding checks, numeric
bit complexity, storage and copying are outside that measure.

**untouched** shows that a slot outside the write set retains its initial
value. Hence **writes** requires at least k instructions to materialize k
distinct changed slots in this model. An evaluator required to return
only the root may avoid materializing intermediates. The theorem gives
no universal optimum for that problem.

## Interaction rank

The Boolean split definition follows the earlier SharedWitnessRank
Conjunction model. A split of width r writes R(x,w) as an XOR of two
one-sided functions and an r-bit inner product over GF(2).
**update_width** proves that, for an inhabited left domain, exactly the
same widths represent all differences R(x,w) XOR R(y,w) as a function
of (x,y) XOR an inner product between features of (x,y) and of w.
In the forward direction the right-only term cancels. In reverse,
fixing a reference x recovers a split. The minimum widths therefore
coincide whenever a finite representation exists.

**unilateral** shows why this cannot predict execution time. Any function
of x alone has width zero, regardless of the work needed to compute it.
Phase 11 uses exact register equality for propagation. It makes no
rank-based prediction for rational arithmetic.

## Scope

The Lean model assumes successful pure operations. It does not verify
the Rust compiler, heap scheduling, arithmetic kernel, resource limits
or cancellation. The [implementation and measurements](../../docs/incremental-evaluation.md)
cover those engineering decisions separately.

## Phase 12 break-even analysis

[Adaptive.lean](Adaptive.lean) imports the phase 11 model. To check both
files from this folder with Lean 4.33.1, run the following commands.

```sh
out=$(mktemp -d)
lean -DwarningAsError=true -o "$out/Incremental.olean" Incremental.lean
LEAN_PATH="$out" lean -DwarningAsError=true Adaptive.lean
```

**partition_work** partitions a program into scheduled and skipped gates.
Every gate contributes one visit plus its operand count to exactly one
side. **pays** gives a strict break-even criterion. If F is full work,
S scheduled work and H the additional cost of incremental execution,
then S + H < F exactly when H is smaller than the skipped work.
Shared costs cancel. **stream_pays** sums this identity across updates
and charges any incremental setup premium once. Total savings must exceed
that premium plus all update overheads. In this model H may depend on
the schedule. The result requires consistent units throughout.

**adaptive_correct** proves that either choice yields the same register
state under the ordering and cache hypotheses of **propagate**.
**dense_threshold** instantiates the decision for the estimate used by
RustLace. Charging one unit per scheduled gate plus one per update favors
a full pass when skipped work is at most that charge. Those weights are
an engineering estimate. The theorem proves the comparison for those
weights, without assigning a time to a gate.

**prediction_bound** compares a decision with the cheaper path given an
exact full cost and a forecast of incremental cost. Excess cost is at
most the absolute forecast error plus selection cost. Probing and forced
paths are outside this bound. **cycle_pays** evaluates the chosen sampling
interval under stationary costs. After one incremental observation and
seven sweeps, seven times the per-call saving must exceed setup plus eight
decisions to beat always running incrementally. **stale_cost** bounds the
penalty for up to seven stale sweeps at fixed costs. It does not bound
how many times the workload can change.

**patch_correct** and **patch_fold** prove replacement of changed terms
in a cached sum using exact addition and subtraction. The proof inducts
over old/new operand pairs. It moves each subtraction through the prefix,
cancels the old term, then folds the replacement into that prefix.
**left_total** connects the recursive specification to a left fold.
**patch_count** counts two operations per changed occurrence, including
repeated references. **patch_pays** gives the threshold for a sum with
n terms, k changed occurrences and h extra operation units. Updating
wins exactly when 2k + h + 1 < n. Rust compares arithmetic counts with
h = 0. Scanning operands, allocating values and differences in operand
size still affect measured time.

See the [phase 12 measurements](../../docs/adaptive-execution.md).

## Phase 13 products

[Products.lean](Products.lean) uses the phase 12 fold and replacement
loop. The model assumes exact, associative and commutative multiplication,
a unit distinct from zero, no zero divisors and cancellation by a nonzero
factor. It covers exact rational arithmetic. It does not assume division
by zero has a useful value. Run the following from this folder.

```sh
out=$(mktemp -d)
export LEAN_PATH="$out"
lean -DwarningAsError=true -o "$out/Incremental.olean" Incremental.lean
lean -DwarningAsError=true -o "$out/Adaptive.olean" Adaptive.lean
lean -DwarningAsError=true Products.lean
```

### Correctness

- **zero_iff** and **safe_divisors** show that a product vanishes exactly
  when it contains a zero, and a nonzero old product permits division by
  every old occurrence. **seeded_fold** connects the specification to
  multiplication from the first operand.
- **replace_nonzero** and **ratio_correct** handle an arbitrary list of
  old/new pairs. Dividing out an old factor and multiplying in its
  replacement preserves the intended product at every step.
  **update_correct** combines that rule with a zero test and a fresh
  product fallback. **replacement_count** counts changed occurrences.
- **factor_out**, **recover_cofactor** and **reuse_cofactor** separate one
  position from the remaining factors. A cached product of the remaining
  factors stays valid across any change to that position, including
  transitions through zero, as long as the other factors stay fixed.
- **zero_loses_information** and **no_total_only_update** explain the
  recovery requirement. For instance, 0 × 3 and 0 × 5 both give zero.
  Replacing 0 by 1 must return 3 in one case and 5 in the other. An
  updater receiving only the old total and the old/new factor values
  cannot distinguish these cases.

### Profitability

Let n count all factor occurrences, k the changed occurrences, M the cost
of a multiplication, D the cost of a division and H the extra bookkeeping.
All costs are nonnegative integers in the same units. The baseline uses
n − 1 multiplications for a nonempty product.

| Result | Strict saving condition |
|---|---|
| **ratio_pays** | k(D + M) + H < (n − 1)M |
| **policy_threshold** | 3k + 1 < n for D = 2, M = 1 and H = 0 |
| **cofactor_pays** | H < (n − 2)M for an available cofactor and n ≥ 2 |
| **zero_pays** | Testing for a zero costs less than (n − 1)M |
| **cofactor_stream_pays** | Setup + (r + z)H < r(n − 2)M for r nonzero and z zero outputs at one changing position |

The stream comparison lets both strategies short-circuit zeros and
cancels their shared costs. Only nonzero outputs save multiplications.
The single zero comparison uses a baseline that visits all factors.
The actual cost of exact division and multiplication varies with bit
length and cancellation. The model neither fixes that ratio in hardware
nor proves profitability for every stream. See the
[phase 13 measurements](../../docs/incremental-products.md).

### Exact information requirements

The [product information theorem](product-information.md) classifies the
minimal distinctions required to answer up to k indexed writes. It also
derives the shortest distinguishing sequence and proves how the cost
changes when true old values are available from operand registers.

## Phase 14 grouped product reuse

[GroupedProducts.lean](GroupedProducts.lean) checks a lazy alternative to
maintaining the nonzero product after every change. Compile it after the
[product information modules](product-information.md#verification) with
the same LEAN_PATH using `lean -DwarningAsError=true GroupedProducts.lean`.

* **project** and **count_only** extract the zero count from the old/new
  update rule. The count uses only zero tests and natural number operations.
* **split_product** partitions the product by position. **stable** proves
  that writes inside a group preserve the product of all positions outside
  it. **divide_out** and **recover** derive that cofactor from a nonzero
  old product by exact division.
* **lazy_correct** combines these results for any finite stream of valid
  writes in the group. A positive count certifies a zero result. Otherwise,
  multiplying the cofactor by the current values inside the group gives
  exactly the full product. A repeated operand is modeled by one write
  for each affected occurrence.
* **reuse_pays** compares reuse to rebuilding after both strategies have
  checked for zeros. Let n be the number of factors, a the group size, M
  the multiplication cost, H extra bookkeeping per call, r the number of
  nonzero answers and z the number of zero answers. Reuse wins exactly
  when setup + (r + z)H < r(n − 1 − a)M for a proper group. This model
  predicts arithmetic savings under the given costs. It does not assign
  machine times to exact arithmetic.

See the [implementation and measurements](../../docs/grouped-products.md).

## Phase 15 adaptive groups and cofactor caching

[AdaptiveGroups.lean](AdaptiveGroups.lean) proves 14 results about
reusing exact products. Run the following with Lean 4.33.1 from this
directory. Only Std and the earlier local proofs are needed.

```sh
set -e
out=$(mktemp -d)
export LEAN_PATH="$out"
for m in Incremental Adaptive Products ProductInformation ProductMachine ProductDeltas GroupedProducts AdaptiveGroups; do
  lean -DwarningAsError=true -o "$out/$m.olean" "$m.lean"
done
```

### What a group must cover

A group G lets an evaluator hold the product of factors outside G fixed.
**coverage** characterizes when that cofactor is valid for every input
and every sequence of independent writes from an allowed set. Every
allowed position must belong to G. For necessity, start with ones and
write zero to an uncovered position. Sufficiency follows from phase 14's
stability proof. **minimum_width** therefore gives a matching lower bound
on active width for this policy class. This is not a lower bound on all
algorithms or on DAGs whose inputs necessarily change together.

**restored** proves that an older cofactor works again if the current
outside values equal the saved ones, regardless of intervening writes.
Equality of those values is sufficient. Different values can also
produce the same product. **narrow** proves the identity for moving
unchanged factors from the group into its cofactor. **split_cached**
proves reconstruction from two partial products, with the cofactor
included on the left.

### When the work pays off

The following statements use nonnegative integer costs in consistent
units and strict improvement. Equality means a tie.

* **trace_pays** covers an arbitrary sequence. Add up the savings on
  cheaper steps. They must exceed setup, tracking and the sum of the
  losses on more expensive steps. The comparison allows varying costs
  and admits charges for evictions or bad predictions.
* **cache_pays** gives the fixed-cost case. Let B be arithmetic cost on
  a miss, a the active width, M the cost of multiplication, V validation
  per hit, H extra work per miss and S setup. With p hits and q misses,
  caching wins exactly when S + qH < p(B − aM − V).
  **viable** requires a positive margin for any number of hits to
  suffice. **hit_threshold** gives the minimum hit count as
  ⌊(S + qH)/(B − aM − V)⌋ + 1 when the denominator is positive.
* **group_pays** specializes the comparison to one group.
  **segment_pays** compares keeping width u throughout with using
  widths a and b for r and s nonzero answers, in multiplication units.
  Adaptation wins exactly when its extra cost is below
  r(u − a) + s(u − b). **shrink_pays** accounts for the first narrow
  evaluation. Moving a − b factors into the cofactor costs exactly the
  multiplications saved on that first call. Later uses create savings.
* **cycle_threshold** compares a fresh partition plus two predicted
  cycles against three misses of type A and two of type B. The model
  charges one tracking unit per predicted reuse. **split_pays** compares
  two partial products with recomputing a widened group. If the left
  side has L active positions and the right R, a left-only update saves
  R − 1 multiplications and a right-only update saves L. Updating both
  saves none. Summed savings must exceed tracking.

These theorems do not predict future activity, validate the Rust
implementation or assign hardware timings. See the
[policy and benchmark](../../docs/adaptive-groups.md) for the engineering
choices and their measured consequences.

## Phase 16 bounded history probes

[BoundedPolicy.lean](BoundedPolicy.lean) uses only Std. Run
`lean -DwarningAsError=true BoundedPolicy.lean` in this directory.

For each product, count unsuccessful probes U, validated restorations H,
and fallbacks F. An unsuccessful probe here means any history decision
other than restoration, including a useful widening or a new admission.
The initial reserve is 480. Charge 15 per unsuccessful probe, leave it
unchanged on a restoration and earn one on a fallback. A stale snapshot
can forfeit the rest. For every prefix, **reserve** proves

    15 U + remaining ≤ 480 + F.

Thus **probe_bound** gives U ≤ 30 + floor((U + F)/16). With no hits,
U + F is the total number of eligible misses. **tight** and **attainable**
show the bound can be reached after 32 probes and after any number of
additional full cycles of 480 skips and 32 probes.

**preserved** and **refines** relate the two-mode model to this accounting.
The model encodes a positive counter n as n − 1. Each mode transition
preserves the counter range and extends a valid trace. The Rust counters
use n directly. This is a model proof with separate Rust tests.

Let N = U + F + H. If routing and other overhead cost at most G per
opportunity, unsuccessful probes cost at most P extra, and each
restoration saves at least D net of its lookup, **pays** gives a
sufficient condition for strict improvement over the chosen baseline.

    D H > G N + P (30 + floor((U + F)/16))

**overhead** bounds the excess cost under the same assumptions with
D = 0. Costs of changes that persist beyond a decision must be included
in these charges. The unconditional result bounds probe counts. It gives
no unconditional bound on elapsed time or arbitrary-precision arithmetic.
See the [implementation and measurements](../../docs/bounded-policy.md).

## Phase 17 limb-weighted arithmetic

[LimbCosts.lean](LimbCosts.lean) uses Std. Run
`lean -DwarningAsError=true LimbCosts.lean` from this directory.

Count the base-2⁶⁴ limbs in a rational's numerator magnitude and
denominator together. **component** and **width** show that the output
width of a reduced product is at most the sum of the input widths,
given the component bounds and minimal output widths. For division,
exchange the second numerator and denominator after excluding zero.

For an initial width s and successive factor widths X, charge the
product of the input widths at each operation and let the running width
grow by addition. **decompose** gives the closed form

    sweep(s, X) = s · sum(X) + pairs(X)
    pairs(X) = sum of X[i] · X[j] over i < j

**combine** decomposes a run at any split. **upper** bounds the sum of
actual width products by the additive estimate even when cancellation
reduces intermediate widths. Comparing two upper bounds alone cannot
order the actual costs.

Let D be the old result width, R the old widths at removed occurrences
and K the retained widths. The two routes construct the same cofactor,
then multiply in the new active values. That shared tail cancels.
**profitable** and **threshold** give the exact strict comparison and
cutoff on D in the pure model. **reversal** shows why counts alone
are insufficient. **reciprocal_example** shows how a retained reciprocal
can favor division.

**hybrid** adds a fixed charge C per weighted call. With a switching
margin F, moving from a rebuild to division pays in this model exactly when

    2 · (D · sum(R) + pairs(R) + C · |R|) + F
      < pairs(K) + C · (|K| − 1).

**keep_division** quantifies when saving fixed charges offsets higher
limb work. **fixed_reversal** gives a concrete change of decision.
**implements_select** verifies the two branches of the modeled Boolean
selector. **no_regret** bounds its selected estimate by both the incumbent
estimate and the cheaper estimate plus F. Selection overhead is separate.
**robust** transfers a strict switch to real savings if the two one-sided
estimation errors and the decision cost together fit in F in common units.

The proof does not calibrate the cost of GCD, allocation or rational
arithmetic on a processor. The [implementation and measurements](../../docs/limb-costs.md)
describe the calibration experiment and its limits.

## Phase 18 incremental cost statistics

[IncrementalCosts.lean](IncrementalCosts.lean) imports LimbCosts. From
this directory run

```sh
out=$(mktemp -d)
export LEAN_PATH="$out"
lean -DwarningAsError=true -o "$out/LimbCosts.olean" LimbCosts.lean
lean -DwarningAsError=true IncrementalCosts.lean
```

Write S for the sum of operand widths, P for the sum of products over
unordered pairs of distinct occurrences, and W for the number of widths
at least eight. A repeated register counts once per position. For
disjoint groups A and B, S and W add and the third quantity obeys

    P(A ∪ B) = P(A) + P(B) + S(A) S(B).

**pairs_append**, **concatenate**, **sum_perm** and **invariant** show
that positions can be partitioned in any order. **inverse** and
**retained** remove the old changed occurrences from the total, including
the cross term. **replacement** adds the new ones. **exact_trace** proves
that the maintained summary equals a fresh summary after any valid
sequence. Each update must supply the old and new occurrences with a
common unchanged remainder. Rust tests check this precondition against
a scan of the operand list.

**same_choice** proves equality with the phase 17 decision for arbitrary
cost constants. **guard_needed** gives two width lists with identical
sum and pair score but distinct decisions because one contains an
eight-limb operand. S and P alone therefore cannot implement that policy
on all model inputs. The theorem does not assert that three machine
words are necessary.

**sensitive** and **distinguish** show that varying any one independent
new width changes the required observation for an exact summary. In a
deterministic coordinate-query model, skipping an independent coordinate
leaves the observations unchanged when that coordinate alone varies.
Hence every coordinate must be read. The O(k) update matches this bound
for k independently supplied widths. The argument does not apply to
preaggregated deltas, constrained duplicate writes or a reader required
only to output the Boolean decision.

**pays** quantifies the separate cost of maintaining the summary. For
t updates with K changed occurrences in total and m phase 17 scans of
width n, assign I to setup, S to each old scan position, U to each
changed occurrence and H to each update. When nS is positive, maintaining
the summary wins strictly in this accounting exactly when

    m ≥ floor((I + K U + t H) / (n S)) + 1.

In this last formula S denotes a cost. Full refreshes and other costs
must be accounted for consistently. See [measurements](../../docs/incremental-costs.md).

## Phase 19 compiled bindings and change-driven evaluation

[Bindings.lean](Bindings.lean) imports Incremental. From this directory run

```sh
out=$(mktemp -d)
export LEAN_PATH="$out"
lean -DwarningAsError=true -o "$out/Incremental.olean" Incremental.lean
lean -DwarningAsError=true Bindings.lean
```

A layout maps each required input to a position in a caller's vector.
**exists_layout** characterizes validity by uniqueness of all supplied
names and coverage of every required one. **lookup** proves the selected
value agrees with any matching position. **reuse** proves that validating
the mapped names suffices when every supplied position is covered.
Extra names require separate duplicate checks. **ordered** gives
equivalence for any evaluator on input vectors when the vector follows
the validated order.

**exact_iff** and **list_exact** characterize when a sparse assignment
reconstructs a complete target state. Each written value must equal
its target and each omitted value must be unchanged. **absent** and
**present** connect unique-key lists to partial maps. **missing_change**
gives a witness to state disagreement if a change is omitted. The final
expression may still coincide, for example when another factor is zero.

**evaluate** combines reconstruction with the earlier propagation
theorem. With topological order, consistent cached gates and unchanged
dependencies at skipped gates, the affected program gives the same
state as executing every gate on the complete refresh. The intermediate
target contains fresh inputs and the old gate registers. The theorem
assumes validated input indices, a valid baseline and a correct schedule.
Rust tests cover the API checks and invalidation behavior.

**quadratic** and **permutation_cost** count exactly n² name comparisons
in the old path for a valid complete permutation. Duplicate checking
uses n(n−1)/2 and searching the n positions uses n(n+1)/2. These are
comparisons, independent of how many bytes a comparison inspects.

**pays** gives the first profitable call count for setup I, baseline B
and steady cost F, assuming F < B. It is floor(I/(B−F)) + 1.
**sparse_pays** allows variable batch sizes. For t calls with K total
submitted assignments, fixed cost H per call, and U per assignment,
sparse binding wins exactly when

    I + K U < t (B − H).

All costs must use common units. Any work done to discover changes must
be charged to the sparse side. Only identical downstream costs cancel.
See [API and measurements](../../docs/compiled-bindings.md).
