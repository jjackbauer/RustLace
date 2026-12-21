# Phase 6 · Symbolic dependencies and interaction rank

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

When the input list consists entirely of equalities or inequalities between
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

## Benchmark against main

Run `python tools/bench-symbolic.py ../baseline` with a separate checkout of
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
the packed reference. Prefer the list form for independent comparisons.
The specialized table also wins on the smallest inputs.
