import Std
set_option autoImplicit false
namespace Foundations

-- Each pair denotes an occurrence. Equal values and repeated edges are allowed.
def total : List Rat → Rat
  | [] => 0
  | x :: xs => x + total xs

theorem perm {xs ys : List Rat} (p : xs.Perm ys) : total xs = total ys := by
  induction p with
  | nil => rfl
  | cons _ _ ih => simp [total, ih]
  | swap x y l => simp only [total]; grind
  | trans _ _ ih jh => exact ih.trans jh

def patch (s : Rat) : List (Rat × Rat) → Rat
  | [] => s
  | (a,b) :: ps => patch (s - a + b) ps

theorem sparse (ps : List (Rat × Rat)) (kept : List Rat) :
    patch (total (ps.map Prod.fst ++ kept)) ps = total (ps.map Prod.snd ++ kept) := by
  induction ps generalizing kept with
  | nil => rfl
  | cons pair ps ih =>
    obtain ⟨a,b⟩ := pair
    have move (l : List Rat) : total (l ++ b :: kept) = b + total (l ++ kept) := by
      induction l with
      | nil => rfl
      | cons x xs h => simp only [List.cons_append, total, h]; grind
    simp only [List.map_cons, List.cons_append, total, patch]
    rw [show a + total (ps.map Prod.fst ++ kept) - a + b =
        total (ps.map Prod.fst ++ b :: kept) by rw [move]; grind, ih, move]

theorem reverseEdges (old fresh kept : List Rat) (ps : List (Rat × Rat))
    (p : old.Perm (ps.map Prod.fst ++ kept)) (q : fresh.Perm (ps.map Prod.snd ++ kept)) :
    patch (total old) ps = total fresh := by rw [perm p, perm q, sparse]

theorem fewerReads (n k : Nat) (h : 2*k < n-1) : k+k < n ∧ 2*k < n-1 := by omega

-- Integer closure permits direct construction with positive denominator one.
theorem integers (a b : Int) :
    (a : Rat) + (b : Rat) = ((a+b : Int) : Rat) ∧
    (a : Rat) - (b : Rat) = ((a-b : Int) : Rat) ∧
    (a : Rat) * (b : Rat) = ((a*b : Int) : Rat) ∧
    ((a+b : Int) : Rat).den = 1 ∧ ((a-b : Int) : Rat).den = 1 ∧
    ((a*b : Int) : Rat).den = 1 := by simp only [Rat.den_intCast]; simp

-- A translation by an integer preserves even the exact common divisor.
theorem translate (a b k : Int) : Int.gcd (a+k*b) b = Int.gcd a b :=
  Int.gcd_add_mul_right_left b a k

-- An internal node is rebuilt iff at least one child was touched.
inductive Tree where
  | leaf (old fresh : Rat)
  | fork (left right : Tree)

def eval (new : Bool) : Tree → Rat
  | .leaf a b => if new then b else a
  | .fork l r => eval new l * eval new r

def dirty : Tree → Bool
  | .leaf a b => a != b
  | .fork l r => dirty l || dirty r

def refresh : Tree → Rat
  | .leaf _ b => b
  | .fork l r => if dirty l || dirty r then refresh l * refresh r
                 else eval false l * eval false r

theorem clean (t : Tree) (h : dirty t = false) : eval false t = eval true t := by
  induction t with
  | leaf a b => simpa [eval] using (show a = b by simpa [dirty] using h)
  | fork l r hl hr =>
    simp [dirty] at h
    simp [eval, hl h.1, hr h.2]

theorem tree (t : Tree) : refresh t = eval true t := by
  induction t with
  | leaf => rfl
  | fork l r hl hr =>
    simp only [refresh, eval, hl, hr]
    split
    · rfl
    · rename_i h
      simp at h
      rw [clean l h.1, clean r h.2]

-- At each level charge at most one ancestor per changed leaf.
def charge (k : Nat) : Nat → Nat
  | 0 => 0
  | h+1 => min k (2^h) + charge k h

theorem levelBound (k h : Nat) : charge k h ≤ k*h := by
  induction h with
  | zero => simp [charge]
  | succ h ih => rw [charge, Nat.mul_succ]; omega

-- Three factors, additive width estimate. Cross terms alone cannot
-- distinguish the orders. Writing the intermediate breaks the tie.
theorem order (a b c : Nat) :
    a*b+(a+b)*c+(a+b) ≤ b*c+a*(b+c)+(b+c) ↔ a ≤ c := by
  rw [Nat.add_mul, Nat.mul_add]; omega

-- Favor a stored value only when enough future hits repay the build.
theorem reuse (build hits lookup compute : Nat) :
    build + hits*lookup < hits*compute ↔ build < hits*(compute-lookup) := by
  rw [Nat.mul_sub]; omega

-- Periodic resampling bounds wasted work per mistake when excess cost is capped.
def excess : List Nat → Nat
  | [] => 0
  | x :: xs => x + excess xs

theorem regret (xs : List Nat) (cap m : Nat)
    (lim : xs.length ≤ 7*m) (bounded : ∀ x ∈ xs, x ≤ cap) :
    excess xs ≤ 7*m*cap := by
  suffices excess xs ≤ xs.length*cap from Nat.le_trans this (Nat.mul_le_mul_right cap lim)
  clear lim
  induction xs with
  | nil => simp [excess]
  | cons x xs ih =>
    simp at bounded
    rw [excess, List.length_cons, Nat.succ_mul]
    have := ih bounded.2
    omega

-- A row stores f(t), Δf(t), ..., Δ^d f(t). Its last entry must be constant.
def diff (f : Nat → Rat) : Nat → Rat := fun i => f (i+1) - f i
def row (f : Nat → Rat) (i : Nat) : Nat → List Rat
  | 0 => [f i]
  | d+1 => f i :: row (diff f) i d

def stable (f : Nat → Rat) : Nat → Prop
  | 0 => ∀ i, f (i+1) = f i
  | d+1 => stable (diff f) d

def advance : List Rat → List Rat
  | a :: b :: rest => (a+b) :: advance (b :: rest)
  | xs => xs

theorem headRow (f : Nat → Rat) (i d : Nat) :
    ∃ tail, row f i d = f i :: tail := by cases d <;> simp [row]

theorem step (f : Nat → Rat) (d i : Nat) (h : stable f d) :
    advance (row f i d) = row f (i+1) d := by
  induction d generalizing f with
  | zero => simp [row, advance, show f (i+1) = f i from h i]
  | succ d ih =>
    have eq := ih (diff f) h
    obtain ⟨tail, ht⟩ := headRow (diff f) i d
    simp only [row]
    rw [ht, advance, ← ht, eq]
    congr 1
    simp [diff]; grind

def quartic (x : Rat) := 3*x^4 + 2*x^3 + 7*x + 1

theorem quarticGrid (a h : Rat) : stable (fun i => quartic (a+i*h)) 4 := by
  simp only [stable, diff, quartic]
  intro i
  simp
  grind

-- Invariance for any function of a linear form, including nonlinear consumers.
theorem invariant (f : Rat → Rat) (x y dx dy a b : Rat) (h : a*dx+b*dy = 0) :
    f (a*(x+dx)+b*(y+dy)) = f (a*x+b*y) := by
  congr 1
  grind

-- b is the positive denominator, u the scaled argument. No division needed.
theorem scaledQuartic (x u b : Rat) (h : x*b = u) :
    quartic x*b^4 = 3*u^4 + 2*u^3*b + 7*u*b^3 + b^4 := by
  subst u
  unfold quartic
  grind

theorem scaleDiff (f : Nat → Rat) (c : Rat) (i : Nat) :
    diff (fun n => f n * c) i = diff f i * c := by unfold diff; grind

-- Split levels at the smallest p with k ≤ 2^p. The first p levels
-- together have fewer than 2k nodes, later levels cost at most k each.
theorem geometric (k p : Nat) : charge k p + 1 ≤ 2^p := by
  induction p with
  | zero => simp [charge]
  | succ p ih => rw [charge, Nat.pow_succ]; omega

theorem splitBound (k p rest : Nat) (cut : 2^p ≤ 2*k) :
    charge k (p+rest) < 2*k + rest*k := by
  induction rest with
  | zero => have := geometric k p; simp; omega
  | succ r ih =>
    rw [← Nat.add_assoc, charge, Nat.succ_mul r k]
    have := Nat.min_le_left k (2^(p+r))
    omega

-- Repeated steps agree at every sample, including a zero or negative stride.
def run (xs : List Rat) : Nat → List Rat
  | 0 => xs
  | n+1 => advance (run xs n)

theorem samples (f : Nat → Rat) (d n : Nat) (h : stable f d) :
    run (row f 0 d) n = row f n d := by
  induction n with
  | zero => rfl
  | succ n ih => rw [run, ih, step f d n h]

-- Fixed independent reuse decisions, no capacity constraint or shared build costs.
def best : List (Nat × Nat) → Nat
  | [] => 0
  | (a,b) :: xs => min a b + best xs

def bill : List (Nat × Nat) → List Bool → Nat
  | [], _ => 0
  | (a,b) :: xs, flags =>
    (if flags.headD false then a else b) + bill xs flags.tail

theorem optimal (xs : List (Nat × Nat)) (flags : List Bool) :
    best xs ≤ bill xs flags := by
  induction xs generalizing flags with
  | nil => simp [best, bill]
  | cons x xs ih =>
    obtain ⟨a,b⟩ := x
    rw [best,bill]
    have := ih flags.tail
    split <;> omega
end Foundations
