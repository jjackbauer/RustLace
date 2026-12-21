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
