"""Summarize one selection CSV. Equal weight per complete stream."""

import csv
from collections import defaultdict
from statistics import geometric_mean, median
import sys

samples = defaultdict(lambda: defaultdict(list))
with open(sys.argv[1], newline="") as stream:
    for row in csv.DictReader(stream):
        key = tuple(
            int(row[k]) for k in ("degree", "den", "divisor", "width", "samples")
        )
        samples[key][row["mode"]].append(int(row["ns"]))

rows = []
for key, runs in samples.items():
    assert all(len(v) == 9 for v in runs.values())
    values = {mode: median(v) for mode, v in runs.items()}
    values["best28"] = min(
        values[m] for m in ("ordered", "lifted", "sparse") if m in values
    )
    rows.append(values)
    print(
        *key,
        *(
            values.get(m, "-")
            for m in (
                "eval_at",
                "horner",
                "ordered",
                "lifted",
                "adaptive",
                "best28",
                "independent",
            )
        )
    )


def report(label, group):
    if not group:
        return
    elapsed = sum(v["adaptive"] for v in group)
    print(label, len(group), "adaptive_ns", elapsed)
    for name in ("eval_at", "horner", "ordered", "lifted", "best28", "independent"):
        if not all(name in v for v in group):
            continue
        ratios = [v[name] / v["adaptive"] for v in group]
        total = sum(v[name] for v in group)
        print(
            name,
            total,
            "total ratio",
            round(total / elapsed, 4),
            "geomean",
            round(geometric_mean(ratios), 4),
            "wins",
            sum(x > 1 for x in ratios),
        )


report("phase28 suite", rows[:28])
report("first 35", rows[:35])
report("next eight", rows[35:43])
report("last four", rows[43:])
report("quotients", [v for k, v in zip(samples, rows) if k[2]])
report("all", rows)
