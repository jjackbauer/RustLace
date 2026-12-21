# Lazy precision in RustLace

A small output request can avoid a large intermediate calculation. With the usual
1,000-place budget, `evalf(sqrt(2), 8)` asks the square root kernel for eight places.
The precision-limited result is `1.41421356`. A plain `sqrt(2)` still computes at
the engine budget. Assigning the root before calling `evalf` also computes it in full.

## How the decision works

The interpreter examines the argument tree before executing it. It builds a short
sequence of operations only for supported pure expressions. This sequence lasts one
call. It reads the current lexical bindings and never changes the engine's precision.

- Nonnegative integer radicands must fit in a 64-bit word. A square root of an integer
  has a finite decimal expansion only for a perfect square. A shorter prefix therefore
  retains the root's exactness flag. Repeated roots share work within each pass.
- A ratio of nonnegative 64-bit integers with a positive denominator coprime to 10
  has a purely repeating fractional part unless it is integral. The planner checks
  whether the initial remainder recurs **before** the computation cap. It uses constant
  storage and at most one remainder step per budgeted place. This check applies to
  budgets from 20 through 100,000 places.
- If the cycle fits, `digits(1/97, -1, 6)` can read the exact text `010309` directly.
  At 96 places the period closes exactly at the cap, so the ordinary inexact-input
  refusal still applies. At 97 places it succeeds. Passing `digits(1, -1, 6, 97)`
  requests the exact ratio independently of the cap.
- If the cycle does not fit, `evalf` can consume an inexact prefix directly. An exact
  recurring Real stays on the ordinary `evalf` path. Division of a finite expression
  by a positive word containing only factors 2 and 5 uses an exact reciprocal.
- Supported combinations include finite constants and exact scalar variables,
  unary signs, addition, subtraction and multiplication. Other calls, assignments,
  unsupported types, user overrides and active progress observers retain eager evaluation.

## Why a short prefix is enough

For a nonnegative root or quotient truncated at p places, the full-budget value
lies between that prefix and the prefix plus 10 to the power −p. A standalone kernel
can truncate directly at the requested place. In a composite expression RustLace starts
with eight extra places, carries lower and upper bounds through finite decimal
arithmetic and checks both ends after truncation. Multiplication checks all four
endpoint products so negative values are covered.

Equal endpoints at the requested precision certify the same published digits.
Otherwise the planner doubles the working precision. It tries at most three passes,
each using at most half the engine budget. Requests over 1,000 places, deep or large
plans and unresolved bounds go through the existing evaluator. For example,
`sqrt(2)*sqrt(2)` can lie just below 2 after the individual roots have been truncated.
The engine keeps that operation eager instead of simplifying it to 2.

The bounds concern the value the existing evaluator would store. They do not turn
a precision-limited result into an exact mathematical value. Tests compare the
optimized path with observed eager evaluation, including numeric kind, sign, period
and exactness. The ordinary interpreter still handles errors and cancellation.

## Reproduction

Use the same Rust toolchain for all checkouts. Run from the phase 5 checkout.

```sh
git worktree add --detach ../rustlace-main 4bb7f313342c044708b7061131161dd7b7d2ceb1
git worktree add --detach ../rustlace-phase4 16ecff3640367b12f403bbbe9990b898ba1e1bd3
python tools/bench-precision.py ../rustlace-main ../rustlace-phase4
git worktree remove ../rustlace-main
git worktree remove ../rustlace-phase4
```

The phase 4 argument is optional. The harness builds the same Rust driver against
each checkout with release optimization, thin LTO and one code generation unit.
It measures complete `Engine::eval` calls including parsing, using one warm engine
per case. Formatting and signature checks happen outside the timed loop. Every
round checks typed output, exactness and period metadata against the other builds.
There are nine rounds with rotating order. Each batch doubles until it runs for at
least 15 ms. Ratios divide the baseline median by the phase 5 median.

## Results on 21 December 2026

Linux x86-64, AMD EPYC 9V74, one logical CPU for the benchmark processes,
Rust 1.100.1. The engine computation and display budgets were set to 1,000
places except for the row marked 30. All 15 result signatures agreed across
all three builds. Times are median microseconds per call. Higher ratios favor phase 5.

| Expression | Main | Phase 4 | Phase 5 | vs main | vs phase 4 |
|---|---:|---:|---:|---:|---:|
| `evalf(sqrt(2),8)` | 194.155 | 200.177 | 15.400 | 12.61× | 13.00× |
| `evalf(sqrt(2),80)` | 196.587 | 197.003 | 29.840 | 6.59× | 6.60× |
| `evalf(sqrt(2),800)` | 211.341 | 210.450 | 216.062 | 0.98× | 0.97× |
| `evalf(sqrt(2),12)` (budget 30) | 21.152 | 21.397 | 20.723 | 1.02× | 1.03× |
| `evalf((sqrt(2)+sqrt(3))*sqrt(2)-5,16)` | 726.517 | 709.183 | 79.988 | 9.08× | 8.87× |
| `evalf((sqrt(2)+sqrt(3))/2,12)` | 512.450 | 459.496 | 65.350 | 7.84× | 7.03× |
| `evalf(sqrt(2)+sqrt(2)+sqrt(2),12)` | 633.048 | 631.680 | 38.859 | 16.29× | 16.26× |
| `evalf(1000000000000*sqrt(2),12)` | 242.426 | 243.003 | 108.985 | 2.22× | 2.23× |
| `evalf(sqrt(2)*sqrt(2),12)` | 514.496 | 485.073 | 483.373 | 1.06× | 1.00× |
| `evalf(sqrt(144),12)` | 145.135 | 139.028 | 11.428 | 12.70× | 12.17× |
| `evalf(1/10007,12)` | 3441.538 | 363.343 | 15.582 | 220.87× | 23.32× |
| `evalf(2/10007+sqrt(5),12)` | 3728.848 | 605.011 | 45.656 | 81.67× | 13.25× |
| `evalf(1/7,12)` | 15.323 | 14.940 | 14.392 | 1.06× | 1.04× |
| `evalf(17+25,12)` | 3.059 | 3.090 | 3.101 | 0.99× | 1.00× |
| `sqrt(2)` | 215.320 | 185.078 | 196.770 | 1.09× | 0.94× |

The largest improvement came from requesting only 12 places of 1/10007. Phase 4
had already reduced the cost of finding recurring decimals. Phase 5 avoided building
the full 1,000-place intermediate and its index. The remaining work includes a bounded
remainder walk to preserve exactness metadata.

The 800-place request fell back and ran about 2% slower than main. The simple integer
control ran about 1% slower. Plain square roots have no precision consumer and use the
same eager algorithm. Small differences on these controls can include measurement
noise. These observations describe this host and these scripts.

The Linux non-desktop workspace run passed 5,564 tests. The release corpus passed
234 cases. The language documentation runner passed 199 examples. Windows and desktop
acceptance were outside this local comparison.
