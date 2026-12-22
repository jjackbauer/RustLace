import Std
set_option autoImplicit false
namespace LazyButterfly

-- The multiplier is canonical. The other operand can be much wider.
def largest : Nat := 1004535809
theorem primes : 998244353 ≤ largest ∧ 469762049 ≤ largest ∧ largest < 2^30 := by decide

theorem productFits (p b w : Nat) (hp : p ≤ largest)
    (hb : b < 18*p) (hw : w < p) : b*w < 2^64 := by
  have h := Nat.mul_le_mul (Nat.le_trans (Nat.le_of_lt hb) (Nat.mul_le_mul_left 18 hp))
    (Nat.le_trans (Nat.le_of_lt hw) hp)
  exact Nat.lt_of_le_of_lt h (by decide)

-- A counterexample to certifying 19p on the interval information alone.
theorem nextFails : (19*largest-1)*(largest-1) ≥ 2^64 := by decide

theorem grow (p k a r : Nat) (ha : a < k*p) (hr : r < p) :
    r ≤ a+p ∧ a+r < (k+1)*p ∧ a+p-r < (k+1)*p := by
  rw [Nat.add_mul, Nat.one_mul]
  omega

theorem noWrap (p a r : Nat) (hp : p ≤ largest)
    (ha : a < 18*p) (hr : r < p) : a+p < 2^64 ∧ a+r < 2^64 := by
  unfold largest at hp
  omega

theorem productResidue (b w p : Nat) : b*w%p = (b%p)*w%p := by
  rw [Nat.mod_mul_mod]

theorem sumResidue (a r p : Nat) : (a+r)%p = (a%p+r)%p := by
  rw [Nat.mod_add_mod]

theorem diffResidue (a r p : Nat) (hr : r < p) :
    (a+p-r)%p = (if a%p ≥ r then a%p-r else a%p+p-r) := by
  have hp : 0 < p := by omega
  have h := Nat.mod_lt a hp
  rw [show a+p-r=a+(p-r) by omega, ← Nat.mod_add_mod]
  split
  · rw [show a%p+(p-r) = a%p-r+p by omega, Nat.add_mod_right,
        Nat.mod_eq_of_lt (by omega)]
  · rw [Nat.mod_eq_of_lt (by omega)]
    omega

-- Reachable representatives after d unreduced stages.
inductive Reach (p : Nat) : Nat → Nat → Prop where
  | start {a} : a < p → Reach p 0 a
  | plus {d a r} : Reach p d a → r < p → Reach p (d+1) (a+r)
  | minus {d a r} : Reach p d a → r < p → Reach p (d+1) (a+p-r)

theorem bound {p d a : Nat} (h : Reach p d a) : a < (d+1)*p := by
  induction h with
  | start h => simpa using h
  | plus _ hr ih => exact (grow _ _ _ _ ih hr).2.1
  | minus _ hr ih => exact (grow _ _ _ _ ih hr).2.2

theorem window {p d a : Nat} (h : Reach p d a) (hd : d ≤ 17) :
    a < 18*p := Nat.lt_of_lt_of_le (bound h) (Nat.mul_le_mul_right p (by omega))

theorem restart {p : Nat} (hp : 0 < p) (a : Nat) : Reach p 0 (a%p) :=
  .start (Nat.mod_lt _ hp)

def twist (p w : Nat) : Nat → Nat
  | 0 => 1
  | i+1 => twist p w i * w % p

theorem powers (p w i : Nat) (hp : 1 < p) : twist p w i = w^i % p := by
  induction i with
  | zero => simp [twist, Nat.mod_eq_of_lt hp]
  | succ i ih => rw [twist, ih, Nat.mod_mul_mod, Nat.pow_succ]

-- Whole butterfly, with the same canonical outputs as the eager version.
theorem butterfly (p a b w : Nat) (hp : 0 < p) :
    let r := b*w%p
    let s := (b%p)*w%p
    ((a+r)%p,(a+p-r)%p) =
      ((a%p+s)%p, if a%p ≥ s then a%p-s else a%p+p-s) := by
  dsimp
  rw [sumResidue, diffResidue _ _ _ (Nat.mod_lt _ hp), productResidue b w p]

theorem cachedWord (p w i : Nat) (hp : 1 < p) (h : p ≤ largest) :
    twist p w i < 2^32 := by
  rw [powers p w i hp]
  exact Nat.lt_trans (Nat.mod_lt _ (by omega)) (Nat.lt_of_le_of_lt h (by decide))

-- Cache payload, ignoring vector and synchronization metadata.
def words : Nat → Nat
  | 0 => 0
  | n+1 => words n + 2^n

theorem geometric (n : Nat) : words n + 1 = 2^n := by
  induction n with
  | zero => rfl
  | succ n ih => rw [words, Nat.pow_succ]; omega

theorem memory : 6*4*words 18 < 6*1024*1024 := by
  have h := geometric 18
  omega

-- For the impulse (p-1,0,...), every right subtree is zero modulo p.
-- The last frequency takes the minus output at each stage, adding p.
def path (p : Nat) : Nat → Nat
  | 0 => p-1
  | d+1 => path p d + p

theorem pathValue (p d : Nat) (hp : 0 < p) :
    path p d = (d+1)*p-1 ∧ Reach p d (path p d) := by
  induction d with
  | zero =>
    rw [path]
    exact ⟨by simp, .start (by omega)⟩
  | succ d ih =>
    rw [path]
    constructor
    · rw [Nat.add_mul (d+1) 1 p, Nat.one_mul]
      have h := Nat.mul_le_mul_right p (show 1 ≤ d+1 by omega)
      have e := ih.1
      omega
    · exact .minus ih.2 hp

-- 1004531977 is the inverse of the transform length. Leaving the
-- last value unreduced until after scaling would overflow the word.
theorem scaleWitness :
    1004531977 < largest ∧ (2^18 * 1004531977) % largest = 1 ∧
    path largest 18 * 1004531977 ≥ 2^64 := by decide
end LazyButterfly
