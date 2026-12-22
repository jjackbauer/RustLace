import Lifting
set_option autoImplicit false
namespace Foundations.Lifting.Window

variable {f : Seq} {d : Nat}

-- A right-edge row is anchored at the LAST sample in the retained window.
def right (f : Seq) (s : Nat) : Nat → List Rat
  | 0 => [f s]
  | k+1 => f (s+k+1) :: right (diff f) s k

def backStep : List Rat → List Rat
  | [] => []
  | v :: vs =>
    let tail := backStep vs
    (v + tail.headD 0) :: tail

theorem rightHead (f : Seq) (s d : Nat) :
    (right f s d).headD 0 = f (s+d) := by
  cases d <;> simp [right,Nat.add_assoc]

theorem next (hf : stable f d) (s : Nat) :
    backStep (right f s d) = right f (s+1) d := by
  induction d generalizing f with
  | zero =>
    simp [right, backStep, show f (s+1) = f s from hf s]; grind
  | succ d ih =>
    simp only [right,backStep,ih (f := diff f) hf,rightHead]
    rw [show s+1+d = s+d+1 by omega]
    unfold diff
    grind

-- The triangle needs only a consecutive window, in chronological order.
def lastTriangle : Nat → List Rat → List Rat
  | 0, xs => xs
  | k+1, xs => xs.getLast?.getD 0 :: lastTriangle k (pairs xs)

theorem seedLast (f : Seq) (s d : Nat) : (seed f s d).getLast? = some (f (s+d)) := by
  induction d generalizing s with
  | zero => rfl
  | succ d ih =>
    have e := ih (s+1)
    rw [seed]
    cases h : seed f (s+1) d with
    | nil => simp [h] at e
    | cons x xs =>
      rw [h] at e
      rw [show s+d.succ = s+1+d by omega]
      exact e

theorem build (f : Seq) (s d : Nat) :
    lastTriangle d (seed f s d) = right f s d := by
  induction d generalizing f with
  | zero => rfl
  | succ d ih =>
    rw [lastTriangle, seedLast, adjacent, ih, right]
    rfl

def advanceN (xs : List Rat) : Nat → List Rat
  | 0 => xs
  | n+1 => backStep (advanceN xs n)

theorem resume (hf : stable f d) (s n : Nat) :
    advanceN (lastTriangle d (seed f s d)) n = right f (s+n) d := by
  induction n with
  | zero => exact build f s d
  | succ n ih => rw [advanceN, ih, next hf,Nat.add_assoc]

theorem move (hf : stable f d) (s : Nat) : stable (fun i => f (s+i)) d := by
  induction s with
  | zero => simpa using hf
  | succ s ih =>
    have h := shift ih
    exact (show (fun i => f (s+1+i)) = (fun i => f (s+(i+1))) by funext i; congr 1; omega).symm ▸ h

-- Integrality of the entire tail forces integrality of the missing predecessor.
theorem previous (hf : stable f d) (c : Rat) (tail : ∀ i, clears c (f (i+1))) :
    clears c (f 0) := by
  induction d generalizing f with
  | zero => rw [← hf 0]; exact tail 0
  | succ d ih =>
    have h := ih (f := diff f) hf (fun i => minus (tail (i+1)) (tail i))
    have eq : f 0 = f 1 - diff f 0 := by unfold diff; grind
    rw [eq]
    exact minus (tail 0) h

theorem tailIff (hf : stable f d) (s : Nat) (c : Rat) :
    (∀ i, clears c (f (s+i))) ↔ ∀ i, clears c (f i) := by
  induction s with
  | zero => simp
  | succ s ih =>
    refine ⟨fun h => ih.mp ?_,fun h i => h _⟩
    have tail : ∀ i, clears c (f (s+(i+1))) := by
      intro i; rw [show s+(i+1) = s+1+i by omega]; exact h i
    intro i
    cases i with
    | zero => exact previous (move hf s) c tail
    | succ i => exact tail i

theorem scaleInvariant (hf : stable f d) (s : Nat) :
    scale (fun i => f (s+i)) d = scale f d := by
  have same (c : Nat) : scale (fun i => f (s+i)) d ∣ c ↔ scale f d ∣ c := by
    rw [least (move hf s),least hf]
    exact tailIff hf s c
  exact Nat.dvd_antisymm ((same _).mpr (Nat.dvd_refl _)) ((same _).mp (Nat.dvd_refl _))


theorem exactResume (hf : stable f d) (s n : Nat) :
    let D := scale (fun i => f (s+i)) d
    let g := fun i => f i * (D : Rat)
    (advanceN (lastTriangle d (seed g s d)) (n+1)).headD 0 =
      f (s+d+1+n) * (scale f d : Rat) := by
  dsimp only
  rw [scaleInvariant hf s, resume (scaled hf _),rightHead]
  rw [show s+(n+1)+d = s+d+1+n by omega]

-- Sample-only lower bound. Falling products vanish on the observed prefix.
def spike : Nat → Seq
  | 0 => fun _ => 1
  | k+1 => fun i => spike k i * ((i : Rat) - k)

theorem spikeDegree (k : Nat) : stable (spike k) k := by
  induction k with
  | zero => intro; rfl
  | succ k ih =>
    have h : stable (fun i : Nat => (i : Rat) - k) 1 := by
      rw [stable]; intro i; simp [diff]; grind
    exact mul ih h

theorem zeros (k i : Nat) (lt : i < k) : spike k i = 0 := by
  induction k with
  | zero => omega
  | succ k ih =>
    rw [spike]
    by_cases eq : i = k
    · rw [eq]; grind
    · dsimp only; rw [ih (by omega)]; grind

theorem nonzero (k i : Nat) (le : k ≤ i) : spike k i ≠ 0 := by
  induction k with
  | zero => simp [spike]
  | succ k ih =>
    rw [spike]
    have nz := ih (by omega)
    have ne : (i : Rat) ≠ (k : Rat) := by simp; omega
    grind

theorem insufficient (k : Nat) :
    ∃ g : Seq, stable g k ∧ (∀ i < k, g i = 0) ∧ g k = 1/2 ∧ ¬ clears 1 (g k) := by
  let c : Rat := (1/2) / spike k k
  refine ⟨fun i => spike k i * c,scaled (spikeDegree k) c,?_,?_⟩
  · intro i h; dsimp only; rw [zeros k i h]; grind
  · have eq : spike k k * c = 1/2 := by
      rw [Rat.mul_comm]; exact Rat.div_mul_cancel (nonzero k k (by omega))
    dsimp only; rw [eq]; refine ⟨rfl,?_⟩
    rintro ⟨z,h⟩
    have e := congrArg Rat.den h
    rw [Rat.den_intCast] at e
    revert e; decide +kernel
end Foundations.Lifting.Window
