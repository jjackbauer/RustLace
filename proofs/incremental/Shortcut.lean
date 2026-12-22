import Triangle
set_option autoImplicit false
namespace Triangle

def shift (x : Row) : Row
  | 0 => 0
  | j+1 => x j
def D (x : Row) : Row := fun j => x j - shift x j

theorem shiftDelta (k i : Nat) : shift (delta k i) = delta k (i+1) := by
  induction k generalizing i with
  | zero => funext j; cases j <;> simp [delta,shift,I]
  | succ k ih =>
    funext j
    have a := congrFun (ih i) j
    have b := congrFun (ih (i+1)) j
    cases j <;> simp only [shift,delta] at * <;> omega

theorem Ddelta (k i : Nat) : D (delta k i) = delta (k+1) i := by
  funext j; unfold D; rw [shiftDelta]; rfl

def lift (A : Matrix) : Matrix
  | 0 => I 0
  | i+1 => D (A i)

theorem liftMix {x y z : Row} (h : mix x y z) : mix (D x) (D y) (D z) := by
  rcases h with h|h|h
  · left; intro j; cases j <;> simp only [D,shift,h] <;> omega
  · right; left; intro j; cases j <;> simp only [D,shift,h] <;> omega
  · right; right; intro j; cases j <;> simp only [D,shift,h] <;> omega

theorem liftPath {A B : Matrix} {d n : Nat} (p : Path d unrestricted A B n) :
    Path (d+1) unrestricted (lift A) (lift B) n := by
  induction p with
  | nil => exact .nil _
  | @step A B C i j n e _ ih =>
    refine .step (B := lift B) (i := i+1) (j := j+1)
      ⟨Nat.succ_le_succ e.dst,Nat.succ_le_succ e.src,by have := e.distinct; omega,
       trivial,liftMix e.op,?_⟩ ih
    intro k le ne
    cases k with
    | zero => rfl
    | succ k => simp only [lift,e.fixed k (by omega) (by omega)]

def Saves (d saving : Nat) := ∃ A n, Path d unrestricted I A n ∧ Goal d A ∧ n+saving ≤ T d

theorem extend {d saving : Nat} (h : Saves d saving) : Saves (d+1) saving := by
  obtain ⟨A,n,p,g,cost⟩ := h
  have eq : layer 1 = lift I := by
    funext i
    cases i with
    | zero => rfl
    | succ i =>
      simp only [layer,Nat.min_eq_left (show 1 ≤ i+1 by omega),Nat.add_sub_cancel,lift]
      exact (Ddelta 0 i).symm
  have a := relax (trianglePrefix (d+1) 1 (by omega))
  rw [eq,Nat.add_sub_cancel,T,Nat.add_sub_cancel_left] at a
  refine ⟨lift A,_,concat a (liftPath p),?_,by rw [T]; omega⟩
  intro i hi
  cases i with
  | zero => rfl
  | succ i => simp only [lift,g i (by omega),target,Ddelta]

theorem propagate {d m saving : Nat} (h : Saves d saving) (le : d ≤ m) : Saves m saving := by
  induction le with
  | refl => exact h
  | step _ ih => exact extend ih

-- Every interval of the standard sweep is a shortest down-only migration.
theorem segment {A B C : Matrix} {d a b c n : Nat}
    (pre : Path d down I A a) (_midpath : Path d down A B b) (post : Path d down B C c)
    (g : Goal d C) (total : a+b+c = T d) (alt : Path d down A B n) : b ≤ n := by
  have := optimalDown (concat (concat pre alt) post) g
  omega
end Triangle
