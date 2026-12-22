import Std
set_option autoImplicit false
namespace Stopping

-- B(n) includes a shared prefix and cumulative lifted work.
-- G(n) is the cumulative direct premium. K is a fixed conversion price.
def oracle (b g k : Nat) := b + min g k

-- Relative excess <= p/q. Cross multiplication handles a zero optimum.
def safe (p q cost opt : Nat) := q*cost ≤ (q+p)*opt

theorem oracleOptimal (b g k past : Nat) :
    oracle b g k ≤ b+g ∧ oracle b g k ≤ b+past+k ∧
    oracle b g k = min (b+g) (b+0+k) := by unfold oracle; omega

theorem buyGap (p q b g k past : Nat) :
    safe p q (b+past+k) (oracle b g k) ↔
    q*(past+k) ≤ q*min g k + p*(b+min g k) := by
  unfold safe oracle
  rw [Nat.add_mul, Nat.mul_add q b, Nat.mul_add q (b+past), Nat.mul_add q past]
  rw [Nat.mul_add q b]
  omega

-- Once conversion meets the target on this request, no later
-- stopping time can spoil it under nonnegative premiums.
theorem future (p q b g k past B G : Nat) (hb : b ≤ B) (hg : g ≤ G)
    (h : safe p q (b+past+k) (oracle b g k)) :
    safe p q (B+past+k) (oracle B G k) := by
  rw [buyGap] at h ⊢
  have hm : min g k ≤ min G k := by omega
  exact Nat.le_trans h (Nat.add_le_add (Nat.mul_le_mul_left q hm)
    (Nat.mul_le_mul_left p (Nat.add_le_add hb hm)))

-- Before the crossing there is no regret. At the crossing the
-- additive loss is EXACTLY the past premium. Later it stays constant.
theorem crossing (b past g k : Nat) (h : past < k) (le : k ≤ g) :
    b+past+k = oracle b g k + past ∧ b+past+k < 2*oracle b g k := by
  unfold oracle; omega

theorem early (b g k : Nat) (h : g ≤ k) : b+g = oracle b g k := by
  unfold oracle; omega

-- Conversion is triggered by the forecast of this prefix. A crossing
-- that comes too soon or too late costs at most one error margin extra.
theorem uncertain (b past g k err : Nat)
    (prev : past < k+err) (now : k ≤ g+err) (mono : past ≤ g) :
    b+past+k ≤ 2*oracle b g k + err := by
  unfold oracle; omega

theorem waitError (b g k err : Nat) (h : g ≤ k+err) :
    b+g ≤ oracle b g k + err := by unfold oracle; omega

-- Blind current cost: two continuations share the same past. Paying
-- fails on zero savings; waiting fails on a single arbitrarily large spike.
theorem blind (r : Nat) :
    ∃ k g : Nat, ∀ buy : Bool, ∃ premium : Nat, (premium = 0 ∨ premium = g) ∧
      r * oracle 1 premium k < (if buy then 1+k else 1+premium) := by
  refine ⟨r+1,r*(1+(r+1)),?_⟩
  intro buy
  cases buy with
  | false =>
    refine ⟨r*(1+(r+1)), Or.inr rfl, ?_⟩
    have h : oracle 1 (r*(1+(r+1))) (r+1) ≤ 1+(r+1) := by unfold oracle; omega
    simpa [Nat.add_comm] using Nat.lt_succ_of_le (Nat.mul_le_mul_left r h)
  | true =>
    refine ⟨0, Or.inl rfl, ?_⟩
    simp [oracle]; omega


def Mono (f : Nat → Nat) := ∀ i j, i ≤ j → f i ≤ f j

-- j is the number of requests answered directly AFTER the mandatory
-- window. A decision to switch is taken only on arrival of request j+1.
def bill (B G : Nat → Nat) (k j n : Nat) :=
  if n ≤ j then B n + G n else B n + G j + k

def fits (B G : Nat → Nat) (k p q j : Nat) :=
  ∀ n, safe p q (bill B G k j n) (oracle (B n) (G n) k)

theorem stopTest {B G : Nat → Nat} (mb : Mono B) (mg : Mono G)
    (k p q j : Nat) :
    fits B G k p q j ↔
      (∀ n ≤ j, safe p q (B n + G n) (oracle (B n) (G n) k)) ∧
      safe p q (B (j+1) + G j + k) (oracle (B (j+1)) (G (j+1)) k) := by
  constructor
  · intro h
    exact ⟨fun n hn => by simpa [bill,hn] using h n, by simpa [bill,show ¬j+1≤j by omega] using h (j+1)⟩
  · rintro ⟨rent,buy⟩ n
    unfold bill
    split
    · exact rent n (by omega)
    · exact future _ _ _ _ _ _ _ _ (mb _ _ (by omega)) (mg _ _ (by omega)) buy

theorem safeSame (p q x : Nat) : safe p q x x := by
  unfold safe; rw [Nat.add_mul]; omega

theorem crossGuarantee {B G : Nat → Nat} (mg : Mono G) {j k : Nat}
    (first : G j < k) (arrive : k ≤ G (j+1)) (n : Nat) :
    bill B G k j n ≤ oracle (B n) (G n) k + G j ∧
    bill B G k j n ≤ 2*oracle (B n) (G n) k := by
  unfold bill
  split
  · have := mg n j (by omega)
    unfold oracle; omega
  · have := crossing (B n) (G j) (G n) k first (Nat.le_trans arrive (mg _ n (by omega)))
    omega

-- Among all feasible conversion times, moving to the first affordable
-- one preserves feasibility, even when G has plateaus or large jumps.
theorem firstSafe {B G : Nat → Nat} (mb : Mono B) (mg : Mono G)
    {k p q i j : Nat} (le : i ≤ j) (ok : fits B G k p q j)
    (now : safe p q (B (i+1)+G i+k) (oracle (B (i+1)) (G (i+1)) k)) :
    fits B G k p q i := by
  rw [stopTest mb mg] at ok ⊢
  exact ⟨fun n hn => ok.1 n (Nat.le_trans hn le),now⟩

namespace Flat
def base (s l n : Nat) := s+n*l
def premium (g n : Nat) := n*g
theorem baseMono (s l : Nat) : Mono (base s l) :=
  fun _ _ h => Nat.add_le_add_left (Nat.mul_le_mul_right l h) _
theorem premMono (g : Nat) : Mono (premium g) :=
  fun _ _ h => Nat.mul_le_mul_right g h

-- Up to and including the first crossing, only conversion day matters.
theorem test (s l g k p q j : Nat) (before : j*g ≤ k) :
    fits (base s l) (premium g) k p q j ↔
      q*(j*g+k) ≤ q*min ((j+1)*g) k + p*(s+(j+1)*l+min ((j+1)*g) k) := by
  rw [stopTest (baseMono s l) (premMono g),buyGap]
  refine ⟨fun h => h.2, fun h => ⟨?_,h⟩⟩
  intro n hn
  unfold premium
  rw [← early _ _ _ (Nat.le_trans (Nat.mul_le_mul_right g hn) before)]
  exact safeSame _ _ _

theorem earlyTest (s l g k p q j : Nat) (h : (j+1)*g ≤ k) :
    fits (base s l) (premium g) k p q j ↔
      q*k ≤ q*g + p*(s+(j+1)*l+(j+1)*g) := by
  have h' := Nat.mul_le_mul_right g (Nat.le_succ j)
  rw [test s l g k p q j (Nat.le_trans h' h),Nat.min_eq_left h]
  rw [Nat.succ_mul j g,Nat.mul_add q (j*g), Nat.mul_add q (j*g)]
  omega

theorem lateNecessary (s l g k p q j : Nat) (h : k ≤ (j+1)*g)
    (ok : fits (base s l) (premium g) k p q j) :
    j*(q*g) ≤ p*(s+l+k) + j*(p*l) := by
  have e := ((stopTest (baseMono s l) (premMono g) k p q j).mp ok).2
  unfold base premium at e
  rw [buyGap,Nat.min_eq_right h,Nat.mul_add q (j*g),Nat.succ_mul j l] at e
  rw [show s+(j*l+l)+k = s+l+k+j*l by omega,Nat.mul_add p,
    Nat.mul_left_comm q j g,Nat.mul_left_comm p j l] at e
  omega


theorem lateTest (s l g k p q j : Nat) (before : j*g ≤ k) (h : k ≤ (j+1)*g) :
    fits (base s l) (premium g) k p q j ↔
    j*(q*g) ≤ p*(s+l+k) + j*(p*l) := by
  refine ⟨lateNecessary s l g k p q j h, fun e => ?_⟩
  rw [test s l g k p q j before,Nat.min_eq_right h,Nat.mul_add q (j*g),Nat.succ_mul j l]
  rw [show s+(j*l+l)+k = s+l+k+j*l by omega,Nat.mul_add p,
    Nat.mul_left_comm q j g,Nat.mul_left_comm p j l]
  omega

theorem smaller (i j a b c : Nat) (le : i ≤ j) (h : j*a ≤ c+j*b) :
    i*a ≤ c+i*b := by
  by_cases ha : a ≤ b
  · have := Nat.mul_le_mul_left i ha; omega
  · have := Nat.mul_le_mul_right (a-b) le
    rw [Nat.mul_sub,Nat.mul_sub] at this
    omega

-- r is the last strictly pre-crossing prefix length. Every finite
-- deterministic switch is weakly dominated in worst ratio by one
-- of just two choices, j = r-1 or j = r (truncated at zero).
theorem twoCandidates (s l g k p q r : Nat) (lo : r*g < k) (hi : k ≤ (r+1)*g) :
    (∃ j, fits (base s l) (premium g) k p q j) ↔
      fits (base s l) (premium g) k p q (r-1) ∨
      fits (base s l) (premium g) k p q r := by
  constructor
  · rintro ⟨j,ok⟩
    by_cases hj : j < r
    · left
      have h := Nat.mul_le_mul_right g (show j+1 ≤ r by omega)
      have h' : r-1+1 = r := by omega
      rw [earlyTest s l g k p q (r-1) (by rw [h']; omega),h']
      rw [earlyTest s l g k p q j (by omega)] at ok
      have h'' := Nat.mul_le_mul_right l (show j+1 ≤ r by omega)
      exact Nat.le_trans ok (Nat.add_le_add_left (Nat.mul_le_mul_left p (by omega)) _)
    · right
      have bound := Nat.mul_le_mul_right g (show r+1 ≤ j+1 by omega)
      rw [lateTest s l g k p q r (by omega) hi]
      exact smaller _ j _ _ _ (by omega) (lateNecessary s l g k p q j (by omega) ok)
  · rintro (a|b)
    · exact ⟨_,a⟩
    · exact ⟨_,b⟩

-- A policy that never converts cannot improve the bound either.
theorem never (s l g k p q r : Nat) (lo : r*g < k) (hi : k ≤ (r+1)*g)
    (ok : ∀ n, safe p q (s+n*l+n*g) (oracle (s+n*l) (n*g) k)) :
    fits (base s l) (premium g) k p q r := by
  rw [lateTest s l g k p q r (Nat.le_of_lt lo) hi]
  have bound (n : Nat) (hn : k ≤ n*g) :
      n*(q*g) ≤ q*k + p*(s+k) + n*(p*l) := by
    have hn' := ok n
    unfold safe oracle at hn'
    rw [Nat.min_eq_right hn, Nat.add_mul, Nat.mul_add q (s+n*l),
        Nat.mul_add q (s+n*l), show s+n*l+k = s+k+n*l by omega,
        Nat.mul_add p,Nat.mul_left_comm p n l,Nat.mul_left_comm q n g] at hn'
    omega
  have step : q*g ≤ p*l := by
    let n := q*k+p*(s+k)+r+1
    have ng := Nat.mul_le_mul_right g (show r+1 ≤ n by unfold n; omega)
    have h2 := bound n (by omega)
    apply Nat.le_of_not_gt; intro bad
    have lower := Nat.mul_le_mul_left n (show p*l+1 ≤ q*g by omega)
    rw [Nat.mul_add,Nat.mul_one] at lower
    unfold n at *
    omega
  have := Nat.mul_le_mul_left r step
  omega
end Flat
end Stopping

namespace Stopping
-- A common-work floor tightens the competitive bound. With direct
-- cost 96 and lifted cost 32, the premium is twice the common cost.
theorem fiveThirds {B G : Nat → Nat} (mg : Mono G) {j k : Nat}
    (first : G j < k) (arrive : k ≤ G (j+1))
    (floor : ∀ n, G n ≤ 2 * B n) (n : Nat) :
    3 * bill B G k j n ≤ 5 * oracle (B n) (G n) k := by
  have := floor n
  unfold bill oracle
  split
  · have := mg n j (by omega); omega
  · have h := mg (j+1) n (by omega)
    omega

-- Tight family for this floor. Scale the costs to direct 3, lifted 1.
-- With K = 2(r+1) the best possible excess is 2r / (s+3(r+1)).
namespace Flat
theorem tightUpper (s r : Nat) :
    fits (base s 1) (premium 2) (2*(r+1)) (2*r) (s+3*(r+1)) r := by
  rw [test _ _ _ _ _ _ _ (by omega),Nat.min_eq_left (by omega)]
  grind

theorem tightLower (s r j : Nat) :
    let q := s+3*(r+1)
    let O := oracle (base s 1 (j+1)) (premium 2 (j+1)) (2*(r+1))
    (q+2*r)*O ≤ q*bill (base s 1) (premium 2) (2*(r+1)) j (j+1) := by
  dsimp only [oracle,base,premium,bill]
  rw [if_neg (by omega : ¬j+1 ≤ j)]
  by_cases h : j ≤ r
  · rw [Nat.min_eq_left (by omega)]
    have := Nat.mul_le_mul_left r h
    grind
  · rw [Nat.min_eq_right (by omega)]
    have := Nat.mul_le_mul_left s (show r ≤ j by omega)
    have := Nat.mul_le_mul_left r (show r ≤ j by omega)
    grind
end Flat
end Stopping
