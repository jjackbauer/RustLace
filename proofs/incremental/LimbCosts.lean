import Std

/-!
Model the size of a rational by the sum of its numerator and denominator
limb counts. Charge the product of the two input sizes at each step.
Prefix sizes grow additively in this estimate, including for division.
-/
namespace Incremental.LimbCosts
/-- A reduced component bounded by the product of the original components
fits in the sum of their limb capacities. -/
theorem component {B a b x y z : Nat} (hx : x < B^a) (hy : y < B^b)
    (hz : z ≤ x*y) : z < B^(a+b) := by
  rw [Nat.pow_add]
  exact Nat.lt_of_le_of_lt hz (Nat.mul_lt_mul_of_lt_of_lt hx hy)

/-- Apply this to multiplication, or swap the second numerator and
denominator for division by a nonzero value. Component magnitudes are
natural numbers. Minimality is required only for the two output widths. -/
theorem width {B a b c d x y u v n m i j : Nat}
    (hx : x < B^a) (hy : y < B^b) (hu : u < B^c) (hv : v < B^d)
    (hn : n ≤ x*u) (hm : m ≤ y*v)
    (num : ∀ k, n < B^k → i ≤ k) (den : ∀ k, m < B^k → j ≤ k) :
    i+j ≤ (a+b)+(c+d) := by
  have := num _ (component hx hu hn)
  have := den _ (component hy hv hm)
  omega


def sweep (start : Nat) : List Nat → Nat
  | [] => 0
  | x :: xs => start*x + sweep (start+x) xs

def pairs : List Nat → Nat
  | [] => 0
  | x :: xs => x*xs.sum + pairs xs

theorem decompose (s : Nat) (xs : List Nat) :
    sweep s xs = s*xs.sum + pairs xs := by
  induction xs generalizing s with
  | nil => simp [sweep, pairs]
  | cons x xs ih =>
    rw [sweep, ih, pairs, List.sum_cons, Nat.add_mul, Nat.mul_add]
    omega

theorem combine (s : Nat) (xs ys : List Nat) :
    sweep s (xs ++ ys) = sweep s xs + sweep (s+xs.sum) ys := by
  induction xs generalizing s with
  | nil => simp [sweep]
  | cons x xs ih =>
    simp only [List.cons_append, sweep, ih, List.sum_cons, Nat.add_assoc]

/-- If the next actual width is at most the sum of the input widths,
the additive model bounds the sum of input-size products. -/
inductive Runs : Nat → List Nat → Nat → Prop where
  | nil (s) : Runs s [] 0
  | step {s x t xs c} : t ≤ s+x → Runs t xs c → Runs s (x::xs) (s*x+c)

theorem upper {s c : Nat} {xs : List Nat} (r : Runs s xs c) : c ≤ sweep s xs := by
  induction r with
  | nil => simp [sweep]
  | @step s x t xs c ht _ ih =>
    have := Nat.mul_le_mul_right xs.sum ht
    rw [decompose] at ih
    rw [sweep, decompose]
    omega

/-- D is the old result width, R the old removed widths and K the retained
widths. Both routes finish with the same active factors and exact cofactor. -/
theorem profitable (D fee tail : Nat) (R K : List Nat) :
    2*sweep D R + fee + tail < sweep 0 K + tail ↔
    2*(D*R.sum + pairs R) + fee < pairs K := by
  simp only [decompose, Nat.zero_mul, Nat.zero_add]
  omega

theorem threshold (D fee : Nat) (R K : List Nat) (pos : 0 < R.sum) :
    2*sweep D R + fee < sweep 0 K ↔
    D < (pairs K - (2*pairs R + fee) + (2*R.sum-1)) / (2*R.sum) := by
  rw [Nat.lt_iff_add_one_le (m := D), Nat.le_div_iff_mul_le (by omega), decompose, decompose, Nat.add_mul, Nat.one_mul,
      Nat.mul_add, Nat.mul_left_comm D 2]
  simp only [Nat.zero_mul, Nat.zero_add]
  omega

/-- Same two removed positions and eight retained positions, same old size.
The count alone cannot choose the cheaper route in this model. -/
theorem reversal :
    2*sweep 64 [2,2] + 20 < sweep 0 [9,9,9,9,9,9,9,9] ∧
    sweep 0 [2,2,2,2,2,2,2,2] + 20 < 2*sweep 64 [32,32] := by decide

theorem reciprocal_example :
    sweep 0 [2,2,2,2,2,2,2,2] + 20 < 2*sweep 10 [10,2] ∧
    2*sweep 2 [10,2] + 20 < sweep 0 [10,2,2,2,2,2,2,2] := by decide

/-- Add a fixed charge per operation in addition to the limb product.
A rebuild starts with a clone, so only the subsequent terms multiply. -/
def division (D C : Nat) (R : List Nat) := 2*(sweep D R + C*R.length)
def rebuild (C : Nat) (K : List Nat) := sweep 0 K + C*(K.length-1)

theorem hybrid (D C fee tail : Nat) (R K : List Nat) :
    division D C R + fee + tail < rebuild C K + tail ↔
    2*(D*R.sum + pairs R) + fee + C*(2*R.length) <
      pairs K + C*(K.length-1) := by
  unfold division rebuild
  rw [decompose, decompose, Nat.mul_add 2, Nat.mul_left_comm C 2]
  simp only [Nat.zero_mul, Nat.zero_add]
  omega

/-- An incumbent with fewer weighted calls survives if its extra limb
work is covered by the saved fixed charges plus the switching margin. -/
theorem keep_division (D C fee : Nat) (R K : List Nat)
    (few : 2*R.length ≤ K.length-1) :
    division D C R ≤ rebuild C K + fee ↔
    2*sweep D R ≤ sweep 0 K + fee + C*(K.length-1-2*R.length) := by
  unfold division rebuild
  have := Nat.mul_le_mul_left C few
  rw [Nat.mul_sub C (K.length-1), Nat.mul_add 2, Nat.mul_left_comm C 2]
  rw [Nat.mul_left_comm C 2] at this
  omega

theorem fixed_reversal :
    rebuild 0 [2,2,2,2,2,2,2,2] + 20 < division 18 0 [18,2] ∧
    division 18 256 [18,2] ≤ rebuild 256 [2,2,2,2,2,2,2,2] + 20 ∧
    rebuild 256 [2,2,2,2,2,2,2,2] + 20 < division 130 256 [130,2] := by decide

def select (legacy other fee : Nat) :=
  if other + fee < legacy then other else legacy

def useDivision (legacy : Bool) (divCost foldCost fee : Nat) : Bool :=
  if legacy then decide (foldCost + fee ≥ divCost) else decide (divCost + fee < foldCost)

theorem implements_select (legacy : Bool) (d f fee : Nat) :
    (if useDivision legacy d f fee then d else f) =
    (if legacy then select d f fee else select f d fee) := by
  cases legacy <;> simp [useDivision, select] <;> split <;> split <;> omega

theorem no_regret (a b fee : Nat) :
    select a b fee ≤ a ∧ select a b fee ≤ min a b + fee := by
  unfold select
  split <;> omega

/-- A switch saves real work if the margin covers both one-sided errors
and the extra cost of choosing. All quantities must share cost units. -/
theorem robust (a b actualA actualB errA errB gate fee : Nat)
    (switch : b + fee < a) (budget : errA + errB + gate ≤ fee)
    (lo : a ≤ actualA + errA) (hi : actualB ≤ b + errB) :
    actualB + gate < actualA := by omega

end Incremental.LimbCosts
