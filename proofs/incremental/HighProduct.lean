import Limb64
set_option autoImplicit false
namespace Limb64.HighProduct

-- K is the split radix. Drop the product of the two low blocks.
def kept (x v k : Nat) : Nat :=
  k * ((x%k)*(v/k) + (x/k)*(v%k) + k*((x/k)*(v/k)))

theorem split (x v k : Nat) :
    x*v = kept x v k + (x%k)*(v%k) := by
  unfold kept
  calc
    x*v = (k*(x/k)+x%k)*(k*(v/k)+v%k) := by rw [Nat.div_add_mod, Nat.div_add_mod]
    _ = _ := by simp only [Nat.add_mul, Nat.mul_add]; ac_rfl

theorem guard {w j : Nat} (hj : 2*j < w) : 2 * (B^j * B^j) ≤ B^w := by
  have h : 2 ≤ B := by decide
  rw [← Nat.pow_add]
  calc
    _ ≤ B * B^(j+j) := Nat.mul_le_mul_right _ h
    _ = B^(j+j+1) := by rw [Nat.pow_succ, Nat.mul_comm]
    _ ≤ B^w := Nat.pow_le_pow_right (by decide) (by omega)

theorem omitted {k h : Nat} (x v : Nat) (hk : 0 < k) (hg : 2*(k*k) ≤ h) :
    2*((x%k)*(v%k)) < h := by
  have a := Nat.mul_le_mul_right (v%k) (Nat.le_of_lt (Nat.mod_lt x hk))
  have b := Nat.mul_lt_mul_of_pos_left (Nat.mod_lt v hk) hk
  omega

theorem highGap {k h : Nat} (x v : Nat) (hk : 0 < k) (hg : 2*(k*k) ≤ h) :
    kept x v k / h ≤ x*v/h ∧ x*v/h ≤ kept x v k / h + 1 := by
  have e := omitted x v hk hg
  have hp : 0 < h := by omega
  have a := Nat.div_add_mod (kept x v k) h
  have b := Nat.mod_lt (kept x v k) hp
  have eq := split x v k
  constructor
  · exact Nat.div_le_div_right (by omega)
  · have upper : x*v / h < kept x v k / h + 2 := by
      apply (Nat.div_lt_iff_lt_mul hp).mpr
      rw [Nat.add_mul, Nat.mul_comm (kept x v k / h) h]
      omega
    omega

-- Error identity using the truncated product, before rounding to a quotient.
theorem scaled (t h x e d v f p l : Nat) (hv : t*h = d*v + f)
    (hp : x*v = p + l) :
    (t*x + e)*(t*h) = t*p*d + t*l*d + t*x*f + e*(t*h) := by
  calc
    _ = (t*x)*(d*v+f) + e*(t*h) := by rw [← hv, Nat.add_mul]
    _ = (t*(x*v))*d + t*x*f + e*(t*h) := by rw [Nat.mul_add]; ac_rfl
    _ = _ := by rw [hp, Nat.mul_add, Nat.add_mul]

theorem residualBound {n d t h k : Nat} (ht : 0 < t) (hd : 2*t ≤ d)
    (hn : n < t*h) (hk : 0 < k) (hg : 2*(k*k) ≤ h) :
    let q := kept (n/t) (t*h/d) k / h
    q*d ≤ n ∧ n-q*d < 3*d := by
  let x := n/t
  let v := t*h/d
  let p := kept x v k
  let l := x%k * (v%k)
  have hs : 0 < t*h := by omega
  have dp : 0 < d := by omega
  have hp : 0 < h := by have := omitted x v hk hg; omega
  have hx : t*x+n%t = n := Nat.div_add_mod n t
  have hv : t*h = d*v + (t*h)%d := (Nat.div_add_mod _ _).symm
  have he := scaled t h x (n%t) d v ((t*h)%d) p l hv (split x v k)
  rw [hx] at he
  have a := Nat.mul_lt_mul_of_pos_right (Nat.mod_lt p hp) dp
  have al := Nat.mul_lt_mul_of_pos_left a ht
  have b := Nat.mul_lt_mul_of_pos_right (omitted x v hk hg) dp
  have bl := Nat.mul_lt_mul_of_pos_left b ht
  have c := Nat.lt_of_le_of_lt (Nat.mul_le_mul_right ((t*h)%d) (show t*x ≤ t*h by omega))
      (Nat.mul_lt_mul_of_pos_left (Nat.mod_lt _ dp) hs)
  have z := Nat.mul_lt_mul_of_pos_right (show 2*(n%t) < d by have := Nat.mod_lt n ht; omega) hs
  have pe : t*p*d = (p/h*d)*(t*h) + t*(p%h*d) := by
    calc
      _ = t*(h*(p/h)+p%h)*d := by rw [Nat.div_add_mod]
      _ = _ := by rw [Nat.mul_add, Nat.add_mul]; ac_rfl
  have be : t*(2*((x%k)*(v%k))*d) = 2*(t*l*d) := by unfold l; ac_rfl
  rw [be] at bl
  rw [Nat.mul_assoc 2 (n%t), Nat.mul_comm d (t*h)] at z
  rw [← Nat.mul_assoc t h d] at al bl
  change p/h*d ≤ n ∧ n-p/h*d < 3*d
  constructor
  · apply Nat.le_of_mul_le_mul_right _ hs
    omega
  · have upper : n < p/h*d + 3*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := t*h)
      rw [Nat.add_mul, Nat.mul_comm (3*d), Nat.mul_left_comm (t*h) 3]
      omega
    omega

-- The missing carry really can lower the shifted product.
theorem gapAttained :
    kept (B^3-1) (B^3-1) B / B^3 + 1 = ((B^3-1)*(B^3-1))/B^3 := by
  decide

-- Rust combines the cross terms and the shifted high product,
-- then drops w-j limbs from that smaller accumulator.
theorem combine (x v j r : Nat) :
    let k := B^j
    kept x v k / B^(j+r) =
      ((x%k)*(v/k) + (x/k)*(v%k) + k*((x/k)*(v/k))) / B^r := by
  simp only [kept, Nat.pow_add]
  exact Nat.mul_div_mul_left _ _ (Nat.pow_pos (by decide))

theorem exactDivision {n d m w j : Nat} (hd : 2*B^m ≤ d) (hu : d < B^(m+1))
    (hn : n < B^m * B^w) (hj : 2*j < w) :
    let q := kept (n / B^m) (B^m * B^w / d) (B^j) / B^w
    let r := n - q*d
    n/d = q + r/d ∧ n%d = r%d ∧ r/d ≤ 2 ∧ r < B^(m+2)-1 := by
  have pos : 0 < B := by decide
  have hp : 0 < B^m := Nat.pow_pos pos
  have h := residualBound hp hd hn (Nat.pow_pos pos) (guard hj)
  have ans := Limb64.correct (by omega : 0 < d) h.1 rfl h.2
  refine ⟨ans.1, ans.2.1, ans.2.2, Nat.lt_of_lt_of_le h.2 ?_⟩
  rw [Nat.pow_succ B (m+1)]
  unfold B at *
  omega

end Limb64.HighProduct
