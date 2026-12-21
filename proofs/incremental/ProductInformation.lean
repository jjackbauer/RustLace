import Products
set_option autoImplicit false
namespace Incremental.Products.Information

-- Independent occurrence positions, exact rational values. A write supplies
-- the index and the new value. No access to the old factor is assumed.
abbrev Values := Nat → Rat
def prod (sites : List Nat) (x : Values) := total (· * ·) (1 : Rat) (sites.map x)
def zeros (sites : List Nat) (x : Values) := sites.filter fun i => decide (x i = 0)
def replace (x : Values) (s : List Nat) (v : Values) : Values :=
  fun i => if i ∈ s then v i else x i
def ones : Values := fun _ => 1
def probe (sites : List Nat) (x : Values) (s : List Nat) :=
  prod sites (replace x s ones)

variable {sites s : List Nat} {x y : Values} {i k : Nat}

theorem zeros_nodup (h : sites.Nodup) : (zeros sites x).Nodup :=
  List.Pairwise.sublist List.filter_sublist h

@[simp] theorem mem_zeros : i ∈ zeros sites x ↔ i ∈ sites ∧ x i = 0 := by
  simp [zeros]

-- A probe sets the requested occurrences to one. Every response factors
-- into the probe and a multiplier that depends only on the writes.
theorem response (sites s : List Nat) (x v : Values) :
    prod sites (replace x s v) =
      probe sites x s * prod sites (replace ones s v) := by
  unfold probe prod
  induction sites with
  | nil => simp [total]
  | cons a t ih =>
    simp only [List.map_cons, total, ih]
    by_cases ha : a ∈ s
    · simp only [replace, ha, if_true, ones, Rat.one_mul]
      rw [← Rat.mul_assoc, Rat.mul_comm (v a), Rat.mul_assoc]
    · simp [replace, ha, ones, Rat.mul_assoc]

theorem exposed : probe sites x s ≠ 0 ↔ zeros sites x ⊆ s := by
  unfold probe prod
  have h := zero_iff (· * ·) (1 : Rat) 0 (by decide)
    (fun _ _ => Rat.mul_eq_zero) (sites.map (replace x s ones))
  rw [Ne, h, List.mem_map]
  constructor
  · intro hn j hj
    obtain ⟨m,e⟩ := mem_zeros.mp hj
    apply Classical.byContradiction
    intro out
    exact hn ⟨j,m,by simp [replace,out,e]⟩
  · rintro sub ⟨j,m,e⟩
    by_cases hj : j ∈ s
    · simp [replace,hj,ones] at e
    · exact hj (sub (mem_zeros.mpr ⟨m,by simpa [replace,hj] using e⟩))

theorem hidden (h : ¬ zeros sites x ⊆ s) : probe sites x s = 0 :=
  Classical.byContradiction fun hn => h (exposed.mp hn)

theorem same_probe (h : ∀ j ∈ sites, j ∈ s ↔ j ∈ (zeros sites x)) :
    probe sites x s = probe sites x (zeros sites x) := by
  unfold probe prod
  apply congrArg (total (· * ·) (1 : Rat))
  exact List.map_congr_left fun j m => by simp only [replace, h j m]

-- One additional probe after neutralizing all zeros recovers a factor.
theorem remove_one (hd : sites.Nodup) (m : i ∈ sites) (out : i ∉ s) :
    probe sites x s = x i * probe sites x (i :: s) := by
  induction sites with
  | nil => simp at m
  | cons a t ih =>
    obtain ⟨fresh,dist⟩ := List.nodup_cons.mp hd
    have step (w : List Nat) :
        probe (a :: t) x w = replace x w ones a * probe t x w := rfl
    rw [step,step]
    rcases List.mem_cons.mp m with e | hm
    · subst a
      have tailEq : probe t x (i :: s) = probe t x s := by
        unfold probe prod
        apply congrArg (total (· * ·) (1 : Rat))
        exact List.map_congr_left fun j hj => by
          have ne : j ≠ i := fun eq => fresh (eq ▸ hj)
          simp [replace,ne]
      rw [tailEq]
      simp [replace,ones,out]
    · have ne : a ≠ i := fun eq => fresh (eq.symm ▸ hm)
      rw [ih dist hm]
      have eq : replace x (i :: s) ones a = replace x s ones a := by simp [replace,ne]
      rw [eq, ← Rat.mul_assoc, Rat.mul_comm _ (x i), Rat.mul_assoc]

def SameProbes (sites : List Nat) (k : Nat) (x y : Values) :=
  ∀ s : List Nat, s.length ≤ k → probe sites x s = probe sites y s

def SameAnswers (sites : List Nat) (k : Nat) (x y : Values) :=
  ∀ s : List Nat, s.length ≤ k → ∀ v : Values,
    prod sites (replace x s v) = prod sites (replace y s v)

theorem probes_complete : SameAnswers sites k x y ↔ SameProbes sites k x y := by
  constructor
  · exact fun h w hw => h w hw ones
  · intro h w hw v
    rw [response,response sites w y,h w hw]

theorem supports (hd : sites.Nodup) (h : SameProbes sites k x y)
    (hx : (zeros sites x).length ≤ k) : zeros sites x = zeros sites y := by
  have sub : zeros sites y ⊆ zeros sites x := by
    apply exposed.mp
    rw [← h _ hx]
    exact exposed.mpr (fun _ m => m)
  have hy := Nat.le_trans ((zeros_nodup hd).length_le_of_subset sub) hx
  have back : zeros sites x ⊆ zeros sites y := by
    apply exposed.mp
    rw [h _ hy]
    exact exposed.mpr (fun _ m => m)
  apply List.filter_congr
  intro j m
  apply Bool.eq_iff_iff.mpr
  simp only [decide_eq_true_eq]
  exact ⟨fun e => (mem_zeros.mp (back (mem_zeros.mpr ⟨m,e⟩))).2,
         fun e => (mem_zeros.mp (sub (mem_zeros.mpr ⟨m,e⟩))).2⟩

theorem recover_all (hd : sites.Nodup) (h : SameProbes sites k x y)
    (hx : (zeros sites x).length < k) : sites.map x = sites.map y := by
  have same := supports hd h (Nat.le_of_lt hx)
  apply List.map_congr_left
  intro j m
  by_cases hj : j ∈ zeros sites x
  · exact (mem_zeros.mp hj).2.trans (mem_zeros.mp (same ▸ hj : j ∈ zeros sites y)).2.symm
  have eq := h _ (Nat.le_of_lt hx)
  have more := h (j :: zeros sites x) (by simp; omega)
  have nz : probe sites y (j :: zeros sites x) ≠ 0 := by
    rw [← more]
    exact exposed.mpr (List.subset_cons_of_subset _ (List.Subset.refl _))
  rw [remove_one hd m hj, remove_one (x := y) hd m hj, more] at eq
  exact (Rat.mul_div_cancel nz).symm.trans
    ((congrArg (fun q => q / probe sites y (j :: zeros sites x)) eq).trans (Rat.mul_div_cancel nz))

-- At the boundary a successful probe must spend all its writes on zeros.
theorem tight (hd : sites.Nodup) (hx : (zeros sites x).length = k)
    (hs : s.length ≤ k) (sub : zeros sites x ⊆ s) :
    probe sites x s = probe sites x (zeros sites x) := by
  apply same_probe
  intro j _
  refine ⟨fun m => ?_,fun m => sub m⟩
  apply Classical.byContradiction
  intro out
  have distinct : (j :: zeros sites x).Nodup :=
    List.nodup_cons.mpr ⟨out, zeros_nodup hd⟩
  have larger : j :: zeros sites x ⊆ s := by
    intro a ha
    rcases List.mem_cons.mp ha with e | mem
    · exact e.symm ▸ m
    · exact sub mem
  have := distinct.length_le_of_subset larger
  simp only [List.length_cons] at this
  omega

inductive Key where
  | blocked
  | boundary (positions : List Nat) (remaining : Rat)
  | visible (factors : List Rat)
  deriving DecidableEq, Repr

def summary (sites : List Nat) (k : Nat) (x : Values) : Key :=
  let z := zeros sites x
  if z.length > k then .blocked
  else if z.length = k then .boundary z (probe sites x z)
  else .visible (sites.map x)

theorem necessary (hd : sites.Nodup) (h : SameProbes sites k x y) :
    summary sites k x = summary sites k y := by
  by_cases hx : (zeros sites x).length > k
  · have hy : (zeros sites y).length > k := by
      apply Nat.lt_of_not_le
      intro le
      have rev : SameProbes sites k y x := fun w hw => (h w hw).symm
      rw [supports hd rev le] at le
      omega
    simp [summary,hx,hy]
  have same := supports hd h (by omega)
  unfold summary
  dsimp only
  rw [← same, h _ (by omega : (zeros sites x).length ≤ k)]
  by_cases eq : (zeros sites x).length = k
  · simp [eq]
  · rw [recover_all hd h (by omega)]

theorem sufficient (hd : sites.Nodup) (same : summary sites k x = summary sites k y) :
    SameProbes sites k x y := by
  intro w hw
  unfold summary at same
  dsimp only at same
  split at same <;> split at same <;> try contradiction
  · next hx hy =>
      have blocked (v : Values) (big : (zeros sites v).length > k) :
          probe sites v w = 0 := by
        apply hidden
        intro sub
        have := (zeros_nodup hd).length_le_of_subset sub
        omega
      rw [blocked x hx, blocked y hy]
  all_goals split at same <;> try contradiction
  all_goals split at same <;> try contradiction
  · simp only [Key.boundary.injEq] at same
    by_cases sub : zeros sites x ⊆ w
    · have sub' : zeros sites y ⊆ w := same.1 ▸ sub
      rw [tight hd (by assumption) hw sub, tight hd (by assumption) hw sub']
      exact same.2
    · have out : ¬ zeros sites y ⊆ w := same.1 ▸ sub
      rw [hidden sub, hidden out]
  · have eq := List.map_inj_left.mp (Key.visible.inj same)
    unfold probe prod
    apply congrArg (total (· * ·) (1 : Rat))
    exact List.map_congr_left fun j m => by simp only [replace, eq j m]

theorem classification (hd : sites.Nodup) :
    SameAnswers sites k x y ↔ summary sites k x = summary sites k y :=
  probes_complete.trans ⟨necessary hd, sufficient hd⟩

-- Sequences may repeat indices. A write replaces the current value.
abbrev Write := Nat × Rat
def put (x : Values) (w : Write) : Values :=
  fun i => if i = w.1 then w.2 else x i

def SameTraces (sites : List Nat) (k : Nat) (x y : Values) :=
  ∀ ws : List Write, ws.length ≤ k →
    prod sites (ws.foldl put x) = prod sites (ws.foldl put y)

theorem compose (x v : Values) (w : Write) (s : List Nat) :
    replace (put x w) s v =
      replace x (w.1 :: s) (fun i => if i ∈ s then v i else w.2) := by
  funext i
  by_cases hi : i ∈ s <;> simp [replace,put,hi]

theorem step (h : SameAnswers sites (k+1) x y) (w : Write) :
    SameAnswers sites k (put x w) (put y w) := by
  intro s hs v
  rw [compose,compose y]
  exact h _ (by simpa using hs) _

@[simp] theorem replace_nil (x v : Values) : replace x [] v = x := by
  funext i
  simp [replace]

theorem output (h : SameAnswers sites k x y) : prod sites x = prod sites y := by
  simpa using h [] (by simp) ones

theorem replay (x v : Values) (s : List Nat) :
    (s.map fun i => (i,v i)).foldl put x = replace x s v := by
  induction s generalizing x with
  | nil => simp
  | cons j js ih =>
    rw [List.map_cons, List.foldl_cons, ih]
    funext i
    by_cases eq : i = j <;> simp [put, replace, eq]

theorem traces_iff : SameTraces sites k x y ↔ SameAnswers sites k x y := by
  constructor
  · intro h s hs v
    have eq := h (s.map fun i => (i,v i)) (by simpa using hs)
    rwa [replay,replay] at eq
  · intro h ws
    induction ws generalizing k x y with
    | nil => exact fun _ => output h
    | cons w ws ih =>
      cases k with
      | zero => simp
      | succ n =>
        intro le
        exact ih (step h w) (by simpa using le)

theorem trace_classification (hd : sites.Nodup) :
    SameTraces sites k x y ↔ summary sites k x = summary sites k y :=
  traces_iff.trans (classification hd)

-- Equal summaries remain equal after any identical write with one less
-- unit of budget. This is what permits online state transitions.
theorem transition (hd : sites.Nodup)
    (eq : summary sites (k+1) x = summary sites (k+1) y) (w : Write) :
    summary sites k (put x w) = summary sites k (put y w) :=
  (classification hd).mp (step ((classification hd).mpr eq) w)

-- A fixed deterministic initial-state encoding answers all bounded traces
-- exactly iff it distinguishes at least the classes separated by summary.
def AnswersFrom {S : Type} (sites : List Nat) (k : Nat) (encode : Values → S) :=
  ∃ decode : S → List Write → Rat, ∀ x ws, ws.length ≤ k →
    decode (encode x) ws = prod sites (ws.foldl put x)

theorem minimal {S : Type} (hd : sites.Nodup) (encode : Values → S) :
    AnswersFrom sites k encode ↔
    ∀ x y, encode x = encode y → summary sites k x = summary sites k y := by
  constructor
  · rintro ⟨decode, sound⟩ a b eq
    apply (trace_classification hd).mp
    intro ws le
    rw [← sound a ws le, ← sound b ws le, eq]
  · intro refines
    classical
    let repr (s : S) : Values :=
      if h : ∃ v, encode v = s then Classical.choose h else ones
    refine ⟨fun s ws => prod sites (ws.foldl put (repr s)), ?_⟩
    intro v ws le
    have ex : ∃ t, encode t = encode v := ⟨v,rfl⟩
    have eq : encode (repr (encode v)) = encode v := by
      dsimp only [repr]
      rw [dif_pos ex]
      exact Classical.choose_spec ex
    exact (trace_classification hd).mpr (refines _ _ eq) ws le

theorem summary_suffices (hd : sites.Nodup) :
    AnswersFrom sites k (summary sites k) :=
  (minimal hd _).mpr fun _ _ eq => eq

end Incremental.Products.Information
