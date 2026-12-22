import Lifting
set_option autoImplicit false
namespace Selection

-- Costs in a common unit. Setup includes conversions, probes and any
-- guard overhead relative to a caller already committed to the baseline.
structure Cost where
  setup : Nat
  step : Nat

def bill (c : Cost) (n : Nat) := c.setup + n*c.step

theorem breakEven (base alt : Cost) (n overhead : Nat)
    (h : base.setup ≤ alt.setup + overhead) :
    overhead + bill alt n < bill base n ↔
    alt.setup + overhead - base.setup < n*(base.step-alt.step) := by
  unfold bill
  rw [Nat.mul_sub]
  omega

-- Selector compares the two estimates. Ties avoid changing representation.
def choose (base alt : Nat) : Bool := decide (alt < base)
def price (base alt : Nat) (switch : Bool) := if switch then alt else base

theorem modelOptimal (base alt : Nat) :
    price base alt (choose base alt) = min base alt := by
  simp only [price, choose, decide_eq_true_eq]; split <;> omega

-- If each estimate is within its own radius, a strict gap beyond both
-- radii and the dispatch bill certifies a real gain, including overhead.
def Near (estimate actual radius : Nat) :=
  estimate ≤ actual + radius ∧ actual ≤ estimate + radius

theorem certified (b l actualB actualL eb el dispatch : Nat)
    (hb : Near b actualB eb) (hl : Near l actualL el)
    (gap : l + eb + el + dispatch < b) :
    dispatch + price actualB actualL (choose b l) < actualB := by
  unfold Near at hb hl
  simp only [price,choose,decide_eq_true_eq]; split <;> omega

theorem regret (b l actualB actualL eb el dispatch : Nat)
    (hb : Near b actualB eb) (hl : Near l actualL el) :
    dispatch + price actualB actualL (choose b l) ≤
      min actualB actualL + eb + el + dispatch := by
  unfold Near at hb hl
  simp only [price,choose,decide_eq_true_eq]; split <;> omega

-- Pilot model, retained for comparison with selection-pilot.csv.
theorem pilot (d n : Nat) :
    2*(d+1)+4 < n ↔ bill ⟨2*(d+1)+4,1⟩ n < bill ⟨0,2⟩ n := by
  simp only [bill]; omega

-- Revised proxy. Charge 96 per seed, two per triangle subtraction,
-- 128 to install a row and 32 per lifted step versus 96 directly.
def setup (d : Nat) := 96*(d+1) + d*(d+1) + 128
def threshold (d : Nat) := setup d / 64

theorem liftRule (d n : Nat) :
    threshold d < n ↔ bill ⟨setup d,32⟩ n < bill ⟨0,96⟩ n := by
  simp only [threshold,bill]; omega

theorem enoughSeeds (d n : Nat) (h : threshold d < n) : d+1 < n := by
  unfold threshold setup at h; omega

theorem short (d n : Nat) (h : n ≤ 3) : n ≤ threshold d := by
  unfold threshold setup; omega

theorem bounded (d : Nat) (h : d ≤ 256) : setup d ≤ 90592 := by
  have : d*(d+1) ≤ 65792 := Nat.mul_le_mul h (Nat.succ_le_succ h)
  unfold setup; omega

theorem selectorBill (d n : Nat) :
    price (bill ⟨0,96⟩ n) (bill ⟨setup d,32⟩ n) (decide (threshold d < n)) =
      min (bill ⟨0,96⟩ n) (bill ⟨setup d,32⟩ n) := by
  simp only [liftRule]
  exact modelOptimal _ _

-- First call is full either way. Charge two units per sparse assignment
-- and one fixed bookkeeping unit per subsequent call.
theorem sparseRule (width moving n : Nat) (hn : 1 < n) :
    2*moving+1 < width ↔
    width+(n-1)*(2*moving+1) < width+(n-1)*width := by
  rw [Nat.add_lt_add_iff_left]
  exact (Nat.mul_lt_mul_left (show 0 < n-1 by omega)).symm

-- A batch portfolio repays its dispatcher against BOTH fixed strategies
-- exactly when each side's aggregate excess exceeds dispatch cost.
theorem portfolio (baseTotal altTotal oracle dispatch : Nat)
    (hb : oracle ≤ baseTotal) (hl : oracle ≤ altTotal) :
    oracle + dispatch < min baseTotal altTotal ↔
      dispatch < baseTotal-oracle ∧ dispatch < altTotal-oracle := by omega

-- The representation choice may vary per sample. Agreement on
-- every reachable sample is enough for extensional equivalence.
theorem output {V : Type} (ref first second : Nat → V) (pick : Nat → Bool)
    (a : ∀ i, first i = ref i) (b : ∀ i, second i = ref i) :
    (fun i => if pick i then second i else first i) = ref := by
  funext i; simp [a,b]

open Foundations Foundations.Lifting
theorem gridOutput {f : Seq} {d : Nat} (hf : stable f d) (n : Nat) :
    let g := fun i => f i * (scale f d : Rat)
    ∀ i < n, ∃ tail, (if decide (threshold d < n) then
      run (triangle d (seed g 0 d)) i else [g i]) = g i :: tail := by
  dsimp only
  intro i _
  split
  · exact endToEnd hf i
  · exact ⟨[],rfl⟩

end Selection

namespace Selection

-- Aggregate exact payoffs over a list of streams with distinct costs.
-- Local predictions can err. Charge the actual excess separately.
structure Trial where
  direct : Nat
  lifted : Nat
  pickLift : Bool
  dispatch : Nat

def sumCost (f : Trial → Nat) (xs : List Trial) := (xs.map f).sum
def floorCost (t : Trial) := min t.direct t.lifted
def selected (t : Trial) := price t.direct t.lifted t.pickLift
def overhead (t : Trial) := t.dispatch + (selected t - floorCost t)
def paid (t : Trial) := selected t + t.dispatch

theorem excessIdentity (xs : List Trial) :
    sumCost paid xs = sumCost floorCost xs + sumCost overhead xs := by
  induction xs with
  | nil => rfl
  | cons t xs ih =>
    simp only [sumCost, List.map_cons, List.sum_cons] at *
    have le : floorCost t ≤ selected t := by
      unfold floorCost selected price; split <;> omega
    unfold paid overhead at *
    omega

theorem opportunity (xs : List Trial) (fixed : Trial → Nat)
    (h : ∀ t, floorCost t ≤ fixed t) :
    sumCost fixed xs = sumCost floorCost xs +
      sumCost (fun t => fixed t - floorCost t) xs := by
  induction xs with
  | nil => rfl
  | cons t xs ih =>
    simp only [sumCost, List.map_cons, List.sum_cons] at *
    have := h t
    omega

-- Necessary and sufficient for winning over both fixed policies.
theorem beatsBoth (xs : List Trial) :
    sumCost paid xs < min (sumCost Trial.direct xs) (sumCost Trial.lifted xs) ↔
    sumCost overhead xs < min
      (sumCost (fun t => t.direct - floorCost t) xs)
      (sumCost (fun t => t.lifted - floorCost t) xs) := by
  rw [excessIdentity, opportunity xs Trial.direct (fun t => Nat.min_le_left ..),
      opportunity xs Trial.lifted (fun t => Nat.min_le_right ..)]
  omega

end Selection

namespace Selection
-- When combining rows avoids normalizing two intermediate rationals,
-- compare the paired costs. A further nonnegative saving only helps.
theorem paired (a b n : Nat) :
    (setup a + setup b) / 128 < n ↔
      bill ⟨setup a,32⟩ n + bill ⟨setup b,32⟩ n <
      bill ⟨0,96⟩ n + bill ⟨0,96⟩ n := by
  simp only [bill]; omega

theorem jointSaving (a b n saved : Nat)
    (pay : (setup a + setup b) / 128 < n) :
    bill ⟨setup a,32⟩ n + bill ⟨setup b,32⟩ n - saved <
    bill ⟨0,96⟩ n + bill ⟨0,96⟩ n := by
  have := (paired a b n).mp pay
  omega

theorem jointSeedBound (a b n : Nat) (h : max a b + 1 ≤ n) :
    a + 1 ≤ n ∧ b + 1 ≤ n := by omega
end Selection
