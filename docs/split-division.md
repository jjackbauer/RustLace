# Phase 49 · One-off division with a short reciprocal

[Lean proofs](../proofs/incremental/SplitDivision.lean) · [Rust kernel](../lovelace-nat/src/selective/split.rs) · [Phase 48](reciprocal-lift.md) · [First calls](split-division.csv) · [Repeated calls](split-division-repeat.csv)

For a single wide division, the first recursive approximation from Phase 48 already has enough precision to divide two smaller blocks exactly. The ordinary Nat API now uses this approach for balanced operands. It avoids the final full-width reciprocal refinement. Callers dividing repeatedly by the same number can still use PreparedDivisor.

## Error bound

Let B = 2⁶⁴. The divisor d occupies n limbs and the dividend x occupies n+p. Choose k = ⌊p/2⌋, h = ⌈p/2⌉+1, H = B^k and S = B^(n+h). Split x = aH+b. First divide a by d, giving q₁ and r₁. Then divide r₁H+b by d, giving q₂ and r₂. The answer is q₁H+q₂ with remainder r₂. Since r₁ < d and b < H, the second quotient is below H and can be concatenated without addition.

Both stage inputs X satisfy X < B^(n+h−1), hence 3X ≤ S. With J = B^(n−h−2) in the dispatched range, round the divisor upward to A = J⌈d/J⌉. Compute y = ⌊S/A⌋ using the existing recursive constructor on the shortened operands S/J and A/J. Since JS ≤ d², the seed residual E = S−dy satisfies 0 ≤ E < 3d. The same y works for both stages.

Set t = B^(n−1), u = B^(h+1). Write X = tc+v and cy = uq+r with v < t and r < u. The implementation takes the high part q. Lean checks the identity

$$
XS = qdS + rtd + XE + vdy.
$$

Here rtd < Sd, XE ≤ Sd and vdy < Sd. Thus 0 ≤ X−qd < 3d. The estimate is error-bounded and needs at most two increments. When a shorter cyclic transform is available, the modulus exceeds 3d and recovers the full residual uniquely. The two stages share the original divisor spectra. Otherwise the kernel subtracts the full product. Quotient and remainder are exact after correction.

The ten Lean theorems cover the rounded seed, precision split, error identity, correction bound, second input and reconstruction. They model natural-number arithmetic. The Rust implementation and transforms are checked by tests. The dispatch applies to 4,096 ≤ n ≤ 65,536 and ⌊n/2⌋ ≤ p ≤ n+1. Other shapes and declined results retain the prior division paths. The thresholds are engineering choices. This experiment measures approximately 2n-by-n divisions.

## Benchmark design

Shared Linux x86-64 AMD EPYC 9V74 host, Rust 1.100.1 with -O and one codegen unit per library. CPU affinity 1, 1–6 or 0–8 with matching LOVELACE_THREADS. GMP 6.3.0 and FLINT 3.6.0 use the native quotient-and-remainder functions from the python-flint 0.9.0 wheel. FLINT can delegate to GMP. num-bigint 0.5.1 uses div_rem. All timings are wall-clock milliseconds. Parallel RustLace has access to multiple CPUs, so these numbers do not measure equal CPU work.

Each size uses six different seeded positive decimal pairs (120–125), with a 2n-digit dividend starting with 7 and an n-digit divisor starting with 5. Each pair and CPU budget gets a fresh process. The six engine positions rotate with the seed. Inputs are converted outside the timer using GMP byte export and temporary limb constructors in the RustLace builds. Every quotient and remainder is parity-verified in full against num-bigint outside the timer. Native comparisons start with empty output buffers.

Phase 48 (8af137d) is measured both through ordinary division and through a fresh prepared divisor including construction and one call. Those two paths share a library within the process, so either may initialize common tables first. Phase 49 includes all seed, transform and correction work inside ordinary division. No reciprocal is carried across calls. Timed sections exclude destruction of returned values and prepared plans.

## First call

Times are medians per engine. Speedup is the median of the six paired Phase 48 ordinary / Phase 49 ratios. Plan totals are calculated per sample before taking medians. The CSVs also include setup times alone and paired wins.

| CPUs | Divisor digits | P48 ordinary | P48 plan total | P49 ordinary | GMP | FLINT | num-bigint | Speedup |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|150,000|80.49|15.21|13.95|3.82|4.01|15.45|5.775×|
|1|460,000|107.40|54.08|43.93|14.01|13.77|77.47|2.405×|
|1|900,000|209.30|109.31|99.49|23.77|24.84|209.26|2.088×|
|1|1,000,000|248.39|121.67|90.64|35.68|36.55|255.43|2.688×|
|6|150,000|78.13|9.93|8.74|3.65|3.53|14.17|8.807×|
|6|460,000|70.25|27.70|23.32|13.14|13.39|75.25|3.153×|
|6|900,000|185.79|51.18|49.33|25.50|24.36|222.23|3.788×|
|6|1,000,000|172.44|50.58|47.23|34.24|36.03|264.09|3.683×|
|9|150,000|81.48|9.63|8.80|3.71|3.54|14.24|9.103×|
|9|460,000|76.47|26.48|21.51|13.60|14.14|84.60|3.333×|
|9|900,000|167.31|53.98|40.43|23.50|24.98|213.57|4.148×|
|9|1,000,000|178.34|51.50|42.67|33.22|34.39|250.54|4.219×|

Phase 49 won 72/72 against ordinary Phase 48, 58/72 against a fresh Phase 48 plan, 0/72 against GMP and 3/72 against FLINT. The large 150,000-digit gain occurs below the old Burnikel–Ziegler threshold. At one million digits on nine CPUs the median paired speedup was 4.219× against ordinary division and 1.266× against preparing a divisor for a single use.

## Repeat in the same process

Two further million-digit divisor pairs (126 and 127) each run six times. The table excludes the first round and covers ten observations per CPU budget. These reuse process tables and native buffers. Each prepared comparison still creates a fresh plan. Repetitions of the same input are correlated.

| CPUs | Divisor digits | P48 ordinary | P48 plan total | P49 ordinary | GMP | FLINT | num-bigint | Speedup |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|1,000,000|241.34|125.97|94.84|33.29|33.86|246.68|2.649×|
|6|1,000,000|169.62|45.20|37.76|32.13|33.36|239.86|4.335×|
|9|1,000,000|160.50|44.05|37.89|32.45|31.98|241.55|4.37×|

The nine-CPU median gap to GMP fell to 5.45 ms in this cohort. The different seeds and shared host limit comparisons between the two experiments. The one-CPU gap remains substantial. For a repeated divisor, select a persistent prepared plan and account for its one-time setup separately as in Phase 48.

## Verification

Lean 4.33.1 checked ten theorems with warnings treated as errors and no sorryAx dependencies. Release natural-number tests passed 321 cases. The workspace excluding desktop passed 5,679 with two ignored. The Python rational oracle matched 730 cases. New tests cover odd and even quotient lengths against independent Knuth division, dispatch boundaries, zero low blocks, maximal limbs and residuals near the divisor.
