import Std
set_option autoImplicit false
namespace Reciprocal

def factor (b p w : Nat) := (b*w+(p-1))/p

theorem rounding (b p w : Nat) (hp : 0 < p) :
    ∃ e < p, factor b p w * p = b*w + e := by
  have h := Nat.div_add_mod (b*w+(p-1)) p
  have r := Nat.mod_lt (b*w+(p-1)) hp
  unfold factor
  rw [Nat.mul_comm p] at h
  exact ⟨p-1-((b*w+(p-1))%p), by omega, by omega⟩

theorem fits (b p w : Nat) (hp : 0 < p) (hb : p ≤ b) (hw : w < p) :
    factor b p w < b := by
  unfold factor
  rw [Nat.div_lt_iff_lt_mul hp, Nat.mul_comm b p, Nat.mul_comm p b]
  have h := Nat.mul_le_mul_left b (show w+1 ≤ p by omega)
  rw [Nat.mul_add, Nat.mul_one] at h
  omega

-- The wrap is deliberate. The low word times p recovers the exact
-- residue, while the high word of x*c is the exact quotient.
theorem split (b p w x c e : Nat) (hb : 0 < b) (hp : 0 < p)
    (hc : c*p = b*w+e) (small : x*e < b) :
    x*c/b = x*w/p ∧ ((x*c%b)*p)/b = x*w%p := by
  have full : (x*c*p)/b = x*w := by
    rw [Nat.mul_assoc, hc, Nat.mul_add, Nat.mul_left_comm x b w,
        Nat.mul_add_div hb, Nat.div_eq_of_lt small, Nat.add_zero]
  have eq : (x*c/b)*p + (x*c%b*p)/b = x*w := by
    have h := congrArg (fun a => a*p) (Nat.div_add_mod (x*c) b)
    simp only [Nat.add_mul, Nat.mul_assoc] at h
    rw [← full, Nat.mul_assoc x c p, ← h, Nat.mul_add_div hb]
  have hr : (x*c%b*p)/b < p := by
    rw [Nat.div_lt_iff_lt_mul hb, Nat.mul_comm p b]
    exact Nat.mul_lt_mul_of_pos_right (Nat.mod_lt _ hb) hp
  constructor
  · rw [← eq, Nat.mul_comm (x*c/b) p, Nat.mul_add_div hp,
        Nat.div_eq_of_lt hr, Nat.add_zero]
  · rw [← eq, Nat.mul_comm (x*c/b) p, Nat.mul_add_mod, Nat.mod_eq_of_lt hr]

theorem kernel (p w x : Nat) (hp : 0 < p) (hmax : p ≤ 1004535809)
    (hw : w < p) (hx : x < 18*p) :
    let c := factor (2^64) p w
    c < 2^64 ∧ x*c/2^64 = x*w/p ∧ (x*c%2^64)*p/2^64 = x*w%p := by
  obtain ⟨e,he,h⟩ := rounding (2^64) p w hp
  have h1 : x ≤ 18*1004535809 := by omega
  have h2 : e ≤ 1004535809 := by omega
  have small := Nat.lt_of_le_of_lt (Nat.mul_le_mul h1 h2)
    (show 18*1004535809*1004535809 < 2^64 by decide)
  exact ⟨fits _ _ _ hp (by omega) hw, split _ _ _ _ _ _ (by decide) hp h small⟩

theorem wide (x y : Nat) (hx : x < 2^64) (hy : y < 2^64) :
    x*y < 2^128 := by
  exact Nat.lt_of_le_of_lt (Nat.mul_le_mul (Nat.le_of_lt_succ hx) (Nat.le_of_lt_succ hy)) (by decide)

-- Narrow comparison kernel. The floor reciprocal can undershoot by one.
theorem narrow (p w x : Nat) (hp : 0 < p) (hx : x < 2^32) :
    let c := 2^32*w/p
    let q := x*c/2^32
    q*p ≤ x*w ∧ x*w < q*p+2*p := by
  let c := 2^32*w/p
  let e := 2^32*w%p
  let q := x*c/2^32
  let t := x*c%2^32
  have he : e < p := Nat.mod_lt _ hp
  have ht : t < 2^32 := Nat.mod_lt _ (by decide)
  have h1 : c*p+e = 2^32*w := by
    rw [Nat.mul_comm c]; exact Nat.div_add_mod _ _
  have h2 : 2^32*q+t = x*c := Nat.div_add_mod _ _
  have eq : 2^32*(q*p)+t*p+x*e = 2^32*(x*w) := by
    rw [← Nat.mul_assoc, ← Nat.add_mul, h2, Nat.mul_assoc, ← Nat.mul_add, h1,
      Nat.mul_left_comm x]
  have h3 := Nat.mul_lt_mul_of_pos_right ht hp
  have h4 := Nat.lt_of_le_of_lt (Nat.mul_le_mul_left x (Nat.le_of_lt he))
    (Nat.mul_lt_mul_of_pos_right hx hp)
  change q*p ≤ x*w ∧ x*w < q*p+2*p
  omega

theorem correction (r p : Nat) (hr : r < 2*p) :
    r%p = if p ≤ r then r-p else r := by
  split
  · have h : (r-p+p)%p = r-p := by
      rw [Nat.add_mod_right, Nat.mod_eq_of_lt (by omega)]
    rwa [Nat.sub_add_cancel (by omega : p ≤ r)] at h
  · exact Nat.mod_eq_of_lt (by omega)

theorem narrowBound (p a r : Nat) (h : p ≤ 1004535809) (ha : a < 4*p)
    (hr : r < 2*p) :
    let v := if 2*p ≤ a then a-2*p else a
    v+r < 4*p ∧ r ≤ v+2*p ∧ v+2*p-r < 4*p ∧ 4*p < 2^32 := by
  dsimp
  split <;> omega

theorem needOne : let p := 1004535809
                  p*1-(p*(2^32*1/p)/2^32)*p = p := by decide

-- Beyond the lazy window, an admissible multiplier causes a one-unit error.
theorem tooWide :
    let p := 1004535809
    let w := 447316785
    let x := 19*p-1
    let c := factor (2^64) p w
    w < p ∧ (x*c%2^64)*p/2^64 = x*w%p+1 := by decide

theorem payload : 6*8*(2^18-1) < 12*1024*1024 := by decide

-- A sharp test of when both words are correct. If the scaled
-- rounding error reaches one full radix, they cannot both be exact.
theorem iffSmall (b p w x c e : Nat) (hb : 0 < b) (hp : 0 < p)
    (hc : c*p = b*w+e) :
    (x*c/b = x*w/p ∧ (x*c%b)*p/b = x*w%p) ↔ x*e < b := by
  refine ⟨?_, split b p w x c e hb hp hc⟩
  rintro ⟨hi,lo⟩
  have full : (x*c*p)/b = x*w + x*e/b := by
    rw [Nat.mul_assoc, hc, Nat.mul_add, Nat.mul_left_comm x b w, Nat.mul_add_div hb]
  have h := congrArg (fun a => a*p) (Nat.div_add_mod (x*c) b)
  simp only [Nat.add_mul, Nat.mul_assoc] at h
  rw [Nat.mul_assoc x c p, ← h, Nat.mul_add_div hb, hi,lo,
    Nat.mul_comm (x*w/p) p, Nat.div_add_mod] at full
  exact (Nat.div_lt_iff_lt_mul hb).mp (show x*e/b < 1 by omega) |>
    fun t => by simpa using t

-- For the comparison loop one subtraction at the boundary suffices.
theorem narrowExact (p w x : Nat) (hp : 0 < p) (hx : x < 2^32) :
    let q := x*(2^32*w/p)/2^32
    let r := x*w-q*p
    (if p ≤ r then r-p else r) = x*w%p := by
  have h := narrow p w x hp hx
  dsimp only at h ⊢
  rw [← correction _ _ (by omega)]
  have eq := Nat.sub_add_cancel h.1
  exact (Nat.add_mul_mod_self_right _ _ _).symm.trans (congrArg (fun t => t%p) eq)

-- Recover the residue with a rounded prefix of the wrapped word.
theorem prefixExact (d s p w x c e : Nat) (hd : 0 < d) (hs : 0 < s) (hp : 0 < p)
    (hc : c*p = d*s*w+e) (budget : x*e+d*p < d*s) :
    ((x*c%(d*s)/d+1)*p)/s = x*w%p := by
  let b := d*s
  let l := x*c%b
  let q := x*c/b
  let r := x*w%p
  have hb : 0 < b := Nat.mul_pos hd hs
  have small : x*e < b := by
    have := Nat.mul_pos hd hp
    unfold b
    omega
  have hq : q = x*w/p := (split b p w x c e hb hp hc small).1
  have rem : l*p = b*r+x*e := by
    have u : b*q+l = x*c := Nat.div_add_mod _ _
    have v : q*p+r = x*w := by rw [hq, Nat.mul_comm]; exact Nat.div_add_mod _ _
    have f : b*(q*p)+l*p = b*(q*p)+(b*r+x*e) := by
      rw [← Nat.mul_assoc, ← Nat.add_mul, u, Nat.mul_assoc, hc, Nat.mul_add,
          Nat.mul_left_comm x, ← Nat.add_assoc, Nat.mul_assoc b q p, ← Nat.mul_add, v]
    exact Nat.add_left_cancel f
  let a := d-l%d
  have ha : a < d ∨ a = d := by unfold a; omega
  have pad : d*(l/d+1) = l+a := by
    have := Nat.div_add_mod l d
    have := Nat.mod_lt l hd
    rw [Nat.mul_add, Nat.mul_one]
    unfold a
    omega
  -- For exact multiples the padding equals d, so a strict budget is needed.
  have h : x*e+a*p < b := by
    have := Nat.mul_le_mul_right p (show a ≤ d by omega)
    unfold b
    omega
  change ((l/d+1)*p)/s = r
  rw [← Nat.mul_div_mul_left _ _ hd, ← Nat.mul_assoc, pad, Nat.add_mul, rem,
      Nat.add_assoc, Nat.mul_add_div hb, Nat.div_eq_of_lt h, Nat.add_zero]

theorem stage (p w x : Nat) (hp : 0 < p) (hmax : p ≤ 1004535809)
    (hw : w < p) (hx : x < 17*p) :
    let c := factor (2^64) p w
    let t := x*c%2^64/2^30 + 1
    c < 2^64 ∧ t*p < 2^64 ∧ t*p/2^34 = x*w%p := by
  obtain ⟨e,he,h⟩ := rounding (2^64) p w hp
  have h1 := Nat.mul_le_mul (show x ≤ 17*1004535809 by omega)
    (show e ≤ 1004535809 by omega)
  have budget : x*e+2^30*p < 2^30*2^34 := by omega
  refine ⟨fits _ _ _ hp (by omega) hw, ?_, prefixExact (2^30) (2^34) p w x _ e
    (by decide) (by decide) hp h budget⟩
  have hl := Nat.mod_lt (x*factor (2^64) p w) (show 0 < 2^64 by decide)
  apply Nat.lt_of_le_of_lt (Nat.mul_le_mul (show x*factor (2^64) p w%2^64/2^30+1 ≤ 2^34 by omega) hmax)
  decide

theorem stageLimit :
    let p := 1004535809
    let x := 18081644559
    let w := 447316785
    17*p ≤ x ∧ x < 18*p ∧ w < p ∧
      (x*factor (2^64) p w%2^64/2^30+1)*p/2^34 = x*w%p+1 := by decide

-- Exact equality of the lazy representatives, including subtraction.
def butterfly (p w a b : Nat) :=
  let t := b*w%p
  (a+t, a+p-t)

theorem quartet (p w a b c d : Nat) (ha : a<p) (hb : b<p) (hc : c<p) (hd : d<p) :
    let u := butterfly p 1 a b
    let v := butterfly p 1 c d
    let s := if c+d ≥ p then c+d-p else c+d
    let t := (c+p-d)*w%p
    (butterfly p 1 u.1 v.1, butterfly p w u.2 v.2) =
      ((a+b+s, a+b+p-s), (a+p-b+t, a+p-b+p-t)) ∧
    a+b < 2*p ∧ a+p-b < 2*p ∧ c+p-d < 2*p ∧ s < p ∧ t < p ∧
    a+b+s < 3*p ∧ a+p-b+t < 3*p ∧ a+b+p-s < 3*p ∧ a+p-b+p-t < 3*p := by
  have h : (c+d)%p = if c+d ≥ p then c+d-p else c+d := correction _ _ (by omega)
  have hs := Nat.mod_lt (c+d) (show 0 < p by omega)
  have ht := Nat.mod_lt ((c+p-d)*w) (show 0 < p by omega)
  simp only [butterfly, Nat.mul_one, Nat.mod_eq_of_lt hb, Nat.mod_eq_of_lt hd, ← h]
  constructor
  · trivial
  · omega

-- For fixed word size b = d*s, a full prefix range fits a word
-- iff p < d. Increasing d can only shrink the admissible noise budget.
theorem wordFit (d s p : Nat) (hs : 0 < s) (pos : 0 < d) :
    (∀ l < d*s, (l/d+1)*p < d*s) ↔ p < d := by
  constructor
  · intro h
    have h1 := h (d*(s-1)) (Nat.mul_lt_mul_of_pos_left (by omega) pos)
    rw [Nat.mul_div_cancel_left _ pos, Nat.sub_add_cancel hs, Nat.mul_comm d s] at h1
    exact Nat.lt_of_mul_lt_mul_left h1
  · intro hp l hl
    rw [Nat.mul_comm] at hl
    have h : l/d+1 ≤ s := (Nat.div_lt_iff_lt_mul pos).mpr hl
    exact Nat.lt_of_le_of_lt (Nat.mul_le_mul_right p h)
      (by rw [Nat.mul_comm d s]; exact Nat.mul_lt_mul_of_pos_left hp hs)

theorem bestCut (d p x e b : Nat) (h : 2^29 ≤ p) (fit : p < 2^d)
    (safe : x*e+2^d*p < b) : 30 ≤ d ∧ x*e+2^30*p < b := by
  have k : 30 ≤ d := by
    apply Nat.le_of_not_gt
    intro bad
    have := Nat.pow_le_pow_right (show 0 < 2 by decide) (show d ≤ 29 by omega)
    omega
  have := Nat.mul_le_mul_right p (Nat.pow_le_pow_right (show 0 < 2 by decide) k)
  exact ⟨k, by omega⟩
end Reciprocal
