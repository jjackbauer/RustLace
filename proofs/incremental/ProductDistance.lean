import ProductInformation
set_option autoImplicit false
namespace Incremental.Products.Information

-- If the states differ on the product sites, this is the first horizon
-- at which an observer can tell them apart.
def firstDifference (sites : List Nat) (x y : Values) : Nat :=
  let a := zeros sites x
  let b := zeros sites y
  if a ≠ b then min a.length b.length
  else if probe sites x a ≠ probe sites y b then a.length
  else a.length + 1

variable {sites : List Nat} {x y : Values} {k : Nat}

theorem distinguish_iff (hd : sites.Nodup) (diff : sites.map x ≠ sites.map y) :
    (∃ ws : List Write, ws.length ≤ k ∧
      prod sites (ws.foldl put x) ≠ prod sites (ws.foldl put y)) ↔
      firstDifference sites x y ≤ k := by
  have witness : (∃ ws : List Write, ws.length ≤ k ∧
      prod sites (ws.foldl put x) ≠ prod sites (ws.foldl put y)) ↔
      ¬ SameTraces sites k x y := by
    simp [SameTraces]
  rw [witness, trace_classification hd]
  unfold firstDifference summary
  dsimp only
  by_cases z : zeros sites x = zeros sites y
  · rw [← z]
    by_cases p : probe sites x (zeros sites x) = probe sites y (zeros sites x)
    · simp only [p, ne_eq, not_true_eq_false, if_false]
      split
      · simp; omega
      · split <;> simp [diff] <;> omega
    · simp only [ne_eq, not_true_eq_false, if_false, if_pos p]
      split
      · simp; omega
      · split <;> simp [diff,p] <;> omega
  · rw [if_pos z]
    repeat' split
    all_goals simp [diff,z] <;> omega

theorem shortest_trace (hd : sites.Nodup) (diff : sites.map x ≠ sites.map y) :
    ∃ ws : List Write, ws.length = firstDifference sites x y ∧
      prod sites (ws.foldl put x) ≠ prod sites (ws.foldl put y) := by
  obtain ⟨ws,le,ne⟩ := (distinguish_iff hd diff).mpr (Nat.le_refl _)
  have lb := (distinguish_iff (k := ws.length) hd diff).mp ⟨ws,Nat.le_refl _,ne⟩
  exact ⟨ws, Nat.le_antisymm le lb, ne⟩

end Incremental.Products.Information
