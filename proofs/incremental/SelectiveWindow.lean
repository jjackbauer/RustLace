import Std
set_option autoImplicit false
namespace SelectiveWindow

-- A Lagrange response Q has (X-a) Q = c M. For nonzero c,
-- the interior recurrence has these two implications.
theorem silent (q m : Nat → Prop) (l r : Nat) (lr : l ≤ r)
    (step : ∀ i, q i → (q (i+1) ↔ m (i+1))) :
    (∀ i, l ≤ i → i ≤ r → q i) ↔
      q l ∧ ∀ i, l < i → i ≤ r → m i := by
  constructor
  · intro all
    refine ⟨all l (by omega) lr,?_⟩
    intro i hi hr
    cases i with
    | zero => omega
    | succ i => exact (step i (all i (by omega) (by omega))).mp (all _ (by omega) hr)
  · rintro ⟨base,gap⟩ i hi hr
    induction i with
    | zero => have : l = 0 := by omega
              exact this ▸ base
    | succ i ih =>
      by_cases h : l=i+1
      · exact h ▸ base
      exact (step i (ih (by omega) (by omega))).mpr (gap _ (by omega) hr)

-- Synthetic division in a residue field: if Q_i is zero, then
-- M_{i+1} = -a Q_{i+1} vanishes exactly when Q_{i+1} does.
theorem recurrence {A : Type} (zero : A) (scale : A → A)
    (faithful : ∀ x, scale x = zero ↔ x = zero)
    (q m : Nat → A) (eq : ∀ i, q i = zero → m (i+1) = scale (q (i+1))) :
    ∀ i, q i = zero → (q (i+1) = zero ↔ m (i+1) = zero) := by
  intro i h
  rw [eq i h, faithful]

-- Monic M of degree k gives a nonzero leading coefficient in every
-- normalized response. Every interval ending there needs every column.
theorem endpoint {A : Type} (zero : A) (q : Nat → Nat → A) (k l : Nat)
    (hl : l < k) (top : ∀ j, j < k → q j (k-1) ≠ zero) :
    ∀ j, j < k → ∃ i, l ≤ i ∧ i < k ∧ q j i ≠ zero := by
  intro j hj
  exact ⟨k-1,by omega,by omega,top j hj⟩

-- Carry through an omitted prefix. One coefficient contains at most
-- t digit products, each no greater than (b-1)^2.
theorem carry (b t c x : Nat) (hb : 1 < b)
    (hc : c ≤ t*(b-1)) (hx : x ≤ t*((b-1)*(b-1))) :
    (x+c)/b ≤ t*(b-1) := by
  have e : t*((b-1)*(b-1))+t*(b-1)=t*(b-1)*b := by
    rw [← Nat.mul_assoc, ← Nat.mul_succ, show (b-1).succ=b by omega]
  have h := Nat.div_le_div_right (c:=b) (show x+c ≤ t*(b-1)*b by omega)
  rwa [Nat.mul_div_cancel _ (by omega : 0 < b)] at h

theorem chain (b t : Nat) (hb : 1 < b) (xs : List Nat)
    (h : ∀ x ∈ xs, x ≤ t*((b-1)*(b-1))) (c : Nat) (hc : c ≤ t*(b-1)) :
    xs.foldl (fun a x => (x+a)/b) c ≤ t*(b-1) := by
  induction xs generalizing c with
  | nil => exact hc
  | cons x xs ih =>
    exact ih (fun y hy => h y (List.mem_cons_of_mem _ hy)) _
      (carry _ _ _ _ hb hc (h x (by simp)))

-- Exact criterion for all incoming carries in the closed interval.
theorem certify (v g bound : Nat) (hg : 0 < g) :
    (∀ c, c ≤ bound → (v+c)/g = v/g) ↔ v%g+bound < g := by
  have e := Nat.div_add_mod v g
  constructor
  · intro h
    have z := Nat.div_add_mod (v+bound) g
    rw [h bound (by omega)] at z
    have := Nat.mod_lt (v+bound) hg
    omega
  · intro h c hc
    calc
      _ = (v%g+c+g*(v/g))/g := by congr 1; omega
      _ = v/g := by rw [Nat.add_mul_div_left _ _ hg,Nat.div_eq_of_lt (by omega),Nat.zero_add]

-- Shifted convolution length in base 2^32. w and j count 64-bit limbs.
theorem fits (w j n : Nat) (hw : 2*j < w) :
    (2*w-1 ≤ n ∧ 2*j+4*(w-j)-1 ≤ n) ↔ 4*w-2*j-1 ≤ n := by omega

theorem fuse (l h a b s : Nat) :
    l*b + h*(a+s*b) = (l*b+h*a)+s*(h*b) := by
  rw [Nat.mul_add,Nat.mul_left_comm h s,Nat.add_assoc]

theorem headroom : 131072*(2^32-1) < 2^64 ∧
    131072*((2^32-1)*(2^32-1)) < 998244353*1004535809*469762049 := by decide

-- Use (a-X)Q=M. Scaling a response by a nonzero constant does not
-- affect support. pow i is multiplication by a^i for the selected node.
structure Weights (A : Type) where
  zero : A
  add : A → A → A
  sub : A → A → A
  mulA : A → A
  pow : Nat → A → A
  start : ∀ x, pow 0 x = x
  next : ∀ i x, pow i (mulA x) = pow (i+1) x
  linear : ∀ i x y, pow i (sub x y) = sub (pow i x) (pow i y)
  cancel : ∀ x y, add y (sub x y) = x
  rightZero : ∀ x, sub x zero = x
  faithful : ∀ i x, pow i x = zero ↔ x = zero

variable {A : Type}
def partialSum (w : Weights A) (m : Nat → A) : Nat → A
  | 0 => w.pow 0 (m 0)
  | i+1 => w.add (partialSum w m i) (w.pow (i+1) (m (i+1)))

theorem telescope (w : Weights A) (q m : Nat → A)
    (first : m 0 = w.mulA (q 0))
    (step : ∀ i, m (i+1) = w.sub (w.mulA (q (i+1))) (q i)) (i : Nat) :
    partialSum w m i = w.pow (i+1) (q i) := by
  induction i with
  | zero => rw [partialSum,first,w.next]
  | succ i ih => rw [partialSum,ih,step,w.linear,w.next,w.cancel]

-- The same gap condition works for every selected node.
theorem closedForm (w : Weights A) (q m : Nat → A) (l r : Nat) (hl : l ≤ r)
    (first : m 0 = w.mulA (q 0))
    (step : ∀ i, m (i+1) = w.sub (w.mulA (q (i+1))) (q i)) :
    (∀ i, l ≤ i → i ≤ r → q i = w.zero) ↔
      partialSum w m l = w.zero ∧ ∀ i, l < i → i ≤ r → m i = w.zero := by
  rw [telescope w q m first step,w.faithful]
  have ha (x : A) : w.mulA x = w.zero ↔ x = w.zero := by
    have h := w.next 0 x
    rw [w.start] at h
    rw [h,w.faithful]
  exact silent (fun i => q i = w.zero) (fun i => m i = w.zero) l r hl
    (recurrence w.zero w.mulA ha q m (fun i h => by rw [step,h,w.rightZero]))

-- Independent input coordinates. In the linear setting each read
-- corresponds to a response vector, and zero outside the interval
-- is irrelevant. A single nonzero response forces a read.
theorem necessary {X Y : Type} (read : X → Nat → A) (answer : X → Y)
    (S : Nat → Prop) (j : Nat)
    (sufficient : ∀ x y, (∀ i, S i → read x i = read y i) → answer x = answer y)
    (x y : X) (changed : answer x ≠ answer y)
    (same : ∀ i, i ≠ j → read x i = read y i) : S j := by
  apply Classical.byContradiction
  intro missing
  exact changed (sufficient x y (fun i hi => same i (fun e => missing (e ▸ hi))))

-- A binary split produces disjoint possible degrees in the two
-- branches. This is the support step for (X^b-u) times a lower block.
theorem distinct (b i j : Nat) (hi : i < b) : i ≠ b+j := by omega

theorem layout (w j : Nat) (h : 2*j < w) (hj : 0 < j) :
    let start := 2*(w-j)-2
    let stop := 4*w-2*j-1
    2*j ≤ start ∧ start+1 < 2*w-1 ∧ stop-start = 2*w+1 ∧
    stop-2*j = 4*(w-j)-1 ∧ 2*w-1 ≤ stop := by
  dsimp
  omega

-- A finite linear decoder. Its columns may include any nonzero
-- per-node normalization. Only the following elementary laws are used.
structure Linear (A : Type) where
  zero : A
  one : A
  add : A → A → A
  mul : A → A → A
  addLeft : ∀ x, add zero x = x
  addRight : ∀ x, add x zero = x
  timesZero : ∀ x, mul x zero = zero
  zeroTimes : ∀ x, mul zero x = zero
  timesOne : ∀ x, mul x one = x

def dot (f : Linear A) (q x : Nat → A) : Nat → A
  | 0 => f.zero
  | n+1 => f.add (dot f q x n) (f.mul (q n) (x n))

theorem unit (f : Linear A) (q : Nat → A) (j n : Nat) :
    dot f q (fun i => if i=j then f.one else f.zero) n =
      if j<n then q j else f.zero := by
  induction n with
  | zero => simp [dot]
  | succ n ih =>
    rw [dot,ih]
    by_cases e : n=j
    · subst j; simp [f.timesOne,f.addLeft]
    · rw [if_neg e,f.timesZero,f.addRight]
      simp only [show j<n+1 ↔ j<n by omega]

theorem zeroResponse (f : Linear A) (q : Nat → A) (n : Nat) :
    dot f q (fun _ => f.zero) n = f.zero := by
  induction n with
  | zero => rfl
  | succ n ih => rw [dot,ih,f.timesZero,f.addRight]

-- Exact minimum set over all sample vectors for any interval [l,r].
theorem minimum (f : Linear A) (q : Nat → Nat → A) (k l r : Nat) (S : Nat → Prop) :
    (∀ x y : Nat → A, (∀ j, S j → x j = y j) →
      ∀ i, l ≤ i → i ≤ r → dot f (q i) x k = dot f (q i) y k) ↔
    (∀ j, j<k → (∃ i, l ≤ i ∧ i ≤ r ∧ q i j ≠ f.zero) → S j) := by
  constructor
  · rintro h j hj ⟨i,hi,hr,diff⟩
    apply Classical.byContradiction
    intro missing
    have e := h (fun t => if t=j then f.one else f.zero) (fun _ => f.zero)
      (fun t ht => if_neg (show t ≠ j from fun eq => missing (eq ▸ ht))) i hi hr
    rw [unit,if_pos hj,zeroResponse] at e
    exact diff e
  · intro h x y same i hi hr
    suffices ∀ n, n ≤ k → dot f (q i) x n = dot f (q i) y n from this k (by omega)
    intro n
    induction n with
    | zero => intro; rfl
    | succ n ih =>
      intro hn
      rw [dot,dot,ih (by omega)]
      by_cases e : q i n = f.zero
      · rw [e,f.zeroTimes,f.zeroTimes]
      · rw [same n (h n (by omega) ⟨i,hi,hr,e⟩)]
end SelectiveWindow
