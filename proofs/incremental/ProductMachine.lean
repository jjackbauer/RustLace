import ProductInformation
set_option autoImplicit false
namespace Incremental.Products.Information

variable {sites : List Nat} {x : Values} {k i : Nat} {r : Rat}

-- A finite table is needed only in the visible case.
def table (sites : List Nat) (vs : List Rat) : Values :=
  fun j => ((sites.zip vs).lookup j).getD 0

theorem table_map (x : Values) (m : i ∈ sites) :
    table sites (sites.map x) i = x i := by
  induction sites with
  | nil => simp at m
  | cons a l ih =>
    by_cases e : i = a
    · simp [table,e]
    · have ne : (i == a) = false := by simpa using e
      have mem : i ∈ l := (List.mem_cons.mp m).resolve_left e
      simpa [table,List.lookup_cons,ne] using ih mem

def advance (sites : List Nat) (remaining : Nat) (q : Key) (w : Write) : Key :=
  match q with
  | .blocked => .blocked
  | .boundary z c =>
    if w.1 ∈ z ∧ w.2 ≠ 0 then .boundary (z.erase w.1) (w.2 * c) else .blocked
  | .visible vs => summary sites remaining (put (table sites vs) w)

def read (q : Key) : Rat :=
  match q with
  | .blocked => 0
  | .boundary z c => if z.isEmpty then c else 0
  | .visible vs => total (· * ·) (1 : Rat) vs

theorem read_summary (sites : List Nat) (k : Nat) (x : Values) :
    read (summary sites k x) = prod sites x := by
  have hp : probe sites x [] = prod sites x := by simp [probe]
  by_cases e : zeros sites x = []
  · cases k <;> simp [summary,e,read,hp,prod]
  have out : ¬ zeros sites x ⊆ [] := by simpa using e
  have hz := hp.symm.trans (hidden out)
  unfold summary
  dsimp only
  split
  · exact hz.symm
  · split
    · simp [read,e,hz]
    · rfl

-- Each write can remove at most one zero position.
theorem untouched_zeros (hd : sites.Nodup) (w : Write) :
    (zeros sites x).erase w.1 ⊆ zeros sites (put x w) := by
  intro a h
  obtain ⟨m,e⟩ := mem_zeros.mp (List.erase_subset h)
  by_cases ne : a = w.1
  · subst a
    exact False.elim ((zeros_nodup (x := x) hd).not_mem_erase h)
  exact mem_zeros.mpr ⟨m,by simp [put,ne,e]⟩

theorem repaired (hd : sites.Nodup) (hi : i ∈ zeros sites x) (hr : r ≠ 0) :
    zeros sites (put x (i,r)) = (zeros sites x).erase i ∧
    probe sites (put x (i,r)) ((zeros sites x).erase i) =
      r * probe sites x (zeros sites x) := by
  have dist := zeros_nodup (x := x) hd
  constructor
  · rw [dist.erase_eq_filter]
    unfold zeros
    rw [List.filter_filter]
    apply List.filter_congr
    intro j _
    by_cases e : j = i <;> simp [put,e,hr]
  · rw [remove_one hd (mem_zeros.mp hi).1 dist.not_mem_erase]
    have eq : replace (put x (i,r)) (i :: (zeros sites x).erase i) ones =
        replace x (zeros sites x) ones := by
      funext j
      by_cases e : j = i
      · subst j
        simp [replace,hi]
      · simp [put,replace,e,List.mem_erase_of_ne e]
    unfold probe
    rw [eq]
    simp [put]

theorem advance_correct (hd : sites.Nodup) (k : Nat) (x : Values) (w : Write) :
    advance sites k (summary sites (k+1) x) w = summary sites k (put x w) := by
  have dist := zeros_nodup (x := x) hd
  unfold summary
  dsimp only
  split
  · next big =>
      have below := List.le_length_erase (l := zeros sites x) (a := w.1)
      have le := (show ((zeros sites x).erase w.1).Nodup from
        List.Pairwise.sublist List.erase_sublist dist).length_le_of_subset (untouched_zeros hd w)
      rw [if_pos (by omega : (zeros sites (put x w)).length > k)]
      rfl
  · split
    · next eq =>
      rcases w with ⟨j,v⟩
      by_cases useful : j ∈ zeros sites x ∧ v ≠ 0
      · obtain ⟨hz,hp⟩ := repaired hd useful.1 useful.2
        have len := List.length_erase_of_mem useful.1
        simp [advance,useful.1,useful.2,hz,hp,len,eq]
      · have sub : zeros sites x ⊆ zeros sites (put x (j,v)) := by
          intro a m
          obtain ⟨mem,zero⟩ := mem_zeros.mp m
          apply mem_zeros.mpr
          refine ⟨mem,?_⟩
          by_cases e : a = j
          · subst a
            have hv : v = 0 := Classical.byContradiction fun h => useful ⟨m,h⟩
            simp [put,hv]
          · simp [put,e,zero]
        have le := dist.length_le_of_subset sub
        have big : (zeros sites (put x (j,v))).length > k := by omega
        simp only [advance, if_neg useful, if_pos big]
    · change summary sites k (put (table sites (sites.map x)) w) = summary sites k (put x w)
      apply (classification hd).mp
      intro s _ v
      unfold prod
      apply congrArg (total (· * ·) (1 : Rat))
      exact List.map_congr_left fun j m => by simp only [replace,put,table_map x m]

def runKey (sites : List Nat) : Nat → Key → List Write → Key
  | _, q, [] => q
  | 0, q, _ :: _ => q
  | k+1, q, w :: ws => runKey sites k (advance sites k q w) ws

theorem machine_correct (hd : sites.Nodup) (ws : List Write) (le : ws.length ≤ k) :
    read (runKey sites k (summary sites k x) ws) = prod sites (ws.foldl put x) := by
  induction ws generalizing k x with
  | nil => simpa only [runKey, List.foldl_nil] using read_summary sites k x
  | cons w ws ih =>
    cases k with
    | zero => simp at le
    | succ n =>
      rw [runKey, advance_correct hd, List.foldl_cons]
      exact ih (by simpa using le)

end Incremental.Products.Information
