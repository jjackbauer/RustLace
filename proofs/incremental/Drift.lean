import Stopping
set_option autoImplicit false
namespace Stopping.Drift

-- B is the common prefix plus the sum of pointwise cheaper costs.
-- G sums positive direct premiums. V sums positive lifted premiums.
-- A competitor switching after a prefix has paid past direct premium,
-- some conversion price, then the suffix's lifted premium.
theorem lower (B G L : Nat) (neverSwitch : Bool) (past price suffix : Nat)
    (low : L ≤ price) :
    oracle B G L ≤
      (if neverSwitch then B+G else B+past+price+suffix) := by
  unfold oracle; split <;> omega

-- Threshold T with an underestimate allowance
-- eMinus. At conversion the old true premium was below T+eMinus.
-- Pay retention/instrumentation E.
theorem loss (B G L T U E V eMinus past price suffix : Nat)
    (hi : price ≤ U) (rev : suffix ≤ V)
    (prev : past < T+eMinus) (mono : past ≤ G) :
    B + past + price + suffix + E ≤
      oracle B G L + U + V + E + (T+eMinus-1-L) := by
  unfold oracle
  omega

-- If triggering on L, the two-sided error is charged only on the
-- relevant branch. The waiting policy must check the current request.
theorem waiting (B G L E eMinus : Nat) (wait : G < L+eMinus) :
    B+G+E ≤ oracle B G L + E + eMinus := by
  unfold oracle; omega

-- A stronger bound uses the fact that past is a prefix of G.
theorem sharper (B G L U E V ePlus eMinus past price suffix : Nat)
    (hi : price ≤ U) (rev : suffix ≤ V)
    (prev : past < L+eMinus) (now : L ≤ G+ePlus) (mono : past ≤ G) :
    B+past+price+suffix+E ≤
      2*oracle B G L + (U-L) + V + E + max eMinus ePlus := by
  unfold oracle; omega

-- A relative certificate can absorb additive penalties when the
-- independently established lower bound is large enough.
theorem relative (A O err p q : Nat) (h : A ≤ 2*O+err)
    (scale : q*err ≤ p*O) : q*A ≤ (2*q+p)*O := by
  have h' := Nat.mul_le_mul_left q h
  rw [Nat.mul_add, ← Nat.mul_assoc q 2, Nat.mul_comm q 2] at h'
  rw [Nat.add_mul]; omega

-- Even with the current prices visible, a single irrevocable upgrade
-- can be defeated if its future cost can reverse without a bound.
-- Up to t, direct costs one per step, lifted zero, setup one, prefix one.
-- A switch by t admits a next-step reversal. Failure to switch admits
-- a stop at t. The competitor chooses direct or a first-step switch.
theorem reversal (r : Nat) :
    let t := 2*r+1
    let spike := r*(1+t)
    ∀ upgraded : Bool,
      (if upgraded then r*(1+t) < 1+1+spike
       else r*(1+1) < 1+t) := by
  dsimp only
  intro upgraded
  split <;> omega
end Stopping.Drift
