import ProductMachine
set_option autoImplicit false
namespace Incremental.Products.Information.Deltas

-- The host now supplies the true old value as well as the new one.
-- The state is (zero count, product of all nonzero occurrences).
abbrev Acc := Nat × Rat

def push (a : Rat) (q : Acc) : Acc :=
  if a = 0 then (q.1 + 1, q.2) else (q.1, a * q.2)

def pop (a : Rat) (q : Acc) : Acc :=
  if a = 0 then (q.1 - 1, q.2) else (q.1, q.2 / a)

def init (sites : List Nat) (x : Values) : Acc :=
  sites.foldr (fun i q => push (x i) q) (0,1)

def value (q : Acc) : Rat := if q.1 = 0 then q.2 else 0

theorem undo (a : Rat) (q : Acc) : pop a (push a q) = q := by
  by_cases h : a = 0
  · simp [pop,push,h]
  · simp [pop,push,h,Rat.mul_comm a q.2,Rat.mul_div_cancel h]

theorem swap (a b : Rat) (q : Acc) :
    push a (push b q) = push b (push a q) := by
  by_cases ha : a = 0 <;> by_cases hb : b = 0 <;> simp [push,ha,hb]
  rw [← Rat.mul_assoc, Rat.mul_comm a b, Rat.mul_assoc]

theorem init_value (sites : List Nat) (x : Values) :
    value (init sites x) = prod sites x := by
  induction sites with
  | nil => rfl
  | cons a t ih =>
    change value (push (x a) (init t x)) = x a * prod t x
    rw [← ih]
    by_cases h : x a = 0 <;> by_cases z : (init t x).1 = 0 <;> simp [value,push,h,z]

theorem init_spec (sites : List Nat) (x : Values) :
    init sites x = ((zeros sites x).length, probe sites x (zeros sites x)) := by
  have rest : probe sites x (zeros sites x) =
      prod sites (fun i => if x i = 0 then 1 else x i) := by
    unfold probe prod
    apply congrArg (total (· * ·) (1 : Rat))
    exact List.map_congr_left fun i m => by simp [replace, m, ones]
  rw [rest]
  clear rest
  induction sites with
  | nil => rfl
  | cons a t ih =>
    change push (x a) (init t x) = (_, (if x a = 0 then 1 else x a) *
      prod t (fun i => if x i = 0 then 1 else x i))
    rw [ih]
    by_cases h : x a = 0 <;> simp [push,h,zeros]

theorem outside {sites : List Nat} (x : Values) (w : Write) (out : w.1 ∉ sites) :
    init sites (put x w) = init sites x := by
  induction sites with
  | nil => rfl
  | cons a t ih =>
    simp only [List.mem_cons, not_or] at out
    change push (put x w a) (init t (put x w)) = push (x a) (init t x)
    rw [ih out.2]
    simp [put,Ne.symm out.1]

-- The same residual state works for the old and new occurrence.
theorem isolate {sites : List Nat} (hd : sites.Nodup) (x : Values)
    (w : Write) (m : w.1 ∈ sites) :
    ∃ c, init sites x = push (x w.1) c ∧ init sites (put x w) = push w.2 c := by
  induction sites with
  | nil => simp at m
  | cons a t ih =>
    obtain ⟨fresh,dist⟩ := List.nodup_cons.mp hd
    rcases List.mem_cons.mp m with eq | mem
    · subst a
      refine ⟨init t x,rfl,?_⟩
      change push (put x w w.1) (init t (put x w)) = _
      rw [outside x w fresh]
      simp [put]
    · obtain ⟨c,h,g⟩ := ih dist mem
      have ne : a ≠ w.1 := fun e => fresh (e.symm ▸ mem)
      refine ⟨push (x a) c,?_,?_⟩
      · change push (x a) (init t x) = _
        rw [h,swap]
      · change push (put x w a) (init t (put x w)) = _
        rw [g,swap]
        simp [put,ne]

def update (q : Acc) (old new : Rat) := push new (pop old q)

theorem update_correct {sites : List Nat} (hd : sites.Nodup) (x : Values)
    (w : Write) (m : w.1 ∈ sites) :
    update (init sites x) (x w.1) w.2 = init sites (put x w) := by
  obtain ⟨c,h,g⟩ := isolate hd x w m
  rw [update,h,g,undo]

-- A stream of old/new pairs may revisit an occurrence any number of times.
def events (x : Values) : List Write → List (Rat × Rat)
  | [] => []
  | w :: ws => (x w.1, w.2) :: events (put x w) ws

theorem stream {sites : List Nat} (hd : sites.Nodup) (x : Values)
    (ws : List Write) (valid : ∀ w ∈ ws, w.1 ∈ sites) :
    (events x ws).foldl (fun q e => update q e.1 e.2) (init sites x) =
      init sites (ws.foldl put x) := by
  induction ws generalizing x with
  | nil => rfl
  | cons w ws ih =>
    simp only [events,List.foldl_cons,update_correct hd x w (valid w (by simp))]
    exact ih _ (fun a m => valid a (List.mem_cons_of_mem _ m))

-- Per-occurrence arithmetic cost for a batch of changed old/new pairs.
-- Zero crossings require only one of division and multiplication.
def cost (d m : Nat) : List (Rat × Rat) → Nat
  | [] => 0
  | (a,b) :: rest =>
    (if a = 0 then 0 else d) + (if b = 0 then 0 else m) + cost d m rest

def nonzero (vs : List Rat) := (vs.filter fun v => decide (v ≠ 0)).length

theorem cost_exact (d m : Nat) (es : List (Rat × Rat)) :
    cost d m es = nonzero (es.map Prod.fst) * d + nonzero (es.map Prod.snd) * m := by
  unfold nonzero
  induction es with
  | nil => simp [cost]
  | cons pair rest ih =>
    obtain ⟨a,b⟩ := pair
    by_cases ha : a = 0 <;> by_cases hb : b = 0 <;>
      simp [cost, ha, hb, ih, Nat.succ_mul] <;> omega

-- Compare a maintained accumulator with a rebuild strategy that checks
-- for zeros first. Each event is a changed occurrence, with multiple
-- occurrences allowed per batch. Only nonzero batch outputs require a fold.
theorem pays (es : List (Rat × Rat)) (n outputs d m upkeep scans : Nat) :
    cost d m es + upkeep < scans + outputs * ((n - 1) * m) ↔
    nonzero (es.map Prod.fst) * d + upkeep <
      scans + outputs * ((n - 1) * m) - nonzero (es.map Prod.snd) * m := by
  rw [cost_exact]
  omega

-- Equal bookkeeping and no nonzero output imply no strict advantage
-- for eager maintenance, even if some events are arithmetically free.
theorem masked_interval (es : List (Rat × Rat)) (d m h : Nat) :
    ¬ cost d m es + h < h := by omega

end Incremental.Products.Information.Deltas
