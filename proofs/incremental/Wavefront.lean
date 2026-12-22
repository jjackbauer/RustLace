import Std
set_option autoImplicit false
namespace Wavefront

-- m prime channels, r extra copies of Y on different grids, p workers.
-- First-layer work = (A,D,Y) per channel plus r. B is independent
-- and may use any of the first three waves. H,E then U,L each cost 2m.
-- a of the 2m input transforms A,D and b of the m B transforms
-- have completed before seed release. Only these are seed independent.
def Six (m r p a b : Nat) : Prop :=
  a ≤ 2*m ∧ b ≤ m ∧ ∃ i j k : Nat,
    i+j+k+b = m ∧ 3*m+r+i ≤ p+a ∧ 2*m+j ≤ p ∧ 2*m+k ≤ p

theorem six_iff (m r p a b : Nat) :
    Six m r p a b ↔ a ≤ 2*m ∧ b ≤ m ∧ 2*m ≤ p ∧
      3*m+r ≤ p+a ∧ 8*m+r ≤ 3*p+a+b := by
  constructor
  · rintro ⟨_,_,i,j,k,_,_,_,_⟩
    omega
  · intro h
    let i := min (m-b) (p+a-(3*m+r))
    let j := min (m-b-i) (p-2*m)
    refine ⟨h.1,h.2.1,i,j,m-b-i-j,?_⟩
    unfold j i
    omega

-- Sharp size of the seed-independent precomputation, in transforms.
def advance (m r p : Nat) := max (3*m+r-p) (8*m+r-3*p)

theorem minimum (m r p : Nat) (hr : r ≤ m) (hp : 2*m ≤ p) :
    (∃ a b, Six m r p a b ∧ a+b = advance m r p) ∧
    (∀ a b, Six m r p a b → advance m r p ≤ a+b) := by
  unfold advance
  constructor
  · refine ⟨3*m+r-p, m-2*(p-2*m),?_⟩
    rw [six_iff]
    omega
  · intro a b h
    rw [six_iff] at h
    omega

-- With one extra wave, all the first-layer jobs can use waves 1 and 2.
-- Place H,E in wave 3 and U,L in wave 4. Fit B into the spare slots.
def Seven (m r p : Nat) : Prop :=
  ∃ a b i j k l : Nat, a+b=3*m+r ∧ i+j+k+l=m ∧
    a+i ≤ p ∧ b+j ≤ p ∧ 2*m+k ≤ p ∧ 2*m+l ≤ p

theorem seven_iff (m r p : Nat) (hr : r ≤ m) (hp : 2*m ≤ p) :
    Seven m r p ↔ 8*m+r ≤ 4*p := by
  constructor
  · rintro ⟨a,b,i,j,k,l,_,_,_,_,_,_⟩
    omega
  · intro h
    let a := min p (3*m+r)
    let b := 3*m+r-a
    let i := min m (p-a)
    let j := min (m-i) (p-b)
    let k := min (m-i-j) (p-2*m)
    refine ⟨a,b,i,j,k,m-i-j-k,?_⟩
    unfold k j i b a
    omega

-- Necessary deadline cuts for arbitrary interleavings without hoisting.
-- Last three waves on each chain are Z, Q and final inverse.
def Cuts (m r p t : Nat) : Prop :=
  6 ≤ t ∧ 3*m+r ≤ (t-5)*p ∧ 8*m+r ≤ (t-3)*p

def latency (m r p : Nat) :=
  if 3*m+r ≤ p then 6 else if 8*m+r ≤ 4*p then 7 else 8

theorem lower (m r p t : Nat) (h : Cuts m r p t) : latency m r p ≤ t := by
  unfold latency
  by_cases a : t = 6
  · subst t
    simp [Cuts] at h
    split <;> omega
  by_cases b : t = 7
  · subst t
    simp [Cuts] at h
    split <;> try omega
    split <;> omega
  unfold Cuts at h
  split <;> try omega
  split <;> omega

-- Eight-wave witness: A,D then both seed copies, H,E then U,L,
-- then B, Z, Q, final inverse.
theorem attained (m r p : Nat) (hr : r ≤ m) (hp : 2*m ≤ p) :
    (latency m r p = 6 ∧ Six m r p 0 0) ∨
    (latency m r p = 7 ∧ Seven m r p) ∨
    (latency m r p = 8 ∧ 2*m ≤ p ∧ m+r ≤ p) := by
  rw [six_iff,seven_iff m r p hr hp]
  unfold latency
  split <;> try omega
  split <;> omega

theorem threePrimes :
    [latency 3 3 6,latency 3 3 9,latency 3 3 12] = [8,7,6] ∧
    [latency 3 0 6,latency 3 0 9,latency 3 0 12] = [7,6,6] ∧
    [advance 3 0 6,advance 3 0 7,advance 3 0 8,advance 3 0 9] = [6,3,1,0] := by decide

-- Precomputation has two constraints. One completed transform occupies
-- one row at seed release and consumes one otherwise idle transform slot.
theorem storage (m r p slots spare bytes row : Nat) (hr : r ≤ m) (hp : 2*m ≤ p) :
    (∃ a b, Six m r p a b ∧ a+b ≤ slots ∧ a+b ≤ spare ∧ (a+b)*row ≤ bytes) ↔
    advance m r p ≤ slots ∧ advance m r p ≤ spare ∧ advance m r p * row ≤ bytes := by
  obtain ⟨⟨a,b,ok,h⟩,lower⟩ := minimum m r p hr hp
  constructor
  · rintro ⟨i,j,fit,space,time,cost⟩
    have small := lower i j fit
    exact ⟨Nat.le_trans small space,Nat.le_trans small time,
      Nat.le_trans (Nat.mul_le_mul_right row small) cost⟩
  · intro bounds
    exact ⟨a,b,ok,by omega,by omega,by rw [h]; exact bounds.2.2⟩

-- For a cut with live rows and no recomputation, at least this many
-- whole rows must be reloaded in the whole-row storage model.
theorem spill {m r p a b keep evict slots : Nat} (hr : r ≤ m) (hp : 2*m ≤ p)
    (ok : Six m r p a b) (alloc : a+b = keep+evict) (cap : keep ≤ slots) :
    advance m r p - slots ≤ evict := by
  have := (minimum m r p hr hp).2 a b ok
  omega

-- General time bound under an explicit bandwidth ceiling and compulsory
-- input traffic. No additive assumption about overlapping communication.
theorem bandwidth {wall wave span traffic rate : Nat}
    (path : span*wave ≤ wall) (io : traffic ≤ wall*rate) (hr : 0 < rate) :
    max (span*wave) ((traffic+(rate-1))/rate) ≤ wall := by
  have h : (traffic+(rate-1))/rate < wall+1 := by
    rw [Nat.div_lt_iff_lt_mul hr,Nat.add_mul,Nat.one_mul]
    omega
  omega

-- If a wave is removed, the extra non-overlapped cost must be smaller.
theorem crossover (span wave shared old : Nat) :
    span*wave+shared < (span+1)*wave+old ↔ shared < wave+old := by
  rw [Nat.add_mul,Nat.one_mul]
  omega

-- Aligned row bases in a modulo-indexed cache. Adding one line of
-- padding rotates the set used by corresponding lines of adjacent rows.
theorem aligned (i stride sets offset : Nat) :
    (i*(stride*sets)+offset)%sets = offset%sets := by
  rw [← Nat.mul_assoc, Nat.mul_comm (i*stride), Nat.mul_add_mod]

theorem rotate (i stride sets offset : Nat) :
    (i*(stride*sets+1)+offset)%sets = (i+offset)%sets := by
  rw [Nat.mul_add,Nat.mul_one,Nat.add_assoc,aligned]

theorem rotatedDistinct {i j sets : Nat} (hi : i < sets) (hj : j < sets)
    (stride offset : Nat) (same : (i*(stride*sets+1)+offset)%sets =
      (j*(stride*sets+1)+offset)%sets) : i = j := by
  rw [rotate,rotate] at same
  have h := congrArg (fun x => (x+(sets-offset%sets))%sets) same
  rw [Nat.mod_add_mod,Nat.mod_add_mod,Nat.add_assoc,Nat.add_assoc,
      ← Nat.add_mod_mod i,← Nat.add_mod_mod j] at h
  have hlt := Nat.mod_lt offset (show 0 < sets by omega)
  have eq : ∀ k : Nat, (k+(offset+(sets-offset%sets))%sets)%sets = k%sets := by
    intro k
    rw [← Nat.mod_add_mod offset, show offset%sets+(sets-offset%sets) = sets by omega, Nat.mod_self,Nat.add_zero]
  rw [eq,eq,Nat.mod_eq_of_lt hi,Nat.mod_eq_of_lt hj] at h
  exact h

-- A job is labelled by the number of transforms strictly downstream
-- on a longest path. A legal wave cannot contain a job whose tail
-- would run past the end of the schedule.
abbrev Profile := List (List Nat)
def legal (p : Nat) : Profile → Prop
  | [] => True
  | w::ws => w.length ≤ p ∧ (∀ d ∈ w, d ≤ ws.length) ∧ legal p ws

def due (d : Nat) : Profile → Nat
  | [] => 0
  | w::ws => (w.filter (fun x => decide (d ≤ x))).length + due d ws

theorem deadline {p : Nat} (d : Nat) (ws : Profile) (ok : legal p ws) :
    due d ws ≤ (ws.length-d)*p := by
  induction ws with
  | nil => simp [due]
  | cons w ws ih =>
    simp only [legal] at ok
    have r := ih ok.2.2
    simp only [due,List.length_cons]
    by_cases h : d ≤ ws.length
    · rw [show ws.length+1-d = 1+(ws.length-d) by omega, Nat.add_mul, Nat.one_mul]
      exact Nat.add_le_add (Nat.le_trans (List.length_filter_le _ _) ok.1) r
    · have none : w.filter (fun x => decide (d ≤ x)) = [] := by
        apply List.filter_eq_nil_iff.mpr
        intro x hx
        have := ok.2.1 x hx
        simp [show ¬ d ≤ x by omega]
      rw [none,List.length_nil,Nat.zero_add]
      exact Nat.le_trans r (Nat.mul_le_mul_right _ (by omega))

theorem profileLower {m r p : Nat} (hm : 0 < m) (ws : Profile)
    (ok : legal p ws) (first : 3*m+r ≤ due 5 ws)
    (middle : 8*m+r ≤ due 3 ws) : latency m r p ≤ ws.length := by
  have h := Nat.le_trans first (deadline 5 ws ok)
  have len : 6 ≤ ws.length := by
    apply Classical.byContradiction
    intro hshort
    rw [show ws.length-5=0 by omega,Nat.zero_mul] at h
    omega
  exact lower _ _ _ _ ⟨len,h,Nat.le_trans middle (deadline 3 ws ok)⟩

-- Fixed-wave roofline model. c is the compute time of one transform
-- in isolation; b is compulsory bytes per transform divided by the
-- sustained bandwidth of the whole group, in common time units.
def wave (workers c b : Nat) := max c (workers*b)
def pairTime (m c b : Nat) :=
  4*wave (2*m) c b + 3*wave m c b
def tripleTime (m c b : Nat) :=
  2*wave (3*m) c b + wave (2*m) c b + 3*wave m c b

-- Exact time saved, before synchronization or extra traffic.
theorem saving (m c b : Nat) :
    pairTime m c b = tripleTime m c b + min c (3*(c-2*(m*b))) := by
  unfold pairTime tripleTime wave
  rw [Nat.mul_assoc 2, Nat.mul_assoc 3 m b]
  omega

theorem faster (m c b : Nat) :
    tripleTime m c b < pairTime m c b ↔ 2*(m*b) < c := by
  rw [saving]
  omega

theorem overhead (m c b pairExtra tripleExtra : Nat) :
    tripleTime m c b + tripleExtra < pairTime m c b + pairExtra ↔
    tripleExtra < min c (3*(c-2*(m*b))) + pairExtra := by
  rw [saving]
  omega

-- For the three-prime schedule all nine workers can be busy but
-- there is no speedup once aggregate bandwidth is saturated by six.
theorem saturation (m c b : Nat) (sat : c ≤ 2*(m*b)) :
    pairTime m c b = tripleTime m c b := by
  rw [saving]
  omega

-- The equal-grid kernel reuses the unscaled seed spectrum
-- when multiplying by the divisor, and retains the lower product
-- unreduced until adding the correction. Boundaries agree exactly.
theorem delayedReduction (u v x y p : Nat) :
    (u*v+x*y)%p = ((u*v)%p+(x*y)%p)%p := Nat.add_mod _ _ _

-- A contiguous row can cost at most one additional line if unaligned.
theorem lineSpan (bytes line offset : Nat) (pos : 0 < line) (inside : offset < line) :
    (bytes+offset+(line-1))/line ≤ (bytes+(line-1))/line+1 := by
  apply Nat.le_trans (Nat.div_le_div_right (show bytes+offset+(line-1) ≤ bytes+(line-1)+line by omega))
  rw [Nat.add_div_right _ pos]
  exact Nat.le_refl _

end Wavefront
