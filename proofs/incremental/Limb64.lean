import Std
set_option autoImplicit false

namespace Limb64

abbrev B : Nat := 2^64

-- Division by a prepared reciprocal. T is the discarded low-place scale.
def estimate (n d t h : Nat) : Nat := ((n / t) * ((t*h) / d)) / h

-- Give each rounding error its own nonnegative term, in units of 1/s.
theorem errorIdentity (n a v d s e : Nat)
    (ha : n = a + e) (hv : s = d*v + s%d) :
    n*s = (a*v/s*d)*s + (a*v%s)*d + a*(s%d) + e*s := by
  calc
    n*s = a*s + e*s := by rw [ha, Nat.add_mul]
    _ = a*(d*v) + a*(s%d) + e*s := by
      rw [← Nat.mul_add, ← hv]
    _ = (a*v)*d + a*(s%d) + e*s := by ac_rfl
    _ = (a*v/s*d)*s + (a*v%s)*d + a*(s%d) + e*s := by
      have he : a*v*d = (a*v/s*d)*s + (a*v%s)*d := by
        calc
          _ = (s*(a*v/s) + a*v%s)*d := by rw [Nat.div_add_mod]
          _ = _ := by rw [Nat.add_mul]; ac_rfl
      rw [he]

theorem residual {n d t h : Nat} (ht : 0 < t) (hd : t ≤ d) (hn : n < t*h) :
    estimate n d t h * d ≤ n ∧ n - estimate n d t h * d < 3*d := by
  let s := t*h
  let a := t*(n/t)
  let v := s/d
  have hs : 0 < s := by unfold s; omega
  have dp : 0 < d := by omega
  have ha : n = a + n%t := (Nat.div_add_mod n t).symm
  have hv : s = d*v + s%d := (Nat.div_add_mod s d).symm
  have bound : a < s := by change n < s at hn; omega
  have eq : a*v/s = estimate n d t h := by
    unfold a v s estimate
    rw [Nat.mul_assoc, Nat.mul_div_mul_left _ _ ht]
  have err := errorIdentity n a v d s (n%t) ha hv
  rw [eq] at err
  have h1 := Nat.mul_lt_mul_of_pos_right (Nat.mod_lt (a*v) hs) dp
  have h2 := Nat.lt_of_le_of_lt (Nat.mul_le_mul_right (s%d) (Nat.le_of_lt bound))
      (Nat.mul_lt_mul_of_pos_left (Nat.mod_lt s dp) hs)
  have h3 := Nat.mul_lt_mul_of_pos_right (Nat.lt_of_lt_of_le (Nat.mod_lt n ht) hd) hs
  rw [Nat.mul_comm s d] at h1 h2
  constructor
  · apply Nat.le_of_mul_le_mul_right _ hs
    omega
  · have upper : n < estimate n d t h*d + 3*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := s)
      rw [Nat.add_mul, Nat.mul_assoc 3 d s]
      omega
    omega

-- Only the residue of the product is needed when the residual fits.
theorem recover {n p m : Nat} (hp : p ≤ n) (hr : n-p < m) :
    (n%m + m - p%m)%m = n-p := by
  have hm : 0 < m := by omega
  have hm' := Nat.mod_lt p hm
  have split : n%m = (n-p + p%m)%m := by rw [Nat.add_mod_mod, Nat.sub_add_cancel hp]
  rw [split]
  by_cases small : n-p + p%m < m
  · rw [Nat.mod_eq_of_lt small, show n-p + p%m + m - p%m = n-p+m by omega,
        Nat.add_mod_right, Nat.mod_eq_of_lt hr]
  · rw [Nat.mod_eq_sub_mod (by omega : n-p + p%m ≥ m),
        Nat.mod_eq_of_lt (by omega : n-p + p%m - m < m),
        show n-p + p%m - m + m - p%m = n-p by omega, Nat.mod_eq_of_lt hr]

-- One extra 64-bit limb is sufficient for any m-limb positive divisor.
theorem cyclicResidual {n d m w : Nat} (hd : B^m ≤ d) (hu : d < B^(m+1))
    (hn : n < B^m * B^w) :
    let q := estimate n d (B^m) (B^w)
    let modulus := B^(m+2)-1
    (n%modulus + modulus - (q*d)%modulus)%modulus = n-q*d ∧ n-q*d < 3*d := by
  have bound := residual (Nat.pow_pos (by decide : 0 < B)) hd hn
  refine ⟨recover bound.1 ?_, bound.2⟩
  rw [Nat.pow_succ B (m+1)]
  unfold B at *
  omega


-- Folding high coefficients into low ones before carry propagation.
theorem foldHigh (lo hi k : Nat) (hk : 0 < k) :
    (lo + k*hi) % (k-1) = (lo + hi) % (k-1) := by
  have eq : lo + k*hi = lo + hi + (k-1)*hi := by
    have h := Nat.add_mul (k-1) 1 hi
    rw [Nat.sub_add_cancel hk, Nat.one_mul] at h
    omega
  rw [eq, Nat.add_mul_mod_self_left]

-- Correct the provisional quotient directly from the recovered residual.
theorem correct {n d q r : Nat} (hd : 0 < d) (low : q*d ≤ n)
    (hr : r = n-q*d) (limit : r < 3*d) :
    n/d = q + r/d ∧ n%d = r%d ∧ r/d ≤ 2 := by
  have h := Nat.div_add_mod r d
  have bound : r/d < 3 := by
    apply Nat.lt_of_mul_lt_mul_left (a := d)
    rw [Nat.mul_comm d 3]
    omega
  have eq : n/d = q + r/d ∧ n%d = r%d := by
    apply (Nat.div_mod_unique hd).mpr
    rw [Nat.mul_add, Nat.mul_comm d q]
    exact ⟨by omega, Nat.mod_lt r hd⟩
  exact ⟨eq.1, eq.2, by omega⟩

-- A nonzero borrow is impossible when the high word reaches q.
theorem fusedCarry {q x c u : Nat} (hq : q < B) (hx : x < B)
    (hc : c ≤ q) (hu : u < B) :
    let p := q*x + c
    p < 2^128 ∧ p/B + (if u < p%B then 1 else 0) ≤ q := by
  have h := Nat.mul_le_mul_left q (show x+1 ≤ B by omega)
  rw [Nat.mul_add, Nat.mul_one] at h
  let p := q*x+c
  have bound : p ≤ q*B := by unfold p; omega
  have decomp := Nat.div_add_mod p B
  change p < 2^128 ∧ p/B + (if u < p%B then 1 else 0) ≤ q
  unfold B at *
  split <;> omega


-- A genuine base-2^64 example requiring two corrections at current precision.
theorem tight :
    let d := 2*B + B/6
    let n := (B^4/d - 4)*d
    n < B^4 ∧ 2*B ≤ d ∧ d < B^2 ∧
      n/d = estimate n d B (B^3) + 2 ∧ n%d = 0 := by
  decide

-- Doubling the reciprocal scale halves one error. If the leading limb
-- is at least two, discarding t-place low digits costs less than 1/2.
theorem oneCorrection {n d t h : Nat} (ht : 0 < t) (hd : 2*t ≤ d) (hn : n < t*h) :
    let q := estimate n d t (2*h)
    q*d ≤ n ∧ n-q*d < 2*d := by
  let s := t*(2*h)
  let a := t*(n/t)
  let v := s/d
  have twice : s = 2*(t*h) := by unfold s; ac_rfl
  have hs : 0 < s := by omega
  have dp : 0 < d := by omega
  have ha : n = a + n%t := (Nat.div_add_mod n t).symm
  have hv : s = d*v + s%d := (Nat.div_add_mod s d).symm
  have bound : a < t*h := by omega
  have eq : a*v/s = estimate n d t (2*h) := by
    unfold a v s estimate
    rw [Nat.mul_assoc, Nat.mul_div_mul_left _ _ ht]
  have err := errorIdentity n a v d s (n%t) ha hv
  rw [eq] at err
  have h1 := Nat.mul_lt_mul_of_pos_right (Nat.mod_lt (a*v) hs) dp
  have h2 := Nat.lt_of_le_of_lt (Nat.mul_le_mul_right (s%d) (Nat.le_of_lt bound))
      (Nat.mul_lt_mul_of_pos_left (Nat.mod_lt s dp) (by omega : 0 < t*h))
  have h3 := Nat.mul_lt_mul_of_pos_right (show 2*(n%t) < d from by
    have := Nat.mod_lt n ht
    omega) hs
  have half : d*s = 2*(t*h*d) := by rw [twice]; ac_rfl
  rw [Nat.mul_comm s d] at h1
  rw [Nat.mul_assoc 2 (n%t) s] at h3
  constructor
  · apply Nat.le_of_mul_le_mul_right _ hs
    omega
  · have upper : n < estimate n d t (2*h)*d + 2*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := s)
      rw [Nat.add_mul, Nat.mul_assoc 2 d s]
      omega
    omega

end Limb64
