import Std
set_option autoImplicit false
namespace Pruned

def rev : Nat → Nat → Nat
  | 0, _ => 0
  | d+1, i => (i%2)*2^d + rev d (i/2)

theorem bound (d i : Nat) : rev d i < 2^d := by
  induction d generalizing i with
  | zero => simp [rev]
  | succ d ih =>
    have := ih (i/2)
    rw [rev, Nat.pow_succ]
    have h : i%2 = 0 ∨ i%2 = 1 := by omega
    rcases h with h|h <;> rw [h] <;> simp <;> omega

-- Four consecutive destinations read one column in quarter order 0,2,1,3.
theorem column (d i : Nat) :
    rev (d+2) (4*i) = rev d i ∧
    rev (d+2) (4*i+1) = 2*2^d + rev d i ∧
    rev (d+2) (4*i+2) = 2^d + rev d i ∧
    rev (d+2) (4*i+3) = 3*2^d + rev d i := by
  have step (j : Nat) (k : Nat) :
      rev (k+1) (2*j) = rev k j ∧ rev (k+1) (2*j+1) = 2^k + rev k j := by
    simp [rev, Nat.mul_add_div]
  rw [show 4*i = 2*(2*i) by omega, (step _ _).1,(step _ _).2,
    show 2*(2*i)+2=2*(2*i+1) by omega, show 2*(2*i)+3=2*(2*i+1)+1 by omega,
    (step _ _).1,(step _ _).2,(step _ _).1,(step _ _).2,Nat.pow_succ]
  omega

def pad (x : Nat → Nat) (m i : Nat) := if i < m then x i else 0

theorem zeros (x : Nat → Nat) (m q j : Nat) (h : m ≤ 2*q) :
    pad x m (2*q+j) = 0 ∧ pad x m (3*q+j) = 0 := by
  simp [pad, show ¬ 2*q+j<m by omega, show ¬ 3*q+j<m by omega]

-- Canonical residues of two consecutive radix-two stages.
def pair (p a b : Nat) := ((a+b)%p,(a+p-b)%p)
def four (p w a c b d : Nat) :=
  let u := pair p a c
  let v := pair p b d
  (pair p u.1 v.1, pair p u.2 ((v.2*w)%p))

theorem half (p w a b : Nat) (ha : a<p) (hb : b<p) :
    four p w a 0 b 0 = (pair p a b, pair p a ((b*w)%p)) := by
  simp [four,pair,Nat.add_mod_right,Nat.mod_eq_of_lt ha,Nat.mod_eq_of_lt hb]

theorem quarter (p w a : Nat) (ha : a<p) :
    four p w a 0 0 0 = ((a,a),(a,a)) := by
  rw [half _ _ _ _ ha (by omega)]
  simp [pair,Nat.add_mod_right,Nat.mod_eq_of_lt ha]

theorem lazyBound (p a b : Nat) (ha : a<p) (hb : b<p) :
    a+b < 2*p ∧ b ≤ a+p ∧ a+p-b < 2*p := by omega

-- Workers own disjoint four-word output blocks.
theorem disjoint (i j r s : Nat) (h : i<j) (hr : r<4) :
    4*i+r < 4*j+s := by omega

-- All low outputs and exactly the requested high prefix are needed.
theorem keepPrefix (h k i : Nat) (hk : h ≤ k) (hi : i<h) :
    i<k ∧ (h+i<k ↔ i<k-h) := by omega

theorem support (a b i j : Nat) (hi : i<a) (hj : j<b) :
    i+j < a+b-1 := by omega

theorem savings (q m : Nat) (h : m ≤ 2*q) :
    (m-q) ≤ q ∧ 3*q ≤ 4*q-(m-q) := by omega

-- Fuse the first two dense stages after bit reversal, including the
-- zero extension. The pairs list indices (0,2) and (1,3), respectively.
def dense (x : Nat → Nat) (m p w d i : Nat) :=
  let readAt := fun k => pad x m (rev (d+2) (4*i+k))
  four p w (readAt 0) (readAt 1) (readAt 2) (readAt 3)

def seed (x : Nat → Nat) (m p w d i : Nat) :=
  let j := rev d i
  let a := pad x m j
  let b := pad x m (2^d+j)
  if 2^d+j < m then (pair p a b, pair p a ((b*w)%p))
  else ((a,a),(a,a))

theorem equivalent (x : Nat → Nat) (m p w d i : Nat)
    (h : m ≤ 2*2^d) (hx : ∀ j, x j < p) :
    dense x m p w d i = seed x m p w d i := by
  obtain ⟨h0,h1,h2,h3⟩ := column d i
  obtain ⟨z2,z3⟩ := zeros x m (2^d) (rev d i) h
  have small (j : Nat) : pad x m j < p := by
    unfold pad
    split
    · exact hx j
    · have := hx 0
      omega
  dsimp only [dense,seed,Nat.add_zero]
  rw [h0,h1,h2,h3,z2,z3]
  split
  · exact half _ _ _ _ (small _) (small _)
  · next hmiss =>
      rw [show pad x m (2^d+rev d i) = 0 by simp [pad,hmiss]]
      exact quarter _ _ _ (small _)

-- Splitting an output interval at any block boundary gives exactly
-- the same sequence, without overlaps or missing blocks.
theorem splitWork {A : Type} (f : Nat → A) (a b : Nat) :
    (List.range (a+b)).map f =
      (List.range a).map f ++ (List.range b).map (fun j => f (a+j)) := by
  induction b with
  | zero => simp
  | succ b ih =>
    rw [Nat.add_succ,List.range_succ, List.map_append,ih,List.range_succ (n := b)]
    simp

-- The final inverse writes all low lanes and a high prefix. Scaling
-- before or after discarding the unused suffix agrees.
theorem scaledPrefix (lo hi : List Nat) (k : Nat) (scale : Nat → Nat)
    (h : lo.length ≤ k) :
    ((lo ++ hi).map scale).take k =
      lo.map scale ++ (hi.take (k-lo.length)).map scale := by
  rw [← List.map_take,List.take_append, List.take_of_length_le h, List.map_append]
end Pruned
