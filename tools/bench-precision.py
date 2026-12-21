"""Compare identical Engine::eval calls on RustLace checkouts."""
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def build(repo, out):
    (out / "src").mkdir(parents=True, exist_ok=True)
    (out / "Cargo.toml").write_text(f"""
[package]
name = "precision-bench"
version = "0.1.0"
edition = "2024"
[dependencies]
lovelace-lang = {{ path = "{repo.as_posix()}/lovelace-lang" }}
[profile.release]
lto = "thin"
codegen-units = 1
""")
    (out / "src/main.rs").write_bytes((ROOT / "tools/precision-bench.rs").read_bytes())
    subprocess.run(["cargo", "build", "--release", "--offline"], cwd=out, check=True)
    return out / "target/release" / ("precision-bench.exe" if sys.platform == "win32" else "precision-bench")


def compare(bins):
    samples = [{} for _ in bins]
    signatures = {}
    for i in range(9):
        for j in range(len(bins)):
            k = (i + j) % len(bins)
            for row in subprocess.check_output([bins[k]], text=True).splitlines():
                name, ns, result = row.split(" ", 2)
                if signatures.setdefault(name, result) != result:
                    raise ValueError(f"{name}: {signatures[name]} != {result}")
                samples[k].setdefault(name, []).append(int(ns))
    labels = ["main", "phase4"] if len(bins) == 3 else ["main"]
    print("case", *(s + "_ns" for s in labels), "phase5_ns", *("vs_" + s for s in labels))
    if not signatures:
        raise ValueError("no samples")
    for name in signatures:
        if any(len(s.get(name, [])) != 9 for s in samples):
            raise ValueError(f"missing samples for {name}")
        times = [median(s[name]) for s in samples]
        print(name, *times, *(round(t / times[-1], 3) for t in times[:-1]))


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit("usage: python tools/bench-precision.py <main-checkout> [phase4-checkout]")
    paths = [Path(arg).resolve() for arg in sys.argv[1:]] + [ROOT]
    with tempfile.TemporaryDirectory() as tmp:
        compare([build(repo, Path(tmp) / str(i)) for i, repo in enumerate(paths)])
