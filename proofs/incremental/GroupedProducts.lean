import ProductDeltas
set_option autoImplicit false
namespace Incremental.Products.Information.Grouped

-- Project the old/new update onto just the zero count. In particular
-- this function performs no rational multiplication or division.
def tick (z : Nat) (e : Rat × Rat) : Nat :=
  (z - (if e.1 = 0 then 1 else 0)) + (if e.2 = 0 then 1 else 0)

theorem project (q : Deltas.Acc) (es : List (Rat × Rat)) :
    es.foldl tick q.1 =
      (es.foldl (fun a e => Deltas.update a e.1 e.2) q).1 := by
  induction es generalizing q with
  | nil => rfl
  | cons e rest ih =>
    have step : tick q.1 e = (Deltas.update q e.1 e.2).1 := by
      by_cases a : e.1 = 0 <;> by_cases b : e.2 = 0 <;>
        simp [tick,Deltas.update,Deltas.pop,Deltas.push,a,b]
    rw [List.foldl_cons, List.foldl_cons, step, ih]

theorem count_only {sites : List Nat} (hd : sites.Nodup) (x : Values)
    (ws : List Write) (valid : ∀ w ∈ ws, w.1 ∈ sites) :
    (Deltas.events x ws).foldl tick (zeros sites x).length =
      (zeros sites (ws.foldl put x)).length := by
  have h := project (Deltas.init sites x) (Deltas.events x ws)
  rw [Deltas.stream hd x ws valid, Deltas.init_spec, Deltas.init_spec] at h
  exact h

def active (sites group : List Nat) := sites.filter fun i => decide (i ∈ group)
def fixed (sites group : List Nat) := sites.filter fun i => decide (i ∉ group)

theorem split_product (sites group : List Nat) (x : Values) :
    prod sites x = prod (fixed sites group) x * prod (active sites group) x := by
  unfold fixed active prod
  induction sites with
  | nil => simp [total]
  | cons i rest ih =>
    by_cases m : i ∈ group
    · simp only [List.filter_cons, m, not_true_eq_false, decide_false, decide_true,
        Bool.false_eq_true, if_false, if_true, List.map_cons, total, ih]
      rw [← Rat.mul_assoc, Rat.mul_comm (x i), Rat.mul_assoc]
    · simp [m, total, ih, Rat.mul_assoc]

-- An arbitrary number of writes inside the group preserve the cofactor.
theorem stable (sites group : List Nat) (x : Values) (ws : List Write)
    (inside : ∀ w ∈ ws, w.1 ∈ group) :
    prod (fixed sites group) (ws.foldl put x) = prod (fixed sites group) x := by
  induction ws generalizing x with
  | nil => rfl
  | cons w ws ih =>
    rw [List.foldl_cons, ih _ (fun a m => inside a (List.mem_cons_of_mem _ m))]
    unfold prod
    apply congrArg (total (· * ·) (1 : Rat))
    apply List.map_congr_left
    intro j m
    have out : j ∉ group := of_decide_eq_true (List.mem_filter.mp m).2
    have ne : j ≠ w.1 := fun e => out (e.symm ▸ inside w (by simp))
    simp [put,ne]

theorem divide_out (xs : List Rat) (c : Rat)
    (nz : c * total (· * ·) 1 xs ≠ 0) :
    xs.foldl (· / ·) (c * total (· * ·) 1 xs) = c := by
  induction xs with
  | nil => simp [total]
  | cons a rest ih =>
    have eq : c * total (· * ·) 1 (a :: rest) = (c * total (· * ·) 1 rest) * a := by
      rw [total, Rat.mul_comm a, Rat.mul_assoc]
    rw [eq] at nz
    have safe := not_or.mp (mt Rat.mul_eq_zero.mpr nz)
    rw [List.foldl_cons, eq, Rat.mul_div_cancel safe.2, ih safe.1]

theorem recover (sites group : List Nat) (x : Values) (nz : prod sites x ≠ 0) :
    ((active sites group).map x).foldl (· / ·) (prod sites x) =
      prod (fixed sites group) x := by
  rw [split_product sites group x] at nz ⊢
  exact divide_out _ _ nz

-- Branch on the projected count before doing arithmetic on hidden factors.
theorem lazy_correct {sites : List Nat} (hd : sites.Nodup) (group : List Nat)
    (x : Values) (ws : List Write) (valid : ∀ w ∈ ws, w.1 ∈ sites)
    (inside : ∀ w ∈ ws, w.1 ∈ group) :
    let z := (Deltas.events x ws).foldl tick (zeros sites x).length
    let y := ws.foldl put x
    (if z = 0 then prod (fixed sites group) x * prod (active sites group) y else 0)
      = prod sites y := by
  dsimp only
  rw [count_only hd x ws valid]
  split
  · rw [← stable sites group x ws inside, ← split_product]
  · next nz =>
      have eq := Deltas.init_value sites (ws.foldl put x)
      rw [Deltas.init_spec] at eq
      simpa [Deltas.value,nz] using eq

-- n factors, a active occurrences, r nonzero answers, z masked answers.
-- Both strategies skip arithmetic on masked answers. H charges additional
-- scan and tracking work per update. Setup includes preparing the cofactor.
theorem reuse_pays (n a r z m h setup : Nat) :
    setup + (r+z)*h + r*(a*m) < r*((n-1)*m) ↔
    setup + (r+z)*h < r*((n-1-a)*m) := by
  rw [Nat.sub_mul (n-1) a m, Nat.mul_sub]
  omega

end Incremental.Products.Information.Grouped
