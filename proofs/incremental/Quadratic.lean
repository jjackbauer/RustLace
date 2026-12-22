import Geodesic
import Information
set_option autoImplicit false
namespace Migration.Quadratic
open Network

-- A fixed integer scale is carried alongside. Values newest first.
abbrev Vec := Int × Int × Int
def op (x y z : Int) := z = x+y ∨ z = x-y ∨ z = y-x
def edit (x y : Vec) :=
  (x.2 = y.2 ∧ (op x.1 x.2.1 y.1 ∨ op x.1 x.2.2 y.1)) ∨
  (x.1 = y.1 ∧ x.2.2 = y.2.2 ∧ (op x.2.1 x.1 y.2.1 ∨ op x.2.1 x.2.2 y.2.1)) ∨
  (x.1 = y.1 ∧ x.2.1 = y.2.1 ∧ (op x.2.2 x.1 y.2.2 ∨ op x.2.2 x.2.1 y.2.2))

theorem symmetric {x y : Vec} (h : edit x y) : edit y x := by
  unfold edit op at *
  grind

inductive Stage where | samples | older | both | row
  deriving DecidableEq
open Stage

def code : Stage → Vec → Vec
  | samples, x => x
  | older, (a,b,c) => (a,b,b-c)
  | both, (a,b,c) => (a,a-b,b-c)
  | row, (a,b,c) => (a,a-b,(a-b)-(b-c))

def decode : Stage → Vec → Vec
  | samples, x => x
  | older, (a,b,u) => (a,b,b-u)
  | both, (a,v,u) => (a,a-v,a-v-u)
  | row, (a,v,w) => (a,a-v,a-v-v+w)

theorem inverse (i : Stage) (x : Vec) : decode i (code i x) = x := by
  obtain ⟨a,b,c⟩ := x
  cases i <;> simp [code,decode] <;> omega

theorem allPairs (i j : Stage) : Factors (code i) (code j) := by
  intro x y h
  have := congrArg (decode i) h
  rw [inverse,inverse] at this; rw [this]

def index : Stage → Nat
  | samples => 0 | older => 1 | both => 2 | row => 3

def distance : Distance Stage where
  cost x y := (index x - index y) + (index y - index x)
  refl := by simp
  pos := by intro x y; cases x <;> cases y <;> simp [index]
  tri := by intro x y z; omega

-- Programs are fixed sequences of unit edits. Intermediate registers
-- may hold any triples, including states outside the four named stages.
abbrev Encoding := Vec → Vec
inductive Program : Encoding → Encoding → Nat → Prop where
  | same (x) : Program x x 0
  | step {x y z n} : (∀ v, edit (x v) (y v)) → Program y z n → Program x z (n+1)

theorem append {x y z : Encoding} {m n : Nat} (a : Program x y m) (b : Program y z n) :
    Program x z (m+n) := by
  induction a with
  | same => simpa using b
  | step e _ ih => rw [Nat.succ_add]; exact .step e (ih b)

-- A witness and a potential certify lower bounds even for unnamed temporaries.
def start : Vec := (0,1,0)
def finish : Vec := (0,-1,-2)

theorem separate (x : Vec) (p : edit start x) (q : edit finish x) : False := by
  obtain ⟨a,b,c⟩ := x
  simp only [edit,op,start,finish,Prod.mk.injEq] at p q
  omega

open Classical in
noncomputable def level (x : Vec) : Nat :=
  if x = start then 0 else if x = finish then 3 else if edit start x then 1 else 2

theorem ends : ¬edit start finish := by simp [edit,start,finish]

theorem lip {x y : Vec} (e : edit x y) : level y ≤ level x + 1 := by
  unfold level
  have t := symmetric e
  have h := ends
  have no := separate x
  grind

theorem levels (i : Stage) : level (code i start) = index i := by
  cases i <;> simp [level,code,start,index,finish,edit,op]

theorem bound {x y : Encoding} {n : Nat} (p : Program x y n) :
    level (y start) ≤ level (x start)+n ∧ level (x start) ≤ level (y start)+n := by
  induction p with
  | same => simp
  | step e _ ih =>
    have h := lip (e start)
    have t := lip (symmetric (e start))
    omega

theorem minimum (i j : Stage) (n : Nat) (p : Program (code i) (code j) n) :
    distance.cost i j ≤ n := by
  have h := bound p
  rw [levels,levels] at h
  simp only [distance]; omega


theorem unit (i j : Stage) (d : distance.cost i j = 1) : ∀ v, edit (code i v) (code j v) := by
  rintro ⟨a,b,c⟩
  cases i <;> cases j <;> simp [distance,index] at d
  all_goals simp only [edit,op,code,Prod.mk.injEq]; grind

theorem exactlyAdjacent (i j : Stage) (n : Nat) :
    Canonical distance i j n ↔ n = 1 ∧ distance.cost i j = 1 := by
  constructor
  · rintro ⟨ne,rfl,strict⟩
    have aux (k : Stage) : k = i ∨ k = j ∨
        distance.cost i j < distance.cost i k + distance.cost k j := by
      by_cases h : k = i
      · exact .inl h
      by_cases e : k = j
      · exact .inr (.inl e)
      exact .inr (.inr (strict k h e))
    have a := aux older
    have b := aux both
    cases i <;> cases j <;> simp [distance,index] at *
  · rintro ⟨rfl,h⟩
    refine ⟨fun e => ?_,h.symm,?_⟩
    · subst j; rw [distance.refl] at h; contradiction
    intro k a b
    have := distance.pos i k (Ne.symm a)
    have := distance.pos k j b
    omega

theorem routeProgram {i j : Stage} {n : Nat} (r : Route (Canonical distance) i j n) :
    Program (code i) (code j) n := by
  induction r with
  | stay => exact .same _
  | hop _ edge _ ih =>
    obtain ⟨rfl,h⟩ := (exactlyAdjacent ..).mp edge
    rw [Nat.add_comm]
    exact .step (unit _ _ h) ih

theorem optimal (i j : Stage) :
    Program (code i) (code j) (distance.cost i j) ∧
    ∀ n, Program (code i) (code j) n → distance.cost i j ≤ n :=
  ⟨routeProgram (enough distance i j),minimum i j⟩

theorem differentCosts :
    Canonical (uniform Stage) samples row 1 ∧
    ¬Canonical distance samples row 3 ∧ distance.cost samples row = 3 := by
  rw [exactlyAdjacent]
  exact ⟨allRequired (by decide),by decide,rfl⟩
end Migration.Quadratic
