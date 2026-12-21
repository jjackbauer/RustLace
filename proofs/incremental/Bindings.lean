import Incremental
set_option autoImplicit false
namespace Incremental.Bindings

variable {V Name : Type} {n m : Nat}

/-- A validated layout maps each plan input to its position in the
caller's complete vector. Unused names are allowed, duplicates are not. -/
def Layout (need : Fin n → Name) (names : Fin m → Name)
    (atPos : Fin n → Fin m) : Prop :=
  (∀ a b, names a = names b → a = b) ∧ ∀ i, names (atPos i) = need i

variable {need : Fin n → Name} {names : Fin m → Name} {pos : Fin n → Fin m}

theorem exists_layout :
    (∃ p, Layout need names p) ↔
    (∀ a b, names a = names b → a = b) ∧ ∀ i, ∃ j, names j = need i := by
  constructor
  · rintro ⟨p, unique, covers⟩
    exact ⟨unique, fun i => ⟨p i, covers i⟩⟩
  · rintro ⟨unique, covers⟩
    exact ⟨fun i => Classical.choose (covers i), unique, fun i => Classical.choose_spec (covers i)⟩

theorem lookup (ok : Layout need names pos) (values : Fin m → V)
    (i : Fin n) (j : Fin m) (matchName : names j = need i) :
    values (pos i) = values j := by
  rw [ok.1 _ _ ((ok.2 i).trans matchName.symm)]

theorem reuse (ok : Layout need names pos) (next : Fin m → Name)
    (same : ∀ i, next (pos i) = need i)
    (surj : ∀ j, ∃ i, pos i = j) : Layout need next pos := by
  have eq : next = names := by
    funext j
    obtain ⟨i, rfl⟩ := surj j
    exact (same i).trans (ok.2 i).symm
  rw [eq]
  exact ok

theorem ordered (ok : Layout need names pos) (values : Fin m → V)
    (env : Name → V) (bound : ∀ j, values j = env (names j))
    (eval : (Fin n → V) → V) :
    eval (fun i => values (pos i)) = eval (fun i => env (need i)) := by
  congr 1
  funext i
  rw [bound, ok.2]

/-- Delta is the partial map after rejecting repeated or invalid indices.
Unmentioned registers retain their previous values. -/
def applyDelta (old : State V) (delta : Nat → Option V) : State V :=
  fun i => (delta i).getD (old i)

theorem exact_iff (old target : State V) (d : Nat → Option V) :
    applyDelta old d = target ↔
    (∀ i x, d i = some x → x = target i) ∧
    (∀ i, d i = none → old i = target i) := by
  constructor
  · intro h
    subst target
    exact ⟨fun i x hx => by simp [applyDelta, hx], fun i hi => by simp [applyDelta, hi]⟩
  · rintro ⟨written, omitted⟩
    funext i
    cases h : d i with
    | none => simpa [applyDelta, h] using omitted i h
    | some x => simpa [applyDelta, h] using written i x h

/-- List representation of a sparse call, with validity checked on keys. -/
def writes : List (Nat × V) → Nat → Option V
  | [], _ => none
  | (j, x) :: xs, i => if j = i then some x else writes xs i

theorem absent (xs : List (Nat × V)) (i : Nat) :
    writes xs i = none ↔ i ∉ xs.map Prod.fst := by
  induction xs with
  | nil => simp [writes]
  | cons pair xs ih =>
    obtain ⟨j, x⟩ := pair
    by_cases h : j = i <;> simp [writes, h, ih, Ne.symm]

theorem present (xs : List (Nat × V)) (unique : (xs.map Prod.fst).Nodup)
    (i : Nat) (v : V) : writes xs i = some v ↔ (i,v) ∈ xs := by
  induction xs with
  | nil => simp [writes]
  | cons pair xs ih =>
    obtain ⟨j, x⟩ := pair
    rw [List.map_cons, List.nodup_cons] at unique
    by_cases h : j = i
    · subst j
      have miss : (i,v) ∉ xs := fun h => unique.1 (List.mem_map.mpr ⟨(i,v),h,rfl⟩)
      simp [writes, miss, eq_comm]
    · simp [writes, h, Ne.symm h, ih unique.2]

theorem list_exact (old target : State V) (xs : List (Nat × V))
    (unique : (xs.map Prod.fst).Nodup) :
    applyDelta old (writes xs) = target ↔
      (∀ i v, (i,v) ∈ xs → v = target i) ∧
      (∀ i, i ∉ xs.map Prod.fst → old i = target i) := by
  simp only [exact_iff, present xs unique, absent]

theorem missing_change (old target : State V) (d : Nat → Option V) (i : Nat)
    (missing : d i = none) (changed : old i ≠ target i) :
    applyDelta old d i ≠ target i := by
  simpa [applyDelta, missing] using changed

/-- Target is the complete input refresh with prior gate registers.
Use the earlier ordered-program theorem for change propagation. -/
theorem evaluate (p : List (Gate V)) (scheduled : Nat → Bool)
    (old target : State V) (d : Nat → Option V)
    (written : ∀ i x, d i = some x → x = target i)
    (omitted : ∀ i, d i = none → old i = target i)
    (topo : Incremental.ordered p)
    (cached : ∀ g ∈ p, g.compute old = target g.dst)
    (clean : ∀ g ∈ p, scheduled g.dst = false →
      ∀ i ∈ g.deps, run p target i = old i) :
    run (affected p scheduled) (applyDelta old d) = run p target := by
  rw [(exact_iff old target d).mpr ⟨written, omitted⟩]
  exact propagate p scheduled old target topo cached clean

/-- Count a linear search through each position once and every unordered
pair once for duplicate detection in a complete permutation. -/
def comparisons : Nat → Nat
  | 0 => 0
  | k+1 => comparisons k + k + (k+1)

theorem quadratic (k : Nat) : comparisons k = k*k := by
  induction k with
  | zero => rfl
  | succ k ih => rw [comparisons, ih, Nat.succ_mul, Nat.mul_succ]

theorem permutation_cost (k : Nat) (positions : List Nat)
    (p : positions.Perm (List.range k)) :
    (List.range k).sum + (positions.map Nat.succ).sum = k*k := by
  have aux : (positions.map Nat.succ).sum = ((List.range k).map Nat.succ).sum := by
    generalize List.range k = ys at *
    induction p with
    | nil => rfl
    | cons _ _ ih => simp [ih]
    | swap x y l => simp only [List.map_cons, List.sum_cons]; omega
    | trans _ _ h t => exact h.trans t
  rw [aux, ← quadratic]
  clear aux p positions
  induction k with
  | zero => rfl
  | succ k ih =>
    rw [List.range_succ, List.map_append, List.sum_append, List.sum_append, comparisons]
    simp only [List.sum_singleton, List.map_singleton]
    omega

theorem pays (setup calls baseline fast : Nat) (gain : fast < baseline) :
    setup + calls*fast < calls*baseline ↔
    setup / (baseline-fast) + 1 ≤ calls := by
  rw [← Nat.lt_iff_add_one_le, Nat.div_lt_iff_lt_mul (by omega), Nat.mul_sub]
  omega

theorem sparse_pays (setup calls full perWrite writes fixed common : Nat) :
    setup + calls*fixed + writes*perWrite + common < calls*full + common ↔
    setup + writes*perWrite < calls*(full-fixed) := by
  rw [Nat.mul_sub]
  omega

end Incremental.Bindings
