import Incremental
set_option autoImplicit false

namespace Incremental
variable {V : Type}

-- Skipped work is computed on the complement of the actual schedule.
theorem partition_work (p : List (Gate V)) (mark : Nat → Bool) :
    work (affected p mark) + work (affected p (fun i => !mark i)) = work p := by
  unfold affected
  induction p with
  | nil => rfl
  | cons g gs ih =>
    dsimp only at ih
    cases h : mark g.dst <;> simp [h, work] <;> omega

-- Charge common costs equally. Extra costs must be in the same units.
theorem pays (p : List (Gate V)) (mark : Nat → Bool) (common extra : Nat) :
    common + work (affected p mark) + extra < common + work p ↔
      extra < work (affected p (fun i => !mark i)) := by
  have := partition_work p mark
  omega

-- For a stream, charge any incremental setup premium once.
theorem stream_pays (updates : List (Nat → Bool)) (p : List (Gate V))
    (extra : (Nat → Bool) → Nat) (setup : Nat) :
    setup + (updates.map (fun m => work (affected p m) + extra m)).sum <
      updates.length * work p ↔
    setup + (updates.map extra).sum <
      (updates.map (fun m => work (affected p (fun i => !m i)))).sum := by
  have total : (updates.map (fun m => work (affected p m) + extra m)).sum +
      (updates.map (fun m => work (affected p (fun i => !m i)))).sum =
      updates.length * work p + (updates.map extra).sum := by
    induction updates with
    | nil => simp
    | cons m ms ih =>
      have := partition_work p m
      simp only [List.map_cons, List.sum_cons, List.length_cons, Nat.succ_mul]
      omega
  omega

-- Full and incremental share the same register file and observable result.
theorem adaptive_correct (p : List (Gate V)) (mark : Nat → Bool) (old s : State V)
    (useFull : Bool) (topo : ordered p)
    (cached : ∀ g ∈ p, g.compute old = s g.dst)
    (clean : ∀ g ∈ p, mark g.dst = false → ∀ i ∈ g.deps, run p s i = old i) :
    run (if useFull then p else affected p mark) s = run p s := by
  cases useFull
  · exact propagate p mark old s topo cached clean
  · rfl

-- The Rust predictor charges one unit per scheduled gate plus one per update.
def estimate (scheduled : List (Gate V)) := work scheduled + scheduled.length + 1

theorem dense_threshold (p : List (Gate V)) (mark : Nat → Bool) :
    work p ≤ estimate (affected p mark) ↔
    work (affected p (fun i => !mark i)) ≤ (affected p mark).length + 1 := by
  have := partition_work p mark
  unfold estimate
  omega

-- With a known full cost, the excess over the cheaper path is at most
-- the absolute prediction error plus selection cost. Exploration is separate.
theorem prediction_bound (full actual forecast selection : Nat) :
    selection + (if full ≤ forecast then full else actual) ≤
      min full actual + selection + (forecast - actual + (actual - forecast)) := by
  split <;> omega

-- One incremental observation and seven full passes with stationary
-- costs. Account for eight decisions and an optional one-time premium.
theorem cycle_pays (inc full decision setup : Nat) :
    setup + inc + 7 * full + 8 * decision < 8 * inc ↔
    setup + 8 * decision < 7 * (inc - full) := by
  omega

-- A stale decision can spend at most the remaining seven passes
-- before the next observation of a stable pattern.
theorem stale_cost (inc full decision n : Nat) (h : n ≤ 7) :
    n * (full + decision) ≤ n * inc + 7 * (full - inc + decision) := by
  calc
    _ ≤ n * (inc + (full - inc + decision)) := Nat.mul_le_mul_left n (by omega)
    _ = n * inc + n * (full - inc + decision) := Nat.mul_add _ _ _
    _ ≤ _ := Nat.add_le_add_left (Nat.mul_le_mul_right _ h) _

-- Reuse a sum via deltas in an exact additive group. The hypotheses are
-- identities of addition/subtraction, independent of numeric representation.
section Sum
variable {A : Type} (add sub : A → A → A) (zero : A)

def total : List A → A
  | [] => zero
  | x :: xs => add x (total xs)

def patch [DecidableEq A] : List (A × A) → A → A
  | [], s => s
  | (x,y) :: xs, s => patch xs (if x = y then s else add (sub s x) y)

theorem patch_correct [DecidableEq A]
    (exchange : ∀ a b c, add (add a b) c = add a (add b c))
    (comm : ∀ a b, add a b = add b a)
    (cancel : ∀ a b, sub (add a b) a = b)
    (preserve : ∀ a b c, sub (add a b) c = add a (sub b c))
    (pairs : List (A × A)) (prefixSum : A) :
    patch add sub pairs (add prefixSum (total add zero (pairs.map Prod.fst))) =
      add prefixSum (total add zero (pairs.map Prod.snd)) := by
  induction pairs generalizing prefixSum with
  | nil => rfl
  | cons pair rest ih =>
    obtain ⟨x,y⟩ := pair
    simp only [List.map_cons, total, patch]
    split
    · next h =>
      subst y
      rw [← exchange, ← exchange, ih]
    · rw [preserve, cancel, exchange, comm _ y, ← exchange, ih, exchange]

-- Match a left-to-right implementation that seeds the accumulator
-- from an arbitrary prefix, including zero or a first operand.
theorem left_total
    (assoc : ∀ a b c, add (add a b) c = add a (add b c))
    (right_id : ∀ a, add a zero = a) (xs : List A) (seed : A) :
    xs.foldl add seed = add seed (total add zero xs) := by
  induction xs generalizing seed with
  | nil => exact (right_id seed).symm
  | cons x xs ih => rw [List.foldl_cons, ih, assoc, total]

theorem patch_fold [DecidableEq A]
    (assoc : ∀ a b c, add (add a b) c = add a (add b c))
    (comm : ∀ a b, add a b = add b a)
    (right_id : ∀ a, add a zero = a)
    (cancel : ∀ a b, sub (add a b) a = b)
    (preserve : ∀ a b c, sub (add a b) c = add a (sub b c))
    (pairs : List (A × A)) (seed : A) :
    patch add sub pairs ((pairs.map Prod.fst).foldl add seed) =
      (pairs.map Prod.snd).foldl add seed := by
  rw [left_total add zero assoc right_id, left_total add zero assoc right_id]
  exact patch_correct add sub zero assoc comm cancel preserve pairs seed

def patchOps [DecidableEq A] : List (A × A) → Nat
  | [] => 0
  | (x,y) :: xs => (if x = y then 0 else 2) + patchOps xs

theorem patch_count [DecidableEq A] (pairs : List (A × A)) :
    patchOps pairs = 2 * (pairs.filter fun t => decide (t.1 ≠ t.2)).length := by
  induction pairs with
  | nil => rfl
  | cons pair xs ih =>
    obtain ⟨x,y⟩ := pair
    by_cases h : x = y <;> simp [patchOps, h, ih] <;> omega

-- A left fold over n nonempty terms uses n-1 additions. A patch uses
-- two operations per changed occurrence, counting repeated edges.
theorem patch_pays (n k overhead : Nat) :
    2*k + overhead < n - 1 ↔ 2*k + overhead + 1 < n := by
  omega
end Sum
end Incremental
