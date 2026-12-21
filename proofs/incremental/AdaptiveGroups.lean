import GroupedProducts
set_option autoImplicit false
namespace Incremental.Products.Information.Grouped.Adaptive

-- A restored complement is valid even after arbitrary intervening values.
-- The test is exact equality outside the group, not equality of the mask.
theorem restored (sites group : List Nat) (old now : Values) (c : Rat)
    (saved : c = prod (fixed sites group) old)
    (check : ∀ i ∈ sites, i ∉ group → old i = now i) :
    c * prod (active sites group) now = prod sites now := by
  have eq : (fixed sites group).map old = (fixed sites group).map now := by
    apply List.map_congr_left
    intro j m
    obtain ⟨mem,out⟩ := List.mem_filter.mp m
    exact check j mem (of_decide_eq_true out)
  rw [split_product sites group now, saved]
  unfold prod
  rw [eq]

-- Narrowing reclassifies factors formerly in the active group as fixed.
theorem narrow (sites large small : List Nat) (x : Values) (sub : small ⊆ large) :
    prod (fixed sites large) x * prod (fixed (active sites large) small) x =
      prod (fixed sites small) x := by
  have left : fixed (fixed sites small) large = fixed sites large := by
    unfold fixed
    rw [List.filter_filter]
    apply List.filter_congr
    intro j _
    by_cases h : j ∈ large
    · simp [h]
    · have out : j ∉ small := fun m => h (sub m)
      simp [h,out]
  have right : active (fixed sites small) large = fixed (active sites large) small := by
    unfold active fixed
    rw [List.filter_filter,List.filter_filter]
    apply List.filter_congr
    intro j _
    exact Bool.and_comm _ _
  rw [split_product (fixed sites small) large x,left,right]

-- A fixed cofactor is universally reusable without value checks precisely
-- when the group covers every position the workload is allowed to write.
def Unconditional (sites allowed group : List Nat) :=
  ∀ (x : Values) (ws : List Write), (∀ w ∈ ws, w.1 ∈ allowed) →
    prod (fixed sites group) (ws.foldl put x) = prod (fixed sites group) x

theorem coverage {sites allowed group : List Nat} (valid : allowed ⊆ sites) :
    Unconditional sites allowed group ↔ allowed ⊆ group := by
  constructor
  · intro h j m
    apply Classical.byContradiction
    intro out
    have mem : j ∈ fixed sites group :=
      List.mem_filter.mpr ⟨valid m,decide_eq_true out⟩
    have same := h ones [(j,0)] (by simp [m])
    have old : prod (fixed sites group) ones = 1 := by
      generalize fixed sites group = xs
      induction xs with
      | nil => rfl
      | cons a t ih =>
        change ones a * prod t ones = 1
        rw [ih]
        exact Rat.one_mul _
    have now : prod (fixed sites group) (put ones (j,0)) = 0 := by
      unfold prod
      apply (zero_iff (· * ·) (1 : Rat) 0 (by decide) (fun _ _ => Rat.mul_eq_zero) _).mpr
      exact List.mem_map.mpr ⟨j,mem,by simp [put]⟩
    rw [List.foldl_cons,List.foldl_nil,old,now] at same
    exact (by decide : (0 : Rat) ≠ 1) same
  · intro sub x ws h
    exact stable sites group x ws (fun w m => sub (h w m))

-- The union of possible write positions minimizes active width for this
-- policy class. Revalidation permits going beyond this lower bound.
theorem minimum_width {sites allowed group : List Nat} (valid : allowed ⊆ sites)
    (distinct : allowed.Nodup) (h : Unconditional sites allowed group) :
    Unconditional sites allowed allowed ∧ allowed.length ≤ (active sites group).length := by
  refine ⟨(coverage valid).mpr (List.Subset.refl _), distinct.length_le_of_subset ?_⟩
  intro i m
  exact List.mem_filter.mpr ⟨valid m, decide_eq_true ((coverage valid).mp h m)⟩

-- Split a trace into two segments with different working sets. Extra
-- setup and tracking are repaid exactly by the removed multiplications.
theorem segment_pays (u a b r s extra : Nat) (ha : a ≤ u) (hb : b ≤ u) :
    extra + r*a + s*b < (r+s)*u ↔ extra < r*(u-a) + s*(u-b) := by
  have := Nat.mul_le_mul_left r ha
  have := Nat.mul_le_mul_left s hb
  rw [Nat.add_mul, Nat.mul_sub, Nat.mul_sub]
  omega

-- Costs include setup once, plus the cost of displaced entries, if any.
structure Bill where
  baseline : Nat
  chosen : Nat
  tracking : Nat

def gain (b : Bill) := b.baseline - b.chosen
def loss (b : Bill) := b.chosen - b.baseline

theorem trace_pays (bs : List Bill) (setup : Nat) :
    setup + (bs.map (fun b => b.chosen + b.tracking)).sum <
      (bs.map Bill.baseline).sum ↔
    setup + (bs.map (fun b => loss b + b.tracking)).sum < (bs.map gain).sum := by
  have balance : (bs.map (fun b => b.chosen + b.tracking)).sum + (bs.map gain).sum =
      (bs.map Bill.baseline).sum + (bs.map (fun b => loss b + b.tracking)).sum := by
    induction bs with
    | nil => rfl
    | cons b rest ih =>
      simp only [List.map_cons,List.sum_cons,gain,loss] at *
      omega
  omega

-- A hit costs one multiplication per active position plus validation.
-- A miss has the baseline arithmetic cost and may add tracking overhead.
theorem cache_pays (hits misses base a m validate missCost setup : Nat) :
    setup + hits * (a*m + validate) + misses * (base + missCost) <
      (hits + misses) * base ↔
    setup + misses * missCost < hits * (base - (a*m + validate)) := by
  rw [Nat.mul_sub, Nat.add_mul, Nat.mul_add misses]
  omega

-- Minimum profitable number of hits given a positive net saving per hit.
theorem hit_threshold (cost saving hits : Nat) (pos : 0 < saving) :
    cost < hits * saving ↔ cost / saving + 1 ≤ hits := by
  exact (Nat.div_lt_iff_lt_mul pos).symm

-- Widening covers a recurring cycle if each update only changes positions
-- in the union. Compare against paying the miss cost every time.
theorem group_pays (r a base overhead setup : Nat) :
    setup + r * (a + overhead) < r * base ↔
      setup < r * (base - (a + overhead)) := by
  rw [Nat.mul_sub]
  omega

-- Regrouping from width a to b costs a-b extra multiplications to form
-- the smaller group's cofactor. They replace the same work on the first hit.
theorem shrink_pays (r a b overhead : Nat) (sub : b ≤ a) :
    a - b + (r+1)*b + overhead < (r+1)*a ↔ overhead < r*(a-b) := by
  rw [Nat.succ_mul, Nat.succ_mul, Nat.mul_sub]
  omega

-- Rust uses a conservative one-unit tracking allowance and the phase 13
-- estimate of two multiplication units per division on a nonzero miss.
def miss (n k : Nat) := min (n-1) (3*k)

-- Repartition once instead of paying the current miss, followed by
-- two predicted A/B cycles with no full sweep or intervening eviction.
theorem cycle_threshold (n k j width : Nat) :
    (n-1) + 4*(width+1) < miss n k + 2*(miss n k + miss n j) ↔
    (n-1 - miss n k) + 4*(width+1) < 2*(miss n k + miss n j) := by
  have h : miss n k ≤ n-1 := Nat.min_le_left _ _
  omega

-- A cached candidate can be profitable for some positive number of
-- future hits exactly when validation leaves a strictly positive margin.
theorem viable (base width validate setup : Nat) :
    (∃ hits : Nat, setup + hits * (width + validate) < hits * base) ↔
      width + validate < base := by
  constructor
  · rintro ⟨hits,h⟩
    have := (group_pays hits width base validate setup).mp h
    apply Classical.byContradiction
    intro no
    rw [Nat.sub_eq_zero_of_le (Nat.le_of_not_gt no), Nat.mul_zero] at this
    omega
  · intro h
    refine ⟨setup+1,(group_pays _ _ _ _ _).mpr ?_⟩
    have := Nat.mul_le_mul_left (setup+1) (show 1 ≤ base - (width + validate) by omega)
    omega

-- Split a widened group into two sides. The fixed factor belongs to
-- the left. Each branch refreshes exactly the side(s) that changed.
theorem split_cached (sites union right : List Nat) (now : Values) (c l r : Rat)
    (hc : c = prod (fixed sites union) now)
    (hl : l = c * prod (fixed (active sites union) right) now)
    (hr : r = prod (active (active sites union) right) now) :
    l * r = prod sites now := by
  rw [hl, hr, hc, Rat.mul_assoc, ← split_product, ← split_product]

-- One left-only update costs l+1 multiplies. A right-only update costs r.
-- Updating both costs l+r, so simultaneous changes give no savings.
theorem split_pays (l r leftOnly rightOnly both tracking : Nat)
    (nonempty : 1 ≤ r) :
    leftOnly * (l+1) + rightOnly * r + both * (l+r) + tracking <
      (leftOnly + rightOnly + both) * (l+r) ↔
    tracking < leftOnly * (r-1) + rightOnly * l := by
  have h := Nat.mul_le_mul_left leftOnly nonempty
  rw [Nat.add_mul, Nat.add_mul, Nat.mul_sub]
  simp only [Nat.mul_add, Nat.mul_one] at *
  omega

end Incremental.Products.Information.Grouped.Adaptive
