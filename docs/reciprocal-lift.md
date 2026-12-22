# Phase 48 · Faster reciprocal construction

[Lean results](../proofs/incremental/ReciprocalLift.lean) · [Rust implementation](../lovelace-nat/src/selective/lift.rs) · [Prepared division](../lovelace-nat/src/selective.rs) · [Phase 47](block-fusion.md) · [Measurements in nanoseconds](reciprocal-lift.csv)

Phase 47 built a prepared divisor by dividing a power of two and keeping only the quotient. Phase 48 computes the same exact integer from a shorter reciprocal, one residual and a truncated multiplication. This changes the cost of preparing a divisor. Ordinary division and the warm quotient algorithm are unchanged.

## Derivation

Use B = 2⁶⁴. Let d have n limbs and let the requested maximum dividend width be n+p. We want ⌊B^(n+p)/d⌋. Define

- h = ⌈p/2⌉ + 1, H = B^(p−h), S = B^(n+h), T = B^(n+2h−p). Thus S = HT and the target numerator is HS.
- J = B^max(0,n−h−2), A = J⌈d/J⌉. Form y = ⌊S/A⌋ by recursively dividing the smaller power S/J by A/J. Round upward even if the last retained limb overflows.
- E = S−dy. If J > 1, then JS ≤ d². Since A ≥ d and Ay ≤ S, Jy ≤ d. Hence E < A + Jy ≤ 3d. When J = 1 the seed uses d itself and E < d.

This error bound allows the same cyclic product as prepared division whenever it shortens the transform. Its modulus B^k−1 exceeds 3d. The top-level divisor spectra survive in the plan. Rounded divisors at lower levels use separate caches, which are dropped after each recursive call.

Write E = Ja + b, 0 ≤ b < J. Split ya at T/J, obtaining yE = Tz + r + u where r is J times the low part, r < T, and u = yb ≤ d. For J = 1, u = 0. The estimate q = Hy + z obeys the exact identity

$$
T(HS-dq)=E^2+d(r+u).
$$

The right side is nonnegative and strictly below d(r+10d). Therefore q is exact if r+10d ≤ T. Since T ≥ B^(n+2), a leading remainder limb below B−1 leaves at least T/B of headroom, enough to certify the result. Otherwise the error is still strictly less than two quotient units. A single comparison of (q+1)d against HS resolves that case.

The Lean file checks the prefix and scale bounds, truncation error, identity, guard, and both rounding branches. The proof is about natural-number arithmetic. It assumes the input decompositions and does not verify Rust memory operations or the transform implementation. Tests compare exact reciprocals against Knuth division, exercise the one-unit correction using (B^k+1)(B^k−1) = B^(2k)−1, and cover extreme leading limbs, exact powers, unequal widths, a carry out of a rounded prefix and plan reuse.

## Dispatch

Use the new constructor when both n and p are in 4,096–65,536. Recursive calls switch to ordinary division when either dimension falls below 512. The other public paths retain their previous behavior. These thresholds are engineering choices. The timing samples concentrate on balanced divisions. There is no claim of an optimal crossover for every shape.

## Independent workloads

Tests ran on a shared Linux x86-64 AMD EPYC 9V74 host, Rust 1.100.1 with -O and one codegen unit per RustLace library. Affinity was CPU 1, CPUs 1–6 or CPUs 0–8 and LOVELACE_THREADS matched. Phase 47 is 05181c3. The comparison uses GMP 6.3.0 mpz_tdiv_qr, FLINT 3.6.0 fmpz_tdiv_qr from the python-flint 0.9.0 wheel, and num-bigint 0.5.1 div_rem. FLINT can delegate to GMP. External libraries use ordinary division with no separate plan charge. GMP and FLINT reuse output storage in repeated trials. Timed calls exclude input generation, conversion and verification.

First, a pilot alternated Phase 47 and the proposed implementation on five generated decimal pairs per limb count at each CPU budget. Divisors ranged from 4,096 to 60,000 limbs with double-width dividends. Both exact outputs were parity-verified between versions. Preparation won 165/165 pairs and preparation plus first use won 164/165. At 51,906 limbs the median paired setup speedups were 3.92×, 6.74× and 5.30× on one, six and nine CPUs. The pilot included a redundant allocation reservation removed before the comparisons below.

For each fixed size, seed 105 generates a positive n-digit divisor and 2n-digit dividend with leading digits 5 and 7. Each process builds five fresh plans per RustLace version, alternating construction order. Six divisions per plan rotate through all engines. Both outputs are parity-verified against num-bigint for each timed Rust result and for both native engines before timing. Decimal conversion can initialize shared transform tables. First use includes lazy plan work. Each cumulative time is the median of actual per-round totals. Warm results are medians of calls 2–6 across five rounds. Values below are milliseconds.

## Setup and first division

|CPUs|Digits|Setup 47|Setup 48|Ratio|47 incl. setup|48 incl. setup|GMP|FLINT|num-bigint|
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|150,000|80.88|8.86|9.128×|87.81|13.93|3.98|3.77|14.53|
|1|460,000|94.39|27.80|3.395×|129.78|56.94|15.11|14.48|91.64|
|1|900,000|214.71|62.91|3.413×|271.31|111.90|23.84|26.39|214.82|
|1|1,000,000|251.33|68.20|3.685×|370.67|147.49|32.11|34.66|260.32|
|6|150,000|77.85|6.56|11.872×|82.49|10.86|3.89|3.72|13.87|
|6|460,000|65.44|14.93|4.383×|74.12|23.01|12.87|12.72|71.82|
|6|900,000|139.21|27.24|5.11×|158.70|46.23|24.01|23.20|203.69|
|6|1,000,000|180.52|32.28|5.591×|203.31|50.28|34.10|34.44|259.02|
|9|150,000|76.12|6.89|11.048×|79.37|10.49|3.70|3.89|13.37|
|9|460,000|102.63|19.82|5.178×|118.42|32.86|13.26|13.56|78.59|
|9|900,000|151.80|27.73|5.473×|172.56|46.95|24.80|25.59|222.82|
|9|1,000,000|208.71|30.66|6.808×|237.99|55.38|44.28|36.03|257.48|

## One million digits per divisor

|CPUs|Calls|Phase 47|Phase 48|GMP|FLINT|num-bigint|
|---:|---:|---:|---:|---:|---:|---:|
|1|3|454.53|228.33|102.28|103.53|817.18|
|1|6|571.51|362.68|213.25|209.59|1649.88|
|1|warm|39.87|39.79|36.05|33.90|260.52|
|6|3|245.41|80.60|103.95|103.01|789.70|
|6|6|296.20|126.18|209.49|209.43|1642.56|
|6|warm|15.78|13.42|32.70|33.72|261.16|
|9|3|277.46|88.92|113.59|114.15|797.71|
|9|6|344.59|159.67|221.70|225.19|1561.07|
|9|warm|17.86|16.09|35.17|37.12|252.05|

Three and six calls include preparation once. The warm rows give time per call. At one million digits, six CPUs reduced median setup from 180.52 to 32.28 ms. The median total through the first division fell from 203.31 to 50.28 ms. Ordinary GMP and FLINT still win for a single division. By three calls both parallel RustLace configurations lead on this input. Serial execution still trails both even after warmup. The unchanged warm algorithm and shared host make small timing differences hard to interpret.

The largest speedup occurs at 150,000 digits, where the previous implementation still uses Knuth division below its 10,240-limb divide-and-conquer threshold. The size transition explains why the previous setup time can be lower for a larger divisor. The benchmark does not imply a general 11× gain.

## Observed crossover through 40 calls

Seed 106, six CPUs, one million divisor digits. Three fresh plans in the same process. Each comparison rotates engine order, includes setup and lazy initialization in the RustLace total, and records the first cumulative count that stays ahead through call 40.

| Round | Setup | First use | Ordinary RustLace | Ahead of both from call | Phase 48 total | GMP total | FLINT total |
|---:|---:|---:|---:|---:|---:|---:|---:|
|1|99.35|23.71|191.76|7|686.51|1330.48|1310.62|
|2|41.11|20.72|170.76|3|660.48|1463.31|1472.70|
|3|37.04|16.47|177.62|3|658.32|1391.21|1371.33|

One setup took 99.35 ms. The variation is large enough that three calls should not be treated as a guaranteed crossover. The ordinary RustLace column measures a separate call without a prepared divisor.

## Fresh processes

Five additional million-digit pairs (seeds 107–111) each ran in a fresh process with six CPUs. Each engine divided once with rotating order and full result checks afterward. A temporary input adapter creates RustLace numbers from external limbs, avoiding transform initialization by the decimal parser. Native inputs are imported before timing and their output buffers start empty. The measurements exclude process launch and parsing. Medians for setup, division and total are computed separately.

| Engine | Setup | Division | Total |
|---|---:|---:|---:|
|Phase 47|213.05|25.51|237.96|
|Phase 48|42.00|31.20|73.04|
|GMP|–|40.40|40.40|
|FLINT|–|37.73|37.73|
|num-bigint|–|273.82|273.82|

The median first total improved by 3.26× in fresh processes. This independent cohort confirms a substantial setup gain while preserving the one-off advantage of GMP and FLINT. Different seeds and host load prevent attributing the whole difference from the fixed-input trial to transform initialization.

## Verification

Lean 4.33.1 checked 17 theorems with warnings treated as errors. The axiom audit reported no sorryAx dependencies. The release natural-number suite passed 318 tests. The workspace excluding desktop passed 5,676 tests with two ignored. The rational oracle matched 730 cases. The external drivers checked the full quotient and remainder, including all five cold-start inputs.
