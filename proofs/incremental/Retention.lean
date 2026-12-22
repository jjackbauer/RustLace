import Stopping
set_option autoImplicit false
namespace Stopping.Retention

-- w samples are necessary. h charges once per retained sample.
-- l is common work per request, g is the direct premium, k is conversion.
def cap (w g h k : Nat) := w*g+w*h+k
def opt (w l g h k n : Nat) := oracle (n*l) (n*g) (cap w g h k)

-- Skip j, save the next w, convert only upon another request.
def pay (w l g h k j n : Nat) :=
  if n ≤ j+w then n*l+n*g+(n-j)*h else n*l+j*g+cap w g h k

def fitsAll (w l g h k p q j : Nat) :=
  ∀ n, safe p q (pay w l g h k j n) (opt w l g h k n)

theorem directOpt (w l g h k n : Nat) (before : n ≤ w) :
    opt w l g h k n = n*l+n*g := by
  have := Nat.mul_le_mul_right g before
  unfold opt oracle cap; omega

theorem lower (w l g h k j n : Nat) : opt w l g h k n ≤ pay w l g h k j n := by
  unfold opt oracle pay; split <;> omega

theorem attained (w l g h k n : Nat) :
    opt w l g h k n = min (n*l+n*g) (pay w l g h k 0 n) := by
  unfold pay
  split
  · rw [directOpt w l g h k n (by omega)]; omega
  · simp only [opt,oracle,Nat.zero_mul]; omega

-- At most j of the first n samples may be discarded if w must be
-- available by j+w. The delayed capture therefore minimizes every
-- pre-conversion prefix simultaneously for a fixed deadline.
theorem latest (j w n saved : Nat) (before : n ≤ j+w)
    (enough : w ≤ saved+(j+w-n)) : n-j ≤ saved := by omega

theorem both (p q cost b g k : Nat) :
    safe p q cost (oracle b g k) ↔
    safe p q cost (b+g) ∧ safe p q cost (b+k) := by
  unfold oracle safe
  by_cases h : g ≤ k
  · rw [Nat.min_eq_left h]
    have := Nat.mul_le_mul_left (q+p) (show b+g ≤ b+k by omega)
    omega
  · rw [Nat.min_eq_right (by omega : k ≤ g)]
    have := Nat.mul_le_mul_left (q+p) (show b+k ≤ b+g by omega)
    omega

theorem vsDirect (n l g a h p q : Nat) :
    safe p q (n*l+n*g+a*h) (n*l+n*g) ↔
    a*(q*h) ≤ n*(p*(l+g)) := by
  unfold safe
  rw [Nat.add_mul, Nat.mul_add q, ← Nat.mul_add n, Nat.mul_left_comm q a h,
      Nat.mul_left_comm p n (l+g)]
  omega

theorem vsLift (n l g a h p q c : Nat) :
    safe p q (n*l+n*g+a*h) (n*l+c) ↔
    n*(q*g)+a*(q*h) ≤ (q+p)*c + n*(p*l) := by
  unfold safe
  rw [Nat.mul_add (q+p),Nat.add_mul q p (n*l),Nat.mul_add q,Nat.mul_add q,
      Nat.mul_left_comm q n g,Nat.mul_left_comm q a h,Nat.mul_left_comm p n l]
  omega

theorem preceding (w l g h k p q j n : Nat) (hn : n ≤ j+w)
    (endOK : safe p q (pay w l g h k j (j+w)) (opt w l g h k (j+w))) :
    safe p q (pay w l g h k j n) (opt w l g h k n) := by
  unfold pay opt at *
  rw [if_pos hn,both,vsDirect,vsLift]
  rw [if_pos (Nat.le_refl _), Nat.add_sub_cancel_left,both,vsDirect,vsLift] at endOK
  obtain ⟨rent,lift⟩ := endOK
  constructor
  · by_cases e : n ≤ j
    · simp [Nat.sub_eq_zero_of_le e]
    rw [Nat.add_mul] at rent
    have hx := Flat.smaller (n-j) w (q*h) (p*(l+g)) (j*(p*(l+g))) (by omega) rent
    rw [← Nat.add_mul,show j+(n-j) = n by omega] at hx
    exact hx
  · let c := (q+p)*cap w g h k
    have e : w*(q*h) ≤ c := by
      unfold c cap
      rw [Nat.mul_left_comm w q h]
      exact Nat.mul_le_mul (by omega) (by omega)
    have end' : (j+w)*(q*g) ≤ c-w*(q*h) + (j+w)*(p*l) := by unfold c at *; omega
    have hx := Flat.smaller n (j+w) (q*g) (p*l) (c-w*(q*h)) hn end'
    have := Nat.mul_le_mul_right (q*h) (show n-j ≤ w by omega)
    unfold c at *; omega

-- All possible adversarial stopping times reduce to the last capture
-- and the first converted request, including before enough samples exist.
theorem twoStops (w l g h k p q j : Nat) :
    fitsAll w l g h k p q j ↔
      safe p q (pay w l g h k j (j+w)) (opt w l g h k (j+w)) ∧
      safe p q (pay w l g h k j (j+w+1)) (opt w l g h k (j+w+1)) := by
  constructor
  · exact fun ok => ⟨ok _,ok _⟩
  rintro ⟨a,b⟩ n
  by_cases hn : n ≤ j+w
  · exact preceding _ _ _ _ _ _ _ _ n hn a
  unfold pay opt at b ⊢
  rw [if_neg hn]
  rw [if_neg (by omega : ¬j+w+1 ≤ j+w)] at b
  have le : j+w+1 ≤ n := by omega
  exact future _ _ _ _ _ _ _ _ (Nat.mul_le_mul_right l le) (Nat.mul_le_mul_right g le) b


-- Four inequalities. The first two are easier for larger j. The last
-- two are easier for smaller j, by Flat.smaller.
def lowerCuts (w l g h k p q j : Nat) : Prop :=
  w*(q*h) ≤ (j+w)*(p*(l+g)) ∧
  q*(w*h+k) ≤ q*g + (j+w+1)*(p*(l+g))

def upperCuts (w l g h k p q j : Nat) : Prop :=
  j*(q*g) ≤ q*k+p*(w*l+cap w g h k)+j*(p*l) ∧
  j*(q*g) ≤ p*(w*l+l+cap w g h k)+j*(p*l)

theorem cuts (w l g h k p q j : Nat) :
    fitsAll w l g h k p q j ↔
    lowerCuts w l g h k p q j ∧ upperCuts w l g h k p q j := by
  rw [twoStops]
  unfold pay opt
  rw [if_pos (Nat.le_refl _),if_neg (by omega : ¬j+w+1 ≤ j+w),
    Nat.add_sub_cancel_left,both,both,vsDirect]
  have pre :
      safe p q ((j+w)*l+(j+w)*g+w*h) ((j+w)*l+cap w g h k) ↔
      j*(q*g) ≤ q*k+p*(w*l+cap w g h k)+j*(p*l) := by
    unfold safe cap
    simp only [Nat.add_mul,Nat.mul_add,Nat.mul_left_comm q j,Nat.mul_left_comm p j]
    omega
  have post :
      safe p q ((j+w+1)*l+j*g+cap w g h k) ((j+w+1)*l+cap w g h k) ↔
      j*(q*g) ≤ p*(w*l+l+cap w g h k)+j*(p*l) := by
    unfold safe
    simp only [Nat.one_mul,Nat.add_mul,Nat.mul_add,Nat.mul_left_comm q j,Nat.mul_left_comm p j]
    omega
  have dir :
      safe p q ((j+w+1)*l+j*g+cap w g h k) ((j+w+1)*l+(j+w+1)*g) ↔
      q*(w*h+k) ≤ q*g + (j+w+1)*(p*(l+g)) := by
    unfold safe cap
    simp only [Nat.add_mul,Nat.mul_add,Nat.one_mul,Nat.mul_left_comm p j,Nat.mul_left_comm p w]
    omega
  rw [pre,post,dir]
  unfold lowerCuts upperCuts
  exact ⟨fun h => ⟨⟨h.1.1,h.2.1⟩,h.1.2,h.2.2⟩,
    fun h => ⟨⟨h.1.1,h.2.1⟩,h.1.2,h.2.2⟩⟩

theorem interval (w l g h k p q i j r : Nat) (a : i ≤ j) (b : j ≤ r)
    (left : fitsAll w l g h k p q i) (right : fitsAll w l g h k p q r) :
    fitsAll w l g h k p q j := by
  rw [cuts] at left right ⊢
  obtain ⟨⟨h1,h2⟩,_⟩ := left
  obtain ⟨_,⟨h3,h4⟩⟩ := right
  exact ⟨⟨Nat.le_trans h1 (Nat.mul_le_mul_right _ (by omega)),
          Nat.le_trans h2 (Nat.add_le_add_left (Nat.mul_le_mul_right _ (by omega)) _)⟩,
          Flat.smaller j r _ _ _ b h3, Flat.smaller j r _ _ _ b h4⟩


-- In the costly-conversion regime the conversion-day constraints
-- already imply both retention-day constraints.
theorem collapse (w l g h k p q j : Nat) (hc : g+h ≤ k) :
    fitsAll w l g h k p q j ↔
    q*(w*h+k) ≤ q*g+(j+w+1)*(p*(l+g)) ∧
    j*(q*g) ≤ p*(w*l+l+cap w g h k)+j*(p*l) := by
  rw [cuts]
  constructor
  · exact fun e => ⟨e.1.2,e.2.2⟩
  rintro ⟨a,b⟩
  have aux := Nat.mul_le_mul_left q hc
  rw [Nat.mul_add] at aux
  refine ⟨⟨?_,a⟩,?_,b⟩
  · by_cases e : q*h ≤ p*(l+g)
    · exact Nat.mul_le_mul (by omega) e
    rw [Nat.mul_add q, Nat.mul_left_comm q w,Nat.succ_mul] at a
    omega
  · by_cases e : q*g ≤ p*l
    · have := Nat.mul_le_mul_left j e
      omega
    rw [show w*l+l+cap w g h k = w*l+cap w g h k+l by omega,Nat.mul_add p] at b
    omega

-- At any alternative finite delay there is a stopping time forcing
-- this ratio. Include a separate witness against never converting.
def sharp (w l g h k p q j : Nat) :=
  fitsAll w l g h k p q j ∧
  (∀ i, ∃ n, 0 < opt w l g h k n ∧
    (q+p)*opt w l g h k n ≤ q*pay w l g h k i n) ∧
  (∃ n, 0 < opt w l g h k n ∧ (q+p)*opt w l g h k n ≤ q*(n*l+n*g))

-- Degree 32, 33 seeds, direct 96, lifted 32, install 1184.
-- With no retention charge, wait 17 then capture 33, buy on 51.
theorem degree32 : sharp 33 32 64 0 1184 35 153 17 := by
  refine ⟨(cuts ..).mpr (by unfold lowerCuts upperCuts; decide +kernel),?_,⟨120, by decide +kernel⟩⟩
  intro i
  refine ⟨i+33+1,?_⟩
  simp only [pay,opt,oracle,cap,if_neg (show ¬ i+33+1 ≤ i+33 by omega)]
  omega

-- Eight units per stored sample. Buy on 55 instead.
theorem degree32paid : sharp 33 32 64 8 1184 173 660 21 := by
  refine ⟨(cuts ..).mpr (by unfold lowerCuts upperCuts; decide +kernel),?_,⟨120, by decide +kernel⟩⟩
  intro i
  refine ⟨i+33+1,?_⟩
  simp only [pay,opt,oracle,cap,if_neg (show ¬ i+33+1 ≤ i+33 by omega)]
  omega


-- Shift the clock to the end of the mandatory prefix. The fixed-price
-- problem charges the entire capture bill on conversion day.
theorem shiftOpt (w l g h k n : Nat) :
    opt w l g h k (w+n) =
    oracle (Flat.base (w*(l+g)) l n) (Flat.premium g n) (w*h+k) := by
  unfold opt oracle Flat.base Flat.premium cap
  rw [Nat.add_mul,Nat.add_mul,Nat.mul_add w]
  omega

theorem shiftCost (w l g h k j n : Nat) :
    bill (Flat.base (w*(l+g)) l) (Flat.premium g) (w*h+k) j n ≤
      pay w l g h k j (w+n) := by
  unfold bill Flat.base Flat.premium pay cap
  rw [Nat.mul_add w, Nat.add_mul,Nat.add_mul]
  split <;> split <;> omega

theorem equivalent (w l g h k p q j : Nat) (hc : g+h ≤ k) :
    fitsAll w l g h k p q j ↔
    fits (Flat.base (w*(l+g)) l) (Flat.premium g) (w*h+k) p q j := by
  constructor
  · intro a n
    have e := a (w+n)
    rw [shiftOpt] at e
    exact Nat.le_trans (Nat.mul_le_mul_left q (shiftCost ..)) e
  · intro a
    have e := a (j+1)
    rw [← shiftOpt, show w+(j+1) = j+w+1 by omega] at e
    have eq : bill (Flat.base (w*(l+g)) l) (Flat.premium g) (w*h+k) j (j+1) =
        (j+w+1)*l+j*g+cap w g h k := by
      unfold bill Flat.base Flat.premium cap
      rw [if_neg (by omega : ¬j+1 ≤ j)]
      simp only [Nat.add_mul,Nat.mul_add,Nat.one_mul]; omega
    rw [eq] at e
    unfold opt at e
    rw [both] at e
    rw [collapse _ _ _ _ _ _ _ _ hc]
    obtain ⟨a1,a2⟩ := e
    constructor
    · unfold safe cap at a1
      simp only [Nat.add_mul,Nat.mul_add,Nat.one_mul,Nat.mul_left_comm p j,
        Nat.mul_left_comm p w] at a1 ⊢
      omega
    · unfold safe at a2
      simp only [Nat.one_mul,Nat.add_mul,Nat.mul_add,Nat.mul_left_comm q j,
        Nat.mul_left_comm p j] at a2 ⊢
      omega

theorem twoDelays (w l g h k p q r : Nat) (hc : g+h ≤ k)
    (lo : r*g < w*h+k) (hi : w*h+k ≤ (r+1)*g) :
    (∃ j, fitsAll w l g h k p q j) ↔
      fitsAll w l g h k p q (r-1) ∨ fitsAll w l g h k p q r := by
  simp only [equivalent w l g h k p q _ hc]
  exact Flat.twoCandidates _ _ _ _ _ _ _ lo hi

-- Counterexample to dropping the last capture check without a hypothesis.
theorem captureMatters :
    safe 2 5 (pay 5 0 1 1 0 4 10) (opt 5 0 1 1 0 10) ∧
    ¬ safe 2 5 (pay 5 0 1 1 0 4 9) (opt 5 0 1 1 0 9) := by
  unfold safe; decide +kernel

end Stopping.Retention

namespace Stopping.Retention

-- The whole-stream common cost survives the paid-window reduction.
theorem paidFiveThirds (w l g h k r : Nat) (hc : g+h ≤ k) (floor : g ≤ 2*l)
    (lo : r*g < w*h+k) (hi : w*h+k ≤ (r+1)*g) :
    fitsAll w l g h k 2 3 r := by
  rw [equivalent _ _ _ _ _ _ _ _ hc]
  intro n
  have ratio (i : Nat) : Flat.premium g i ≤ 2*Flat.base (w*(l+g)) l i := by
    have h' := Nat.mul_le_mul_left i floor
    rw [Nat.mul_left_comm i 2 l] at h'
    unfold Flat.premium Flat.base
    omega
  exact fiveThirds (Flat.premMono g) (j := r) (k := w*h+k) lo hi ratio n
end Stopping.Retention
