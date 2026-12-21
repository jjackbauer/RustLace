# Symbolic dependencies and interaction rank

## Reading an expression

`dependencies(expr)` returns sorted free names as text, their corresponding counts
and a conservative polynomial flag. Counts describe the stored expression after
ordinary simplification. A power such as `x^5` has one occurrence of `x`.
The traversal respects the existing binding rules for roots and formal derivatives.

```lovelace
x = symbol("x"); y = symbol("y"); u = symbol("u"); v = symbol("v")
dependencies(x*y+x)
```
```text
= Dependencies(symbols: [x, y], occurrences: [2, 1], polynomial: True) (Dependencies)
```


Here the names are `[x,y]`, the counts are `[2,1]` and the flag is true.
The Rust APIs are `Expr::dependencies()` and `dependencies::gradient` in
`lovelace-symbolics`. Jacobians and Hessians skip absent variables in sums,
products and nonnegative integer powers of symbols and exact rational numbers.
Other expressions keep the full derivative rules. Each Hessian row reuses
its first derivative. Both outputs remain dense and retain variable order.

## Measuring interactions

Declare the four symbols above before running these examples.

| Call | Rank | Explanation |
|---|---:|---|
| `interaction_rank(x+y+u,[x,y],[u])` | 0 | Each term depends on just one side. |
| `interaction_rank((x+y)*(u+v),[x,y],[u,v])` | 1 | One separated product suffices. |
| `interaction_rank(x*u+y*v,[x,y],[u,v])` | 2 | The two products are independent. |
| `interaction_rank([x==u,y==v],[x,y],[u,v])` | 2 | Each equality alone has rank zero. Conjunction introduces interactions. |

For Boolean data X and witnesses W, rank is the minimum number of products
Uᵢ(X)Vᵢ(W) needed to write the relation as their XOR plus arbitrary local
terms A(X) and B(W). All tests in a list must hold on the same assignment.
There is no existential projection. Rank measures this representation alone.
It does not bound execution time or general circuit size.

The analysis interprets the stored expression over GF(2). Integer coefficients
reduce modulo two, addition is XOR, multiplication is AND and positive integer
powers are idempotent. Equality and inequality compare the resulting bits.
The Rust analyzer also accepts logical AND, OR and NOT nodes. Normal language
evaluation takes place first, so construct symbolic tests before passing them.
Both lists must contain distinct symbols and cover every free input.

`interaction::analyze` expands the unique multilinear Boolean polynomial.
Deleting local terms centers its truth table at the zero row and column.
Evaluating the remaining monomials on each side is an invertible change of
basis (the subset incidence matrix is triangular with unit diagonal).
Sparse binary elimination on the mixed coefficients therefore gives the
exact centered rank. The Rust report includes degree, mixed term count
and essential variables after cancellations. For example, `x^2*u+x*u`
has structural dependencies but vanishes over Boolean inputs.

Expansion can grow exponentially. The analyzer allows 128 symbols total,
65,536 terms per intermediate polynomial, depth 128 and two million work
units for traversal, term updates and elimination. It returns an error on
unsupported input, cancellation or exhausted limits. No approximate rank is returned.

## Independent equality pairs

When a list, multiplication or logical AND consists entirely of equalities or inequalities between
distinct data and witness bits, with every used name appearing just once,
the relation is a permutation on the used bits. With n pairs its centered
rank is 2ⁿ − 2. Centering the permutation rows against one reference row
gives the even-parity subspace of dimension 2ⁿ − 1. Subtracting each row's
first bit removes the all-ones direction, reducing the dimension by one.
Extra unused variables just duplicate rows or columns.

This case skips expansion. Counts must still fit the platform's unsigned
word size. Repeated names fall back to the general algorithm. Tests compare
the complete reports from both paths for one through seven pairs, including
mixtures of equalities and inequalities. Another 768 cases compare polynomial
rank to the size of the row span of an independently enumerated centered table.

## Phase 7 · Adaptive evaluation

The evaluator first checks whether independent pairs give a closed form.
It then considers a packed truth table for a conjunction with 2 to 128
factors and at most seven declared bits on each side. Each of at most
128 rows fits in a single 128-bit word. A cheap estimate multiplies the
widths of the outer factors, counting three terms for equality, two for
inequality and the number of summands for a sum. The packed path starts
when this estimate reaches the larger of 16 and the number of rows.
Larger dimensions, short products and sparse sums retain sparse elimination.
The estimate only selects the algorithm. Results are always exact.

Each factor is normalized separately. Up to eight monomials are evaluated
directly by setting bits for all assignments that contain their variables.
For larger factors a binary subset transform converts coefficients into
assignment values. A bitwise AND combines the factors. The same transform
converts the result back to coefficients, so rank, degree, mixed term count
and essential names all describe the same polynomial. Individual factors
can still exceed the expansion budget.

Tests compare all four fields with forced sparse evaluation over 256 cases
spanning every supported table shape, including empty partitions. They also
check the highest row and column, repeated factors, and errors after a
factor that vanishes.

### Reproduction

Use separate worktrees of main at `4bb7f31` and phase 6 at `5c2b432`.
Run `taskset -c 8 python tools/bench-symbolic.py ../baseline ../phase6`
from the new branch on a Linux host with CPU 8 available. The harness checks
outputs before comparing medians across nine rotating runs on the same
AMD EPYC 9V74 host with Rust 1.100.1, thin LTO and one codegen unit.
Times exclude expression construction. The matrix cases include script
evaluation. Only the first table compares existing main APIs.

| Case | main (ns) | Phase 6 (ns) | Phase 7 (ns) | vs main | vs phase 6 |
|---|---:|---:|---:|---:|---:|
| symbols-8 | 25,397 | 15,391 | 15,353 | 1.654× | 1.002× |
| symbols-1024 | 97,471 | 71,965 | 77,113 | 1.264× | 0.933× |
| jac-4 | 285,223 | 286,579 | 306,819 | 0.93× | 0.934× |
| hess-4 | 266,021 | 86,345 | 92,106 | 2.888× | 0.937× |
| jac-32 | 7,152,641 | 959,220 | 974,942 | 7.336× | 0.984× |
| hess-32 | 6,498,607 | 314,404 | 298,734 | 21.754× | 1.052× |
| jac-64 | 32,269,589 | 2,498,895 | 2,351,008 | 13.726× | 1.063× |
| hess-64 | 27,130,875 | 1,070,766 | 925,063 | 29.329× | 1.158× |

The rank cases use a specialized packed reference compiled alongside main
because main has no rank operation. The suffix gives the number of bits on
each side. The dot product uses parity, eq uses a list of equalities, and
product wraps those equalities in one multiplication. The coupled case
constrains X to W XOR (W shifted right by one). Adjacent equations share
witness bits, so independent matching cannot apply. This map is invertible,
which gives the same expected centered rank as equality.

| Case | reference (ns) | Phase 6 (ns) | Phase 7 (ns) | vs reference | vs phase 6 |
|---|---:|---:|---:|---:|---:|
| dot-3 | 153 | 821 | 866 | 0.177× | 0.948× |
| eq-3 | 159 | 255 | 269 | 0.591× | 0.948× |
| product-3 | 155 | 2,025 | 257 | 0.603× | 7.879× |
| coupled-3 | 149 | 2,927 | 975 | 0.153× | 3.002× |
| dot-5 | 1,751 | 1,494 | 1,917 | 0.913× | 0.779× |
| eq-5 | 2,544 | 546 | 627 | 4.057× | 0.871× |
| product-5 | 2,696 | 41,937 | 538 | 5.011× | 77.95× |
| coupled-5 | 1,810 | 58,854 | 2,493 | 0.726× | 23.608× |
| dot-7 | 28,081 | 2,144 | 2,056 | 13.658× | 1.043× |
| eq-7 | 46,012 | 794 | 746 | 61.678× | 1.064× |
| product-7 | 45,660 | 1,688,710 | 744 | 61.371× | 2269.772× |
| coupled-7 | 25,063 | 2,076,447 | 8,145 | 3.077× | 254.935× |

The seven-pair product now takes 744 ns, about the same as the list form.
Packed evaluation reduces the seven-bit coupled case from 2.08 ms to
8.15 µs. The specialized reference remains faster at three and five bits
for this case. The five-bit dot product took 28% longer than in phase 6
in this run. Neither dot products nor derivative kernels use the packed
path. Small differences across these controls varied between runs.

## Phase 6 historical benchmark against main

At commit `5c2b432`, run `python tools/bench-symbolic.py ../baseline` with a separate checkout of
`main` at `4bb7f313342c044708b7061131161dd7b7d2ceb1` in that directory.
Both binaries use Rust 1.100.1 release mode, thin LTO and one codegen unit.
The following measurements are medians in nanoseconds on Linux x86-64,
AMD EPYC 9V74, pinned to logical CPU 8 with `taskset -c 8`. Nine runs rotate execution order, warming up each case and
doubling batch sizes to at least 15 ms. The harness checks output hashes
outside the timed region. Ratios above one favor phase 6.

### Existing APIs

Symbol discovery uses 1,024 leaves with the indicated number of distinct names.
Matrix calls time `Engine::eval` with preloaded values. Each row function
is a cyclic sum of squares of four variables at size four, or two variables
at sizes 32 and 64. The Hessian uses the first function.

| Case | Main (ns) | Phase 6 (ns) | Ratio |
|---|---:|---:|---:|
| symbols-8 | 25,989 | 15,687 | 1.657× |
| symbols-1024 | 99,053 | 71,815 | 1.379× |
| jac-4 | 289,787 | 308,964 | 0.938× |
| hess-4 | 278,150 | 87,260 | 3.188× |
| jac-32 | 8,461,243 | 891,088 | 9.495× |
| hess-32 | 6,936,130 | 289,022 | 23.999× |
| jac-64 | 32,231,579 | 2,319,513 | 13.896× |
| hess-64 | 26,729,876 | 839,257 | 31.849× |

The largest gains come from skipping zero derivatives and reusing the
first derivative. The dense four-variable Jacobian took 6.6% longer.
Small changes can vary across runs on shared hardware.

### New rank API versus a reference implementation

Main has no interaction rank operation. The baseline driver compiled alongside
main evaluates the specific relation directly on every pair of assignments,
centers the table and eliminates packed binary rows. Phase 6 receives prebuilt
symbolic trees and computes the full report. The suffix gives bits per side.
`dot` uses parity of the bitwise products. `eq` supplies independent equality
pairs as a list. `product` supplies the same relation as a single multiplication
tree to measure generic expansion. Both equality forms use the same reference.
The driver checks ranks against n and 2ⁿ − 2 respectively.

| Case | Reference (ns) | Phase 6 (ns) | Ratio |
|---|---:|---:|---:|
| dot-3 | 148 | 960 | 0.154× |
| eq-3 | 162 | 246 | 0.659× |
| product-3 | 156 | 2,099 | 0.074× |
| dot-5 | 1,563 | 1,431 | 1.092× |
| eq-5 | 2,368 | 557 | 4.251× |
| product-5 | 2,418 | 44,170 | 0.055× |
| dot-7 | 24,543 | 2,079 | 11.805× |
| eq-7 | 44,261 | 738 | 59.974× |
| product-7 | 44,084 | 1,784,957 | 0.025× |

At seven pairs, passing the list avoids expanding 2,187 terms and gives
rank 126 in 738 ns. The generic product takes about 40 times as long as
the packed reference. Phase 7 recognizes both forms directly.
The specialized table also wins on the smallest inputs.
