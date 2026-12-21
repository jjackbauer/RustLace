import LimbCosts

namespace Incremental.LimbCosts.IncrementalCosts

structure Stats where
  total : Nat
  cross : Nat
  wide : Nat
  deriving DecidableEq

def stats (xs : List Nat) : Stats :=
  ⟨xs.sum, pairs xs, (xs.filter (fun x => 8 ≤ x)).length⟩

def join (a b : Stats) : Stats :=
  ⟨a.total + b.total, a.cross + b.cross + a.total*b.total, a.wide + b.wide⟩

def remove (a b : Stats) : Stats :=
  ⟨a.total - b.total, a.cross - b.cross - (a.total - b.total)*b.total, a.wide - b.wide⟩

theorem pairs_append (a b : List Nat) :
    pairs (a ++ b) = pairs a + pairs b + a.sum*b.sum := by
  have h := combine 0 a b
  simp only [decompose, Nat.zero_mul, Nat.zero_add] at h
  omega

theorem concatenate (a b : List Nat) :
    stats (a ++ b) = join (stats a) (stats b) := by
  simp [stats, join, List.sum_append, pairs_append]

theorem sum_perm {a b : List Nat} (p : a.Perm b) : a.sum = b.sum := by
  induction p with
  | nil => rfl
  | cons _ _ ih => simp [ih]
  | swap x y l => simp only [List.sum_cons]; omega
  | trans _ _ h k => exact h.trans k

theorem invariant {a b : List Nat} (p : a.Perm b) : stats a = stats b := by
  have eq : pairs a = pairs b := by
    induction p with
    | nil => rfl
    | cons x p ih => simp only [pairs, ih, sum_perm p]
    | swap x y l =>
      simp only [pairs, List.sum_cons, Nat.mul_add, Nat.mul_comm y x]
      omega
    | trans _ _ h k => exact h.trans k
  simp only [stats, eq, sum_perm p, (p.filter (fun x => decide (8 ≤ x))).length_eq]

theorem inverse (a b : Stats) : remove (join a b) b = a := by
  cases a
  cases b
  simp [remove, join]
  omega

variable {old kept gone fresh next : List Nat}

theorem retained (p : old.Perm (kept ++ gone)) :
    remove (stats old) (stats gone) = stats kept := by
  rw [invariant p, concatenate, inverse]

theorem replacement (p : old.Perm (kept ++ gone)) (q : next.Perm (kept ++ fresh)) :
    join (remove (stats old) (stats gone)) (stats fresh) = stats next := by
  rw [retained p, invariant q, concatenate]

/-- A sequence may include recompilation or full refresh. The incremental
case assumes the graph has reported every changed occurrence exactly once. -/
inductive Valid : List Nat → Stats → Prop where
  | full (xs) : Valid xs (stats xs)
  | step {xs ys stay before after s}
      (prev : Valid xs s)
      (p : xs.Perm (stay ++ before)) (q : ys.Perm (stay ++ after)) :
      Valid ys (join (remove s (stats before)) (stats after))

theorem exact_trace {xs : List Nat} {s : Stats} (v : Valid xs s) :
    s = stats xs := by
  induction v with
  | full => rfl
  | step _ p q ih => rw [ih]; exact replacement p q

/-- Each coordinate of an unaggregated list of new widths matters to
the exact summary, even when the other widths are fixed. -/
theorem sensitive (stay pre post : List Nat) {x y : Nat} (diff : x ≠ y) :
    stats (stay ++ pre ++ (x :: post)) ≠ stats (stay ++ pre ++ (y :: post)) := by
  intro eq
  have h := congrArg Stats.total eq
  simp [stats, List.sum_append] at h
  exact diff h

/-- A deterministic reader correct on all such inputs cannot have the
same observable data after changing just one arbitrary width. -/
theorem distinguish {α : Type} (read : List Nat → α) (decode : α → Stats)
    (stay pre post : List Nat) (ok : ∀ xs, decode (read xs) = stats (stay ++ xs))
    {x y : Nat} (diff : x ≠ y) :
    read (pre ++ (x :: post)) ≠ read (pre ++ (y :: post)) := by
  intro eq
  have h := congrArg decode eq
  rw [ok, ok, ← List.append_assoc, ← List.append_assoc] at h
  exact sensitive stay pre post diff h

def choose (legacy : Bool) (D C F n k : Nat) (all out : Stats) : Bool :=
  if D < 8 ∧ all.wide = 0 then legacy else
    useDivision legacy (2*(D*out.total + out.cross + C*k))
      ((remove all out).cross + C*(n-k-1)) F

theorem same_choice (p : old.Perm (kept ++ gone)) (legacy : Bool) (D C F : Nat) :
    choose legacy D C F old.length gone.length (stats old) (stats gone) =
      if D < 8 ∧ (stats old).wide = 0 then legacy else
        useDivision legacy (division D C gone) (rebuild C kept) F := by
  unfold choose
  rw [retained p, p.length_eq, List.length_append, Nat.add_sub_cancel_right]
  simp [stats, division, rebuild, decompose]

/-- Equal sums and equal pair scores need not give the same width guard. -/
theorem guard_needed :
    let a := stats [2,6,7,2,2,2,2,2,2,2]
    let b := stats [3,4,8,2,2,2,2,2,2,2]
    let r := stats [2,2,2]
    a.total = b.total ∧ a.cross = b.cross ∧
      choose false 2 256 20 10 3 a r ≠ choose false 2 256 20 10 3 b r := by decide

/-- Setup I, number of old scans m, width n, scan charge S, total changed
occurrences K (including hits), charge U, calls t and fixed overhead H. -/
theorem pays (I m n S K U t H : Nat) (pos : 0 < n*S) :
    I + K*U + t*H < m*(n*S) ↔ (I + K*U + t*H)/(n*S) + 1 ≤ m := by
  rw [← Nat.lt_iff_add_one_le, Nat.div_lt_iff_lt_mul pos]

end Incremental.LimbCosts.IncrementalCosts
