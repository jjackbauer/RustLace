import Std
set_option autoImplicit false
namespace Incremental
variable {V : Type}
abbrev State (V : Type) := Nat → V

structure Gate (V : Type) where
  dst : Nat
  deps : List Nat
  compute : State V → V
  locality : ∀ s t, (∀ i ∈ deps, s i = t i) → compute s = compute t

def step (g : Gate V) (s : State V) : State V :=
  fun i => if i = g.dst then g.compute s else s i

def run : List (Gate V) → State V → State V
  | [], s => s
  | g :: gs, s => run gs (step g s)

theorem skip (g : Gate V) (s old : State V)
    (cached : g.compute old = s g.dst) (same : ∀ i ∈ g.deps, s i = old i) :
    step g s = s := by
  funext i
  unfold step
  split
  · subst i
    exact (g.locality s old same).trans cached
  · rfl

def affected (p : List (Gate V)) (dirty : Nat → Bool) :=
  p.filter fun g => dirty g.dst

-- The initial state contains new inputs and old cached gate results.
theorem incremental (p : List (Gate V)) (dirty : Nat → Bool) (old s : State V)
    (consistent : ∀ g ∈ p, dirty g.dst = false →
        g.compute old = old g.dst ∧ ∀ j ∈ g.deps, dirty j = false)
    (agree : ∀ i, dirty i = false → s i = old i) :
    run (affected p dirty) s = run p s := by
  induction p generalizing s with
  | nil => rfl
  | cons g gs ih =>
    have rest := fun h (m : h ∈ gs) => consistent h (List.mem_cons_of_mem _ m)
    cases hd : dirty g.dst with
    | false =>
      obtain ⟨hc, hp⟩ := consistent g (by simp) hd
      have eq := skip g s old (hc.trans (agree _ hd).symm) (fun j m => agree j (hp j m))
      simpa [affected, hd, run, eq] using ih s rest agree
    | true =>
      have next : ∀ i, dirty i = false → step g s i = old i := by
        intro i hi
        have ne : i ≠ g.dst := by intro e; rw [e, hd] at hi; contradiction
        simp [step, ne, agree i hi]
      simpa [affected, hd, run] using ih (step g s) rest next

def work : List (Gate V) → Nat
  | [] => 0
  | g :: gs => 1 + g.deps.length + work gs

theorem cost (p : List (Gate V)) :
    work p = p.length + (p.map (fun g => g.deps.length)).sum := by
  induction p with
  | nil => rfl
  | cons g gs ih => simp [work, ih]; omega

theorem bounded (p : List (Gate V)) (dirty : Nat → Bool) :
    work (affected p dirty) ≤ work p := by
  unfold affected
  induction p with
  | nil => exact Nat.le_refl _
  | cons g gs ih =>
    cases hd : dirty g.dst <;> simp [hd, work] <;> omega

theorem untouched (p : List (Gate V)) (s : State V) (i : Nat)
    (h : i ∉ p.map Gate.dst) : run p s i = s i := by
  induction p generalizing s with
  | nil => rfl
  | cons g gs ih =>
    simp only [List.map_cons, List.mem_cons, not_or] at h
    rw [run, ih _ h.2]
    simp [step, h.1]

-- Each slot is assigned once, after its operands.
def ordered : List (Gate V) → Prop
  | [] => True
  | g :: gs => g.dst ∉ gs.map Gate.dst ∧
      (∀ i ∈ g.deps, i ∉ (g :: gs).map Gate.dst) ∧ ordered gs

-- Only immediate operand changes matter. A scheduled gate may return
-- its old value even though one of its operands changed.
theorem propagate (p : List (Gate V)) (scheduled : Nat → Bool) (old s : State V)
    (topo : ordered p)
    (cached : ∀ g ∈ p, g.compute old = s g.dst)
    (clean : ∀ g ∈ p, scheduled g.dst = false →
      ∀ i ∈ g.deps, run p s i = old i) :
    run (affected p scheduled) s = run p s := by
  induction p generalizing s with
  | nil => rfl
  | cons g gs ih =>
    obtain ⟨unique, earlier, rest⟩ := (show _ ∧ _ ∧ _ from topo)
    have next : ∀ h ∈ gs, h.compute old = step g s h.dst := by
      intro h m
      have ne : h.dst ≠ g.dst := fun e => unique (List.mem_map.mpr ⟨h, m, e⟩)
      simp [step, ne, cached h (List.mem_cons_of_mem _ m)]
    have eq := ih (step g s) rest next
      (fun h m => clean h (List.mem_cons_of_mem _ m))
    cases hd : scheduled g.dst with
    | true => simpa [affected, hd, run] using eq
    | false =>
      have same : ∀ i ∈ g.deps, s i = old i := by
        intro i m
        exact (untouched _ s i (earlier i m)).symm.trans (clean g (by simp) hd i m)
      have ident := skip g s old (cached g (by simp)) same
      simpa [affected, hd, run, ident] using eq

-- Each instruction writes one slot. The required final state is materialized.
theorem writes (p : List (Gate V)) (s : State V) (changed : List Nat)
    (distinct : changed.Nodup) (diff : ∀ i ∈ changed, run p s i ≠ s i) :
    changed.length ≤ p.length := by
  have sub : changed ⊆ p.map Gate.dst := by
    intro i hi
    exact Classical.byContradiction fun h => diff i hi (untouched p s i h)
  simpa using distinct.length_le_of_subset sub

-- A differing pair witnesses a mandatory coordinate for any fixed support.
theorem essential (g : Gate V) (s t : State V) (i : Nat)
    (same : ∀ j, j ≠ i → s j = t j) (diff : g.compute s ≠ g.compute t) :
    i ∈ g.deps := by
  apply Classical.byContradiction
  intro h
  exact diff (g.locality s t fun j m => same j (fun e => h (e ▸ m)))

-- A variable can be erased from a sufficient support exactly when
-- changing that variable alone never changes the output.
theorem eliminate (g : Gate V) (i : Nat) :
    (∀ s t, (∀ j ∈ g.deps.filter (· != i), s j = t j) → g.compute s = g.compute t) ↔
    (∀ s t, (∀ j, j ≠ i → s j = t j) → g.compute s = g.compute t) := by
  constructor
  · intro h s t same
    apply h
    intro j m
    exact same j (by simpa using (List.mem_filter.mp m).2)
  · intro h s t same
    let u : State V := fun j => if j = i then t j else s j
    have eq : g.compute s = g.compute u := h s u (fun j ne => by simp [u, ne])
    refine eq.trans (g.locality u t ?_)
    intro j m
    by_cases e : j = i
    · simp [u, e]
    · simpa [u, e] using same j (by simp [m, e])

-- Interaction model from SharedWitnessRank/Conjunction/Span.
abbrev Bits (d : Nat) := Fin d → Bool
variable {X W : Type} {d r : Nat}

def tail (u : Bits (d+1)) : Bits d := fun i => u i.succ
def add (u v : Bits d) : Bits d := fun i => u i ^^ v i
def inner : {d : Nat} → Bits d → Bits d → Bool
  | 0,_,_ => false
  | _+1,u,v => (u 0 && v 0) ^^ inner (tail u) (tail v)

theorem inner_comm (u v : Bits d) : inner u v = inner v u := by
  induction d with
  | zero => rfl
  | succ d ih => rw [inner,inner.eq_2,ih,Bool.and_comm]

theorem inner_add (u v w : Bits d) :
    inner u (add v w) = (inner u v ^^ inner u w) := by
  induction d with
  | zero => rfl
  | succ d ih =>
    rw [inner,inner.eq_2,inner.eq_2,
      show tail (add v w) = add (tail v) (tail w) from rfl,ih]
    exact (show ∀ a b c e f : Bool,
      ((a && (b ^^ c)) ^^ (e ^^ f)) = (((a && b) ^^ e) ^^ ((a && c) ^^ f)) by decide)
      _ (v 0) (w 0) _ _

theorem inner_left (u v w : Bits d) :
    inner (add u v) w = (inner u w ^^ inner v w) := by
  rw [inner_comm,inner_add,inner_comm w,inner_comm w]

def Split (r : Nat) (R : X → W → Bool) :=
  ∃ (A : X → Bool) (F : X → Bits r) (B : W → Bool) (V : W → Bits r),
    ∀ x w, R x w = (A x ^^ B w ^^ inner (F x) (V w))

def Updates (r : Nat) (R : X → W → Bool) :=
  ∃ (A : X → X → Bool) (F : X → X → Bits r) (V : W → Bits r),
    ∀ x y w, (R x w ^^ R y w) = (A x y ^^ inner (F x y) (V w))

theorem update_width (x₀ : X) (R : X → W → Bool) : Split r R ↔ Updates r R := by
  constructor
  · rintro ⟨a,f,b,v,h⟩
    refine ⟨fun x y => a x ^^ a y, fun x y => add (f x) (f y), v, ?_⟩
    intro x y w
    rw [h x w, h y w, inner_left]
    exact (show ∀ a b c d e : Bool,
      ((a ^^ b ^^ c) ^^ (d ^^ b ^^ e)) = ((a ^^ d) ^^ (c ^^ e)) by decide) _ _ _ _ _
  · rintro ⟨a,f,v,h⟩
    refine ⟨a x₀, f x₀, R x₀, v, ?_⟩
    intro x w
    exact (show ∀ a b c d : Bool, (a ^^ b) = (c ^^ d) → b = (c ^^ a ^^ d)
      by decide) _ _ _ _ (h x₀ x w)

theorem unilateral (f : X → Bool) : Split 0 (fun x (_ : W) => f x) := by
  refine ⟨f, fun _ _ => false, fun _ => false, fun _ _ => false, ?_⟩
  intro x w
  simp [inner]
end Incremental
