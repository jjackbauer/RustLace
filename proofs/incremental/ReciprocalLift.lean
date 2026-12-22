import Std
set_option autoImplicit false
namespace ReciprocalLift

-- Round d up to a multiple of j. y is the exact seed for that divisor.
theorem seed {d j a s y u : Nat} (hd : 0 < d) (hj : j ≤ d)
    (ha : d ≤ a) (hb : a ≤ d+j) (hs : s = a*y+u) (hu : u < a)
    (scale : j*s ≤ d*d) :
    j*y ≤ d ∧ d*y ≤ s ∧ s-d*y < 3*d := by
  have low := Nat.mul_le_mul_right y ha
  have high := Nat.mul_le_mul_right y hb
  rw [Nat.add_mul] at high
  have small : j*y ≤ d := by
    apply Nat.le_of_mul_le_mul_left _ hd
    rw [Nat.mul_left_comm]
    exact Nat.le_trans (Nat.mul_le_mul_left j (show d*y ≤ s by omega)) scale
  omega

theorem downscale (s a j : Nat) :
    s/(j*a) = s/j/a := (Nat.div_div_eq_div_mul s j a).symm

-- s = H*T. Split y*e = T*z + r. The target is H*s.
theorem identity {s d y e H T z r : Nat} (scale : s = H*T)
    (err : s = d*y+e) (split : y*e = T*z+r) :
    H*s*T = d*(H*y+z)*T + (e*e+d*r) := by
  calc
    _ = s*s := by rw [scale]; ac_rfl
    _ = d*(H*y)*T + (e*e+d*(y*e)) := by
      have h : d*(H*y)*T = s*(d*y) := by rw [scale]; ac_rfl
      rw [h, err, Nat.mul_add (d*y+e), Nat.add_mul (d*y) e e, Nat.mul_assoc d y e] <;> ac_rfl
    _ = _ := by rw [split, Nat.mul_add d (T*z), Nat.mul_add d (H*y), Nat.add_mul]; ac_rfl

theorem bound {d e r : Nat} (he : e < 3*d) :
    e*e+d*r < d*(r+9*d) := by
  have a := Nat.mul_self_lt_mul_self he
  have h : 3*d*(3*d) = d*(9*d) := by
    rw [show 9 = 3*3 by decide]; ac_rfl
  rw [h] at a
  rw [Nat.mul_add, Nat.add_comm (e*e)]
  exact Nat.add_lt_add_left a _

theorem rounding {n d q t f : Nat} (ht : 0 < t)
    (eq : n*t = d*q*t+f) (small : f < d*t) : n/d = q := by
  apply Nat.div_eq_of_lt_le
  · rw [Nat.mul_comm]
    apply Nat.le_of_mul_le_mul_right _ ht
    omega
  · apply Nat.lt_of_mul_lt_mul_right (a := t)
    rw [Nat.add_mul, Nat.one_mul, Nat.mul_comm q d, Nat.add_mul]
    omega

-- Products use only the high part of e. The discarded tail costs at most d.
theorem truncate {e j a b y d t z r : Nat} (h : e = j*a+b)
    (hb : b < j) (hy : j*y ≤ d) (p : y*a = t*z+r) :
    y*e = j*t*z+(j*r+y*b) ∧ y*b ≤ d := by
  constructor
  · rw [h,Nat.mul_add, Nat.mul_left_comm y j, p, Nat.mul_add, Nat.mul_assoc j t, Nat.add_assoc]
  · rw [Nat.mul_comm]
    exact Nat.le_trans (Nat.mul_le_mul_right y (Nat.le_of_lt hb)) hy

theorem certified {s d y e H T z r u : Nat} (ht : 0 < T)
    (scale : s = H*T) (err : s = d*y+e) (he : e < 3*d)
    (split : y*e = T*z+(r+u)) (hu : u ≤ d) (guard : r+10*d ≤ T) :
    H*s/d = H*y+z := by
  apply rounding ht (identity scale err split)
  exact Nat.lt_of_lt_of_le (bound he) (Nat.mul_le_mul_left d (by omega))

theorem ambiguous {s d y e H T z r u : Nat} (ht : 0 < T)
    (scale : s = H*T) (err : s = d*y+e) (he : e < 3*d)
    (split : y*e = T*z+(r+u)) (hu : u ≤ d) (hr : r < T) (guard : 10*d ≤ T) :
    H*y+z ≤ H*s/d ∧ H*s/d < H*y+z+2 := by
  have hd : 0 < d := by omega
  have eq := identity scale err split
  have b := Nat.lt_of_lt_of_le (bound he)
    (Nat.mul_le_mul_left d (show r+u+9*d ≤ T+T by omega))
  rw [Nat.mul_add d T T] at b
  constructor
  · rw [Nat.le_div_iff_mul_le hd,Nat.mul_comm]
    apply Nat.le_of_mul_le_mul_right _ ht
    omega
  · rw [Nat.div_lt_iff_lt_mul hd]
    apply Nat.lt_of_mul_lt_mul_right (a := T)
    rw [Nat.add_mul, Nat.mul_comm (H*y+z) d, Nat.add_mul, Nat.mul_assoc 2]
    omega

-- The padded mantissa and its upward rounding.
theorem roundedPrefix (d j : Nat) (hj : 0 < j) :
    let a := j*(d/j+if d%j = 0 then 0 else 1)
    d ≤ a ∧ a ≤ d+j := by
  have h := Nat.div_add_mod d j
  have hb := Nat.mod_lt d hj
  dsimp
  split <;> simp only [Nat.mul_add,Nat.mul_one,Nat.add_zero] <;> omega

theorem parameters (n p : Nat) (hp : 512 ≤ p) :
    let h := (p+1)/2+1
    h < p ∧ n+2 ≤ n+(2*h-p) ∧
    (p-h)+(n+(2*h-p)) = n+h ∧ (p-h)+(n+h) = n+p := by
  dsimp
  omega

theorem scaleBound (B n h d : Nat) (large : h+2 < n) (lo : B^(n-1) ≤ d) :
    B^(n-(h+2))*B^(n+h) ≤ d*d := by
  rw [← Nat.pow_add, show n-(h+2)+(n+h) = n-1+(n-1) by omega, Nat.pow_add]
  exact Nat.mul_le_mul lo lo

theorem guardLimb {B d r k : Nat} (hk : 10*d ≤ k) (pos : 0 < k)
    (digit : r/k+1 < B) : r+10*d ≤ B*k := by
  have h := Nat.div_add_mod r k
  have b := Nat.mod_lt r pos
  have a := Nat.mul_le_mul_right k (show r/k+2 ≤ B by omega)
  rw [Nat.add_mul, Nat.mul_comm (r/k) k] at a
  omega

theorem exactSeed {s d y e : Nat} (hd : 0 < d) (h : y = s/d) (err : e = s%d) :
    s = d*y+e ∧ e < 3*d := by
  subst y e
  exact ⟨(Nat.div_add_mod _ _).symm, by have := Nat.mod_lt s hd; omega⟩

theorem roundedSeed {s d j a : Nat} (hd : 0 < d) (hj : j ≤ d)
    (ha : d ≤ a) (hb : a ≤ d+j) (scale : j*s ≤ d*d) :
    let y := s/a
    j*y ≤ d ∧ d*y ≤ s ∧ s-d*y < 3*d :=
  seed hd hj ha hb (Nat.div_add_mod s a).symm (Nat.mod_lt s (by omega)) scale

theorem guardScale (B n h p d : Nat) (base : 10 ≤ B) (hi : d < B^n)
    (extra : p+2 ≤ 2*h) : 10*d ≤ B^(n+(2*h-p)-1) := by
  have e : 10*d ≤ B*B^n := Nat.mul_le_mul base (Nat.le_of_lt hi)
  rw [← Nat.pow_succ'] at e
  exact Nat.le_trans e (Nat.pow_le_pow_right (by omega) (by omega))

theorem correctOnce {d n q : Nat} (hd : 0 < d) (low : q ≤ n/d)
    (high : n/d < q+2) :
    (if (q+1)*d ≤ n then q+1 else q) = n/d := by
  have := Nat.le_div_iff_mul_le (x:=q+1) (y:=n) hd
  split <;> omega

-- A single rule for both branches. Q is the shifted seed plus the
-- high part of the short product. Only a failed guard needs Q+1 tested.
theorem lift {s d y e H T z r u : Nat} (ht : 0 < T)
    (scale : s = H*T) (err : s = d*y+e) (he : e < 3*d)
    (split : y*e = T*z+(r+u)) (hu : u ≤ d) (hr : r < T) (room : 10*d ≤ T)
    (safe : Bool) (test : safe = true → r+10*d ≤ T) :
    let q := H*y+z
    (if safe then q else if (q+1)*d ≤ H*s then q+1 else q) = H*s/d := by
  cases safe with
  | true => exact (certified ht scale err he split hu (test rfl)).symm
  | false =>
    obtain ⟨lo, hi⟩ := ambiguous ht scale err he split hu hr room
    exact correctOnce (by omega) lo hi
end ReciprocalLift
