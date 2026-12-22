# Phase 36 · High products in prepared division

[Lean proofs](../proofs/incremental/HighProduct.lean) · [Rust implementation](../lovelace-nat/src/ntt/high.rs) · [Library comparison](high-product.csv) · [Paired timings](high-product-pairs.csv)

At one million divisor digits, prepared division took 166 ms after warmup, down from 211 ms in [Phase 35](cyclic-division.md). Most of the gain came from reusing the reciprocal transforms. A separate comparison with a cached full product found a much smaller advantage for skipping the low product.

## Exact arithmetic and the guard

Let $B=2^{64}$ and let $D$ have $m+1$ limbs. Write $T=B^m$, $H=B^w$, and $S=TH$, where $m+w$ is the prepared dividend width. For $N<S$ the prepared divider uses $X=⌊N/T⌋$ and $V=⌊S/D⌋$. The original estimate was $⌊XV/H⌋$.

Choose $j=⌊(w-1)/2⌋$, $K=B^j$, $X=X_1K+X_0$ and $V=V_1K+V_0$. Phase 36 computes

$$
P=K(X_0V_1+X_1V_0+KX_1V_1),\qquad q=⌊P/H⌋.
$$

The omitted product $L=X_0V_0$ satisfies $L<K^2≤H/B$. The shifted result can drop by one. The Lean example uses $X=V=B^3-1$, $K=B$ and $H=B^3$. The shortcut does not give an exact high half for arbitrary multiplication.

**Why two corrections still suffice.** Require $2T≤D$, equivalent to a leading divisor limb at least two. The exact error identity is

$$
(N-qD)S=T(P\bmod H)D + TLD + TX(S\bmod D) + (N\bmod T)S.
$$

After division by $DS$, the four nonnegative terms are strictly below one, one half, one and one half respectively. Hence $0≤N-qD<3D$. Phase 35's cyclic modulus still covers the residual. The same two increments and subtractions recover the exact quotient and remainder. The theorem `exactDivision` combines the bound, correction and modulus conditions. The proofs establish arithmetic identities. Rust indexing, allocation and transform code are covered by tests.

## Implementation and cost

The first eligible call stores the transformed high and low reciprocal blocks for each of the three primes in a thread-safe cache owned by the prepared divisor. Each subsequent call transforms the two input blocks. Pointwise operations form the high product and the sum of cross products. Two inverse transforms per prime recover their coefficients. The implementation propagates carries before dropping the final limbs. It checks a coefficient bound for both cross products together, and uses the full product if the leading limb, digit counts, size limits or transform length preclude the shortcut. The ordinary division API is unchanged.

The persistent cache uses six arrays of 64-bit words. At one million digits each array has 131,072 entries, for 6 MiB in total excluding metadata and scratch space. The plan releases this memory when dropped. Reusing a plan across changing dividends preserves the cached spectra.

## Measured comparison

Median milliseconds for exact quotient and remainder. Dividend length is twice the divisor length. Warm timings exclude reciprocal preparation and the first transform cache fill. Cold timings include both. The external libraries use ordinary division without a precomputed reciprocal.

| Divisor digits | Warm 35 | Warm 36 | Cold 35 | Cold 36 | Ordinary 36 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,000 | 0.0093 | 0.0097 | 0.0140 | 0.0141 | 0.0044 | 0.0021 | 0.0021 | 0.0047 |
| 10,000 | 0.518 | 0.522 | 0.860 | 0.925 | 0.328 | 0.098 | 0.095 | 0.231 |
| 40,000 | 10.15 | 7.49 | 15.32 | 14.57 | 5.22 | 0.66 | 0.66 | 2.12 |
| 100,000 | 21.62 | 16.03 | 55.65 | 54.37 | 33.15 | 2.15 | 2.19 | 8.10 |
| 300,000 | 48.45 | 36.13 | 191.53 | 187.91 | 142.22 | 8.09 | 7.66 | 39.89 |
| 1,000,000 | 210.65 | 166.22 | 1,053.20 | 1,037.35 | 825.98 | 31.79 | 33.05 | 235.55 |

At 300,000 and one million digits, only the reused plan beat num-bigint. Even at one million digits, GMP was 5.2 times faster than Phase 36 warm. Both small sizes bypass the split. The cold differences are small at large sizes. With these timings the one-million-digit plan costs more than ordinary RustLace for one call and pays back by the second call.

## Isolating reuse from truncation

The [paired driver](../tools/cyclic-paired.rs) alternated execution order on nine dividends per divisor, checking the two complete answers after each batch. Entries are median ratios of baseline time to Phase 36 time. The cached control uses the same eligibility check and stores the reciprocal in one full-length transform per prime, then computes the entire first product. It is experimental benchmark code. The follow-up used three additional seeds for 27 pairs per row.

| Digits | Phase 35, one CPU | Phase 35, six CPUs | Cached full, seed 4 | Cached full, seeds 5–7 |
|---:|---:|---:|---:|---:|
| 40,000 | 1.333× | 1.144× | 1.020× | 1.034× |
| 100,000 | 1.232× | 1.073× | 1.055× | 1.047× |
| 300,000 | 1.306× | 1.262× | 1.054× | 1.019× |
| 1,000,000 | 1.326× | 1.323× | 0.988× | 1.034× |

At one million digits the initial control favored the full product. The follow-up favored the split in 18 of 27 pairs. These modest differences are sensitive to host load. The cache accounts for most of the measured improvement over Phase 35. The split and the cache together won 35 of 36 one-CPU pairs in this table.

## Reproduction and limits

Linux x86-64 AMD EPYC 9V74, Rust 1.100.1 release, GCC 14.2, GMP 6.3.0 and FLINT 3.6.0 linked directly from python-flint 0.9.0, num-bigint 0.5.1. Native output buffers were reused. FLINT delegates large integers to GMP. The previous revision was 76562617ad150e51468b907d425c9917c0e8dcd0. The main suite used CPU 2, three seeded pairs per size except one pair at a million digits, and five rotating rounds per pair with batches of at least 2 ms. Both revisions and num-bigint ran separately. GMP and FLINT timings pool both revision runs. Every input was checked against GMP before timing. Measurements exclude decimal conversion. Paired runs used CPU 2 or CPUs 1–6, 3 ms minimum batches and seed 4 unless indicated. The host was shared. Timings are observations, not guaranteed speedups. CSV times are nanoseconds.

Run from the project root with Lean 4.33.1. All nine new declarations passed an axiom audit using only standard Lean axioms. The concrete carry example required none.

```sh
cargo test --release -p lovelace-nat
cd proofs/incremental
export LEAN_PATH=.
lean -DwarningAsError=true -o Limb64.olean Limb64.lean
lean -DwarningAsError=true HighProduct.lean
```
