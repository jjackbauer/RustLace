# Papers

Can a proof tell us which parts of a number a program can safely ignore?
These two working papers follow one question from exact arithmetic to a Rust benchmark.

| Working paper | PDF | What you will find |
|---|---|---|
| [1. Exact Query Complexity of Individual Quotient Digits in Positional Arithmetic](query-complexity.md) | [PDF](query-complexity.pdf) | A proof of the worst-case read count, the condition for early termination and the minimum information a prefix must retain. |
| [2. Formalization as an Instrument of Optimization Discovery](optimization-discovery.md) | [PDF](optimization-discovery.pdf) | How a selective reader uses the result, why a dense scan can lose to division and which comparisons remain open. |

The papers describe research. For supported behavior see the [documentation index](../README.md).
The engineering study links to an experimental revision and reports historical timings.

## Check the examples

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
