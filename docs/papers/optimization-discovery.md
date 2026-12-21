# Formalization as an Instrument of Optimization Discovery

## From machine-checked mathematics to runtime performance in RustLace

[RustLace Papers](README.md) · Working paper 2 · 21 December 2026

## Abstract

An engineer can ask which inputs an operation needs before choosing how to implement
it. We examine this practice in an experimental RustLace implementation that returns
one quotient digit. A theorem gives an exact worst-case count of decimal digit reads.
For two divisors it predicts four and 999 reads on a 1,000-digit input. In recorded
benchmarks the prepared reader took 15 ns in the first case and 5,031 ns in the
second, against roughly 1,000 ns for full division and extraction. We trace how
the proof informs the reader and where machine costs enter the design. This case
supports using a proof assistant to test optimization hypotheses. It leaves open
the effect of that practice on development effort.

## 1. The engineering question

Suppose a caller wants the tens digit of a quotient. An implementation can divide
the entire dividend, discard the remainder, then extract one decimal digit. Before
optimizing that sequence, ask a different question. Could changing the first
decimal digit of a thousand-digit dividend ever change the answer?

For divisor 125, the answer is no. For divisor 99, the answer is yes. The same
question for each position gives a specification for a selective reader. A further
question matters for engineering effort. Could an adaptive policy always get
away with fewer reads? The [companion paper](query-complexity.md) rules that out
under exact deterministic single-digit queries. That finding rules out a proposed
worst-case improvement before an engineer builds a decision tree.

This is a retrospective case study. We distinguish a deduction that could be made
before implementation from a historical claim about when an engineer first had an
idea. The available artifacts do not constitute a controlled trial of Lean use.

## 2. From the proof to an algorithm

For fixed positive divisor $D$ and decimal position $i$, put $K=D10^i$.
The exact answer is $f(A)=\lfloor A/K\rfloor\bmod 10$.
The period is $10K$. The companion paper gives two independent ways to omit a digit.
A low digit can vary within one block. A high digit can shift the value by whole
periods. These exclusions form a prefix and a suffix of the ordered positions.
The remaining interval can be empty.

For tens and $D=125$, $K=1250$. A unit change cannot cross an aligned
multiple of 1250 within a group of ten. Every position from five upwards contributes
a multiple of 100,000, itself divisible by 12,500. Only positions 1 through 4
remain. For any width of at least five the exact identity is

$$
f(A)=\left\lfloor\frac{\lfloor A/10\rfloor\bmod 10000}{125}\right\rfloor\bmod 10.
$$

For 99 the period 9,900 contains a factor of 11. No positive power of ten
is a multiple of it. At width 1,000 every position except units is essential.
These predictions depend only on public parameters. The optimality statement
allows different inputs to force the worst case for different algorithms.

### A worked instance

The benchmark repeats the decimal string 84721 two hundred times. For 125 the
four selected digits form 8472. Its quotient by 125 is 67 with remainder 97,
so the answer is 7. For 99 the exact answer is 2. The [finite checker](check.py)
computes both through integer division and a second route using the period.

### Translation into Rust

The [experimental reader](https://github.com/jjackbauer/RustLace/blob/fd67fe81e1401fb1d56d7f4b039e0a21efc0e8bb/lovelace-nat/src/selective.rs)
separates three decisions.

| Decision | Evidence | Consequence |
|---|---|---|
| Which positions may be ignored? | Exact support theorem | The planner strips trailing radix zeros and computes a contiguous range. |
| When may evaluation finish? | A sufficient early-exit condition | With a multi-digit reduced divisor and zero incoming remainder, the last digit cannot make the quotient positive. |
| Which representation should be used? | Cost heuristic | For eligible cached decimals the dispatcher prefers intervals of at most 19 digits, or a decimal scan if the binary limbs are unavailable. |

The evaluator visits selected digits from high to low. Given remainder $r$ and
next digit $c$, it forms $10r+c$ and retains the remainder modulo the reduced
divisor until the last step. The last quotient digit fits because $r$ is below
that divisor. The source must return consistent valid digits. A zero-length
interval yields zero.

The theorem justifies eliminating reads. The cutoff of 19 is an implementation
choice. A Lean proof about a mathematical reader does not establish the behavior
of Rust conversions, caching, bounds checks or dispatch.

## 3. Evidence and method

We use the [recorded results](https://github.com/jjackbauer/RustLace/blob/fd67fe81e1401fb1d56d7f4b039e0a21efc0e8bb/docs/selective-arithmetic.md),
[driver](https://github.com/jjackbauer/RustLace/blob/fd67fe81e1401fb1d56d7f4b039e0a21efc0e8bb/tools/bench-selective.py) and [workload](https://github.com/jjackbauer/RustLace/blob/fd67fe81e1401fb1d56d7f4b039e0a21efc0e8bb/tools/selective-bench.rs).
The pinned revision preserves the experiment alongside later work. The table
transcribes the historical run. All times are empirical medians, rounded to
integer nanoseconds per operation. Ratios are rounded baseline time divided by
candidate time. Arithmetic outputs are exact and the harness checks matching
digests across seven paired runs with alternating order. Each batch doubles until
it lasts at least 15 ms. The reported host used Linux x86-64, AMD EPYC 9V74,
Rust 1.100.1 and release builds with thin LTO.

| Divisor | Candidate | Worst-case decimal probes for a selective reader | Baseline ns | Candidate ns | Ratio |
|---:|---|---:|---:|---:|---:|
| 125 | Prepared | 4 | 1,001 | 15 | 66.733× |
| 125 | Automatic | 4 | 968 | 98 | 9.878× |
| 99 | Prepared | 999 | 1,066 | 5,031 | 0.212× |
| 99 | Automatic | 999 | 992 | 951 | 1.043× |

The probe column describes the mathematical task. Automatic dispatch for 99
uses the binary path when both representations are cached. Its elapsed time
therefore does not measure 999 decimal probes.

The baseline starts with a parsed natural number, divides by $D$, takes the
quotient modulo 100 with another division and divides the small remainder by
ten. The prepared candidate starts with decimal bytes and a reusable plan.
The automatic candidate starts with both representations cached and includes
planning. Each row has its own paired baseline. The difference between prepared
and automatic timings cannot isolate the cost of planning alone.

## 4. Interpretation and competing explanations

The prepared scan for 99 takes about 4.72 times as long as its baseline.
A binary limb packs many decimal digits and the machine can process a whole
limb at once. Counting one decimal digit per probe gives no price for this
operation. For 125, even the automatic path retains a large advantage in this
workload. The small difference for automatic division by 99 is inconclusive
without dispersion data.

A useful competing algorithm follows immediately from periodicity.

$$
f(A)=\left\lfloor\frac{A\bmod (10K)}{K}\right\rfloor.
$$

A limb implementation can compute one remainder without storing a full quotient.
For 125 a decimal implementation can instead parse the fixed four-byte slice
directly. Both are serious baselines. The recorded experiment timed neither
alternative separately. It therefore measures an improvement over the particular
full-division baseline and cannot attribute the full ratio to formalization.

### What would falsify a stronger claim?

A follow-up should cross input widths, divisor families, target positions and
three starting states (decimal only, binary only, both cached). For each cell
compare full extraction, direct modular reduction, a specialized slice where
applicable, a prepared plan and automatic dispatch. Charge conversion to the
path requiring it. Record probe counts separately from elapsed time and allocated
bytes. Include exact multiples, neighbors of block boundaries, all-zero prefixes
and independent random dividends. Check results against full integer division
outside timed regions.

Publish paired samples and uncertainty intervals. If a simpler route matches or
beats the planner, the theorem still predicts which positions matter, while
the extra planning machinery loses its performance justification in that cell.
To test whether formalization saves engineering time, separately track conjectures,
rejections, implementation attempts and person-hours on matched tasks with and
without a proof assistant. Runtime measurements cannot answer that question.

## 5. Relation to prior work

[Bates and Constable's maximum-segment example as developed in Nuprl](https://nuprl-web.cs.cornell.edu/MathLibrary/MaximumSegmentSum/)
illustrates how mathematical reasoning exposes a recurrence.
[Fiat (2015)](https://adam.chlipala.net/papers/FiatPOPL15/) refines declarative
specifications into programs with checkable proof trails.
[Liu et al. (2022)](https://adam.chlipala.net/papers/AtlPOPL22/) use verified
scheduling rewrites for tensor programs.
[Verifying Peephole Rewriting in SSA Compiler IRs](https://arxiv.org/abs/2407.03685)
mechanizes rewrite reasoning in Lean. These precedents establish a long history
of proof-directed program development.

Here the artifact transferred to the programmer is a characterization of the
information an operation requires. The programmer still chooses the data
representation and algorithm. That makes the method applicable to an existing
runtime while leaving a gap between the mathematical model and the deployed code.

## 6. Reproduction and conclusion

From a RustLace clone containing the following revisions, use two unused sibling
directories. The driver requires Python 3 and a Rust toolchain with Cargo.

```sh
git worktree add --detach ../rustlace-baseline 4bb7f313342c044708b7061131161dd7b7d2ceb1
git worktree add --detach ../rustlace-study fd67fe81e1401fb1d56d7f4b039e0a21efc0e8bb
(cd ../rustlace-study && python3 tools/bench-selective.py ../rustlace-baseline)
```

The pinned snapshot lets readers rerun the harness. A new run may differ from
the recorded one. The current release and the research snapshot have separate
contracts.

The useful output of the investigation is a rule for deciding which work can
be omitted, together with a limit on further savings in that model. The negative
result for 99 explains why the runtime needs another decision after the mathematics
is settled. The proof determines what information suffices. Measurement determines
what it costs to get that information.
