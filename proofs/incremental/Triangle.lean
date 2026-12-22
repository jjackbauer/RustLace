import Std
set_option autoImplicit false
namespace Triangle
abbrev Row := Nat → Int
abbrev Matrix := Nat → Row
def I : Matrix := fun i j => if i=j then 1 else 0

-- Rows are exact linear forms on samples, newest first.
def delta : Nat → Matrix
  | 0 => I
  | k+1 => fun i j => delta k i j - delta k (i+1) j

def target : Matrix := fun i => delta i 0

def mix (x y z : Row) := (∀ k, z k = x k + y k) ∨
  (∀ k, z k = x k - y k) ∨ (∀ k, z k = y k - x k)

abbrev Rule := Nat → Nat → Prop
def unrestricted : Rule := fun _ _ => True
def down : Rule := fun i j => j < i

structure Edit (d : Nat) (allow : Rule) (A B : Matrix) (i j : Nat) : Prop where
  dst : i ≤ d
  src : j ≤ d
  distinct : i ≠ j
  allowed : allow i j
  op : mix (A i) (A j) (B i)
  fixed : ∀ k, k ≤ d → k ≠ i → B k = A k

inductive Path (d : Nat) (allow : Rule) : Matrix → Matrix → Nat → Prop where
  | nil (A) : Path d allow A A 0
  | step {A B C i j n} : Edit d allow A B i j → Path d allow B C n → Path d allow A C (n+1)

def Goal (d : Nat) (A : Matrix) := ∀ i ≤ d, A i = target i

variable {A B C : Matrix} {d m n i j : Nat} {allow : Rule}

theorem concat (p : Path d allow A B m) (q : Path d allow B C n) :
    Path d allow A C (m+n) := by
  induction p with
  | nil => simpa using q
  | step e _ ih => rw [Nat.succ_add]; exact .step e (ih q)

theorem relax (p : Path d down A B n) : Path d unrestricted A B n := by
  induction p with
  | nil => exact .nil _
  | step e _ ih => exact .step ⟨e.dst,e.src,e.distinct,trivial,e.op,e.fixed⟩ ih

-- A layer of adjacent differences executes high indices first.
def layer (k : Nat) : Matrix := fun i => delta (min k i) (i-k)
def mid (d k r : Nat) : Matrix := fun i =>
  if r < i ∧ r < d then layer (k+1) i else layer k i

theorem layerStep (k r : Nat) (h : k ≤ r) (hr : r < d) :
    Edit d down (mid d k (r+1)) (mid d k r) (r+1) r := by
  refine ⟨by omega,by omega,by omega,by unfold down; omega,Or.inr (Or.inr ?_),?_⟩
  · intro l
    simp only [mid, if_pos (show r < r+1 ∧ r < d by omega),
      if_neg (show ¬(r+1 < r ∧ r+1 < d) by omega),
      if_neg (show ¬(r+1 < r+1 ∧ r+1 < d) by omega),layer]
    rw [Nat.min_eq_left (show k+1 ≤ r+1 by omega),Nat.min_eq_left h,
        Nat.min_eq_left (show k ≤ r+1 by omega),delta]
    rw [show r+1-(k+1) = r-k by omega,show r+1-k = r-k+1 by omega]
  · intro l _ hl; unfold mid; split <;> split <;> first | rfl | omega

theorem sweep (d k r : Nat) (hk : k ≤ r) (hr : r ≤ d) :
    Path d down (mid d k r) (mid d k k) (r-k) := by
  induction r with
  | zero =>
    have : k = 0 := by omega
    subst k; exact .nil _
  | succ r ih =>
    by_cases eq : k = r+1
    · subst k; rw [Nat.sub_self]; exact .nil _
    have prev : k ≤ r := by omega
    rw [show r+1-k = (r-k)+1 by omega]
    exact .step (layerStep k r prev hr) (ih prev (by omega))

def T : Nat → Nat
  | 0 => 0
  | k+1 => T k + (k+1)

theorem twice (k : Nat) : 2*T k = k*(k+1) := by
  induction k with
  | zero => rfl
  | succ k ih => rw [T,Nat.mul_add,ih]; grind

-- Only indices 0 through d are machine registers.
theorem trianglePrefix (d k : Nat) (le : k ≤ d) :
    Path d down I (layer k) (T d - T (d-k)) := by
  induction k with
  | zero =>
    have e : layer 0 = I := by funext i; simp [layer,delta]
    simp only [e,Nat.sub_zero,Nat.sub_self]; exact .nil _
  | succ k ih =>
    have a := sweep d k d (by omega) (by omega)
    have s : mid d k d = layer k := by funext i; unfold mid; split <;> first | rfl | omega
    have t : mid d k k = layer (k+1) := by
      funext i; unfold mid; split
      · rfl
      · by_cases u : i ≤ k
        · simp only [layer,Nat.min_eq_right u,Nat.min_eq_right (show i ≤ k+1 by omega),
            Nat.sub_eq_zero_of_le u,Nat.sub_eq_zero_of_le (show i ≤ k+1 by omega)]
        · exact False.elim (by omega)
    rw [s,t] at a
    have cost : T d - T (d-k) + (d-k) = T d - T (d-(k+1)) := by
      have e : T (d-k) = T (d-(k+1)) + (d-k) := by
        conv => lhs; rw [show d-k = (d-(k+1))+1 by omega,T]
        omega
      have mono (a b : Nat) (h : a ≤ b) : T a ≤ T b := by
        induction h with
        | refl => exact Nat.le_refl _
        | step _ ih => rw [T]; omega
      have := mono (d-k) d (by omega)
      omega
    rw [← cost]; exact concat (ih (by omega)) a

theorem upper (d : Nat) : ∃ A, Path d down I A (T d) ∧ Goal d A := by
  refine ⟨layer d,?_,?_⟩
  · simpa [T] using trianglePrefix d d (Nat.le_refl _)
  · intro i hi; simp [layer,target,Nat.min_eq_right hi,Nat.sub_eq_zero_of_le hi]

theorem outside (k i j : Nat) (h : i+k < j) : delta k i j = 0 := by
  induction k generalizing i with
  | zero => simp [delta,I,show i ≠ j by omega]
  | succ k ih => simp only [delta]; rw [ih i (by omega),ih (i+1) (by omega)]; rfl

theorem diagonal (k i : Nat) : delta k i (i+k) = (-1:Int)^k := by
  induction k generalizing i with
  | zero => simp [delta,I]
  | succ k ih =>
    simp only [delta]; rw [outside k i _ (by omega),show i+k.succ=i+1+k by omega,ih,Int.pow_succ]
    omega

theorem near (k i : Nat) : delta (k+1) i (i+k) = (k+1 : Int)*(-1:Int)^k := by
  induction k generalizing i with
  | zero => simp [delta,I]
  | succ k ih =>
    rw [delta]; dsimp only; rw [diagonal,show i+k.succ=i+1+k by omega,ih,Int.pow_succ]
    simp only [Int.natCast_succ]
    grind

def Tri (A : Matrix) (d : Nat) := ∀ i ≤ d, (A i i).natAbs = 1 ∧ ∀ j, i < j → A i j = 0
theorem identityTri (d : Nat) : Tri I d := by
  intro i _; simp [I]; intro j h; omega

theorem editTri (e : Edit d down A B i j) (h : Tri A d) : Tri B d := by
  have lt : j < i := e.allowed
  intro r hr
  by_cases eq : r = i
  · subst r
    obtain ⟨da,ua⟩ := h i hr
    obtain ⟨_,ub⟩ := h j e.src
    have z := ub i lt
    constructor
    · rcases e.op with a|a|a <;> rw [a,z] <;> simp [da]
    · intro k hk
      rcases e.op with a|a|a <;> rw [a,ua k hk,ub k (by omega)] <;> rfl
  · rw [e.fixed _ hr eq]; exact h r hr

def weight (A : Matrix) : Nat → Nat
  | 0 => 0
  | k+1 => weight A k + (A (k+1) k).natAbs

theorem grow (e : Edit d down A B i j) (h : Tri A d) (k : Nat) (le : k ≤ d) :
    weight B k ≤ weight A k + (if i ≤ k then 1 else 0) := by
  have lt : j < i := e.allowed
  induction k with
  | zero => simp [weight]
  | succ k ih =>
    rw [weight,weight]
    have prev := ih (by omega)
    by_cases eq : k+1 = i
    · subst i
      have bound : (A j k).natAbs ≤ 1 := by
        by_cases jk : j = k
        · subst j; exact Nat.le_of_eq (h k (by omega)).1
        · rw [(h j e.src).2 k (by omega)]; decide
      rw [if_neg (show ¬ k+1 ≤ k by omega)] at prev
      rcases e.op with a|a|a <;> rw [a] <;> split <;> omega
    · rw [e.fixed _ le eq]; split at prev <;> split <;> omega

theorem potential (p : Path d down A B n) (h : Tri A d) : weight B d ≤ weight A d+n := by
  induction p with
  | nil => exact Nat.le_refl _
  | step e _ ih =>
    have prev := ih (editTri e h)
    have w := grow e h d (Nat.le_refl _)
    split at w <;> omega

theorem finalWeight (goal : Goal d A) (k : Nat) (h : k ≤ d) : weight A k = T k := by
  induction k with
  | zero => rfl
  | succ k ih =>
    have v := near k 0
    rw [Nat.zero_add] at v
    rw [weight,ih (by omega),goal _ h,target,v,T]
    simp [Int.natAbs_mul,Int.natAbs_pow]
    omega

theorem zeroWeight (d : Nat) : weight I d = 0 := by
  induction d with
  | zero => rfl
  | succ k ih => simp [weight,ih,I]

theorem optimalDown (p : Path d down I A n) (goal : Goal d A) : T d ≤ n := by
  have v := potential p (identityTri d)
  rw [finalWeight goal d (Nat.le_refl _),zeroWeight] at v
  omega
end Triangle
