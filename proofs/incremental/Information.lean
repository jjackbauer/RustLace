import Window
set_option autoImplicit false
namespace Migration

variable {S A B C : Type}
-- Each state is considered only on its reachable image.
def Image (a : S → A) := {x : A // ∃ s, a s = x}
def enc (a : S → A) (s : S) : Image a := ⟨a s,s,rfl⟩
def Factors (a : S → A) (b : S → B) := ∀ s t, a s = a t → b s = b t
def Exact (a : S → A) (b : S → B) (m : Image a → Image b) :=
  ∀ s, m (enc a s) = enc b s

theorem factorization (a : S → A) (b : S → B) :
    Factors a b ↔ ∃ m, Exact a b m := by
  constructor
  · intro h
    refine ⟨fun u => enc b (Classical.choose u.property),fun s => ?_⟩
    apply Subtype.ext
    exact h _ _ (Classical.choose_spec (enc a s).property)
  · rintro ⟨m,hm⟩ s t eq
    have e : enc a s = enc a t := Subtype.ext eq
    exact congrArg Subtype.val ((hm s).symm.trans ((congrArg m e).trans (hm t)))

theorem unique {a : S → A} {b : S → B} {m n : Image a → Image b}
    (hm : Exact a b m) (hn : Exact a b n) : m = n := by
  funext x
  obtain ⟨_,s,rfl⟩ := x
  exact (hm s).trans (hn s).symm

theorem compose {a : S → A} {b : S → B} {c : S → C}
    {m : Image a → Image b} {n : Image b → Image c}
    (hm : Exact a b m) (hn : Exact b c n) : Exact a c (n ∘ m) := by
  intro s; simp only [Function.comp_apply, hm s, hn s]

theorem roundTrip {a : S → A} {b : S → B}
    {m : Image a → Image b} {n : Image b → Image a}
    (hm : Exact a b m) (hn : Exact b a n) : n ∘ m = id :=
  unique (compose hm hn) (fun _ => rfl)

-- A common abstract transition commutes with every exact converter.
theorem natural {a : S → A} {b : S → B} {m : Image a → Image b}
    (hm : Exact a b m) (tick : S → S)
    (u : Image a → Image a) (v : Image b → Image b)
    (ua : ∀ s, u (enc a s) = enc a (tick s))
    (vb : ∀ s, v (enc b s) = enc b (tick s)) :
    m ∘ u = v ∘ m := by
  funext x
  obtain ⟨_,s,rfl⟩ := x
  change m (u (enc a s)) = v (m (enc a s))
  rw [ua,hm s,hm (tick s),vb]

theorem paired (a : S → A) (b : S → B) (c : S → C) :
    Factors a (fun s => (b s,c s)) ↔ Factors a b ∧ Factors a c := by
  simp only [Factors,Prod.mk.injEq]; grind

-- A side value repairs a lossy state precisely when it separates
-- all collisions that the target can observe.
theorem repair (a : S → A) (side : S → B) (goal : S → C) :
    Factors (fun s => (a s,side s)) goal ↔
    ∀ s t, a s = a t → goal s ≠ goal t → side s ≠ side t := by
  simp only [Factors,Prod.mk.injEq]; grind

-- A state sufficient for the entire trace has a well-defined successor
-- observation even when the trace is the only state retained.
def trace (step : S → S) (out : S → A) (s : S) : Nat → A
  | 0 => out s
  | n+1 => trace step out (step s) n

theorem sufficient (a : S → A) (tick : S → S) (out : S → B)
    (readable : Factors a out) (closed : Factors a (a ∘ tick)) :
    Factors a (trace tick out) := by
  intro s t h
  funext n
  induction n generalizing s t with
  | zero => exact readable s t h
  | succ n ih => exact ih _ _ (closed _ _ h)

theorem traceClosed (tick : S → S) (out : S → B) :
    Factors (trace tick out) ((trace tick out) ∘ tick) := by
  intro s t h
  funext n
  exact congrFun h (n+1)

-- Quotient output cannot recover the original ordered factors.
theorem lostFactors :
    ¬ Factors (fun p : Rat × Rat => p.1 / p.2) id := by
  intro h
  have e := h (1,1) (2,2) (by decide +kernel)
  revert e; decide +kernel

end Migration
