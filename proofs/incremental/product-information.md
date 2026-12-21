# How much information must a product evaluator retain?

Consider the triples (0, 2, 6) and (0, 3, 4). They have identical products.
Every single overwrite gives the same answer on both triples. If the first
factor becomes t, both products become 12t. Writing elsewhere leaves zero.
Two writes suffice to distinguish them. Set the first and second factors
to one and the answers become 6 and 4. [Lean checks this example](ProductExamples.lean).

The [phase 13 result](Products.lean) shows why a zero total loses information.
Here we characterize exactly which distinctions a deterministic evaluator
must preserve, and how the answer changes when the caller supplies old values.

## Indexed writes with a budget

Take a fixed list of distinct, independently writable positions with rational
values x. Values at distinct positions may be equal. Let Z(x) be the zero
positions, z their number, and R(x) the product of the nonzero entries, with
empty product one. A write supplies only a position and a new value. The
evaluator has its retained state and no access to the original vector.
It must report the current product after every sequence of at most k writes,
including the empty sequence. Repeated writes are allowed.

**Exact classification.** Two inputs can share a state if and only if their
entries in the following table agree, including the row.

| Condition | Information distinguishing states | Reason |
|---|---|---|
| z > k | One common state | At least one zero survives every sequence. |
| z = k | Z(x) and R(x) | Exposing a nonzero answer requires spending every write on a different zero. |
| z < k | The entire vector on the writable positions | One additional write after clearing the zeros can isolate any other factor. |

For k = 0 the middle row retains just the product of a zero-free input.
Minimality concerns distinguishable states. A different representation can
carry the same information. This result gives no fixed byte count for
arbitrary rationals.

### Why the classification is exact

1. Replace the positions in a set S by ones. Call the resulting product
   P(S). For arbitrary replacement values the answer equals P(S) times
   the product of the final replacements at those positions. Consequently
   tests using ones capture every distinction. The final write at a
   repeated position determines its replacement.
2. P(S) is nonzero exactly when S covers Z(x). If the zero set fits the
   budget, the smallest successful set identifies the zero positions, and
   P(Z(x)) gives R(x).
3. If z < k, then for every nonzero position i one can recover its value
   as P(Z(x)) divided by P(Z(x) ∪ {i}). The denominator is nonzero. Hence
   equality under all permitted tests forces every coordinate to agree.
   This compares alternative tests starting from the original state. It
   does not claim that one sequence reveals every coordinate.
4. At z = k the only successful support is the zero set. Its remaining
   product and the supplied values determine the response. Above the
   budget all probes are zero. These cases prove sufficiency.

[ProductInformation.lean](ProductInformation.lean) proves both directions.
**trace_classification** covers ordered sequences. **minimal** says that
a deterministic encoding admits an exact decoder precisely when equality
of encoded states implies equality of the table entries.
[ProductMachine.lean](ProductMachine.lean) implements an executable
transition rule and proves **machine_correct**. In the middle row, a
nonzero write to a zero removes its position and multiplies the residual by
the new value. Any other write leaves too many zeros for the remaining
budget. No original vector is required for that transition.

## Shortest distinguishing sequence

For two different vectors on the fixed positions, the minimum number of
writes needed to make their answers differ is given below.

| First difference | Minimum writes |
|---|---:|
| Different zero sets | min(z₁, z₂) |
| Same zero set, different nonzero products | z |
| Same zero set and nonzero product, different vectors | z + 1 |

In the first case, set every zero of the smaller set to one. A zero in
the other input survives. For equal sizes either set works. In the last
case, clear the common zeros and set a differing factor to one.
[ProductDistance.lean](ProductDistance.lean) proves the lower bound
and existence of a sequence of exactly that length. Zero writes means
the original products already differ.

## When the caller supplies the old value

RustLace retains operand registers. This changes the problem. For every
changed occurrence suppose the caller supplies its true previous value
a and replacement b. The pair (z, R) suffices for any number of updates.

- If a is zero, decrement z. Otherwise divide R by a.
- If b is zero, increment z. Otherwise multiply R by b.
- Report zero when z is positive and R otherwise.

[ProductDeltas.lean](ProductDeltas.lean) proves this invariant for all
finite streams, including repeated writes. This is a sufficiency result.
It assumes a truthful stream and counts only aggregate state. The host
still needs a way to supply the previous values. A shared DAG node may
change several occurrences together. Independent writes in the lower
bound need not all be realizable by that DAG.

**When does maintaining R pay?** Let u and v count nonzero old and new
occurrences across updates. Let D and M be fixed division and multiplication
costs. The arithmetic cost is exactly uD + vM. For n factors, h batches
ending with a nonzero product, maintenance overhead H and baseline scan
cost S, the maintained aggregate beats a zero-aware full fold exactly when

$$
uD + vM + H < S + h(n-1)M.
$$

This uses nonempty products and compares strategies over the same stream
with initialization costs included in the overheads if relevant. When
all outputs stay zero and bookkeeping costs match, eager maintenance
cannot win strictly. Keeping R current can still make the next nonzero
answer cheaper. This comparison uses a full fold as the baseline.
The [phase 13 implementation](../../docs/incremental-products.md) also
reuses cofactors and skips hidden work. Its measured performance cannot
be inferred from the comparison alone.

## Verification

From this directory, use Lean 4.33.1 with Std. All 41 new named theorems
and six examples are checked by the following commands.

```sh
set -e
out=$(mktemp -d)
export LEAN_PATH="$out"
for m in Incremental Adaptive Products ProductInformation ProductDistance ProductMachine ProductDeltas ProductExamples; do
  lean -DwarningAsError=true -o "$out/$m.olean" "$m.lean"
done
```
