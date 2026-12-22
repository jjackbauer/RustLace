import Std
set_option autoImplicit false
namespace Projection

-- a*y = U*u+v, b*y = L*u+w, X = (aH+b)t+c.
-- The first product's discarded fraction contributes floor(vH/u).
theorem combine {a b y U L v w H u m f : Nat}
    (upper : a*y = U*u+v) (lower : b*y = L*u+w)
    (carry : v*H+w = m*u+f) :
    (a*H+b)*y = (U*H+L+m)*u+f := by
  rw [Nat.add_mul, Nat.mul_right_comm a H, upper, lower, Nat.add_mul]
  calc
    _ = U*u*H+L*u+(v*H+w) := by ac_rfl
    _ = _ := by rw [carry,Nat.add_mul (U*H+L),Nat.add_mul (U*H)]; ac_rfl

theorem correction {U E J e b W C r : Nat} (split : E = J*e+b)
    (mul : U*e = C*W+r) :
    U*E = C*(J*W)+(J*r+U*b) := by
  rw [split, Nat.mul_add, Nat.mul_left_comm U J, mul, Nat.mul_add]; ac_rfl

-- The projected upper quotient U need never be corrected separately.
theorem identity {X t A c S d y E u V f H U R C D : Nat}
    (input : X = A*t+c) (seed : S = d*y+E) (scale : S = t*u)
    (proj : A*y = V*u+f) (upper : X = U*H*d+R)
    (corr : U*H*E = C*S+D) :
    X*S = (V+C)*d*S + f*t*d + c*(d*y) + R*E + D*d := by
  have h : X*E = (C*S+D)*d+R*E := by
    rw [← corr,upper,Nat.add_mul]; ac_rfl
  calc
    _ = X*(d*y)+X*E := by rw [← Nat.mul_add,← seed]
    _ = (A*y)*t*d+c*(d*y)+X*E := by rw [input,Nat.add_mul]; ac_rfl
    _ = _ := by
      rw [proj,h,Nat.add_mul (V*u),Nat.add_mul (V*u*t),Nat.add_mul (C*S),
          Nat.add_mul V C,Nat.add_mul (V*d),scale]
      ac_rfl

theorem guard {J W H U b r d : Nat} (tail : b < J) (rem : r < W)
    (small : U*J ≤ d) :
    (J*r+U*b)*H ≤ J*W*H+d*H := by
  rw [Nat.add_mul]
  exact Nat.add_le_add (Nat.mul_le_mul_right _ (Nat.mul_le_mul_left _ (Nat.le_of_lt rem)))
    (Nat.mul_le_mul_right _ (Nat.le_trans (Nat.mul_le_mul_left _ (Nat.le_of_lt tail)) small))

theorem error {X S d q F G R E D H : Nat} (hd : 0 < d) (hs : 0 < S)
    (eq : X*S = q*d*S + F + G + R*E + D*d)
    (f : F < d*S) (g : G ≤ d*S) (upper : R ≤ 4*(d*H)) (seed : E ≤ 3*d)
    (corr : D ≤ S+d*H) (room : 13*(d*H) ≤ S) :
    q*d ≤ X ∧ X-q*d < 4*d := by
  have a := Nat.mul_le_mul upper seed
  have b := Nat.mul_le_mul_right d corr
  have z : 4*(d*H)*(3*d) = 12*((d*H)*d) := by rw [show 12 = 4*3 by decide]; ac_rfl
  rw [z] at a
  rw [Nat.add_mul,Nat.mul_comm S d] at b
  have w := Nat.mul_le_mul_right d room
  rw [Nat.mul_assoc 13,Nat.mul_comm S d] at w
  constructor
  · apply Nat.le_of_mul_le_mul_right _ hs
    omega
  · have h : X < q*d+4*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := S)
      rw [Nat.add_mul,Nat.mul_assoc 4]
      omega
    omega

-- Align the low projection and the correction before rounding.
theorem fusedIdentity {X A t c S d y E H U R J e b z W Q f : Nat}
    (input : X = A*t+c) (seed : S = d*y+E) (scale : S = W*(J*H))
    (align : t = z*(J*H)) (upper : X = U*H*d+R)
    (split : E = J*e+b) (proj : A*y*z+U*e = Q*W+f) :
    X*S = Q*d*S + f*(J*H)*d + c*(d*y) + R*E + U*b*H*d := by
  have h : X*E = U*H*d*(J*e)+U*H*d*b+R*E := by
    rw [upper,Nat.add_mul,split,Nat.mul_add (U*H*d)]
  calc
    _ = X*(d*y)+X*E := by rw [← Nat.mul_add,← seed]
    _ = (A*y)*t*d+c*(d*y)+X*E := by rw [input,Nat.add_mul]; ac_rfl
    _ = (A*y*z+U*e)*(J*H)*d+c*(d*y)+R*E+U*b*H*d := by
      rw [align,h,Nat.add_mul (A*y*z),Nat.add_mul (A*y*z*(J*H))]; ac_rfl
    _ = _ := by rw [proj,Nat.add_mul (Q*W),Nat.add_mul (Q*W*(J*H)),scale]; ac_rfl

theorem fusedBound {X S d q F G R E D H : Nat} (hd : 0 < d) (hs : 0 < S)
    (eq : X*S = q*d*S + F + G + R*E + D*d)
    (f : F < d*S) (g : G ≤ d*S) (upper : R ≤ 4*(d*H)) (seed : E ≤ 3*d)
    (corr : D ≤ d*H) (room : 13*(d*H) ≤ S) :
    q*d ≤ X ∧ X-q*d < 3*d := by
  have a := Nat.mul_le_mul upper seed
  have b := Nat.mul_le_mul_right d corr
  have z : 4*(d*H)*(3*d) = 12*((d*H)*d) := by rw [show 12 = 4*3 by decide]; ac_rfl
  rw [z] at a
  have w := Nat.mul_le_mul_right d room
  rw [Nat.mul_assoc 13,Nat.mul_comm S d] at w
  constructor
  · apply Nat.le_of_mul_le_mul_right _ hs
    omega
  · have h : X < q*d+3*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := S)
      rw [Nat.add_mul,Nat.mul_assoc 3]
      omega
    omega

-- Phase 49 gives a raw upper-stage residue below 3d. Appending the
-- low block leaves a remainder below 3Hd without correcting U.
theorem append {a U d H b r : Nat} (upper : a = U*d+r)
    (hr : r < 3*d) (hb : b < H) :
    a*H+b = U*H*d+(r*H+b) ∧ r*H+b ≤ 4*(d*H) := by
  have t := Nat.mul_le_mul_right H (show r+1 ≤ 3*d by omega)
  rw [Nat.add_mul,Nat.one_mul,Nat.mul_assoc 3] at t
  constructor
  · rw [upper,Nat.add_mul]; ac_rfl
  · omega

theorem omitted {U J b d H : Nat} (prefixBound : U*J ≤ d)
    (tail : b < J) : U*b*H ≤ d*H :=
  Nat.mul_le_mul_right H (Nat.le_trans (Nat.mul_le_mul_left U (Nat.le_of_lt tail)) prefixBound)

theorem fusedQuotient {X A t c S d y E H U R J e b z W : Nat}
    (hd : 0 < d) (hs : 0 < S) (hw : 0 < W)
    (input : X = A*t+c) (seed : S = d*y+E) (scale : S = W*(J*H))
    (align : t = z*(J*H)) (upper : X = U*H*d+R)
    (split : E = J*e+b) (tail : b < J) (small : c ≤ d)
    (prefixBound : U*J ≤ d) (res : R ≤ 4*(d*H))
    (err : E ≤ 3*d) (room : 13*(d*H) ≤ S) :
    let q := (A*y*z+U*e)/W
    q*d ≤ X ∧ X-q*d < 3*d ∧ q ≤ X/d ∧ X/d < q+3 := by
  let v := A*y*z+U*e
  have eq : v = v/W*W+v%W := by rw [Nat.mul_comm (v/W), Nat.div_add_mod]
  have i := fusedIdentity input seed scale align upper split eq
  have f : v%W*(J*H)*d < d*S := by
    have pos : 0 < J*H := Nat.pos_of_mul_pos_left (show 0 < W*(J*H) by omega)
    rw [Nat.mul_comm d S,scale]
    exact Nat.mul_lt_mul_of_pos_right
      (Nat.mul_lt_mul_of_pos_right (Nat.mod_lt v hw) pos) hd
  have g := Nat.mul_le_mul small (show d*y ≤ S by omega)
  obtain ⟨lo,hi⟩ := fusedBound hd hs i f g res err (omitted prefixBound tail) room
  refine ⟨lo,hi,(Nat.le_div_iff_mul_le hd).mpr lo,?_⟩
  change X/d < v/W+3
  rw [Nat.div_lt_iff_lt_mul hd,Nat.add_mul]
  omega

theorem machine : 2*(1004535809-1)^2 < 2^64 ∧
    131100*(2^32-1)^2 < 998244353*1004535809*469762049 := by decide

-- The same high digits arise whether we remove the tail or the low block first.
theorem upperSlice (X t H : Nat) : X/t/H = X/H/t := by
  rw [Nat.div_div_eq_div_mul,Nat.div_div_eq_div_mul,Nat.mul_comm t H]

theorem prefixRoom {X U J d S : Nat} (hd : 0 < d) (lo : U*d ≤ X)
    (input : X ≤ S) (scale : J*S ≤ d*d) : U*J ≤ d := by
  apply Nat.le_of_mul_le_mul_right _ hd
  rw [Nat.mul_comm U J,Nat.mul_assoc]
  exact Nat.le_trans (Nat.mul_le_mul_left J (Nat.le_trans lo input)) scale

theorem alignment (n p : Nat) (wide : 4096 ≤ n) (size : p ≤ n+1) :
    let k := p/2
    let h := (p+1)/2+1
    let j := n-(h+2)
    let w := n+h-k-j
    let z := w-(h+1)
    j+w+k = n+h ∧ z+j+k = n-1 ∧ 2 ≤ z ∧ z ≤ 3 ∧ k+z = h+1 := by
  dsimp
  omega

theorem scaleRoom {B n h k d : Nat} (large : 13 ≤ B)
    (limbs : d < B^n) (guarded : k < h) : 13*(d*B^k) ≤ B^(n+h) := by
  have a := Nat.mul_le_mul large (Nat.mul_le_mul_right (B^k) (Nat.le_of_lt limbs))
  rw [← Nat.pow_add, ← Nat.pow_succ'] at a
  exact Nat.le_trans a (Nat.pow_le_pow_right (by omega) (by omega))
end Projection
