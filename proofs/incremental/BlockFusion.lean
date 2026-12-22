import Std
set_option autoImplicit false
namespace BlockFusion

-- Omitting the rectangle below cuts a and b requires a+b < w.
-- The smallest retained exponent is at most floor((w-1)/2).
theorem twoCuts (w a b : Nat) (safe : a+b < w) :
    min a b ≤ (w-1)/2 ∧
    4*w-2*((w-1)/2)-1 ≤ 4*w-2*min a b-1 := by omega

-- Maximum block width is minimized by the balanced partition.
theorem capacity (xs : List Nat) (z : Nat) (h : ∀ x ∈ xs, x ≤ z) :
    xs.sum ≤ xs.length*z := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    have a := ih (fun y hy => h y (List.mem_cons_of_mem _ hy))
    have b := h x (by simp)
    simp only [List.sum_cons,List.length_cons,Nat.succ_mul]
    omega

theorem best (w m z : Nat) (hm : 0 < m) :
    (w+(m-1))/m ≤ z ↔ w ≤ m*z := by
  rw [← Nat.lt_succ_iff,Nat.div_lt_iff_lt_mul hm,Nat.succ_mul,Nat.mul_comm z]
  omega

theorem balanced (w m : Nat) (hm : 0 < m) :
    let z := (w+(m-1))/m
    w ≤ m*z ∧ m*z < w+m := by
  have h := Nat.div_add_mod (w+(m-1)) m
  have t := Nat.mod_lt (w+(m-1)) hm
  dsimp
  omega

-- Block i begins at scale t. Divide the fixed multiplier v by s/t,
-- or shift it up by t/s, to align every retained contribution at s.
theorem trim (t x v d r : Nat) (hd : 0 < d) (hx : x < r) :
    t*x*v = (t*d)*(x*(v/d)) + t*(x*(v%d)) ∧
    t*(x*(v%d)) ≤ (t*d)*r := by
  constructor
  · calc
      _ = t*x*(d*(v/d)+v%d) := by rw [Nat.div_add_mod]
      _ = _ := by rw [Nat.mul_add]; ac_rfl
  · have h := Nat.mul_le_mul (Nat.le_of_lt hx) (Nat.le_of_lt (Nat.mod_lt v hd))
    apply Nat.le_trans (Nat.mul_le_mul_left t h)
    exact Nat.le_of_eq (by ac_rfl)

theorem align (s x v d : Nat) : (s*d)*x*v = s*(x*(d*v)) := by ac_rfl

-- Sum the independently aligned contributions, including omitted terms.
theorem aggregate (s r : Nat) (xs : List (Nat × Nat × Nat))
    (valid : ∀ row ∈ xs, row.1 = s*row.2.1 + row.2.2 ∧ row.2.2 ≤ s*r) :
    (xs.map Prod.fst).sum = s*(xs.map (fun z => z.2.1)).sum + (xs.map (fun z => z.2.2)).sum ∧
    (xs.map (fun z => z.2.2)).sum ≤ xs.length*(s*r) := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    obtain ⟨a,b⟩ := ih (fun y hy => valid y (List.mem_cons_of_mem _ hy))
    obtain ⟨c,d⟩ := valid x (by simp)
    simp only [List.map_cons,List.sum_cons,List.length_cons,Nat.succ_mul,Nat.mul_add]
    omega

theorem safeLoss (m s r : Nat) (hm : m ≤ 4) (hs : 0 < s*r) :
    2*(m*(s*r)) < 2^64*(s*r) := by
  rw [← Nat.mul_assoc]
  exact Nat.mul_lt_mul_of_pos_right (by omega) hs

-- Each aligned product fits if the sum of its digit counts minus one
-- fits. At most m short blocks overlap at any one coefficient.
theorem overlap (m z d : Nat) (hd : 0 < d) :
    m*((64*z+(d-1))/d) ≤ m*(64*z+(d-1))/d := by
  rw [Nat.le_div_iff_mul_le hd,Nat.mul_assoc]
  exact Nat.mul_le_mul_left _ (Nat.div_mul_le_self _ _)

theorem schedule (m lanes f extra inv : Nat)
    (n : Nat) (hn : m ≤ n) :
    ((m+lanes-1)/lanes)*f + extra + inv ≤ ((n+lanes-1)/lanes)*f + extra + inv := by
  have h := Nat.div_le_div_right (c:=lanes) (show m+lanes-1 ≤ n+lanes-1 by omega)
  have := Nat.mul_le_mul_right f h
  omega

-- Generalized Phase 36 residual proof for any bounded omission.
theorem scaled (t h x e d v f p l : Nat) (hv : t*h = d*v + f)
    (hp : x*v = p + l) :
    (t*x + e)*(t*h) = t*p*d + t*l*d + t*x*f + e*(t*h) := by
  calc
    _ = (t*x)*(d*v+f) + e*(t*h) := by rw [← hv, Nat.add_mul]
    _ = (t*(x*v))*d + t*x*f + e*(t*h) := by rw [Nat.mul_add]; ac_rfl
    _ = _ := by rw [hp, Nat.mul_add, Nat.add_mul]

theorem residualBound {n d t h p l : Nat} (ht : 0 < t) (hd : 2*t ≤ d)
    (hn : n < t*h) (loss : 2*l < h) (split : (n/t)*(t*h/d) = p+l) :
    p/h*d ≤ n ∧ n-p/h*d < 3*d := by
  let x := n/t
  let v := t*h/d
  have hs : 0 < t*h := by omega
  have dp : 0 < d := by omega
  have hp : 0 < h := by omega
  have hx : t*x+n%t = n := Nat.div_add_mod n t
  have hv : t*h = d*v + (t*h)%d := (Nat.div_add_mod _ _).symm
  have he := scaled t h x (n%t) d v ((t*h)%d) p l hv split
  rw [hx] at he
  have a := Nat.mul_lt_mul_of_pos_right (Nat.mod_lt p hp) dp
  have al := Nat.mul_lt_mul_of_pos_left a ht
  have b := Nat.mul_lt_mul_of_pos_right loss dp
  have bl := Nat.mul_lt_mul_of_pos_left b ht
  rw [← Nat.mul_assoc t (2*l) d, Nat.mul_left_comm t 2 l, ← Nat.mul_assoc t h d,Nat.mul_assoc 2 (t*l) d] at bl
  have c := Nat.lt_of_le_of_lt (Nat.mul_le_mul_right ((t*h)%d) (show t*x ≤ t*h by omega))
      (Nat.mul_lt_mul_of_pos_left (Nat.mod_lt _ dp) hs)
  have z := Nat.mul_lt_mul_of_pos_right (show 2*(n%t) < d by have := Nat.mod_lt n ht; omega) hs
  have pe : t*p*d = (p/h*d)*(t*h) + t*(p%h*d) := by
    calc
      _ = t*(h*(p/h)+p%h)*d := by rw [Nat.div_add_mod]
      _ = _ := by rw [Nat.mul_add, Nat.add_mul]; ac_rfl
  rw [Nat.mul_assoc 2 (n%t), Nat.mul_comm d (t*h)] at z
  rw [← Nat.mul_assoc t h d] at al
  change p/h*d ≤ n ∧ n-p/h*d < 3*d
  constructor
  · apply Nat.le_of_mul_le_mul_right _ hs
    omega
  · have upper : n < p/h*d + 3*d := by
      apply Nat.lt_of_mul_lt_mul_right (a := t*h)
      rw [Nat.add_mul, Nat.mul_comm (3*d), Nat.mul_left_comm (t*h) 3]
      omega
    omega


-- Translate the padded reciprocal slice back to an exponent of B.
-- At row i the slice starts at (m-1-i)*b of the padded reciprocal.
theorem offset (w m b i : Nat) (hi : i < m) (hw : b+1 ≤ w) (pad : w ≤ m*b) :
    i*b + ((m-1-i)*b) = (w-b-1) + (m*b+1-w) := by
  have e : (i+(m-1-i)+1)*b = m*b := by
    rw [show i+(m-1-i)+1 = m by omega]
  rw [Nat.add_mul,Nat.add_mul,Nat.one_mul] at e
  omega

-- In a uniform block layout, the maximum padded convolution length
-- and the overlap envelope are monotone in the common capacity.
def digits (w d : Nat) := (64*w+(d-1))/d
def size (m b d : Nat) := digits b d + digits (m*b+1) d - 1
def envelope (m b d : Nat) := m*digits b d * ((2^d-1)^2)

theorem mono (x y d : Nat) (h : x ≤ y) : digits x d ≤ digits y d :=
  Nat.div_le_div_right (by omega)

theorem smallest (w m b d : Nat) (hm : 0 < m) (fits : w ≤ m*b) :
    let a := (w+(m-1))/m
    size m a d ≤ size m b d ∧ envelope m a d ≤ envelope m b d := by
  have e := (best w m b hm).mpr fits
  have s := mono _ _ d e
  have t := mono _ _ d (Nat.add_le_add_right (Nat.mul_le_mul_left m e) 1)
  exact ⟨Nat.sub_le_sub_right (Nat.add_le_add s t) 1,
    Nat.mul_le_mul_right _ (Nat.mul_le_mul_left m s)⟩

-- Minimum under the padded-grid cost model. The real launch and
-- packing charges are measured separately.
theorem waves (f v e : Nat) :
    f+v ≤ ((3+2-1)/2)*f + v + e := by change f+v ≤ 2*f+v+e; omega

theorem threeLanes (f v e : Nat) :
    ((3+3-1)/3)*f + v + e < f+v+v ↔ e < v := by omega

-- With one lane, three forwards and one inverse beat two of each
-- exactly when the extra forward plus overhead costs less than an inverse.
theorem serial (f v e : Nat) : 3*f+v+e < 2*f+2*v ↔ f+e < v := by omega

theorem word : 4*(1004535809-1)^2 < 2^64 ∧
    4*(2^17)*(2^38-1) < 2^64 := by decide

-- Scale of the packed result and cumulative error for any allowed split.
theorem packed (s r u : Nat) (hs : 0<s) :
    s*u/(s*(r*2^64)) = u/(r*2^64) := Nat.mul_div_mul_left _ _ hs

theorem combinedBound (s r u l m n d t : Nat) (hs : 0<s*r)
    (hm : m ≤ 4) (hl : l ≤ m*(s*r)) (ht : 0<t) (hd : 2*t ≤ d)
    (hn : n < t*(s*(r*2^64)))
    (eq : n/t * (t*(s*(r*2^64))/d) = s*u+l) :
    let q := u/(r*2^64)
    q*d ≤ n ∧ n-q*d < 3*d := by
  have h := safeLoss m s r hm hs
  rw [Nat.mul_comm (2^64),Nat.mul_assoc s r] at h
  have loss : 2*l < s*(r*2^64) := by omega
  have ans := residualBound ht hd hn loss eq
  rw [packed s r u (by exact Nat.pos_of_mul_pos_right hs)] at ans
  exact ans
end BlockFusion
