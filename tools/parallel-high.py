"""Compare two local RustLace trees on Linux. Emit checked pairs as CSV."""
import argparse
import os
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]


def inputs(digits, seed):
    rng = random.Random(712003 + seed)
    for size, lead in [(digits, "9"), (digits, "5"), (2 * digits, "7")]:
        yield lead + "".join(rng.choices("0123456789", k=size - 2)) + rng.choice("1379")


def build(previous, dest):
    args = ["rustc", "-O", "--edition=2024"]
    libs = []
    for name, tree in [("prior", previous), ("current", ROOT)]:
        lib = dest / f"lib{name}.rlib"
        subprocess.run(args + ["-Ccodegen-units=1", "--crate-type=rlib", "--crate-name",
                               name, tree / "lovelace-nat/src/lib.rs", "-o", lib], check=True)
        libs.extend(["--extern", f"{name}={lib}"])
    driver = dest / "paired"
    subprocess.run(args + [ROOT / "tools/cyclic-paired.rs", *libs, "-o", driver], check=True)
    return driver


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    opt = parser.parse_args()
    with TemporaryDirectory() as tmp:
        driver = build(opt.previous, Path(tmp))
        print("cpus,seed,digits,index,before_ns,after_ns", flush=True)
        for cpus in [6, 3, 1]:
            for seed in ([9, 10, 11] if cpus == 6 else [9]):
                sizes = [40000, 100000, 180000, 300000, 500000, 1000000]
                for digits in (sizes if cpus == 6 else [300000, 1000000]):
                    case = "\n".join(inputs(digits, seed)) + "\n"
                    rows = subprocess.check_output(
                        ["taskset", "-c", f"1-{cpus}", driver], input=case, text=True,
                        env=dict(os.environ, LOVELACE_THREADS=str(cpus)),
                    ).splitlines()
                    if len(rows) != 9:
                        raise RuntimeError("incomplete comparison")
                    for row in rows:
                        print(f"{cpus},{seed},{row}", flush=True)


if __name__ == "__main__":
    main()
