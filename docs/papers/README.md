# Papers

What can a program safely skip, and when does skipping it save time?
These three working papers follow that question from exact arithmetic to symbolic evaluation.

| Working paper | PDF | What you will find |
|---|---|---|
| [1. Exact Query Complexity of Individual Quotient Digits in Positional Arithmetic](query-complexity.md) | [PDF](query-complexity.pdf) | A proof of the worst-case read count, the condition for early termination and the minimum information a prefix must retain. |
| [2. Formalization as an Instrument of Optimization Discovery](optimization-discovery.md) | [PDF](optimization-discovery.pdf) | How a selective reader uses the result, why a dense scan can lose to division and which comparisons remain open. |
| [3. Proof-Guided Performance Engineering](proof-guided-performance.md) | [PDF](proof-guided-performance.pdf) | Nineteen phases of AI-assisted optimization, including how a failed timing prediction exposed quadratic input binding and led to faster updates. |

The papers describe research. For supported behavior see the [documentation index](../README.md).
The engineering study links to an experimental revision and reports historical timings.

## Check the quotient-digit examples

From the repository root, run the following command with Python 3.9 or later.
It requires only the standard library.

```sh
python3 docs/papers/check.py
```

The [checker](check.py) covers widths from zero through 8, 5, 4, 3, 3 and 2
in bases 2, 3, 4, 5, 6 and 10 respectively. For each width it tests every block
length from one through one beyond the input domain size. The exact expected output is

```text
Checked 1773 games
D = 125, tens digit = 7
D = 99, tens digit = 2
```

These finite checks complement the general proofs. The second paper gives separate
instructions for rerunning the performance experiment.
The third paper links to the experimental revisions, Lean instructions and benchmark drivers for the full case study.

## Reproduce the speedup graph in paper 3

Figure 1 compares the same complete named calls on two 64-input products.
The [raw timings](iteration-results.csv) give each revision, series, round
and time per call in nanoseconds. For each workload divide the median
of the 18 Phase 11 observations by the corresponding median at each phase.

For each commit in the CSV, build the [Rust driver](iteration-bench.rs)
as `src/main.rs` in a separate Cargo binary crate using edition 2024.
Set its sole dependency `lovelace-symbolics` to the path of that checkout's
`lovelace-symbolics` crate. Use the release profile with thin LTO and
one code generation unit. The study used Rust 1.100.1 on Linux x86-64.
The driver prints Steady and Drift in that order.

Run one process per phase per round on the same CPU. In zero-based round
r, start at Phase 11 + r. Visit all nine phases cyclically in increasing
order for series A and decreasing order for series B. The CSV records
rounds 1 through 9 in execution order. See Section 15 for timing boundaries.
