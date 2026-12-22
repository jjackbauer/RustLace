import Information
set_option autoImplicit false
namespace Migration.Basis
open Foundations Foundations.Lifting Foundations.Lifting.Window

-- Recover chronological samples from the latest value and the
-- chronological list of adjacent differences. No history lookup.
def integrate (last : Rat) (ds : List Rat) : List Rat :=
  ds.foldr (fun delta xs => (xs.headD 0 - delta) :: xs) [last]

theorem integrateSeed (f : Seq) (s d : Nat) :
    integrate (f (s+d+1)) (seed (diff f) s d) = seed f s (d+1) := by
  induction d generalizing s with
  | zero =>
    change [f (s+1) - (f (s+1) - f s), f (s+1)] = [f s,f (s+1)]
    grind
  | succ d ih =>
    change ((integrate (f (s+d.succ+1)) (seed (diff f) (s+1) d)).headD 0 - diff f s) ::
      integrate (f (s+d.succ+1)) (seed (diff f) (s+1) d) = f s :: seed f (s+1) (d+1)
    rw [show s+d.succ+1 = s+1+d+1 by omega, ih]
    congr 1
    change f (s+1) - (f (s+1) - f s) = f s
    grind

def recover : List Rat → List Rat
  | [] => []
  | x :: xs => integrate x (recover xs)

theorem invert (f : Seq) (s d : Nat) :
    recover (right f s d) = seed f s d := by
  induction d generalizing f with
  | zero => rfl
  | succ d ih =>
    rw [right,recover,ih,integrateSeed]

theorem equivalent (s d : Nat) :
    Factors (fun f : Seq => seed f s d) (fun f => right f s d) ∧
    Factors (fun f : Seq => right f s d) (fun f => seed f s d) := by
  constructor
  · intro f g eq
    exact (build f s d).symm.trans ((congrArg (lastTriangle d) eq).trans (build g s d))
  · intro f g eq
    exact (invert f s d).symm.trans ((congrArg recover eq).trans (invert g s d))

def integral (c : Rat) (xs : List Rat) := ∀ x ∈ xs, clears c x

theorem integrateIntegral (c v : Rat) (ds : List Rat)
    (h : clears c v) (t : integral c ds) : integral c (integrate v ds) := by
  induction ds with
  | nil => simpa [integrate,integral] using h
  | cons x xs ih =>
    have hx := t x (by simp)
    have rest := ih (fun y hy => t y (by simp [hy]))
    have hd : clears c ((integrate v xs).headD 0) := by
      cases e : integrate v xs with
      | nil => exact ⟨0,by simp⟩
      | cons a as => rw [e] at rest; exact rest a (by simp)
    change integral c (((integrate v xs).headD 0 - x) :: integrate v xs)
    intro y hy
    rcases List.mem_cons.mp hy with rfl|mem
    · exact minus hd hx
    · exact rest y mem

theorem recoverIntegral (c : Rat) (xs : List Rat) (h : integral c xs) :
    integral c (recover xs) := by
  induction xs with
  | nil => exact h
  | cons x xs ih =>
    rw [recover]
    exact integrateIntegral c x _ (h x (by simp)) (ih (fun y hy => h y (by simp [hy])))

theorem rowIntegral (f : Seq) (s d : Nat) (c : Rat)
    (h : ∀ i, clears c (f i)) : integral c (right f s d) := by
  induction d generalizing f with
  | zero => simpa [right,integral] using h s
  | succ d ih =>
    rw [right]
    intro y hy
    rcases List.mem_cons.mp hy with rfl|mem
    · exact h _
    · exact ih (diff f) (fun i => minus (h _) (h i)) y mem

theorem seedMember (f : Seq) (s d i : Nat) (hi : i ≤ d) :
    f (s+i) ∈ seed f s d := by
  induction d generalizing s i with
  | zero => simp [seed,show i=0 by omega]
  | succ d ih =>
    rw [seed]
    cases i with
    | zero => exact List.mem_cons_self
    | succ i =>
      rw [show s+i.succ = s+1+i by omega]
      exact List.mem_cons_of_mem _ (ih _ _ (by omega))

-- The integer lift can be discovered from either basis alone.
theorem sameScale {f : Seq} {d : Nat} (hf : stable f d) (s c : Nat) :
    integral c (right f s d) ↔ scale f d ∣ c := by
  rw [least hf]
  constructor
  · intro h
    have old := recoverIntegral _ _ h
    rw [invert] at old
    apply (tailIff hf s c).mp
    apply (certificate (move hf s) c).mpr
    exact fun i hi => old _ (seedMember f s d i hi)
  · exact rowIntegral f s d _

def pack (c : Nat) (xs : List Rat) := (c,xs.map (fun x : Rat => (x*c).num))
def unpack (p : Nat × List Int) : List Rat := p.2.map (fun z : Int => (z : Rat) / p.1)

theorem unpackPack (c : Nat) (pos : 0 < c) (xs : List Rat) (ok : integral c xs) :
    unpack (pack c xs) = xs := by
  induction xs with
  | nil => rfl
  | cons x xs ih =>
    obtain ⟨z,hz⟩ := ok x (by simp)
    have tail := ih (fun y h => ok y (by simp [h]))
    change ((↑(x*c).num : Rat)/c) :: unpack (pack c xs) = x :: xs
    have nz : (c : Rat) ≠ 0 := by simp; omega
    rw [tail,hz,Rat.num_intCast,← hz,Rat.mul_div_cancel nz]


def denom : List Rat → Nat
  | [] => 1
  | x :: xs => Nat.lcm x.den (denom xs)

theorem denomSpec (xs : List Rat) (c : Nat) : denom xs ∣ c ↔ integral c xs := by
  induction xs with
  | nil => simp [denom,integral]
  | cons x xs ih =>
    rw [denom,Nat.lcm_dvd_iff,ih,← divides]
    simp [integral]

theorem rowScale {f : Seq} {d : Nat} (hf : stable f d) (s : Nat) :
    denom (right f s d) = scale f d := by
  have same (c : Nat) := (denomSpec (right f s d) c).trans (sameScale hf s c)
  exact Nat.dvd_antisymm ((same _).mpr (Nat.dvd_refl _)) ((same _).mp (Nat.dvd_refl _))

def tickZ : List Int → List Int
  | [] => []
  | x :: xs => let ys := tickZ xs; (x + ys.headD 0) :: ys

theorem tickExact (c : Nat) (xs : List Int) :
    unpack (c,tickZ xs) = backStep (unpack (c,xs)) := by
  induction xs with
  | nil => rfl
  | cons x xs ih =>
    change ((↑(x+(tickZ xs).headD 0) : Rat)/c) :: unpack (c,tickZ xs) =
      backStep (((x : Rat)/c) :: unpack (c,xs))
    rw [backStep,← ih]
    congr 1
    cases tickZ xs with
    | nil => simp [unpack]; grind
    | cons y ys =>
      simp [unpack,Rat.div_def]
      grind

theorem cycle {f : Seq} {d : Nat} (hf : stable f d) (s : Nat) :
    let xs := right f s d
    let z := pack (denom xs) xs
    recover (unpack (z.1,tickZ z.2)) = seed f (s+1) d := by
  dsimp only
  rw [rowScale hf, tickExact]
  have h := (sameScale hf s (scale f d)).mpr (Nat.dvd_refl _)
  have old := unpackPack _ (positive f d) _ h
  dsimp only [pack] at old ⊢
  rw [old,next hf,invert]

end Migration.Basis
