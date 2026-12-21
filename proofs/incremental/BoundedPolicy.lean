import Std

/-!
Each product has a reserve. An unsuccessful history probe spends 15 units.
A validated restoration has no charge. A fallback earns one unit.
Discarding reserve early (for example on stale data) is permitted.
-/
namespace Incremental.BoundedPolicy

/-- Initial reserve, final reserve, unpaid probes, restorations, fallbacks. -/
inductive Trace : Nat → Nat → Nat → Nat → Nat → Prop where
  | start (b) : Trace b b 0 0 0
  | probe {b r u h f t} : Trace b r u h f → t + 15 ≤ r → Trace b t (u+1) h f
  | restore {b r u h f} : Trace b r u h f → Trace b r u (h+1) f
  | skip {b r u h f} : Trace b r u h f → Trace b (r+1) u h (f+1)

variable {b r u h f : Nat}

theorem reserve (tr : Trace b r u h f) : 15*u + r ≤ b + f := by
  induction tr <;> omega

/-- Among nonrestoring opportunities, at most 1/16 plus a startup allowance. -/
theorem probe_bound (tr : Trace b r u h f) : u ≤ (b + (u+f)) / 16 := by
  have := reserve tr
  omega

theorem cold (tr : Trace 480 r u 0 f) (n : Nat) (hn : n = u+f) :
    u ≤ 30 + n/16 := by
  have := probe_bound tr
  omega

/-- The bound is attained after the opening burst and each full retry cycle. -/
theorem tight (k : Nat) : (480 + (32*(k+1) + 480*k))/16 = 32*(k+1) := by
  omega

theorem refill (tr : Trace b r u h f) (n : Nat) :
    Trace b (r+n) u h (f+n) := by
  induction n with
  | zero => exact tr
  | succ n ih => exact Trace.skip ih

theorem burst (n : Nat) (tr : Trace b (15*n) u h f) :
    Trace b 0 (u+n) h f := by
  induction n generalizing u with
  | zero => exact tr
  | succ n ih =>
    rw [show u+n.succ = (u+1)+n by omega]
    exact ih (Trace.probe tr (by omega))

theorem attainable (k : Nat) : Trace 480 0 (32*(k+1)) 0 (480*k) := by
  induction k with
  | zero => exact burst 32 (Trace.start 480)
  | succ k ih =>
    rw [Nat.mul_succ 32, Nat.mul_succ 480]
    exact burst 32 (refill ih 480)

/-- Conditional cost bound. G includes routing and other uncharged work per
opportunity. A hit must cover its own probe expense in the assumed model. -/
theorem overhead (tr : Trace b r u h f) (base actual G P : Nat)
    (cost : actual ≤ base + G*(u+h+f) + P*u) :
    actual ≤ base + G*(u+h+f) + P*((b + (u+f))/16) := by
  exact Nat.le_trans cost (Nat.add_le_add_left (Nat.mul_le_mul_left P (probe_bound tr)) _)

/-- With net savings D on each hit, this is sufficient for a strict win. -/
theorem pays (tr : Trace b r u h f) (base actual G P D : Nat)
    (cost : actual + D*h ≤ base + G*(u+h+f) + P*u)
    (gain : G*(u+h+f) + P*((b + (u+f))/16) < D*h) :
    actual < base := by
  have := overhead tr base (actual + D*h) G P cost
  omega

end Incremental.BoundedPolicy

namespace Incremental.BoundedPolicy

/-- Counters store the number of remaining actions minus one, so neither
mode has an invalid zero-length state. -/
inductive Mode where
  | probing (remainingMinusOne : Nat)
  | fallback (remainingMinusOne : Nat)

def credit : Mode → Nat
  | .probing k => 15*(k+1)
  | .fallback k => 480-(k+1)

inductive Outcome where
  | stale
  | restored
  | unpaid

def advance : Mode → Outcome → Mode
  | .fallback 0, _ => .probing 31
  | .fallback (k+1), _ => .fallback k
  | .probing k, .restored => .probing k
  | .probing _, .stale => .fallback 479
  | .probing 0, .unpaid => .fallback 479
  | .probing (k+1), .unpaid => .probing k

def valid : Mode → Prop
  | .probing k => k < 32
  | .fallback k => k < 480

theorem preserved (m : Mode) (o : Outcome) (ok : valid m) :
    valid (advance m o) := by
  cases m with
  | probing k | fallback k =>
    cases k <;> cases o <;> simp [advance, valid] at * <;> omega

/-- The fallback ignores the supplied outcome because it never looks up history. -/
theorem refines {u h f : Nat} (m : Mode) (o : Outcome) (ok : valid m)
    (tr : Trace 480 (credit m) u h f) :
    match m, o with
    | .fallback _, _ => Trace 480 (credit (advance m o)) u h (f+1)
    | .probing _, .restored => Trace 480 (credit (advance m o)) u (h+1) f
    | .probing _, _ => Trace 480 (credit (advance m o)) (u+1) h f := by
  cases m with
  | probing k =>
    cases k <;> cases o <;> simp only [advance, credit] at *
    all_goals first | exact Trace.restore tr | exact Trace.probe tr (by simp [credit] <;> omega)
  | fallback k =>
    have eq : credit (advance (.fallback k) o) = credit (.fallback k) + 1 := by
      cases k <;> simp [advance, credit, valid] at * <;> omega
    change Trace 480 (credit (advance (.fallback k) o)) u h (f+1)
    rw [eq]
    exact Trace.skip tr

end Incremental.BoundedPolicy
