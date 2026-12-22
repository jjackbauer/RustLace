import Std
set_option autoImplicit false
namespace Migration.Online

-- false denotes direct, true denotes lifted. f and r are the two
-- potentially different migration prices. The initial state is direct.
structure Task where
  a : Nat
  b : Nat

def move (f r : Nat) (x y : Bool) := if x = y then 0 else if y then f else r
def serve (t : Task) (x : Bool) := if x then t.b else t.a

-- Lists newest first. Oracle plans end at a designated state after an
-- optional last migration. Coalescing adjacent moves is always legal.
inductive Plan (f r : Nat) : List Task → Bool → Nat → Prop where
  | start (x) : Plan f r [] x (move f r false x)
  | more {ts x c} (h : Plan f r ts x c) (t : Task) (y) :
      Plan f r (t::ts) y (c+serve t x+move f r x y)

structure W where
  a : Nat
  b : Nat

def update (f r : Nat) (w : W) (t : Task) : W :=
  ⟨min (w.a+t.a) (w.b+t.b+r),min (w.b+t.b) (w.a+t.a+f)⟩
def best (f r : Nat) : List Task → W
  | [] => ⟨0,f⟩
  | t::ts => update f r (best f r ts) t
def get (w : W) (x : Bool) := if x then w.b else w.a
def opt (f r : Nat) (ts : List Task) := min (best f r ts).a (best f r ts).b

theorem lower {f r : Nat} {ts : List Task} {x : Bool} {n : Nat}
    (h : Plan f r ts x n) : get (best f r ts) x ≤ n := by
  induction h with
  | start x => cases x <;> simp [get,best,move]
  | @more ts x c h t y ih =>
    cases x <;> cases y <;> simp [get,best,move,serve,update] at * <;> omega

theorem attain (f r : Nat) (ts : List Task) (x : Bool) :
    Plan f r ts x (get (best f r ts) x) := by
  induction ts generalizing x with
  | nil => cases x <;> exact .start _
  | cons t ts ih =>
    have a := Plan.more (ih false) t x
    have b := Plan.more (ih true) t x
    cases x <;> simp [get,best,move,serve,update] at *
    all_goals rw [Nat.min_def]; split <;> assumption

theorem optimum (f r : Nat) (ts : List Task) :
    (∃ x, Plan f r ts x (opt f r ts)) ∧
    ∀ x c, Plan f r ts x c → opt f r ts ≤ c := by
  unfold opt
  constructor
  · by_cases h : (best f r ts).a ≤ (best f r ts).b
    · rw [Nat.min_eq_left h]; exact ⟨false,attain f r ts false⟩
    · rw [Nat.min_eq_right (Nat.le_of_not_ge h)]; exact ⟨true,attain f r ts true⟩
  · intro x c plan
    have := lower plan
    unfold get at this; split at this <;> omega

-- A boundary is tested using the current task BEFORE serving it.
def choose (f r : Nat) (w : W) (t : Task) (x : Bool) : Bool :=
  if x then decide (w.b+t.b < w.a+t.a+f)
  else decide (w.b+t.b+r ≤ w.a+t.a)

structure Online where
  here : Bool
  paid : Nat

def step (f r : Nat) (w : W) (t : Task) (o : Online) : Online :=
  let y := choose f r w t o.here
  ⟨y,o.paid+move f r o.here y+serve t y⟩

def run (f r : Nat) : List Task → Online
  | [] => ⟨false,0⟩
  | t::ts => step f r (best f r ts) t (run f r ts)

def invariant (f r : Nat) (w : W) (o : Online) :=
  w.a ≤ w.b+r ∧ w.b ≤ w.a+f ∧
  (if o.here then o.paid+f+r ≤ 2*w.a+w.b else o.paid+2*f ≤ w.a+2*w.b)

theorem preserve (f r : Nat) (w : W) (t : Task) (o : Online)
    (h : invariant f r w o) : invariant f r (update f r w t) (step f r w t o) := by
  obtain ⟨x,c⟩ := o
  cases x
  · by_cases e : w.b+t.b+r ≤ w.a+t.a
    all_goals simp [invariant,update,step,choose,e,move,serve] at h ⊢ <;> omega
  · by_cases e : w.b+t.b < w.a+t.a+f
    all_goals simp [invariant,update,step,choose,e,move,serve] at h ⊢ <;> omega

theorem maintained (f r : Nat) (ts : List Task) :
    invariant f r (best f r ts) (run f r ts) := by
  induction ts with
  | nil => simp [invariant,best,run]
  | cons t ts ih => exact preserve _ _ _ _ _ ih

theorem competitive (f r : Nat) (ts : List Task) :
    (run f r ts).paid ≤ 3*opt f r ts + (r-f) := by
  have h := maintained f r ts
  unfold invariant at h
  unfold opt
  split at h <;> omega

theorem symmetric (m : Nat) (ts : List Task) :
    (run m m ts).paid ≤ 3*opt m m ts := by simpa using competitive m m ts


-- Exact unit-task lower bound against a deterministic policy.
-- Charge one in its pre-request state and zero in the other state.
def charge (x : Bool) : Task := if x then ⟨0,1⟩ else ⟨1,0⟩

inductive Attack (m : Nat) : List Task → Bool → Nat → Nat → Prop where
  | begin : Attack m [] false 0 0
  | wait {ts x c s} : Attack m ts x c s → Attack m (charge x::ts) x (c+1) s
  | flip {ts x c s} : Attack m ts x c s → Attack m (charge x::ts) (!x) (c+m) (s+1)

-- The deterministic policy sees the newest task and the whole history.
abbrev Policy := List Task → Bool
def position (p : Policy) (ts : List Task) := if ts.isEmpty then false else p ts
def cost (p : Policy) (m : Nat) : List Task → Nat
  | [] => 0
  | t::ts => cost p m ts + move m m (position p ts) (p (t::ts)) + serve t (p (t::ts))

theorem adversary (p : Policy) (m n : Nat) :
    ∃ ts s, ts.length = n ∧ Attack m ts (position p ts) (cost p m ts) s := by
  induction n with
  | zero => exact ⟨[],0,rfl,.begin⟩
  | succ n ih =>
    obtain ⟨ts,s,len,h⟩ := ih
    let x := position p ts
    refine ⟨charge x::ts,?_⟩
    have stay := Attack.wait h
    have flip := Attack.flip h
    have pos : position p (charge x::ts) = p (charge x::ts) := rfl
    rw [pos,cost]
    change ∃ s', _ ∧ Attack m (charge x::ts) _ (cost p m ts +
        move m m x (p (charge x::ts)) + _) s'
    change Attack m (charge x::ts) x _ _ at stay
    change Attack m (charge x::ts) (!x) _ _ at flip
    generalize p (charge x::ts) = y
    have le : (charge x::ts).length = n+1 := by simp [len]
    cases hx : x <;> cases y <;>
      simp [hx,move,serve,charge,len] at stay flip ⊢ <;> exact ⟨_,by assumption⟩

theorem attackBills {m : Nat} {ts : List Task} {x : Bool} {c s : Nat}
    (h : Attack m ts x c s) :
    let w := best m m ts
    w.a+w.b ≤ ts.length+m ∧ get w (!x) ≤ m*(s+1) ∧
    c+s = ts.length + m*s ∧ s ≤ ts.length := by
  induction h with
  | begin => simp [best,get]
  | @wait ts x c s _ ih =>
    cases x <;> simp [best,get,update,charge] at ih ⊢ <;> omega
  | @flip ts x c s _ ih =>
    cases x <;> simp [best,get,update,charge,Nat.mul_succ] at ih ⊢ <;> omega

theorem attackGap {m : Nat} {ts : List Task} {x : Bool} {c s : Nat}
    (h : Attack m ts x c s) :
    3*opt m m ts ≤ c+s+2*m ∧ m*s ≤ c ∧ ts.length ≤ c+s := by
  obtain ⟨a,b,d,e⟩ := attackBills h
  unfold get at b
  rw [Nat.mul_succ] at b
  unfold opt
  split at b <;> omega


-- Every rational ratio below three fails, even with any fixed additive
-- allowance at the selected movement price. The price depends on the
-- proposed ratio alone. The adversary may select a finite horizon.
theorem tight (p q : Nat) (lt : p < 3*q) :
    ∃ m : Nat, 0 < m ∧ ∀ policy : Policy, ∀ b : Nat,
      ∃ ts, p*opt m m ts + b < q*cost policy m ts := by
  let m := p+2
  refine ⟨m,by unfold m; omega,?_⟩
  intro policy b
  let k := p*(2*m)+3*b
  obtain ⟨ts,s,len,attack⟩ := adversary policy m (p*k+k+k+1)
  refine ⟨ts,?_⟩
  apply Nat.lt_of_not_ge
  intro bad
  obtain ⟨a,d,e⟩ := attackGap attack
  have u := Nat.mul_le_mul_right (cost policy m ts) (show p+1 ≤ 3*q by omega)
  have v := Nat.mul_le_mul_left 3 bad
  have z := Nat.mul_le_mul_left p a
  rw [Nat.add_mul,Nat.one_mul,Nat.mul_assoc] at u
  rw [Nat.mul_add,Nat.mul_left_comm 3 p] at v
  rw [Nat.mul_add,Nat.mul_add] at z
  have small : cost policy m ts ≤ p*s+k := by unfold k; omega
  have sBound : s ≤ k := by
    change (p+2)*s ≤ _ at d
    rw [Nat.add_mul] at d; omega
  have := Nat.mul_le_mul_left p sBound
  omega

-- Direction matters. Against a deterministic policy that may switch
-- for the first time on day i+1, charge (1,0) until that day.
-- If i >= R, stopping after R+1 days costs the oracle at most one.
-- Otherwise the next task costs (0,(R+1)^2). The algorithm must pay
-- that much to stay or return, while staying direct throughout costs i+1.
theorem asymmetry (R i : Nat) :
    R < R+1 ∧ (i < R → R*(i+1) < (R+1)*(R+1)) := by
  constructor
  · omega
  intro h
  have := Nat.mul_le_mul_left R (show i+1 ≤ R+1 by omega)
  rw [Nat.add_mul R 1,Nat.one_mul]
  omega


def directed (p : Policy) (r : Nat) : List Task → Nat
  | [] => 0
  | t::ts => directed p r ts + move 1 r (position p ts) (p (t::ts)) + serve t (p (t::ts))

theorem forcingPrefix (p : Policy) (r n : Nat) :
    (∃ ts, position p ts = true ∧ (best 1 r ts).a ≤ n) ∨
    (∃ ts, position p ts = false ∧ directed p r ts = n ∧
        (best 1 r ts).a ≤ n ∧ (best 1 r ts).b ≤ 1) := by
  induction n with
  | zero => exact Or.inr ⟨[],rfl,rfl,Nat.le_refl _,Nat.le_refl _⟩
  | succ n ih =>
    rcases ih with ⟨ts,h,a⟩|⟨ts,h,c,a,b⟩
    · exact Or.inl ⟨ts,h,by omega⟩
    let t : Task := ⟨1,0⟩
    have e : (best 1 r (t::ts)).a ≤ n+1 ∧ (best 1 r (t::ts)).b ≤ 1 := by
      simp [best,update,t]; omega
    cases s : p (t::ts) with
    | false =>
      right
      refine ⟨t::ts,s,?_,e⟩
      rw [directed,h,s,c]
      simp [move,serve,t]
    | true => exact Or.inl ⟨t::ts,s,e.1⟩

-- No uniform pure multiplicative guarantee over all directed prices.
theorem noPureRatio (R : Nat) (p : Policy) :
    let r := (R+1)*(R+1)
    ∃ ts, R * opt 1 r ts < directed p r ts := by
  let r := (R+1)*(R+1)
  change ∃ ts, R * opt 1 r ts < directed p r ts
  rcases forcingPrefix p r (R+1) with ⟨ts,h,a⟩|⟨ts,_,c,_,b⟩
  · let t : Task := ⟨0,r⟩
    refine ⟨t::ts,?_⟩
    have low : opt 1 r (t::ts) ≤ R+1 := by
      simp [opt,best,update,t]; omega
    have price : r ≤ directed p r (t::ts) := by
      rw [directed,h]
      cases p (t::ts) <;> simp [move,serve,t] <;> omega
    have strict : R*(R+1) < r := by unfold r; rw [Nat.add_mul R 1,Nat.one_mul]; omega
    have := Nat.mul_le_mul_left R low
    omega
  · refine ⟨ts,?_⟩
    have low : opt 1 r ts ≤ 1 := by unfold opt; omega
    have := Nat.mul_le_mul_left R low
    rw [Nat.mul_one] at this
    omega

end Migration.Online
