import Triangle
set_option autoImplicit false
namespace Triangle
abbrev Form := List Row → Int
def Alt (f : Form) := ∀ (a : List Row) x y b,
  f (a ++ x::y::b) = -f (a ++ y::x::b)
def Lin (f : Form) := ∀ (a : List Row) (x y : Row) b,
  f (a ++ (fun j => x j - y j)::b) = f (a ++ x::b) - f (a ++ y::b)

def expand (j : Nat) (f : Form) (a : List Row) : Form
  | [] => 0
  | x::xs => x j * f (a ++ xs) - expand j f (a ++ [x]) xs

def det : Nat → Nat → Form
  | _,0 => fun xs => if xs = [] then 1 else 0
  | j,n+1 => expand j (det (j+1) n) []

theorem altExpand (j : Nat) (f : Form) (h : Alt f) (a b : List Row) (x y : Row) (c : List Row) :
    expand j f a (b ++ x::y::c) = -expand j f a (b ++ y::x::c) := by
  induction b generalizing a with
  | nil =>
    simp only [List.nil_append,expand,List.append_assoc,List.singleton_append]
    suffices ∀ u : List Row, expand j f (a ++ x::y::u) c = -expand j f (a ++ y::x::u) c by
      rw [this []]; grind
    induction c with
    | nil => simp [expand]
    | cons z zs ih =>
      intro u
      simp only [expand,List.append_assoc,List.cons_append]
      rw [h,ih]; grind
  | cons z zs ih =>
    simp only [List.cons_append,expand]
    rw [ih,← List.append_assoc,← List.append_assoc,h (a++zs)]
    grind

theorem linExpand (j : Nat) (f : Form) (h : Lin f) (a b : List Row) (x y : Row) (c : List Row) :
    expand j f a (b ++ (fun i => x i - y i)::c) =
    expand j f a (b ++ x::c) - expand j f a (b ++ y::c) := by
  induction b generalizing a with
  | nil =>
    simp only [List.nil_append,expand]
    suffices ∀ u : List Row, expand j f (a ++ (fun i => x i - y i)::u) c =
        expand j f (a ++ x::u) c - expand j f (a ++ y::u) c by
      rw [this []]; grind
    induction c with
    | nil => simp [expand]
    | cons z zs ih =>
      intro u
      simp only [expand,List.append_assoc,List.cons_append]
      rw [h,ih]; grind
  | cons z zs ih =>
    simp only [List.cons_append,expand,← List.append_assoc]
    rw [ih,h]; grind

theorem linear (j n : Nat) : Lin (det j n) := by
  induction n generalizing j with
  | zero => intro a x y b; simp [det]
  | succ n ih => exact linExpand j _ (ih _) []

theorem alternating (j n : Nat) : Alt (det j n) := by
  induction n generalizing j with
  | zero => intro a x y b; simp [det]
  | succ n ih => exact altExpand j _ (ih _) []


theorem duplicate (f : Form) (h : Alt f) (a b : List Row) (x : Row) (c : List Row) :
    f (a ++ x::(b ++ x::c)) = 0 := by
  induction b generalizing a with
  | nil => have := h a x x c; simp only [List.nil_append]; omega
  | cons y ys ih =>
    simp only [List.cons_append]
    rw [h]
    simpa using ih (a++[y])

theorem repeats (f : Form) (h : Alt f) (a : List Row) (x : Row) (c : List Row)
    (mem : x ∈ c) : f (a ++ x::c) = 0 := by
  obtain ⟨b,t,rfl⟩ := List.append_of_mem mem
  exact duplicate f h a b x t

def Bounded (d : Nat) (f : Form) (A : Matrix) (cost : Nat) :=
  ∀ xs : List Nat, (∀ i ∈ xs, i ≤ d) → (f (xs.map A)).natAbs ≤ cost

theorem boundedEdit {d i j cost : Nat} {A B : Matrix} {allow : Rule}
    {f : Form} (lin : Lin f) (alt : Alt f)
    (e : Edit d allow A B i j) (h : Bounded d f A cost) :
    Bounded d f B (cost+cost) := by
  intro xs valid
  have same (l : List Nat) (v : ∀ x ∈ l, x ≤ d) (u : i ∉ l) : l.map B = l.map A := by
    apply List.map_congr_left
    intro k hk
    exact e.fixed k (v k hk) (by intro eq; subst k; contradiction)
  by_cases hit : i ∈ xs
  case neg => rw [same xs valid hit]; have := h xs valid; omega
  obtain ⟨a,b,rfl⟩ := List.append_of_mem hit
  simp only [List.map_append,List.map_cons]
  by_cases later : i ∈ b
  · rw [repeats f alt _ _ _ (List.mem_map_of_mem later)]; simp
  by_cases earlier : i ∈ a
  · obtain ⟨u,v,rfl⟩ := List.append_of_mem earlier
    simp only [List.map_append,List.map_cons,List.append_assoc,List.cons_append]
    rw [duplicate f alt]; simp
  have va : ∀ x ∈ a, x ≤ d := fun x hx => valid x (by simp [hx])
  have vb : ∀ x ∈ b, x ≤ d := fun x hx => valid x (by simp [hx])
  rw [same a va earlier,same b vb later]
  have bi := h _ valid
  have bj := h (a ++ j::b) (by
    intro x hx
    simp only [List.mem_append,List.mem_cons] at hx
    rcases hx with ha|rfl|hb
    · exact va x ha
    · exact e.src
    · exact vb x hb)
  simp only [List.map_append,List.map_cons] at bi bj
  rcases e.op with op|op|op
  · have eq : (fun k => B i k - A j k) = A i := by funext k; rw [op]; omega
    have t := lin (a.map A) (B i) (A j) (b.map A)
    rw [eq] at t; omega
  · rw [show B i = (fun k => A i k - A j k) from funext op,lin]; omega
  · rw [show B i = (fun k => A j k - A i k) from funext op,lin]; omega

theorem noHit (j : Nat) (f : Form) (a b : List Row) (h : ∀ r ∈ b, r j = 0) :
    expand j f a b = 0 := by
  induction b generalizing a with
  | nil => rfl
  | cons x xs ih =>
    rw [expand,h x (by simp),ih _ (by intro r hr; exact h r (by simp [hr]))]
    simp

theorem initial (j n : Nat) (xs : List Nat) : (det j n (xs.map I)).natAbs ≤ 1 := by
  induction n generalizing j xs with
  | zero => simp only [det]; split <;> decide
  | succ n ih =>
    by_cases hit : j ∈ xs
    case neg =>
      rw [det,noHit]; decide
      intro r hr
      obtain ⟨i,hi,rfl⟩ := List.mem_map.mp hr
      simp [I,show i ≠ j by intro eq; subst i; contradiction]
    obtain ⟨a,b,rfl⟩ := List.append_of_mem hit
    simp only [List.map_append,List.map_cons]
    by_cases later : j ∈ b
    · rw [repeats _ (alternating j (n+1)) _ _ _ (List.mem_map_of_mem later)]; decide
    by_cases earlier : j ∈ a
    · obtain ⟨u,v,rfl⟩ := List.append_of_mem earlier
      simp only [List.map_append,List.map_cons,List.append_assoc,List.cons_append]
      rw [duplicate _ (alternating j (n+1))]; decide
    rw [det]
    suffices ∀ u : List Nat, (expand j (det (j+1) n) (u.map I)
        (a.map I ++ I j::b.map I)).natAbs ≤ 1 from this []
    induction a with
    | nil =>
      intro u
      simp only [List.map_nil,List.nil_append,expand]
      rw [noHit j _ _ (b.map I)]
      · have v := ih (j+1) (u++b)
        rw [List.map_append] at v
        simpa [show I j j = 1 by simp [I]] using v
      · intro r hr
        obtain ⟨i,hi,rfl⟩ := List.mem_map.mp hr
        simp [I,show i ≠ j by intro eq; subst i; contradiction]
    | cons x xs ind =>
      intro u
      simp only [List.mem_cons,not_or] at earlier
      simp only [List.map_cons,List.cons_append,expand,show I x j = 0 by
        simp [I,Ne.symm earlier.1],Int.zero_mul,Int.zero_sub,Int.natAbs_neg]
      simpa using ind (by simp) earlier.2 (u++[x])

theorem minorBound {d n : Nat} {A : Matrix} {allow : Rule}
    (p : Path d allow I A n) (j k : Nat) : Bounded d (det j k) A (2^n) := by
  suffices ∀ {B C : Matrix} {m s : Nat}, Path d allow B C m →
      Bounded d (det j k) B s → Bounded d (det j k) C (s*2^m) by
    simpa using this (s := 1) p (fun xs _ => initial j k xs)
  intro B C m s path
  induction path generalizing s with
  | nil => simp
  | step e _ ih =>
    intro h
    have v := ih (boundedEdit (linear j k) (alternating j k) e h)
    simpa only [Nat.pow_succ,Nat.mul_assoc,Nat.mul_comm,Nat.mul_left_comm,← Nat.mul_two] using v

-- A stride of s rows multiplies the leading coefficient by -s.
def diff (s : Nat) : Nat → Nat → Matrix
  | 0,n => delta n
  | k+1,n => fun i j => diff s k (n+s) i j - diff s k n i j

theorem shiftDiff (s k n i j : Nat) :
    diff s k (n+1) i j = diff s k n i j - diff s k n (i+1) j := by
  induction k generalizing n with
  | zero => rfl
  | succ k ih =>
    simp only [diff,show n+1+s = n+s+1 by omega,ih]
    omega

theorem leading (s k n i : Nat) :
    (∀ j, j < i+k → diff s k n i j = 0) ∧ diff s k n i (i+k) = (-(s:Int))^k := by
  induction k generalizing n i with
  | zero =>
    induction n generalizing i with
    | zero => simp [diff,delta,I]; intro j h; omega
    | succ n ih =>
      constructor
      · intro j hj; rw [shiftDiff,(ih i).1 j hj,(ih (i+1)).1 j (by omega)]; rfl
      · rw [shiftDiff,(ih i).2,(ih (i+1)).1 _ (by omega),Int.sub_zero]
  | succ k ih =>
    have advance (r j : Nat) (le : j ≤ i+1+k) :
        diff s k (n+r) i j = diff s k n i j - (r:Int)*diff s k n (i+1) j := by
      induction r with
      | zero => simp
      | succ r ind =>
        have eq : diff s k (n+r) (i+1) j = diff s k n (i+1) j := by
          by_cases h : j = i+1+k
          · subst j; rw [(ih _ _).2,(ih _ _).2]
          · rw [(ih _ _).1 _ (by omega),(ih _ _).1 _ (by omega)]
        rw [← Nat.add_assoc,shiftDiff,ind,eq,Int.natCast_succ]; grind
    constructor
    · intro j hj
      simp only [diff,advance s j (by omega),(ih n (i+1)).1 j (by omega)]
      omega
    · simp only [diff,show i+k.succ = i+1+k by omega,advance s _ (Nat.le_refl _),
        (ih n (i+1)).2,Int.pow_succ]
      grind

def series (s k n : Nat) : Nat → List Row
  | 0 => []
  | r+1 => diff s k n 0 :: series s k (n+s) r

theorem eliminate (f : Form) (hf : Alt f) (hl : Lin f) (s k n r : Nat) (a : List Row) :
    f (a ++ diff s k n 0 :: series s k (n+s) r) =
    f (a ++ diff s k n 0 :: series s (k+1) n r) := by
  induction r generalizing a n with
  | zero => rfl
  | succ r ih =>
    have recStep := ih (n+s) (a++[diff s k n 0])
    simp only [List.append_assoc,List.singleton_append] at recStep
    rw [series,recStep,series]
    have t := hl (a++[diff s k n 0]) (diff s k (n+s) 0) (diff s k n 0)
      (series s (k+1) (n+s) r)
    simp only [List.append_assoc,List.singleton_append] at t
    have z := duplicate f hf a [] (diff s k n 0) (series s (k+1) (n+s) r)
    simp only [List.nil_append] at z
    rw [z] at t
    exact (t.trans (Int.sub_zero _)).symm


theorem seriesZero (s k n r : Nat) (x : Row) (hx : x ∈ series s (k+1) n r) :
    x k = 0 := by
  induction r generalizing n with
  | zero => simp [series] at hx
  | succ r ih =>
    rw [series,List.mem_cons] at hx
    rcases hx with rfl | h
    · exact (leading s (k+1) n 0).1 k (by omega)
    · exact ih (n+s) h

theorem detStep (s k n r : Nat) :
    det k (r+1) (series s k n (r+1)) =
    (-(s:Int))^k * det (k+1) r (series s (k+1) n r) := by
  have e := eliminate _ (alternating k (r+1)) (linear k (r+1)) s k n r []
  simp only [List.nil_append] at e
  have v := (leading s k n 0).2
  rw [Nat.zero_add] at v
  rw [series,e,det,expand,noHit _ _ _ _ (seriesZero s k n r),v,List.nil_append,Int.sub_zero]

def expo (k : Nat) : Nat → Nat
  | 0 => 0
  | r+1 => k + expo (k+1) r

theorem expShift (k r : Nat) : expo k (r+1) = T r + k*(r+1) := by
  induction r generalizing k with
  | zero => simp [expo,T]
  | succ r ih => rw [expo,ih,T]; grind

theorem volume (s k n r : Nat) :
    (det k r (series s k n r)).natAbs = s ^ expo k r := by
  induction r generalizing k with
  | zero => simp [series,det,expo]
  | succ r ih =>
    rw [detStep,Int.natAbs_mul,Int.natAbs_pow,Int.natAbs_neg,Int.natAbs_natCast,
      ih,expo,Nat.pow_add]

def indices (s n : Nat) : Nat → List Nat
  | 0 => []
  | r+1 => n :: indices s (n+s) r

theorem sampled {d : Nat} {A : Matrix} (g : Goal d A) (s n m : Nat) (le : n+s*m ≤ d) :
    (indices s n (m+1)).map A = series s 0 n (m+1) ∧
    (∀ i ∈ indices s n (m+1), i ≤ d) := by
  induction m generalizing n with
  | zero => simp [indices,series,diff,g n (by omega),target,show n ≤ d by omega]
  | succ m ih =>
    rw [Nat.mul_succ] at le
    obtain ⟨eq,h⟩ := ih (n+s) (by omega)
    rw [indices,List.map_cons,eq,g n (by omega),series]
    exact ⟨rfl,by intro i hi; rcases List.mem_cons.mp hi with rfl|t
                  · omega
                  · exact h i t⟩

theorem strideBound {d n : Nat} {A : Matrix} {allow : Rule}
    (p : Path d allow I A n) (g : Goal d A) (s m : Nat) (le : s*m ≤ d) :
    s ^ T m ≤ 2^n := by
  obtain ⟨eq,h⟩ := sampled g s 0 m (by omega)
  have v := minorBound p 0 (m+1) _ h
  rw [eq,volume,expShift,Nat.zero_mul,Nat.add_zero] at v
  exact v

theorem lower {d n : Nat} {A : Matrix} {allow : Rule}
    (p : Path d allow I A n) (g : Goal d A) : T (d/2) ≤ n := by
  have v := strideBound p g 2 (d/2) (by omega)
  exact Nat.le_of_not_gt (fun lt => Nat.not_lt_of_ge v (Nat.pow_lt_pow_right (by decide) lt))
end Triangle
