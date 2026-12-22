import Std
set_option autoImplicit false
namespace Migration.Network
variable {V : Type}

-- Directed shortest conversion costs, measured in integer work units.
structure Distance (V : Type) where
  cost : V → V → Nat
  refl : ∀ x, cost x x = 0
  pos : ∀ x y, x ≠ y → 0 < cost x y
  tri : ∀ x y z, cost x z ≤ cost x y + cost y z

-- An edge relation includes its charge. Self loops may be omitted.
abbrev Edges (V : Type) := V → V → Nat → Prop
inductive Route (E : Edges V) : V → V → Nat → Prop where
  | stay (x) : Route E x x 0
  | hop {x y z c t} : x ≠ y → E x y c → Route E y z t → Route E x z (c+t)

variable (D : Distance V) {E : Edges V} {x y z : V} {c t : Nat}
def Canonical (D : Distance V) : Edges V := fun x y c =>
  x ≠ y ∧ c = D.cost x y ∧
  ∀ z, z ≠ x → z ≠ y → D.cost x y < D.cost x z + D.cost z y

def Sound (D : Distance V) (E : Edges V) := ∀ x y c, E x y c → D.cost x y ≤ c
def Complete (D : Distance V) (E : Edges V) := ∀ x y, Route E x y (D.cost x y)

theorem join (a : Route E x y c) (b : Route E y z t) : Route E x z (c+t) := by
  induction a with
  | stay => simpa using b
  | hop ne edge _ ih => rw [Nat.add_assoc]; exact Route.hop ne edge (ih b)

theorem noShortcut (ok : Sound D E) (r : Route E x y c) : D.cost x y ≤ c := by
  induction r with
  | stay a => simp [D.refl]
  | @hop a b u i j _ edge _ ih =>
    exact Nat.le_trans (D.tri a b u) (Nat.add_le_add (ok _ _ _ edge) ih)

-- Every route realizing a strict distance must begin with the required edge.
theorem mandatory (ok : Sound D E) (full : Complete D E)
    (h : Canonical D x y c) : E x y c := by
  obtain ⟨ne,rfl,strict⟩ := h
  generalize e : D.cost x y = k
  have path : Route E x y k := e ▸ full x y
  cases path with
  | stay => contradiction
  | @hop _ b _ i j diff edge tail =>
    have lo := ok _ _ _ edge
    have hi := noShortcut D ok tail
    by_cases eq : b = y
    · subst b
      have : i = i+j := by omega
      rwa [← this]
    · have := strict b (Ne.symm diff) eq
      omega

-- Repeatedly split a non-strict pair. Both child costs strictly decrease.
theorem enough (x y : V) : Route (Canonical D) x y (D.cost x y) := by
  by_cases eq : x = y
  · subst y; rw [D.refl]; exact .stay _
  by_cases h : ∀ z, z ≠ x → z ≠ y → D.cost x y < D.cost x z + D.cost z y
  · exact Nat.add_zero (D.cost x y) ▸
      Route.hop eq (show Canonical D x y (D.cost x y) from ⟨eq,rfl,h⟩) (.stay y)
  simp only [Classical.not_forall] at h
  obtain ⟨z,nx,ny,bad⟩ := h
  have hx := D.pos x z (Ne.symm nx)
  have hy := D.pos z y ny
  have ht := D.tri x z y
  rw [show D.cost x y = D.cost x z + D.cost z y by omega]
  exact join (enough x z) (enough z y)
termination_by D.cost x y
decreasing_by all_goals omega

theorem exactGraph : Sound D (Canonical D) ∧ Complete D (Canonical D) :=
  ⟨fun _ _ _ h => Nat.le_of_eq h.2.1.symm,enough D⟩

-- The canonical graph is the unique least graph by edge inclusion.
theorem least (ok : Sound D E) :
    Complete D E ↔ ∀ x y c, Canonical D x y c → E x y c := by
  constructor
  · exact fun full _ _ _ => mandatory D ok full
  intro incl a b
  generalize eq : D.cost a b = n
  have path : Route (Canonical D) a b n := eq ▸ enough D a b
  clear eq
  induction path with
  | stay => exact .stay _
  | hop ne edge _ ih => exact .hop ne (incl _ _ _ edge) ih


-- A workload fixes the service state of each request but leaves all
-- intermediate conversion states free. The attainable floor is identical
-- for every sound complete graph, hence also after optimizing the states.
def total (D : Distance V) : V → List (V × Nat) → Nat
  | _, [] => 0
  | u, (v,cost) :: xs => D.cost u v + cost + total D v xs

inductive Plan (E : Edges V) : V → List (V × Nat) → Nat → Prop where
  | done (u) : Plan E u [] 0
  | serve {u v price work rest xs} : Route E u v price → Plan E v xs rest →
      Plan E u ((v,work)::xs) (price+work+rest)

theorem workload (ok : Sound D E) (full : Complete D E) (u : V) (xs : List (V × Nat)) :
    Plan E u xs (total D u xs) ∧ ∀ n, Plan E u xs n → total D u xs ≤ n := by
  induction xs generalizing u with
  | nil => exact ⟨.done _,fun _ _ => Nat.zero_le _⟩
  | cons pair xs ih =>
    obtain ⟨v,w⟩ := pair
    constructor
    · exact .serve (full u v) (ih v).1
    · intro n plan
      cases plan with
      | serve route rest =>
        rw [total]
        exact Nat.add_le_add (Nat.add_le_add_right (noShortcut D ok route) _) ((ih v).2 _ rest)

-- Every direct conversion is possible in both examples. Distances
-- decide whether skipping the middle representation is necessary.
def uniform (V : Type) [DecidableEq V] : Distance V where
  cost x y := if x = y then 0 else 1
  refl := by simp
  pos := by intro x y h; simp [h]
  tri := by intro x y z; split <;> split <;> split <;> grind

theorem allRequired [DecidableEq V] (ne : x ≠ y) : Canonical (uniform V) x y 1 := by
  refine ⟨ne,by simp [uniform,ne],?_⟩
  intro z hx hy
  simp [uniform,ne,Ne.symm hx,hy]

end Migration.Network
