import Std
set_option autoImplicit false
namespace TransformBasis

def pair := 998244353 * 1004535809
def triple := pair * 469762049
def wide := 2198912106497 * 2199000186881

-- Every integer in [0,bound] has a unique representative precisely
-- when the product modulus exceeds the inclusive bound.
theorem interval (bound m : Nat) (hm : 0 < m) :
    (∀ x y : Nat, x ≤ bound → y ≤ bound → x%m = y%m → x=y) ↔ bound < m := by
  constructor
  · intro h
    apply Nat.lt_of_not_ge
    intro hle
    have e := h m 0 (by omega) (by omega) (by simp)
    omega
  · intro h x y hx hy eq
    rwa [Nat.mod_eq_of_lt (by omega : x < m), Nat.mod_eq_of_lt (by omega : y < m)] at eq

theorem envelope (xs : List Nat) (a b : Nat)
    (h : ∀ x ∈ xs, x ≤ a*b) : xs.sum ≤ xs.length*(a*b) := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    have l := ih (fun z hz => h z (List.mem_cons_of_mem _ hz))
    have r := h x (by simp)
    simp only [List.sum_cons, List.length_cons, Nat.add_mul,Nat.one_mul]
    omega

theorem tight (n a b : Nat) :
    (List.replicate n (a*b)).sum = n*(a*b) := by
  induction n with
  | zero => simp
  | succ n ih => rw [List.replicate_succ,List.sum_cons,ih,Nat.succ_mul,Nat.add_comm]

-- The largest universally allowed overlap for a chosen digit width.
theorem cutoff (terms cap m : Nat) (hc : 0 < cap) (hm : 0 < m) :
    terms*cap < m ↔ terms ≤ (m-1)/cap := by
  rw [Nat.le_div_iff_mul_le hc]
  omega

def digits (bits w : Nat) := (bits+(w-1))/w

theorem capacity (bits w n : Nat) (hw : 0 < w) :
    digits bits w ≤ n ↔ bits ≤ n*w := by
  unfold digits
  rw [← Nat.lt_succ_iff, Nat.div_lt_iff_lt_mul hw, Nat.succ_mul]
  omega

theorem monotone (bits w v : Nat) (hw : 0 < w) (h : w ≤ v) :
    digits bits v ≤ digits bits w := by
  apply (capacity _ _ _ (by omega : 0 < v)).mpr
  exact Nat.le_trans ((capacity bits w (digits bits w) hw).mp (Nat.le_refl _))
    (Nat.mul_le_mul_left _ h)

-- In an ordinary, unweighted convolution, terms (1,0) and (0,1)
-- land in a single coefficient, hence must have identical weights.
theorem commonRadix (a b : Nat) (weight : Nat → Nat)
    (h : ∀ i j : Nat, weight (i+j) = a^i*b^j) : a=b := by
  have ha := h 1 0
  have hb := h 0 1
  simp at ha hb
  exact ha.symm.trans hb

theorem work (n d : Nat) (hn : 0 < n) (hd : 0 < d) :
    3*n*d < 2*(2*n)*(d+1) ∧ 2*n*d < 3*n*d := by
  have := Nat.mul_pos hn hd
  simp only [Nat.mul_add,Nat.mul_one,Nat.mul_assoc]
  omega

-- At most 2^17 input digits per operand at the 32-bit baseline.
theorem ranges :
    1004535809 < (2^32-1)^2 ∧ pair < (2^32-1)^2 ∧
    2^17*(2^32-1)^2 < triple ∧ 2^17*(2^32-1)^2 < wide ∧
    (pair-1)/(2^21-1)^2 = 228004 ∧ (pair-1)/(2^22-1)^2 = 57001 ∧
    (triple-1)/(2^35-1)^2 = 399007 ∧ (triple-1)/(2^36-1)^2 = 99751 := by decide

-- 128-bit accumulator headroom with width at least 2.
theorem pack (m coeff carry radix : Nat) (hm : m ≤ triple) (hc : coeff < m)
    (hk : carry < m) (hr : 2 ≤ radix) :
    coeff+carry < 2^128 ∧ (coeff+carry)/radix < m := by
  unfold triple pair at hm
  have h := Nat.mul_le_mul_left m hr
  rw [Nat.div_lt_iff_lt_mul (by omega : 0 < radix)]
  omega

-- Increasing the width can at most halve a positive digit count,
-- whereas the product cap at least doubles.
theorem half (bits w : Nat) (hw : 0 < w) :
    digits bits w ≤ 2*digits bits (w+1) := by
  apply (capacity _ _ _ hw).mpr
  have h := (capacity bits (w+1) (digits bits (w+1)) (by omega)).mp (Nat.le_refl _)
  exact Nat.le_trans h (by
    rw [Nat.mul_assoc, Nat.mul_left_comm]
    exact Nat.mul_le_mul_left _ (by omega))

theorem increasing (bits w : Nat) (hw : 0 < w) :
    digits bits w * (2^w-1)^2 ≤ digits bits (w+1) * (2^(w+1)-1)^2 := by
  have h : 2*(2^w-1) ≤ 2^(w+1)-1 := by rw [Nat.pow_succ]; omega
  have a := Nat.mul_le_mul h (show 2^w-1 ≤ 2^(w+1)-1 by omega)
  rw [Nat.mul_assoc] at a
  have k := Nat.mul_le_mul_right ((2^w-1)^2) (half bits w hw)
  rw [Nat.mul_comm 2 (digits bits (w+1)),Nat.mul_assoc] at k
  apply Nat.le_trans k
  apply Nat.mul_le_mul_left
  simpa only [Nat.pow_two] using a

-- A lower bound for the first feasible width in a fixed point budget.
theorem needed (a b w n : Nat) (hw : 0 < w)
    (fits : digits a w + digits b w ≤ n+1) : digits (a+b) (n+1) ≤ w := by
  have x := (capacity a w (digits a w) hw).mp (Nat.le_refl _)
  have y := (capacity b w (digits b w) hw).mp (Nat.le_refl _)
  have h := Nat.mul_le_mul_right w fits
  rw [Nat.add_mul, Nat.mul_comm (n+1)] at h
  apply (capacity _ _ _ (by omega : 0 < n+1)).mpr
  omega

-- A fixed family with largest prime p, largest pair product pq and
-- full product pqr. Zero signals that the family is insufficient.
def count (bound p pq pqr : Nat) : Nat :=
  if bound < p then 1 else if bound < pq then 2 else if bound < pqr then 3 else 0

theorem least (bound p pq pqr : Nat) (h : p ≤ pq) (k : pq ≤ pqr) :
    (count bound p pq pqr = 1 ↔ bound < p) ∧
    (count bound p pq pqr = 2 ↔ p ≤ bound ∧ bound < pq) ∧
    (count bound p pq pqr = 3 ↔ pq ≤ bound ∧ bound < pqr) ∧
    (count bound p pq pqr = 0 ↔ pqr ≤ bound) := by
  unfold count
  split <;> (try split) <;> (try split) <;> omega

-- At equal length, with common costs cancelled, wide and narrow
-- are costs per modulus and extra is any additional wide overhead.
theorem breakEven (narrow wideCost extra : Nat) :
    2*wideCost + extra < 3*narrow ↔ wideCost < (3*narrow + 1 - extra)/2 := by omega

-- Floor factors in the experimental 41-bit prime control.
theorem wideRemainder (p w x : Nat) (hp : 0 < p) (hx : x < 2^64) :
    let c := 2^64*w/p
    let q := x*c/2^64
    q*p ≤ x*w ∧ x*w < q*p+2*p := by
  let c := 2^64*w/p
  let e := 2^64*w%p
  let q := x*c/2^64
  let t := x*c%2^64
  have he : e < p := Nat.mod_lt _ hp
  have ht : t < 2^64 := Nat.mod_lt _ (by decide)
  have h1 : c*p+e = 2^64*w := by
    rw [Nat.mul_comm c]; exact Nat.div_add_mod _ _
  have h2 : 2^64*q+t = x*c := Nat.div_add_mod _ _
  have eq : 2^64*(q*p)+t*p+x*e = 2^64*(x*w) := by
    rw [← Nat.mul_assoc, ← Nat.add_mul, h2, Nat.mul_assoc, ← Nat.mul_add, h1,
      Nat.mul_left_comm x]
  have h3 := Nat.mul_lt_mul_of_pos_right ht hp
  have h4 := Nat.lt_of_le_of_lt (Nat.mul_le_mul_left x (Nat.le_of_lt he))
    (Nat.mul_lt_mul_of_pos_right hx hp)
  change q*p ≤ x*w ∧ x*w < q*p+2*p
  omega
end TransformBasis
