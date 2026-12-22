import Std
set_option autoImplicit false
namespace DivisorReuse

-- Each row represents one length used by one immutable divisor.
-- 'hits' excludes the compulsory fill. All costs are nonnegative.
structure Row where
  hits : Nat
  miss : Nat
  hit : Nat
  extra : Nat

def original (r : Row) := (r.hits + 1) * r.miss
def cached (r : Row) := r.miss + r.extra + r.hits * r.hit

theorem balance (r : Row) : cached r < original r ↔
    r.extra + r.hits * r.hit < r.hits * r.miss := by
  unfold cached original
  rw [Nat.add_mul, Nat.one_mul]
  omega

theorem noGain (r : Row) (slow : r.miss ≤ r.hit) : original r ≤ cached r := by
  have := Nat.mul_le_mul_left r.hits slow
  unfold cached original
  rw [Nat.add_mul, Nat.one_mul]
  omega

theorem pays (r : Row) (fast : r.hit < r.miss) :
    cached r < original r ↔ r.extra / (r.miss-r.hit) + 1 ≤ r.hits := by
  rw [balance]
  have h := Nat.mul_sub_left_distrib r.hits r.miss r.hit
  have pos : 0 < r.miss-r.hit := by omega
  have div := Nat.div_lt_iff_lt_mul (x := r.extra) (y := r.hits) pos
  omega

theorem firstUseful (miss hit extra : Nat) (fast : hit < miss) :
    let k := extra / (miss-hit)
    original ⟨k,miss,hit,extra⟩ ≤ cached ⟨k,miss,hit,extra⟩ ∧
    cached ⟨k+1,miss,hit,extra⟩ < original ⟨k+1,miss,hit,extra⟩ := by
  intro k
  constructor
  · apply Nat.le_of_not_lt
    rw [pays _ fast]
    exact Nat.not_succ_le_self _
  · rw [pays _ fast]
    exact Nat.le_refl _

-- Matched work outside cyclic multiplication cancels even for mixed sizes.
theorem portfolio (rows : List Row) (shared : Nat) :
    shared + (rows.map cached).sum < shared + (rows.map original).sum ↔
    (rows.map (fun r => r.extra + r.hits*r.hit)).sum <
    (rows.map (fun r => r.hits*r.miss)).sum := by
  have eq : (rows.map cached).sum + (rows.map (fun r => r.hits*r.miss)).sum =
      (rows.map original).sum + (rows.map (fun r => r.extra + r.hits*r.hit)).sum := by
    induction rows with
    | nil => simp
    | cons r rs ih =>
      simp only [List.map_cons, List.sum_cons]
      have e : original r = r.hits*r.miss + r.miss := by
        simp [original,Nat.add_mul]
      rw [e]
      unfold cached at *
      omega
  omega

-- Equal-length, equal-prime spectra of an immutable operand can be reused
-- by an arbitrary deterministic pointwise and inverse transform pipeline.
theorem reuse {A S R : Type} (forward : Nat → Nat → A → S)
    (finish : S → S → R) (p n : Nat) (x d : A) (saved : S)
    (valid : saved = forward p n d) :
    finish (forward p n x) saved = finish (forward p n x) (forward p n d) := by
  rw [valid]

-- Three primes, one divisor transform each. No clock-time inference.
theorem savedForwards (hits : Nat) : (hits+1)*6 = (6+hits*3)+hits*3 := by omega

theorem idealParallel (a b : Nat) :
    max a b - a = b - a := by omega

-- Three u64 spectra at each power of two from 1 through 2^e.
def bytes : Nat → Nat
  | 0 => 24
  | e+1 => bytes e + 24 * 2^(e+1)

theorem allLengths (e : Nat) : bytes e + 24 = 48*2^e := by
  induction e with
  | zero => decide
  | succ e ih => rw [bytes, Nat.pow_succ]; omega

theorem limit : bytes 17 < 6 * 1024^2 := by decide
end DivisorReuse
