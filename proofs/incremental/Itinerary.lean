import Basis
set_option autoImplicit false
namespace Migration.Itinerary
open Foundations Foundations.Lifting Foundations.Lifting.Window Migration.Basis

-- Coordinates are mathematical objects. A change of chart does not
-- consume a sample. Only a tick changes the position in the sequence.
inductive State where
  | window (values : List Rat)
  | rowQ (values : List Rat)
  | rowZ (scale : Nat) (values : List Int)

def readRow (d : Nat) : State → List Rat
  | .window xs => lastTriangle d xs
  | .rowQ xs => xs
  | .rowZ c zs => unpack (c,zs)

inductive Event where | saveWindow | rational | integer | tick

def change (d : Nat) (x : State) : Event → State
  | .saveWindow => .window (recover (readRow d x))
  | .rational => .rowQ (readRow d x)
  | .integer =>
    let row := readRow d x
    let p := pack (denom row) row
    .rowZ p.1 p.2
  | .tick =>
    match x with
    | .rowZ c zs => .rowZ c (tickZ zs)
    | .rowQ xs => .rowQ (backStep xs)
    | .window xs => .window (recover (backStep (lastTriangle d xs)))

def elapsed : Event → Nat
  | .tick => 1
  | _ => 0

theorem eventLaw {f : Seq} {d : Nat} (hf : stable f d) (s : Nat) (x : State)
    (ok : readRow d x = right f s d) (e : Event) :
    readRow d (change d x e) = right f (s+elapsed e) d := by
  cases e with
  | saveWindow =>
    change lastTriangle d (recover (readRow d x)) = right f s d
    rw [ok,invert,build]
  | rational => exact ok
  | integer =>
    change unpack (pack (denom (readRow d x)) (readRow d x)) = right f s d
    rw [ok,rowScale hf]
    exact unpackPack _ (positive f d) _ ((sameScale hf s _).mpr (Nat.dvd_refl _))
  | tick =>
    cases x with
    | window xs =>
      change lastTriangle d (recover (backStep (lastTriangle d xs))) = right f (s+1) d
      change lastTriangle d xs = _ at ok
      rw [ok,next hf,invert,build]
    | rowQ xs =>
      change backStep xs = right f (s+1) d
      change xs = _ at ok
      rw [ok,next hf]
    | rowZ c zs =>
      change unpack (c,tickZ zs) = right f (s+1) d
      change unpack (c,zs) = _ at ok
      rw [tickExact,ok,next hf]

theorem arbitrary {f : Seq} {d : Nat} (hf : stable f d) (s : Nat)
    (x : State) (ok : readRow d x = right f s d) (events : List Event) :
    readRow d (events.foldl (change d) x) = right f (s+(events.map elapsed).sum) d := by
  induction events generalizing x s with
  | nil => exact ok
  | cons e rest ih =>
    rw [List.foldl_cons,ih _ _ (eventLaw hf s x ok e),List.map_cons,List.sum_cons,Nat.add_assoc]

theorem observation {f : Seq} {d : Nat} (hf : stable f d) (s : Nat)
    (events : List Event) :
    (readRow d (events.foldl (change d) (.window (seed f s d)))).headD 0 =
      f (s+d+(events.map elapsed).sum) := by
  rw [arbitrary hf s (.window (seed f s d)) (build f s d),rightHead]
  congr 1; omega

-- Even canonical scales cannot safely be dropped. Two constant
-- degree-zero streams have identical numerator rows, different values.
theorem metadata :
    let a : List Rat := [1]
    let b : List Rat := [1/2]
    (pack (denom a) a).2 = (pack (denom b) b).2 ∧ a ≠ b := by
  decide +kernel

end Migration.Itinerary
