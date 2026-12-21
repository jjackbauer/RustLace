"""Compare the current checkout with a clean baseline worktree passed as argv[1]."""
import pathlib
import statistics
import subprocess
import sys
import tempfile

if len(sys.argv) != 2:
    raise SystemExit("usage: python tools/bench-selective.py <baseline-checkout>")

root = pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    bins = []
    for tag, repo in [('base', pathlib.Path(sys.argv[1]).resolve()), ('new', root)]:
        out = pathlib.Path(tmp) / tag
        out.mkdir()
        (out / 'Cargo.toml').write_text(f"""
[package]
name = "selective-bench"
version = "0.1.0"
edition = "2024"
[features]
candidate = []
[dependencies]
lovelace-nat = {{ path = "{repo.as_posix()}/lovelace-nat" }}
lovelace-real = {{ path = "{repo.as_posix()}/lovelace-real" }}
[profile.release]
lto = "thin"
codegen-units = 1
""")
        (out / 'src').mkdir()
        (out / 'src/main.rs').write_bytes((root/'tools/selective-bench.rs').read_bytes())
        command = ['cargo', 'build', '--offline', '--release']
        if tag == 'new':
            command.extend(['--features', 'candidate'])
        subprocess.run(command, cwd=out, check=True)
        exe = out / 'target/release' / ('selective-bench.exe' if sys.platform == 'win32' else 'selective-bench')
        bins.append(exe)
    samples = [{}, {}]
    digests = {}
    for i in range(7):
        for k in (i % 2, 1 - i % 2):
            rows = subprocess.check_output([bins[k]], text=True).splitlines()
            for row in rows:
                name, ns, digest = row.split()
                if digests.setdefault(name, digest) != digest:
                    raise RuntimeError(f'output mismatch: {name}')
                samples[k].setdefault(name, []).append(int(ns))
    if not digests or any(len(s.get(key, [])) != 7 for key in digests for s in samples):
        raise RuntimeError("incomplete benchmark output")
    print('case baseline_ns branch_ns ratio digest')
    for name, digest in digests.items():
        a, b = [statistics.median(s[name]) for s in samples]
        print(name, a, b, round(a / b, 3), digest)
