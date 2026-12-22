"""Pass paths to main, phase 28, phase 29. CSV goes to stdout."""

from pathlib import Path
from fractions import Fraction
import csv
import subprocess as sp
import sys

driver = Path(__file__).with_suffix(".rs").resolve()
bins = {}
for checkout, cfg, modes in zip(
    sys.argv[1:],
    ["mainline", "", "phase29"],
    [
        ("eval_at", "horner"),
        ("ordered", "lifted", "sparse"),
        ("adaptive", "independent"),
    ],
    strict=True,
):
    cwd = Path(checkout).resolve()
    sp.run(
        ["cargo", "build", "--release", "-p", "lovelace-symbolics"], cwd=cwd, check=True
    )
    root = cwd / "target/release"
    exe = root / "selection"
    paths = [root / "deps", *(root / "build").glob("**/out")]
    cmd = [
        "rustc",
        "--edition=2024",
        "-O",
        str(driver),
        "--extern",
        f"lovelace_symbolics={root}/liblovelace_symbolics.rlib",
        "-o",
        str(exe),
    ]
    if cfg:
        cmd += ["--cfg", cfg]
    sp.run(cmd + [f"-Ldependency={p}" for p in paths], check=True)
    bins.update(dict.fromkeys(modes, exe))
cases = [
    (d, b, q, 1, n)
    for d, b, q in [
        (4, 3, 0),
        (8, 1, 0),
        (8, 3, 0),
        (8, 65537, 0),
        (16, 3, 0),
        (32, 3, 0),
        (8, 3, 4),
    ]
    for n in [4, 32, 128, 512]
]
cases += [
    (2, 7, 0, 1, 11),
    (7, 5, 0, 1, 20),
    (12, 17, 0, 1, 29),
    (24, 2, 0, 1, 53),
    (16, 3, 4, 1, 24),
    (8, 3, 0, 32, 12),
    (8, 3, 0, 32, 128),
]
cases += [
    (3, 11, 0, 1, 9),
    (6, 13, 0, 1, 18),
    (9, 2, 0, 1, 22),
    (10, 1, 0, 1, 24),
    (17, 7, 0, 1, 34),
    (23, 3, 0, 1, 48),
    (27, 5, 0, 1, 60),
    (11, 7, 3, 1, 20),
]
cases += [(13, 5, 2, 1, 22), (19, 11, 5, 1, 27), (5, 3, 14, 1, 21), (12, 7, 6, 1, 8)]
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["degree", "den", "divisor", "width", "samples", "run", "mode", "ns"])
for case in cases:
    d, b, q, w, n = case
    modes = [m for m in bins if (m != "sparse" or w > 1) and (m != "independent" or q)]
    expected = []
    for i in range(n):
        x = Fraction(i, b)
        y = x**d + x + w
        expected.append(y / (x**q + x + 1) if q else y)

    def run(m, *suffix):
        return sp.check_output([bins[m], m, *map(str, case), *suffix], text=True)

    for m in modes:
        if list(map(Fraction, run(m, "verify").splitlines())) != expected:
            raise ValueError((case, m))
    for rep in range(9):
        for j in range(len(modes)):
            m = modes[(j + rep) % len(modes)]
            writer.writerow([*case, rep, m, int(run(m))])
    sys.stdout.flush()
