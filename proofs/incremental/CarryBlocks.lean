import Std
set_option autoImplicit false
set_option maxHeartbeats 1000000
namespace CarryBlocks

-- The actual Garner range is below 2^89. One digit step restores the bound.
theorem step (x c : Nat) (hx : x < 998244353 * 1004535809 * 469762049)
    (hc : c < 2^64) : (x+c) / 2^32 + 1 < 2^64 := by
  omega

-- A block with radix w >= B = 2^64 and zero-input value q*w+r.
theorem normalize (w q r c : Nat) (hw : 2^64 ≤ w) (hr : r < w) (hc : c < 2^64) :
    (q*w+r+c)/w = q + (if w-r ≤ c then 1 else 0) ∧
    (q*w+r+c)%w = (r+c)%w := by
  have hp : 0 < w := by omega
  rw [Nat.add_assoc, Nat.mul_comm q, Nat.mul_add_div hp, Nat.mul_add_mod]
  split
  · have h : (r+c)/w = 1 := by
      have h1 := (Nat.le_div_iff_mul_le hp (x := 1) (y := r+c))
      have h2 := (Nat.div_lt_iff_lt_mul hp (x := r+c) (y := 2))
      omega
    simp [h]
  · simp [Nat.div_eq_of_lt (show r+c < w by omega)]

-- Only the bottom limb and whether all upper limbs are saturated matter.
theorem compact (m h l c : Nat) (hh : h < m) (hl : l < 2^64) (hc : c < 2^64) :
    m*2^64 - (h*2^64+l) ≤ c ↔ h+1 = m ∧ 2^64-l ≤ c := by omega

structure Summary where
  base : Nat
  trigger : Nat

def run (s : Summary) (c : Nat) := s.base + if s.trigger ≤ c then 1 else 0

-- B is an unreachable threshold, so a constant summary is canonical.
def join (a b : Summary) : Summary :=
  ⟨run b a.base, if b.trigger = a.base+1 then a.trigger else 2^64⟩

theorem compose (a b : Summary) (c : Nat) (hc : c < 2^64) :
    run (join a b) c = run b (run a c) := by
  simp only [join, run]
  repeat' split
  all_goals omega

theorem associative (a b d : Summary) (ha : a.base+1 < 2^64) :
    join (join a b) d = join a (join b d) := by
  simp only [join, run, Summary.mk.injEq]
  repeat' split
  all_goals omega

theorem scan (a : Summary) (xs : List Summary) (c : Nat) (hc : c < 2^64) :
    run (xs.foldl join a) c = xs.foldl (fun t s => run s t) (run a c) := by
  induction xs generalizing a with
  | nil => rfl
  | cons s xs ih =>
    simp only [List.foldl_cons, ih, compose _ _ c hc]

-- Combining two adjacent digits emits exactly one limb.
theorem pair (x y c : Nat) :
    let u := x+c
    let v := y+u/2^32
    x+y*2^32+c = (u%2^32+(v%2^32)*2^32) + (v/2^32)*2^64 := by
  dsimp
  omega

-- A constant uses the sentinel threshold B. Every result stays in range.
def valid (s : Summary) := 0 < s.trigger ∧ s.trigger ≤ 2^64 ∧
    ∀ c, c < 2^64 → run s c + 1 < 2^64

theorem closed (a b : Summary) (ha : valid a) (hb : valid b) : valid (join a b) := by
  refine ⟨?_, ?_, ?_⟩
  · simp only [join]; split
    · exact ha.1
    · decide
  · simp only [join]; split
    · exact ha.2.1
    · exact Nat.le_refl _
  · intro c hc
    rw [compose _ _ c hc]
    exact hb.2.2 _ (Nat.lt_of_succ_lt (ha.2.2 _ hc))

theorem encoded (x c : Nat) (hx : x < 2^64) :
    2^64 - x ≤ c ↔ c+x ≥ 2^64 := by omega

-- Recover the zero-input block and the serial carry from the original
-- coefficient stream, with the least significant coefficient first.
def value : List Nat → Nat
  | [] => 0
  | x :: xs => x + 2^32 * value xs

def ripple (xs : List Nat) (c : Nat) :=
  xs.foldl (fun t x => (x+t)/2^32) c

theorem exactCarry (xs : List Nat) (c : Nat) :
    ripple xs c = (value xs+c) / ((2^32)^xs.length) := by
  induction xs generalizing c with
  | nil => simp [ripple, value]
  | cons x xs ih =>
    change ripple xs ((x+c)/2^32) = _
    rw [ih, value, List.length_cons, (show (2^32)^(xs.length+1) = 2^32*((2^32)^xs.length) from Nat.pow_succ'), ← Nat.div_div_eq_div_mul]
    have eq : x+2^32*value xs+c = 2^32*value xs+(x+c) := by omega
    rw [eq, Nat.mul_add_div (by decide : 0 < 2^32)]

theorem rippleBound (xs : List Nat)
    (h : ∀ x ∈ xs, x < 998244353 * 1004535809 * 469762049)
    (c : Nat) (hc : c+1 < 2^64) : ripple xs c+1 < 2^64 := by
  induction xs generalizing c with
  | nil => exact hc
  | cons x xs ih =>
    apply ih (fun z hz => h z (List.mem_cons_of_mem x hz))
    exact step x c (h x (by simp)) (by omega)

def summarize (xs : List Nat) : Summary :=
  let w := (2^32)^xs.length
  ⟨value xs / w, min (2^64) (w - value xs % w)⟩

theorem transfer (xs : List Nat) (hw : 2^64 ≤ (2^32)^xs.length)
    (c : Nat) (hc : c < 2^64) : run (summarize xs) c = ripple xs c := by
  let w := (2^32)^xs.length
  have hw' : 2^64 ≤ w := hw
  have hr : value xs % w < w := Nat.mod_lt _ (by omega)
  have h := (normalize w (value xs/w) (value xs%w) c hw' hr hc).1
  rw [Nat.mul_comm, Nat.div_add_mod] at h
  rw [exactCarry]
  change _ = (value xs+c)/w
  rw [h]
  change value xs/w + (if min (2^64) (w - value xs % w) ≤ c then 1 else 0) = _
  repeat' split
  all_goals omega

theorem summarizedValid (xs : List Nat) (hw : 2^64 ≤ (2^32)^xs.length)
    (h : ∀ x ∈ xs, x < 998244353 * 1004535809 * 469762049) :
    valid (summarize xs) := by
  have hr := Nat.mod_lt (value xs) (show 0 < (2^32)^xs.length by omega)
  refine ⟨?_, ?_, ?_⟩
  · simp only [summarize]; omega
  · exact Nat.min_le_left _ _
  · intro c hc
    rw [transfer xs hw c hc]
    cases xs with
    | nil => simp at hw
    | cons x xs =>
      apply rippleBound xs (fun z hz => h z (List.mem_cons_of_mem x hz))
      exact step x c (h x (by simp)) hc

theorem joinBlocks (xs ys : List Nat) (hx : 2^64 ≤ (2^32)^xs.length)
    (hy : 2^64 ≤ (2^32)^ys.length)
    (h : ∀ x ∈ xs, x < 998244353 * 1004535809 * 469762049)
    (c : Nat) (hc : c < 2^64) :
    run (join (summarize xs) (summarize ys)) c = ripple (xs ++ ys) c := by
  have hnext := (summarizedValid xs hx h).2.2 c hc
  rw [compose _ _ c hc, transfer ys hy _ (by omega), transfer xs hx c hc]
  simp only [ripple, List.foldl_append]
end CarryBlocks
