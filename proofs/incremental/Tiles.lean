import Std
set_option autoImplicit false
namespace Tiles

-- A dense radix-two tree. Each internal node combines two child transforms
-- with exactly one unity position, including the size-two case.
def unity : Nat → Nat
  | 0 => 0
  | k+1 => 2 * unity k + 1

def general : Nat → Nat
  | 0 => 0
  | k+1 => 2 * general k + (2^k-1)

theorem identities (k : Nat) : unity k + 1 = 2^k := by
  induction k with
  | zero => rfl
  | succ k ih => rw [unity, Nat.pow_succ]; omega

theorem count (k : Nat) : 2*(general k + unity k) = k*2^k := by
  induction k with
  | zero => rfl
  | succ k ih =>
    have := Nat.pow_pos (show 0 < 2 by decide) (n := k)
    rw [general, unity, Nat.pow_succ, Nat.add_mul, Nat.one_mul, ← Nat.mul_assoc]
    omega

-- Combining two neighboring tiles removes one additional multiplication
-- relative to processing that merge as a generic stage.
theorem merge (k : Nat) :
    general (k+1) + 1 = 2*general k + 2^k := by
  rw [general]
  have := identities k
  omega

-- A register model with one live vector per independent input row and
-- t temporary vectors. A spill-free tile must meet both capacities.
def fits (k t registers lanes bytes : Nat) :=
  2^k+t ≤ registers ∧ 8*lanes*2^k ≤ bytes

theorem nested (k j t registers lanes bytes : Nat) (h : j ≤ k)
    (ok : fits k t registers lanes bytes) : fits j t registers lanes bytes := by
  have le := Nat.pow_le_pow_right (show 0 < 2 by decide) h
  exact ⟨Nat.le_trans (Nat.add_le_add_right le _) ok.1,
         Nat.le_trans (Nat.mul_le_mul_left _ le) ok.2⟩

theorem frontier (k t registers lanes bytes : Nat)
    (ok : fits k t registers lanes bytes) (stop : ¬fits (k+1) t registers lanes bytes)
    (j : Nat) : fits j t registers lanes bytes ↔ j ≤ k := by
  constructor
  · intro yes
    apply Nat.le_of_not_gt
    intro lt
    exact stop (nested _ _ _ _ _ _ lt yes)
  · exact fun h => nested _ _ _ _ _ _ h ok

-- Charges per pair of length-2^k tiles. One generic merge pass costs
-- two transfers per element, plus one general product per butterfly.
theorem profitable (k product transfer extra : Nat) :
    general (k+1)*product + extra <
      2*general k*product + 2^k*product + 4*2^k*transfer ↔
      extra < product + 4*2^k*transfer := by
  have h := congrArg (fun n => n*product) (merge k)
  simp only [Nat.add_mul, Nat.one_mul] at h
  omega

-- Whole equal-sized tables, without striping. A balanced placement
-- needs ceil(channels/domains) slots in the busiest domain.
theorem domains (channels groups slots : Nat) (hg : 0 < groups) :
    (channels + (groups-1))/groups ≤ slots ↔ channels ≤ groups*slots := by
  rw [← Nat.lt_succ_iff, Nat.div_lt_iff_lt_mul hg, Nat.succ_mul, Nat.mul_comm slots]
  omega

theorem capacity (channels groups bytes table : Nat) (hg : 0 < groups)
    (ht : 0 < table) :
    (channels+(groups-1))/groups*table ≤ bytes ↔
      channels ≤ groups*(bytes/table) := by
  rw [← Nat.le_div_iff_mul_le ht, domains _ _ _ hg]

-- First construction is common. Later uses either regenerate or reload.
theorem reuse (n setup build load store : Nat) :
    setup+store+n*load < setup+n*build ↔
      load < build ∧ store < n*(build-load) := by
  by_cases h : load < build
  · have eq := Nat.mul_sub_left_distrib n build load
    omega
  · have := Nat.mul_le_mul_left n (show build ≤ load by omega)
    omega
end Tiles
