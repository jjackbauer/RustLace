import Adaptive
set_option autoImplicit false
namespace Incremental.Products

-- The phase 12 fold and replacement loop are polymorphic. Here the
-- operations are exact multiplication and division, with guarded cancellation.
variable {A : Type} (mul divide : A → A → A) (one zero : A)
variable (assoc : ∀ a b c, mul (mul a b) c = mul a (mul b c))
    (comm : ∀ a b, mul a b = mul b a)
    (idR : ∀ a, mul a one = a)
    (nz : one ≠ zero)
    (zeroLaw : ∀ a b, mul a b = zero ↔ a = zero ∨ b = zero)
    (cancel : ∀ a b, a ≠ zero → divide (mul a b) a = b)

include nz zeroLaw in
theorem zero_iff (xs : List A) :
    total mul one xs = zero ↔ zero ∈ xs := by
  induction xs with
  | nil => simp [total, nz]
  | cons x xs ih => simp [total, zeroLaw, ih, eq_comm (a := zero)]

include nz zeroLaw in
theorem safe_divisors (pairs : List (A × A))
    (old : total mul one (pairs.map Prod.fst) ≠ zero) :
    ∀ t ∈ pairs, t.1 ≠ zero := by
  intro t ht e
  apply old
  exact (zero_iff mul one zero nz zeroLaw _).mpr (List.mem_map.mpr ⟨t,ht,e⟩)

include assoc comm cancel in
theorem replace_nonzero [DecidableEq A] (pairs : List (A × A)) (p : A)
    (safe : ∀ t ∈ pairs, t.1 ≠ zero) :
    patch mul divide pairs (mul p (total mul one (pairs.map Prod.fst))) =
      mul p (total mul one (pairs.map Prod.snd)) := by
  induction pairs generalizing p with
  | nil => rfl
  | cons pair rest ih =>
    obtain ⟨x,y⟩ := pair
    have h : x ≠ zero := safe (x,y) (by simp)
    have tail := fun t (m : t ∈ rest) => safe t (List.mem_cons_of_mem _ m)
    simp only [List.map_cons, total, patch]
    split
    · next e =>
      subst y
      rw [← assoc, ← assoc, ih _ tail]
    · rw [← assoc p x, comm p x, assoc x, cancel _ _ h,
          assoc, comm _ y, ← assoc, ih _ tail, assoc]

include assoc comm idR nz zeroLaw cancel in
theorem ratio_correct [DecidableEq A] (pairs : List (A × A))
    (old : total mul one (pairs.map Prod.fst) ≠ zero) :
    patch mul divide pairs (total mul one (pairs.map Prod.fst)) =
      total mul one (pairs.map Prod.snd) := by
  have h := replace_nonzero mul divide one zero assoc comm cancel pairs one
    (safe_divisors mul one zero nz zeroLaw pairs old)
  have idL : ∀ a, mul one a = a := fun a => (comm _ _).trans (idR a)
  simpa only [idL] using h

-- The zero branch takes precedence. On exit from zero, a missing
-- cofactor requires a fresh product. No division occurs in either case.
include assoc comm idR nz zeroLaw cancel in
theorem update_correct [DecidableEq A] (pairs : List (A × A)) (tryRatio : Bool) :
    let old := total mul one (pairs.map Prod.fst)
    let next := pairs.map Prod.snd
    (if zero ∈ next then zero
     else if old ≠ zero ∧ tryRatio then patch mul divide pairs old
     else total mul one next) = total mul one next := by
  dsimp only
  split
  · next h => exact ((zero_iff mul one zero nz zeroLaw _).mpr h).symm
  · split
    · next h => exact ratio_correct mul divide one zero assoc comm idR nz zeroLaw cancel pairs h.1
    · rfl

-- Factor an arbitrary occurrence out of the product. The remaining
-- product is independent of the value at that occurrence.
include assoc comm in
theorem factor_out (before after : List A) (x : A) :
    total mul one (before ++ x :: after) = mul x (total mul one (before ++ after)) := by
  induction before with
  | nil => rfl
  | cons b bs ih =>
    simp only [List.cons_append, total, ih]
    rw [← assoc, comm b x, assoc]

include assoc comm cancel in
theorem recover_cofactor (before after : List A) (x : A) (hx : x ≠ zero) :
    divide (total mul one (before ++ x :: after)) x =
      total mul one (before ++ after) := by
  rw [factor_out mul one assoc comm, cancel _ _ hx]

-- Even an old factor of zero does not affect reuse of a valid cofactor.
include assoc comm in
theorem reuse_cofactor (before after : List A) (y c : A)
    (valid : c = total mul one (before ++ after)) :
    mul c y = total mul one (before ++ y :: after) := by
  rw [factor_out mul one assoc comm, valid, comm]

include zeroLaw in
theorem zero_loses_information (a b : A) (different : a ≠ b) :
    mul zero a = mul zero b ∧ a ≠ b := by
  exact ⟨((zeroLaw _ _).mpr (.inl rfl)).trans
    ((zeroLaw _ _).mpr (.inl rfl)).symm, different⟩

-- An updater that sees only the previous product and the old and new
-- factors cannot be correct in general. Replacing zero by one must
-- distinguish the two possible products of the remaining factors.
include nz zeroLaw idR in
theorem no_total_only_update :
    ¬ ∃ f : A → A → A → A, ∀ c x y, f (mul c x) x y = mul c y := by
  rintro ⟨f, h⟩
  have same (c : A) : f zero zero one = c := by
    have hz : mul c zero = zero := (zeroLaw _ _).mpr (.inr rfl)
    simpa only [hz, idR] using h c zero one
  exact nz ((same one).symm.trans (same zero))

-- Bridge the product specification and a left fold seeded by the first factor.
include assoc idR in
theorem seeded_fold (x : A) (xs : List A) :
    xs.foldl mul x = total mul one (x :: xs) := by
  exact left_total mul one assoc idR xs x

-- Count executions of the divide/multiply pair, per occurrence.
def replacements [DecidableEq A] : List (A × A) → Nat
  | [] => 0
  | (x,y) :: xs => (if x = y then 0 else 1) + replacements xs

theorem replacement_count [DecidableEq A] (pairs : List (A × A)) :
    replacements pairs = (pairs.filter fun t => decide (t.1 ≠ t.2)).length := by
  induction pairs with
  | nil => rfl
  | cons pair xs ih =>
    obtain ⟨x,y⟩ := pair
    by_cases h : x = y <;> simp [replacements, h, ih] <;> omega

-- All overheads here are incremental relative to a fresh left fold.
theorem ratio_pays (n k d m h : Nat) :
    k * (d + m) + h < (n - 1) * m ↔
      k * d + h < (n - 1 - k) * m := by
  rw [Nat.mul_add, Nat.sub_mul (n - 1) k m]
  omega

theorem policy_threshold (n k : Nat) :
    k * (2 + 1) < (n - 1) * 1 ↔ 3 * k + 1 < n := by omega

theorem cofactor_pays (n m h : Nat) (hn : 2 ≤ n) :
    m + h < (n - 1) * m ↔ h < (n - 2) * m := by
  rw [show n - 1 = n - 2 + 1 by omega, Nat.succ_mul]
  omega

-- A zero certificate costs a scan but no factor arithmetic.
theorem zero_pays (n m scan : Nat) (hn : 1 ≤ n) :
    scan < (n - 1) * m ↔ scan + m < n * m := by
  conv => rhs; rhs; rw [show n = n - 1 + 1 by omega, Nat.succ_mul]
  omega

-- Repeated changes to one occurrence, with a fixed cofactor. Both
-- strategies may short-circuit zeros. Charge setup once and incremental
-- bookkeeping on every call. Only the r nonzero outputs save multiplies.
theorem cofactor_stream_pays (n r z m h setup shared : Nat) (hn : 2 ≤ n) :
    shared + setup + (r + z) * h + r * m < shared + r * ((n - 1) * m) ↔
      setup + (r + z) * h < r * ((n - 2) * m) := by
  rw [show n - 1 = n - 2 + 1 by omega, Nat.succ_mul, Nat.mul_add r]
  omega

end Incremental.Products
