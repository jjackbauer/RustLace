import Std
set_option autoImplicit false
namespace Truncated

-- A column in a decimation-in-frequency split. All operations here
-- are in the residue domain, with the indicated inverse laws.
structure Ops (A : Type) where
  plus : A → A → A
  sub : A → A → A
  twist : A → A
  untwist : A → A
  half : A → A
  inv : ∀ a, untwist (twist a) = a
  cancel : ∀ a b, sub (plus a b) b = a
  left : ∀ a b, half (plus (plus a b) (sub a b)) = a
  right : ∀ a b, half (sub (plus a b) (sub a b)) = b

variable {A : Type}
def butterfly (o : Ops A) (a b : A) := (o.plus a b, o.twist (o.sub a b))

-- If the second time value is known, only the sum is required.
theorem low (o : Ops A) (a b : A) :
    o.sub (butterfly o a b).1 b = a := o.cancel a b

-- Recover the missing right child's time tail before recursing.
theorem tail (o : Ops A) (a b : A) :
    o.twist (o.sub (o.sub (butterfly o a b).1 b) b) =
      (butterfly o a b).2 := by rw [low]; rfl

def merge (o : Ops A) (s t : A) :=
  (o.half (o.plus s (o.untwist t)),o.half (o.sub s (o.untwist t)))

theorem both (o : Ops A) (a b : A) :
    merge o (butterfly o a b).1 (butterfly o a b).2 = (a,b) := by
  simp [merge,butterfly,o.inv,o.left,o.right]

-- Mixed vectors store Fourier data before k and known time values after k.
def mix (k : Nat) (f x : Nat → A) (i : Nat) := if i < k then f i else x i

theorem split (k h : Nat) (f x : Nat → A) (i : Nat) (hi : i < h) :
    mix k f x i = mix (min k h) f x i ∧
    mix k f x (h+i) = mix (k-h) (fun j => f (h+j)) (fun j => x (h+j)) i := by
  simp only [mix, show i < min k h ↔ i < k by omega,
    show h+i < k ↔ i < k-h by omega]
  exact ⟨trivial,trivial⟩

-- A right child needs no input from its sibling in the forward direction.
-- After the left inverse, exactly the missing time positions are supplied.
theorem rightInput (o : Ops A) (a b f : Nat → A) (r i : Nat) :
    let s := (butterfly o (a i) (b i)).1
    (if i < r then f i else o.twist (o.sub (o.sub s (b i)) (b i))) =
      mix r f (fun j => (butterfly o (a j) (b j)).2) i := by
  simp only [mix,tail]

theorem budget (k h : Nat) (hk : k ≤ 2*h) :
    min k h + (k-h) = k ∧ k-h ≤ h ∧ (k-h = 0 ↔ k ≤ h) := by omega

theorem ordinary (x y i j : Nat) (hi : i < x) (hj : j < y) :
    i+j < x+y-1 := by omega

-- An injective encoding of all k free residues needs at least k
-- residue slots. The caller supplies the cardinality inequality.
theorem lowerBound (p k r : Nat) (hp : 1 < p) (capacity : p^k ≤ p^r) : k ≤ r := by
  exact (Nat.pow_le_pow_iff_right hp).mp capacity

-- Every individual measurement is necessary for full reconstruction
-- when the k outputs can vary independently at a fixed tail.
theorem essential {X : Type} (measure : X → Nat → A) (k j : Nat) (hj : j < k)
    (onto : ∀ f : Nat → A, ∃ x, ∀ i, i < k → measure x i = f i)
    (a b : A) (hne : a ≠ b) :
    ∃ x y, x ≠ y ∧ ∀ i, i < k → i ≠ j → measure x i = measure y i := by
  obtain ⟨x,hx⟩ := onto (fun _ => a)
  obtain ⟨y,hy⟩ := onto (fun i => if i = j then b else a)
  refine ⟨x,y,?_,?_⟩
  · intro e
    subst y
    have h := hy j hj
    simp [hx j hj,hne] at h
  · intro i hi ne
    simp [hx i hi,hy i hi,ne]

-- Canonical division by two for odd moduli.
theorem halve (x p : Nat) (odd : p%2 = 1) (hx : x < p) :
    let t := (2*x)%p
    (if t%2 = 0 then t/2 else (t+p)/2) = x := by
  by_cases h : 2*x < p
  · rw [Nat.mod_eq_of_lt h]; dsimp; split <;> omega
  · have e : (2*x)%p = 2*x-p := by
      rw [Nat.mod_eq_sub_mod (by omega),Nat.mod_eq_of_lt (by omega)]
    rw [e]; dsimp; split <;> omega

theorem lazyRange (a b p : Nat) (ha : a < 2*p) (hb : b < 2*p) :
    (if a+b < 2*p then a+b else a+b-2*p) < 2*p ∧
    b ≤ a+2*p ∧ a+2*p-b < 4*p := by split <;> omega

-- A reference circuit indexed by depth and column. Independent of any
-- particular prime, provided the butterfly laws above hold.
abbrev Vec (A : Type) := Nat → A
abbrev Grid (A : Type) := Nat → Nat → Ops A

def sums (g : Grid A) (d : Nat) (x : Vec A) : Vec A :=
  fun i => (butterfly (g d i) (x i) (x (2^d+i))).1
def diffs (g : Grid A) (d : Nat) (x : Vec A) : Vec A :=
  fun i => (butterfly (g d i) (x i) (x (2^d+i))).2

def spectrum (g : Grid A) : Nat → Vec A → Vec A
  | 0,x => x
  | d+1,x => fun i => if i < 2^d then spectrum g d (sums g d x) i
    else spectrum g d (diffs g d x) (i-2^d)

-- f is available below k, t at and above k. Only outputs below k
-- are specified. No assumption on the values in unavailable positions.
def solve (g : Grid A) : Nat → Nat → Vec A → Vec A → Vec A
  | 0,_,f,_ => f
  | d+1,k,f,t =>
    let h := 2^d
    let l := solve g d (min k h) f (sums g d t)
    let r := solve g d (k-h) (fun j => f (h+j)) (fun j =>
      let o := g d j
      let b := t (h+j)
      o.twist (o.sub (o.sub (l j) b) b))
    fun i =>
      if i < h then
        if h+i < k then (merge (g d i) (l i) (r i)).1
        else (g d i).sub (l i) (t (h+i))
      else (merge (g d (i-h)) (l (i-h)) (r (i-h))).2

theorem reconstruct (g : Grid A) (d k : Nat) (x f t : Vec A)
    (hk : k ≤ 2^d)
    (hf : ∀ i, i < k → f i = spectrum g d x i)
    (ht : ∀ i, k ≤ i → i < 2^d → t i = x i) :
    ∀ i, i < k → solve g d k f t i = x i := by
  induction d generalizing k x f t with
  | zero => exact hf
  | succ d ih =>
    rw [Nat.pow_succ] at hk ht
    let h := 2^d
    let l := solve g d (min k h) f (sums g d t)
    let rt := fun j =>
      let o := g d j
      let b := t (h+j)
      o.twist (o.sub (o.sub (l j) b) b)
    let r := solve g d (k-h) (fun j => f (h+j)) rt
    have hl : ∀ i, i < min k h → l i = sums g d x i := by
      apply ih (min k h) (sums g d x) f (sums g d t) (Nat.min_le_right _ _)
      · intro i hi
        rw [hf i (by omega),spectrum]; dsimp only; rw [if_pos (by omega)]
      · intro i hi hi'
        unfold sums
        rw [ht i (by omega) (by omega),ht (2^d+i) (by omega) (by omega)]
    have hr : ∀ i, i < k-h → r i = diffs g d x i := by
      by_cases e : k ≤ h
      · intro i hi; omega
      apply ih (k-h) (diffs g d x) (fun j => f (h+j)) rt (by omega)
      · intro i hi
        rw [hf (h+i) (by omega),spectrum]; dsimp only; rw [if_neg (by omega),
          show h+i-2^d=i by omega]
      · intro i hi hi'
        dsimp only [rt]
        rw [hl i (by omega),ht (h+i) (by omega) (by omega)]
        exact tail _ _ _
    intro i hi
    rw [solve]
    change (if i<h then (if h+i<k then (merge (g d i) (l i) (r i)).1
      else (g d i).sub (l i) (t (h+i))) else
      (merge (g d (i-h)) (l (i-h)) (r (i-h))).2) = x i
    split
    · split
      · rw [hl i (by omega),hr i (by omega)]
        unfold sums diffs
        rw [both]
      · rw [hl i (by omega),ht (h+i) (by omega) (by omega)]
        exact low _ _ _
    · rw [hl (i-h) (by omega),hr (i-h) (by omega)]
      unfold sums diffs
      rw [both,show 2^d+(i-h)=i by omega]

-- For a fixed known suffix, D can be the projection of solve to any
-- coefficient interval. A slot matters exactly if changing it alone
-- can alter that projection. This characterizes the least read set
-- among the chosen k coordinates, for independently variable inputs.
variable {B : Type}
def matters (D : Vec A → B) (j : Nat) :=
  ∃ x y, (∀ i, i ≠ j → x i = y i) ∧ D x ≠ D y

def enough (D : Vec A → B) (S : Nat → Prop) :=
  ∀ x y, (∀ i, S i → x i = y i) → D x = D y

theorem minimum (D : Vec A → B) (k : Nat)
    (locality : enough D (fun i => i < k)) (S : Nat → Prop) :
    enough D S ↔ ∀ j, j < k → matters D j → S j := by
  constructor
  · intro sufficient j _ witness
    obtain ⟨x,y,agree,diff⟩ := witness
    apply Classical.byContradiction
    intro missing
    apply diff
    apply sufficient
    intro i h
    exact agree i (fun e => missing (e ▸ h))
  · intro contains x y agree
    let z := fun n i => if i < n then y i else x i
    have chain : ∀ n, n ≤ k → D x = D (z n) := by
      intro n
      induction n with
      | zero => intro; simp [z]
      | succ n ih =>
        intro hn
        apply (ih (by omega)).trans
        apply Classical.byContradiction
        intro diff
        have same : ∀ i, i ≠ n → z n i = z (n+1) i := by
          intro i ne
          simp only [z,show i<n+1 ↔ i<n by omega]
        have eq := agree n (contains n (by omega) ⟨_,_,same,diff⟩)
        apply diff
        apply congrArg D
        funext i
        by_cases e : i=n
        · subst i; simp [z,eq]
        · exact same i e
    apply (chain k (Nat.le_refl _)).trans
    apply locality
    intro i hi
    simp [z,hi]

-- First-half coefficients whose partners lie in the known suffix
-- already follow from the left child, with no right frequencies.
theorem middle (g : Grid A) (d k i : Nat) (x f t : Vec A)
    (hk : 2^d ≤ k) (hi : i < 2^d) (ht : k ≤ 2^d+i)
    (hf : ∀ j, j < min k (2^d) → f j = spectrum g (d+1) x j)
    (known : ∀ j, k ≤ j → t j = x j) :
    (g d i).sub (solve g d (2^d) f t i) (t (2^d+i)) = x i := by
  have hs : ∀ j, j < 2^d → f j = spectrum g d (sums g d x) j := by
    intro j hj
    rw [hf j (by rw [Nat.min_eq_right hk]; exact hj),spectrum]
    simp [hj]
  have H := reconstruct g d (2^d) (sums g d x) f t (Nat.le_refl _) hs
    (fun j a b => by omega) i hi
  rw [H,known _ ht]
  exact low _ _ _

-- For a linear interval decoder, slot j changes the interval iff its
-- response column is nonzero. 'blind' is the zero-column case and
-- 'probe' is the unit-vector witness. No enumeration of pairs is needed.
def unitVec (zero one : A) (j : Nat) : Vec A :=
  fun i => if i = j then one else zero

theorem columnTest (D : Vec A → B) (zero one : A) (j : Nat)
    (blind : D (unitVec zero one j) = D (fun _ => zero) →
      ∀ x y, (∀ i, i ≠ j → x i = y i) → D x = D y) :
    matters D j ↔ D (unitVec zero one j) ≠ D (fun _ => zero) := by
  constructor
  · rintro ⟨x,y,h,ne⟩ eq
    exact ne (blind eq x y h)
  · intro h
    refine ⟨unitVec zero one j,fun _ => zero,?_,h⟩
    intro i hi
    simp [unitVec,hi]

theorem pointwise (p a b : Nat) (hp : p ≤ 1004535809)
    (ha : a < 4*p) (hb : b < 4*p) : a*b < 2^64 := by
  have h := Nat.mul_le_mul (show a ≤ 4*1004535809 by omega)
    (show b ≤ 4*1004535809 by omega)
  omega

theorem uniquePrefix (g : Grid A) (d k : Nat) (x y : Vec A)
    (hk : k ≤ 2^d)
    (hf : ∀ i, i < k → spectrum g d x i = spectrum g d y i)
    (ht : ∀ i, k ≤ i → i < 2^d → x i = y i) :
    ∀ i, i < 2^d → x i = y i := by
  intro i hi
  by_cases h : i < k
  · have left := reconstruct g d k x (spectrum g d x) x hk
      (fun _ _ => rfl) (fun _ _ _ => rfl) i h
    exact left.symm.trans (reconstruct g d k y (spectrum g d x) x hk hf ht i h)
  · exact ht i (by omega) hi
end Truncated
