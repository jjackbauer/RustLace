import Std
set_option autoImplicit false
namespace ParallelHigh

-- At a split of weight t, these are the exact two coefficients retained
-- by the high-product estimate before its existing shift and correction.
theorem retained (l h a b t : Nat) :
    (l + t*h)*(a + t*b) = l*a + t*(l*b + h*a + t*(h*b)) := by
  simp only [Nat.mul_add, Nat.mul_comm, Nat.mul_left_comm,
    Nat.add_assoc, Nat.add_left_comm]

-- Only the mixed contribution h*a must cross lanes. The sender can
-- overwrite its own buffer with h*b immediately after computing it.
def highLane {I A : Type} (mul : A → A → A) (h a b : I → A) :=
  (fun i => mul (h i) (a i), fun i => mul (h i) (b i))

theorem oneMessage {I A R : Type} (mul add : A → A → A)
    (inv : (I → A) → R) (l h a b : I → A) :
    let msg := highLane mul h a b
    (inv (fun i => add (mul (l i) (b i)) (msg.1 i)), inv msg.2) =
    (inv (fun i => add (mul (l i) (b i)) (mul (h i) (a i))),
      inv (fun i => mul (h i) (b i))) := by rfl

-- A single retained residue h*b cannot always replace the message h*a.
theorem needMessage (p : Nat) (hp : 1 < p) :
    ∃ h k a b : Nat, (h*b)%p = (k*b)%p ∧ (h*a)%p ≠ (k*a)%p := by
  refine ⟨0,1,1,0,?_⟩
  simp [Nat.mod_eq_of_lt hp]

-- With low fixed at zero and the multiplier (1,0), the cross output
-- recovers every input coordinate. Any exact one-way encoding on this
-- unrestricted family must distinguish all vectors, even given h*b.
theorem distinguish {I M : Type} (p : Nat)
    (encode : (I → Fin p) → M) (decode : M → I → Nat)
    (correct : ∀ h i, decode (encode h) i = ((h i).val * 1) % p) :
    ∀ h k, encode h = encode k → h = k := by
  intro h k same
  funext i
  apply Fin.ext
  have eq := congrArg (fun m => decode m i) same
  simpa only [correct, Nat.mul_one, Nat.mod_eq_of_lt (h i).isLt,
    Nat.mod_eq_of_lt (k i).isLt] using eq

-- a and b end at the exchange, c and d are the remaining cross and
-- high work. The high worker can continue without waiting for a.
def span (a b c d : Nat) := max (max a b + c) (b+d)

theorem pays (a b c d overhead : Nat) :
    span a b c d + overhead < a+b+c+d ↔
    overhead < min (min a b + d) (a+c) := by
  unfold span
  omega

theorem barrierPenalty (a b c d : Nat) :
    max a b + max c d - span a b c d = min (a-b) (d-c) := by
  unfold span
  omega

-- Each prime may absorb its own slack relative to the slowest
-- original prime. A faster lane need not improve in isolation.
theorem withSlack (a b c d overhead budget : Nat)
    (fits : a+b+c+d ≤ budget) :
    span a b c d + overhead < budget ↔
    overhead < (budget - (a+b+c+d)) + min (min a b + d) (a+c) := by
  unfold span
  omega

theorem threePrimes (x y z budget : Nat) :
    max x (max y z) < budget ↔ x < budget ∧ y < budget ∧ z < budget := by
  omega

theorem slots (workers : Nat) (ok : 6 ≤ workers) :
    3 * 2 ≤ workers ∧ ∀ i j s t : Nat, s < 2 → t < 2 →
    2*i+s = 2*j+t → i = j ∧ s = t := by
  constructor
  · exact ok
  · intros; omega
end ParallelHigh
