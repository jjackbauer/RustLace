import Std
set_option autoImplicit false
namespace Partitions

-- Bit reversal places each residue class in one contiguous region.
def rev : Nat → Nat → Nat
  | 0, _ => 0
  | d+1, i => (i%2)*2^d + rev d (i/2)

theorem revBound (d i : Nat) : rev d i < 2^d := by
  induction d generalizing i with
  | zero => simp [rev]
  | succ d ih =>
    have := ih (i/2)
    rw [rev, Nat.pow_succ]
    have h : i%2 = 0 ∨ i%2 = 1 := by omega
    rcases h with h|h <;> rw [h] <;> simp <;> omega

theorem region (k d i : Nat) :
    rev (d+k) i = rev k i * 2^d + rev d (i/2^k) := by
  induction k generalizing i with
  | zero => simp [rev]
  | succ k ih =>
    rw [Nat.add_succ, rev, ih, rev, Nat.add_mul, Nat.mul_assoc,
      ← Nat.pow_add, Nat.add_comm k d, Nat.add_assoc, Nat.div_div_eq_div_mul,
      Nat.pow_succ' (n := k)]

-- Every early butterfly belongs to one partition and uses the same
-- twist index there. q stage blocks per partition, half-width h.
theorem localPair (p q j h t : Nat) (hj : j < q) (ht : t < h) :
    let w := q*(2*h)
    let x := (p*q+j)*(2*h)+t
    x = p*w + (j*(2*h)+t) ∧ p*w ≤ x ∧ x+h < (p+1)*w := by
  have bound := Nat.mul_le_mul_right (2*h) (show j+1 ≤ q by omega)
  simp only [Nat.add_mul, Nat.mul_assoc, Nat.one_mul] at *
  omega

-- An arbitrary stage (including modular butterfly operations) acting
-- independently on the regions can be evaluated in either loop order.
theorem commute {A : Type} (stages : List (A → A)) (pieces : List A) :
    stages.foldl (fun xs f => xs.map f) pieces =
    pieces.map (fun x => stages.foldl (fun a f => f a) x) := by
  induction stages generalizing pieces with
  | nil => simp
  | cons s ss ih => simp only [List.foldl_cons, ih, List.map_map, Function.comp_def]

-- Exact decimation identity before reduction, for any forward or inverse root.
def total (f : Nat → Nat) : Nat → Nat
  | 0 => 0
  | n+1 => total f n + f n

theorem decimate (a : Nat → Nat) (z n : Nat) :
    total (fun i => a i * z^i) (2*n) =
    total (fun i => a (2*i) * (z^2)^i) n +
    z * total (fun i => a (2*i+1) * (z^2)^i) n := by
  induction n with
  | zero => simp [total]
  | succ n ih =>
    rw [Nat.mul_succ, total, total, ih, total, total,
        Nat.pow_succ z (2*n), Nat.pow_mul z 2 n, Nat.mul_add]
    simp only [Nat.mul_comm, Nat.mul_left_comm,
      Nat.add_comm, Nat.add_assoc, Nat.add_left_comm]

-- In quarter-stage time units, d levels and launch cost e per helper.
def one (d t : Nat) := 4*d*t
def two (d t e : Nat) := 2*(d+1)*t+e
def four (d t e : Nat) := (d+6)*t+3*e

theorem twoPays (d t e : Nat) :
    two d t e < one d t ↔ 2*t+e < 2*(d*t) := by
  simp only [two, one, Nat.mul_add, Nat.add_mul, Nat.mul_one, Nat.mul_assoc]
  omega

theorem fourPays (d t e : Nat) :
    four d t e < two d t e ↔ 4*t+2*e < d*t := by
  simp only [two, four, Nat.mul_add, Nat.add_mul, Nat.mul_one, Nat.mul_assoc]
  omega

def choose (d t e : Nat) :=
  if 4*t+2*e < d*t then four d t e
  else if 2*t+e < 2*(d*t) then two d t e else one d t

theorem optimal (d t e : Nat) :
    choose d t e = min (one d t) (min (two d t e) (four d t e)) := by
  have := twoPays d t e
  have := fourPays d t e
  unfold choose
  split <;> try split
  all_goals omega

-- Budget-limited rule used by the dispatcher. Zero helper capacity
-- still leaves the calling lane itself.
def limited (d t e slots : Nat) :=
  if 4 ≤ slots ∧ 4*t+2*e < d*t then four d t e
  else if 2 ≤ slots ∧ 2*t+e < 2*(d*t) then two d t e else one d t

theorem feasibleMin (d t e slots : Nat) : limited d t e slots =
    if 4 ≤ slots then min (one d t) (min (two d t e) (four d t e))
    else if 2 ≤ slots then min (one d t) (two d t e) else one d t := by
  have h₂ := twoPays d t e
  have h₄ := fourPays d t e
  unfold limited
  repeat' split
  all_goals omega

-- A butterfly crossing the partition boundary first appears when its
-- half-width equals one entire partition. Neither side is independent.
theorem firstCross (p w t : Nat) (ht : t < w) :
    p*w+t < (p+1)*w ∧ p*w+t+w = (p+1)*w+t ∧ p*w+t+w < (p+2)*w := by
  simp only [Nat.add_mul, Nat.one_mul]
  omega

theorem regionIndex (k d i : Nat) : rev (d+k) i / 2^d = rev k i := by
  have hp : 0 < 2^d := Nat.pow_pos (by decide)
  rw [region, Nat.mul_comm, Nat.mul_add_div hp, Nat.div_eq_of_lt (revBound _ _),
      Nat.add_zero]

-- Zero communication cannot generally suffice. The zeroth output
-- responds to a change in any one residue class, even after reduction.
theorem impulse (n j : Nat) (hj : j < n) :
    total (fun i => if i = j then 1 else 0) n = 1 := by
  have before (k : Nat) (hk : k ≤ j) :
      total (fun i => if i = j then 1 else 0) k = 0 := by
    induction k with
    | zero => rfl
    | succ k ih =>
      simp [total, ih (by omega), show k ≠ j by omega]
  induction n with
  | zero => omega
  | succ n ih =>
    by_cases e : n = j
    · simp [total, e, before j (by omega)]
    · simp [total, e, ih (by omega)]
end Partitions
