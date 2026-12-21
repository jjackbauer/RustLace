"""Compare differentiation, symbol discovery and Boolean rank on RustLace checkouts."""
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def build(repo, out, candidate, cache=False):
    (out / "src").mkdir(parents=True, exist_ok=True)
    (out / "Cargo.toml").write_text(f"""
[package]
name = "symbolic-bench"
version = "0.1.0"
edition = "2024"
[features]
candidate = []
plans = ["candidate"]
bindings = ["plans"]
[dependencies]
lovelace-lang = {{ path = "{repo.as_posix()}/lovelace-lang" }}
lovelace-symbolics = {{ path = "{repo.as_posix()}/lovelace-symbolics" }}
[profile.release]
lto = "thin"
codegen-units = 1
""")
    (out / "src/main.rs").write_bytes((ROOT / "tools" / ("cache-bench.rs" if cache else "symbolic-bench.rs")).read_bytes())
    feature = "plans" if cache and (repo / "lovelace-symbolics/src/cache/plan.rs").exists() else "candidate"
    if feature == "plans" and (repo / "lovelace-symbolics/src/cache/plan/bindings.rs").exists():
        feature = "bindings"
    subprocess.run(["cargo", "build", "--release", "--offline"] + (["--features", feature] if candidate else []), cwd=out, check=True)
    return out / "target/release" / ("symbolic-bench.exe" if sys.platform == "win32" else "symbolic-bench")


def compare(bins, cache=False):
    samples = [{} for _ in bins]
    signatures = {}
    runs = 12 if len(bins) == 4 else 9
    for i in range(runs):
        for j in range(len(bins)):
            k = (i + j) % len(bins)
            for row in subprocess.check_output([bins[k]], text=True).splitlines():
                name, ns, result = row.split(" ", 2)
                if signatures.setdefault(name, result) != result:
                    raise ValueError(f"{name}: {signatures[name]} != {result}")
                samples[k].setdefault(name, []).append(int(ns))
    labels = ["main", "phase18" if cache else "phase6"] if len(bins) == 3 else ["main"]
    if len(bins) == 4:
        labels = ["main", "phase17", "phase18"]
    print("case", *(s + "_ns" for s in labels), "phase19_ns" if cache else "phase7_ns", *("vs_" + s for s in labels))
    if not signatures:
        raise ValueError("no samples")
    for name in signatures:
        if any(len(s.get(name, [])) != runs for s in samples):
            raise ValueError(f"missing samples for {name}")
        times = [median(s[name]) for s in samples]
        print(name, *times, *(round(t / times[-1], 3) for t in times[:-1]))


if __name__ == "__main__":
    cache = sys.argv[1:2] == ["--cache"]
    if cache:
        del sys.argv[1]
    if len(sys.argv) not in (2, 3) and not (cache and len(sys.argv) == 4):
        raise SystemExit("usage: python tools/bench-symbolic.py [--cache] <main-checkout> [previous-checkout] [phase18-checkout]")
    paths = [Path(arg).resolve() for arg in sys.argv[1:]] + [ROOT]
    with tempfile.TemporaryDirectory() as tmp:
        compare([build(repo, Path(tmp) / str(i), i != 0, cache) for i, repo in enumerate(paths)], cache)
