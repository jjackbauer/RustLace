# Phase 35 · Cyclic remainder recovery

[Phase 34 proof](limb64.md) · [Prepared division](../lovelace-nat/src/selective.rs) · [NTT](../lovelace-nat/src/ntt.rs) · [Comparison medians in ns](cyclic-division.csv) · [Paired observations in ns](cyclic-paired.csv)

With a million-digit divisor reused across nine different dividends, the median paired speedup over Phase 34 was 1.36×. The one-call result including preparation improved 1.07× in the separate library comparison. Ordinary division still takes less time than setting up a reciprocal for one call.

## How the smaller transform works

Let B = 2^64. The prepared reciprocal yields a lower estimate q with residual R = N − qD in [0, 3D). Choose k as the next power of two covering q and at least one more limb than D. Then M = B^k − 1 exceeds 3D. Subtracting the two residues of N and qD modulo M gives exactly R. The two existing quotient corrections are unchanged.

The cyclic convolution uses 2k base-2^32 digits per prime. Both factors fit in that length. At a fixed output index, each index of the shorter factor pairs with at most one index of the other factor. The linear path's coefficient bound therefore still applies, including for all-ones inputs. The same three primes reconstruct the coefficients. Carry beyond limb k wraps back to limb zero, and k all-ones limbs reduce to zero. The same folding reduces the dividend.

Dispatch requires the existing NTT threshold, the existing transform and coefficient bounds, and a strict reduction in transform length after removing leading zero digits. Otherwise the previous full product runs. Ordinary division, reciprocal construction and the first product are unchanged. The Lean proof covers the arithmetic identities. The Rust implementation is validated by tests, including a constructed 1,025-limb divisor that needs both corrections, modular subtraction across zero, and comparison with schoolbook multiplication.

## External comparison

Times in milliseconds. Each dividend has twice the stated decimal length. Warm means the RustLace reciprocal is already available. Cold includes building it on every call. The external columns use ordinary quotient-and-remainder calls. The complete CSV includes ordinary RustLace on both revisions.

| Divisor digits | Warm 34 | Warm 35 | Cold 34 | Cold 35 | Ordinary 35 | GMP | FLINT | num-bigint |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,000 | 0.0094 | 0.0096 | 0.0137 | 0.0155 | 0.0056 | 0.0024 | 0.0022 | 0.0044 |
| 10,000 | 0.512 | 0.608 | 0.821 | 1.044 | 0.438 | 0.121 | 0.120 | 0.214 |
| 40,000 | 14.09 | 10.49 | 19.43 | 17.03 | 6.61 | 0.77 | 0.93 | 2.04 |
| 100,000 | 29.81 | 22.61 | 65.16 | 57.83 | 34.18 | 2.29 | 2.30 | 7.86 |
| 300,000 | 64.80 | 49.89 | 206.06 | 195.88 | 147.44 | 7.98 | 7.87 | 37.59 |
| 1,000,000 | 305.24 | 212.91 | 1,134.64 | 1,056.86 | 824.40 | 30.87 | 30.92 | 236.45 |

The warm million-digit call took about 10% less time than num-bigint in this run. The comparison favors RustLace with divisor-specific preparation. GMP and FLINT were about 6.9× faster even with that advantage. FLINT uses GMP for large integers. On the 1,000- and 10,000-digit cases the cyclic path is inactive. The separate runs disagree on the size of the small-input slowdown, so use the paired measurements for comparing revisions.

Linux x86-64, AMD EPYC 9V74, CPU 2 affinity, rustc 1.100.1, release builds. GMP 6.3.0 and FLINT 3.6.0 linked directly from the python-flint 0.9.0 Linux wheel. num-bigint 0.5.1 ran in its own process. Native output buffers were reused. Each driver compared full quotient and remainder against GMP before timing. Decimal parsing, conversion, and reference checks were excluded. The median pools five rotating rounds per input with batch doubling to at least 2 ms. There were three seeded pairs per size and one at a million digits. GMP and FLINT observations were pooled from the two revision runs. Measurements on a shared host can vary.

## Changing dividends with the same divisor

[Paired driver](../tools/cyclic-paired.rs). Each row uses one divisor and nine inputs N − i floor(N/113) for i from 0 through 8. Both revisions are linked into one process. Call order alternates and both results are compared outside timing. Each batch doubles to at least 3 ms after one warmup. Speedup is the median of the nine individual time ratios.

| Digits | Median ratio | Faster pairs |
|---:|---:|---:|
| 1,000 | 1.080× | 7/9 |
| 10,000 | 0.980× | 4/9 |
| 39,450 | 0.993× | 4/9 |
| 40,000 | 1.356× | 9/9 |
| 100,000 | 1.347× | 9/9 |
| 300,000 | 1.393× | 9/9 |
| 1,000,000 | 1.361× | 9/9 |

At 39,450 digits the divisor occupies 2,048 limbs. The spare limb pushes the cyclic transform to the full length, so dispatch declines. At 40,000 digits both paths would fit the transform limits, and cyclic recovery halves the second transform.

From the Phase 35 checkout, with a sibling Phase 34 worktree, run the paired driver using three decimal input lines (unused first operand, divisor, dividend).

```sh
mkdir -p target
git worktree add --detach ../base35 b7e78cc5c7525564a0785d745cb969568ab3ed5b
rustc -O -Ccodegen-units=1 --edition=2024 --crate-type=rlib --crate-name prior ../base35/lovelace-nat/src/lib.rs -o target/libprior.rlib
rustc -O -Ccodegen-units=1 --edition=2024 --crate-type=rlib --crate-name current lovelace-nat/src/lib.rs -o target/libcurrent.rlib
rustc -O --edition=2024 tools/cyclic-paired.rs --extern prior=target/libprior.rlib --extern current=target/libcurrent.rlib -o target/paired
target/paired < input.txt
```
