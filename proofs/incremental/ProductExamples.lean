import ProductDistance
import ProductDeltas

namespace Incremental.Products.Information.Examples
private def a : Values := fun i => if i = 0 then 0 else if i = 1 then 2 else 6
private def b : Values := fun i => if i = 0 then 0 else if i = 1 then 3 else 4
private def sites := [0,1,2]

-- Both triples have one zero and remaining product twelve.
example : SameTraces sites 1 a b := by
  apply (trace_classification (by decide : sites.Nodup)).mpr
  decide +kernel

example : firstDifference sites a b = 2 := by decide +kernel
example : read (runKey sites 2 (summary sites 2 a) [(0,1),(1,1)]) = 6 := by decide +kernel
example : read (runKey sites 2 (summary sites 2 b) [(0,1),(1,1)]) = 4 := by decide +kernel

-- The remaining budget is exhausted by a write that leaves zero in place.
example : advance sites 0 (summary sites 1 a) (1,7) = .blocked := by decide +kernel

-- With valid old values, the same aggregate can survive repeated zero
-- crossings even when a nonzero occurrence changes behind a zero.
example : Deltas.value ([(2,5),(0,1),(6,0),(0,-2)].foldl
    (fun q e => Deltas.update q e.1 e.2) (Deltas.init sites a)) = -10 := by decide +kernel
end Incremental.Products.Information.Examples
