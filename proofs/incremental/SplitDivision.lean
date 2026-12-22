import Std
set_option autoImplicit false
namespace SplitDivision

-- Divide X using a lower reciprocal y. Omit the bottom t-weight tail.
theorem identity {X S d y E t a b u q r : Nat}
    (scale : S = t*u) (seed : S = d*y+E)
    (digits : X = t*a+b) (product : a*y = u*q+r) :
    X*S = (q*d)*S + r*t*d + X*E + b*(d*y) := by
  calc
    _ = X*(d*y) + X*E := by rw [← Nat.mul_add, ← seed]
    _ = (a*y)*t*d + b*(d*y) + X*E := by rw [digits,Nat.add_mul]; ac_rfl
    _ = _ := by rw [product,Nat.add_mul,Nat.add_mul,scale] <;> ac_rfl

theorem estimate {X S d y E t a b u q r : Nat}
    (pos : 0 < S) (low : t ≤ d) (room : 3*X ≤ S)
    (scale : S = t*u) (seed : S = d*y+E) (err : E < 3*d)
    (digits : X = t*a+b) (tail : b < t)
    (product : a*y = u*q+r) (rem : r < u) :
    q*d ≤ X ∧ X-q*d < 3*d := by
  have eq := identity scale seed digits product
  have hd : 0 < d := by omega
  have h1 : r*t*d < d*S := by
    rw [Nat.mul_comm r, Nat.mul_comm d S, scale]
    exact Nat.mul_lt_mul_of_pos_right (Nat.mul_lt_mul_of_pos_left rem (by omega)) hd
  have h2 : X*E ≤ d*S := by
    calc
      _ ≤ X*(3*d) := Nat.mul_le_mul_left _ (Nat.le_of_lt err)
      _ = d*(3*X) := by ac_rfl
      _ ≤ _ := Nat.mul_le_mul_left _ room
  have h3 : b*(d*y) < d*S :=
    Nat.lt_of_le_of_lt (Nat.mul_le_mul_left _ (show d*y ≤ S by omega))
      (Nat.mul_lt_mul_of_pos_right (by omega) pos)
  constructor
  · apply Nat.le_of_mul_le_mul_right _ pos
    omega
  · have h : X < q*d + 3*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := S)
      rw [Nat.add_mul, Nat.mul_assoc 3 d S]
      omega
    omega

theorem stages (p : Nat) :
    let k := p/2
    let h := (p+1)/2+1
    p-k < h ∧ k < h ∧ k+(p-k) = p := by dsimp; omega

theorem room {B n h w X : Nat} (base : 3 ≤ B) (len : w < h)
    (fits : X < B^(n+w)) : 3*X ≤ B^(n+h) := by
  have b := Nat.mul_le_mul base (Nat.le_of_lt fits)
  rw [← Nat.pow_succ'] at b
  exact Nat.le_trans b (Nat.pow_le_pow_right (by omega) (by omega))

theorem next {r d H b : Nat} (small : r < d) (tail : b < H) :
    r*H+b < d*H := by
  have a := Nat.mul_le_mul_right H (show r+1 ≤ d by omega)
  rw [Nat.add_mul,Nat.one_mul] at a
  omega

theorem combine {X a H b q r d z s : Nat}
    (split : X = a*H+b) (upper : a = q*d+r)
    (lower : r*H+b = z*d+s) (small : s < d) :
    X = (q*H+z)*d+s ∧ s < d := by
  refine ⟨?_,small⟩
  rw [split,upper,Nat.add_mul,Nat.add_assoc,lower,Nat.add_mul (q*H) z]
  ac_rfl

theorem corrections {X q d : Nat} (low : q*d ≤ X) (bound : X-q*d < 3*d) :
    q ≤ X/d ∧ X/d < q+3 := by
  have hd : 0 < d := by omega
  rw [Nat.le_div_iff_mul_le hd, Nat.div_lt_iff_lt_mul hd, Nat.add_mul]
  omega

-- A = J ceil(d/J). For the dispatched shapes J*S <= d^2.
theorem prefixSeed {J d S : Nat} (hd : 0 < d) (hj : 0 < J) (size : J ≤ d)
    (scale : J*S ≤ d*d) :
    let a := d/J + if d%J = 0 then 0 else 1
    let y := S/J/a
    d*y ≤ S ∧ S-d*y < 3*d := by
  let a := d/J + if d%J = 0 then 0 else 1
  have rounding : d ≤ J*a ∧ J*a ≤ d+J := by
    have h := Nat.div_add_mod d J
    have b := Nat.mod_lt d hj
    unfold a
    split <;> simp only [Nat.mul_add,Nat.mul_one,Nat.add_zero] <;> omega
  let y := S/J/a
  have eq : J*a*y + S%(J*a) = S := by
    unfold y
    rw [Nat.div_div_eq_div_mul,Nat.div_add_mod]
  have m := Nat.mod_lt S (show 0 < J*a by omega)
  have low := Nat.mul_le_mul_right y rounding.1
  have high := Nat.mul_le_mul_right y rounding.2
  rw [Nat.add_mul] at high
  have small : J*y ≤ d := by
    apply Nat.le_of_mul_le_mul_left _ hd
    rw [Nat.mul_left_comm]
    exact Nat.le_trans (Nat.mul_le_mul_left J (show d*y ≤ S by omega)) scale
  change d*y ≤ S ∧ S-d*y < 3*d
  omega

-- Connect the slices, two bounded corrections and exact residual.
theorem block {X S d y t u : Nat} (pos : 0 < S) (low : t ≤ d)
    (ht : 0 < t) (hu : 0 < u) (room : 3*X ≤ S)
    (scale : S = t*u) (seed : d*y ≤ S) (err : S-d*y < 3*d) :
    let q := X/t*y/u
    q ≤ X/d ∧ X/d < q+3 ∧ X-q*d < 3*d := by
  have eq : X = t*(X/t)+X%t := (Nat.div_add_mod X t).symm
  have prod : X/t*y = u*(X/t*y/u)+(X/t*y)%u := (Nat.div_add_mod _ _).symm
  obtain ⟨l,b⟩ := estimate pos low room scale (Nat.add_sub_of_le seed).symm err
    eq (Nat.mod_lt _ ht) prod (Nat.mod_lt _ hu)
  have c := corrections l b
  exact ⟨c.1,c.2,b⟩

theorem finalResult {X a H b q r d z s : Nat}
    (split : X = a*H+b) (upper : a = q*d+r)
    (lower : r*H+b = z*d+s) (small : s < d) :
    X/d = q*H+z ∧ X%d = s := by
  have eq := (combine split upper lower small).1
  rw [eq, Nat.mul_comm (q*H+z) d, Nat.mul_add_div (by omega : 0 < d),
    Nat.div_eq_of_lt small,Nat.add_zero, Nat.mul_add_mod, Nat.mod_eq_of_lt small]
  exact ⟨rfl,rfl⟩
end SplitDivision
