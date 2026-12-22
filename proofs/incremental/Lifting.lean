import Foundations
set_option autoImplicit false
namespace Foundations.Lifting

abbrev Seq := Nat → Rat
variable {f g : Seq} {a b : Nat}

theorem zeroStable (d : Nat) : stable (fun _ => 0) d := by
  induction d with
  | zero => intro; rfl
  | succ d ih => rw [stable, show diff (fun _ => 0) = (fun _ => 0) by funext; unfold diff; grind]; exact ih

theorem weaken (hf : stable f a) : stable f (a+1) := by
  induction a generalizing f with
  | zero =>
    have eq : diff f = fun _ => 0 := by
      funext i
      unfold diff
      rw [show f (i+1) = f i from hf i]
      grind
    rw [stable, eq]
    exact zeroStable 0
  | succ a ih => exact ih (f := diff f) hf

theorem raiseDegree (hf : stable f a) (h : a ≤ b) : stable f b := by
  induction h with
  | refl => exact hf
  | step _ ih => exact weaken ih

theorem addSame (hf : stable f a) (hg : stable g a) :
    stable (fun i => f i + g i) a := by
  induction a generalizing f g with
  | zero => intro i; dsimp only; rw [hf i, hg i]
  | succ a ih =>
    have eq : diff (fun i => f i + g i) = fun i => diff f i + diff g i := by
      funext i; unfold diff; grind
    rw [stable, eq]
    exact ih (f := diff f) (g := diff g) hf hg

theorem add (hf : stable f a) (hg : stable g b) :
    stable (fun i => f i + g i) (max a b) :=
  addSame (raiseDegree hf (Nat.le_max_left ..)) (raiseDegree hg (Nat.le_max_right ..))

theorem shift (hf : stable f a) : stable (fun i => f (i+1)) a := by
  induction a generalizing f with
  | zero => intro i; exact hf (i+1)
  | succ a ih => exact ih (f := diff f) hf

theorem mul {f g : Seq} {a b : Nat} (hf : stable f a) (hg : stable g b) :
    stable (fun i => f i * g i) (a+b) := by
  match a,b with
  | 0,0 => intro i; dsimp only; rw [hf i, hg i]
  | 0,b+1 =>
    have eq : diff (fun i => f i * g i) = fun i => f i * diff g i := by
      funext i; unfold diff; dsimp only; rw [hf i]; grind
    rw [Nat.add_succ, stable, eq]
    exact mul hf (g := diff g) (b := b) hg
  | a+1,0 =>
    have eq : diff (fun i => f i * g i) = fun i => diff f i * g i := by
      funext i; unfold diff; dsimp only; rw [hg i]; grind
    rw [Nat.add_zero, stable, eq]
    exact mul (f := diff f) (a := a) hf hg
  | a+1,b+1 =>
    have eq : diff (fun i => f i * g i) =
        fun i => diff f i * g (i+1) + f i * diff g i := by
      funext i; unfold diff; grind
    rw [Nat.add_succ, stable, eq]
    apply addSame
    · rw [show a+1+b = a+(b+1) by omega]
      exact mul (a := a) (f := diff f) hf (shift hg)
    · exact mul hf (b := b) (g := diff g) hg
termination_by a+b
decreasing_by all_goals omega

theorem power (hf : stable f a) (k : Nat) :
    stable (fun i => f i ^ k) (a*k) := by
  induction k with
  | zero => simp; intro; rfl
  | succ k ih =>
    simp only [Nat.mul_succ, Rat.pow_succ]
    exact mul ih hf

theorem affine (x s : Rat) : stable (fun i => x+i*s) 1 := by
  rw [stable]
  intro i
  simp [diff]
  grind

def clears (c y : Rat) : Prop := ∃ z : Int, y*c = (z : Rat)

theorem plus {c x y : Rat} (hx : clears c x) (hy : clears c y) : clears c (x+y) := by
  obtain ⟨u,hu⟩ := hx
  obtain ⟨v,hv⟩ := hy
  refine ⟨u+v, ?_⟩
  simp
  grind

theorem minus {c x y : Rat} (hx : clears c x) (hy : clears c y) : clears c (x-y) := by
  obtain ⟨u,hu⟩ := hx
  obtain ⟨v,hv⟩ := hy
  refine ⟨u-v, ?_⟩
  simp
  grind

-- Every candidate scale works globally iff it works on the first d+1 values.
theorem certificate (hf : stable f a) (c : Rat) :
    (∀ i, clears c (f i)) ↔ (∀ i ≤ a, clears c (f i)) := by
  constructor
  · exact fun h i _ => h i
  intro pre
  induction a generalizing f with
  | zero =>
    intro i
    induction i with
    | zero => exact pre 0 (by omega)
    | succ i ih => rw [hf i]; exact ih
  | succ a ih =>
    have del : ∀ i, clears c (diff f i) :=
      ih (f := diff f) hf (fun i hi => minus (pre (i+1) (by omega)) (pre i (by omega)))
    intro i
    induction i with
    | zero => exact pre 0 (by omega)
    | succ i prev =>
      have e : f (i+1) = f i + diff f i := by unfold diff; grind
      rw [e]
      exact plus prev (del i)

theorem scaled (hf : stable f a) (c : Rat) :
    stable (fun i => f i*c) a := by
  exact mul (b := 0) hf (g := fun _ => c) (by intro; rfl)

theorem liftedOutput (hf : stable f a) (c : Rat) (n : Nat) :
    ∃ tail, run (row (fun i => f i*c) 0 a) n = f n*c :: tail := by
  rw [samples _ _ _ (scaled hf c)]
  exact headRow _ _ _

-- A certificate one sample shorter can miss even the denominator two.
theorem sharpLinear :
    ∃ f : Seq, stable f 1 ∧ clears 1 (f 0) ∧ ¬ clears 1 (f 1) := by
  refine ⟨fun i => 0 + i * (1/2), affine 0 (1/2), ⟨0, by simp; grind⟩, ?_⟩
  rintro ⟨z,hz⟩
  have h := congrArg Rat.den hz
  rw [Rat.den_intCast] at h
  revert h
  decide +kernel

theorem clearDen (y : Rat) : y * y.den = (y.num : Rat) := by
  have e := Rat.num_divInt_den y
  rw [Rat.divInt_eq_div, Rat.intCast_natCast] at e
  have nz : (y.den : Rat) ≠ 0 := by simpa using y.den_nz
  exact (congrArg (fun z : Rat => z * y.den) e.symm).trans (Rat.div_mul_cancel nz)

theorem divides (y : Rat) (c : Nat) : clears c y ↔ y.den ∣ c := by
  constructor
  · rintro ⟨z,h⟩
    have cross : ((y.num * (c : Int) : Int) : Rat) = ((z * y.den : Int) : Rat) := by
      simp only [Rat.intCast_mul, Rat.intCast_natCast]
      rw [← clearDen y, ← h]
      grind
    have eq := congrArg Rat.num cross
    simp only [Rat.num_intCast] at eq
    have mag := congrArg Int.natAbs eq
    simp only [Int.natAbs_mul, Int.natAbs_natCast] at mag
    apply y.reduced.symm.dvd_of_dvd_mul_left
    rw [mag]
    exact Nat.dvd_mul_left _ _
  · rintro ⟨k,rfl⟩
    refine ⟨y.num * k, ?_⟩
    simp only [Rat.intCast_mul, Rat.intCast_natCast, Rat.natCast_mul]
    rw [← Rat.mul_assoc, clearDen]

def scale (f : Seq) : Nat → Nat
  | 0 => (f 0).den
  | n+1 => Nat.lcm (scale f n) (f (n+1)).den

theorem least (hf : stable f a) (c : Nat) :
    scale f a ∣ c ↔ ∀ i, clears c (f i) := by
  rw [certificate hf]
  clear hf
  induction a with
  | zero => simp [scale, divides]
  | succ a ih =>
    rw [scale, Nat.lcm_dvd_iff, ih, ← divides]
    constructor
    · rintro ⟨old,last⟩ i hi
      by_cases eq : i = a+1
      · rwa [eq]
      exact old i (by omega)
    · exact fun h => ⟨fun i hi => h i (by omega), h _ (by omega)⟩

theorem positive (f : Seq) (d : Nat) : 0 < scale f d := by
  induction d with
  | zero => exact Nat.pos_of_ne_zero (f 0).den_nz
  | succ d ih => exact Nat.lcm_pos ih (Nat.pos_of_ne_zero (f (d+1)).den_nz)

theorem minimal (hf : stable f a) :
    (∀ i, clears (scale f a) (f i)) ∧
    ∀ c : Nat, 0 < c → (∀ i, clears c (f i)) → scale f a ≤ c := by
  exact ⟨(least hf _).mp (Nat.dvd_refl _),
    fun c pos h => Nat.le_of_dvd pos ((least hf c).mpr h)⟩

-- Separate scales for numerator and denominator. Keep zero divisors explicit.
theorem quotient (x y s t : Rat) (hs : s ≠ 0) (ht : t ≠ 0) (hy : y ≠ 0) :
    (x*s*t)/(s*(y*t)) = x/y := by
  have nz : s*(y*t) ≠ 0 := by grind
  have h : ((x*s*t)/(s*(y*t)))*(s*(y*t)) = x*s*t := Rat.div_mul_cancel nz
  have e : x/y*y = x := Rat.div_mul_cancel hy
  have eq : ((x*s*t)/(s*(y*t)) - x/y)*(s*(y*t)) = 0 := by grind
  grind


-- Model the initialization triangle. Each round replaces the tail by
-- adjacent differences and preserves the current head.
def pairs : List Rat → List Rat
  | u :: v :: xs => (v-u) :: pairs (v :: xs)
  | _ => []

def seed (f : Seq) (i : Nat) : Nat → List Rat
  | 0 => [f i]
  | d+1 => f i :: seed f (i+1) d

def triangle : Nat → List Rat → List Rat
  | 0, xs => xs
  | _+1, [] => []
  | d+1, u :: xs => u :: triangle d (pairs (u :: xs))

theorem adjacent (f : Seq) (i d : Nat) :
    pairs (seed f i (d+1)) = seed (diff f) i d := by
  induction d generalizing i with
  | zero => rfl
  | succ d ih =>
    change diff f i :: pairs (seed f (i+1) (d+1)) = diff f i :: seed (diff f) (i+1) d
    rw [ih]

theorem initialRow (f : Seq) (d i : Nat) :
    triangle d (seed f i d) = row f i d := by
  induction d generalizing f with
  | zero => rfl
  | succ d ih =>
    change f i :: triangle d (pairs (seed f i (d+1))) = f i :: row (diff f) i d
    rw [adjacent, ih]

theorem endToEnd (hf : stable f a) (n : Nat) :
    let g := fun i => f i * (scale f a : Rat)
    ∃ tail, run (triangle a (seed g 0 a)) n = g n :: tail := by
  dsimp only
  rw [initialRow]
  exact liftedOutput hf _ n

end Foundations.Lifting
