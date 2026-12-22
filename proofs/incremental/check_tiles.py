"""Enumerate exact equal-input ordinary products and modeled dense NTT tiles.

The objective vector counts vector product batches, streamed bytes, and root
generation steps. No time constants or CPU identification are assumed.
"""
from argparse import ArgumentParser
from math import prod

PRIMES = (998244353, 1004535809, 469762049)


def ceildiv(n, d):
    return (n + d - 1) // d


def layouts(bits):
    for m in range(1, 4):
        primes = PRIMES[:m]
        for w in range(2, 45):
            digits = ceildiv(bits, w)
            n = 1 << (2 * digits - 2).bit_length()
            if n < 8 or any((p - 1) % n for p in primes):
                continue
            if digits * ((1 << w) - 1) ** 2 >= prod(primes):
                continue
            yield m, w, n


def candidates(a):
    # One simultaneous channel per prime. Distribute channels evenly.
    for m, w, n in layouts(a.bits):
        live = ceildiv(m, a.domains)
        depth = n.bit_length() - 1
        for k in range(1, depth + 1):
            tile = 1 << k
            if tile + a.temps > a.registers or 8 * a.lanes * tile > a.local:
                break
            # Independent check against the recursive count in Tiles.lean.
            general = sum(tile // 2 - tile // (2**j) for j in range(1, k + 1))
            assert general == k * tile // 2 - tile + 1
            batches = general * ceildiv(n // tile, a.lanes)
            batches += (depth - k) * ceildiv(n // 2, a.lanes)
            data = 16 * n * (depth - k + 1)
            # For later stages only, stream each distinct root once or
            # regenerate each row per transform. The fused constants are local.
            roots = n - tile
            for cached in (False, True):
                if cached and live * 8 * roots > a.cache:
                    continue
                traffic = data + (8 * roots if cached else 0)
                generation = 0 if cached else roots
                yield (m * batches, m * traffic, m * generation), (m, w, n, tile, cached)


def frontier(a):
    plans = {}
    for cost, plan in candidates(a):
        plans.setdefault(cost, plan)
    for cost, plan in sorted(plans.items()):
        if not any(other != cost and all(x <= y for x, y in zip(other, cost))
                   for other in plans):
            yield plan, cost


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    for key, default in dict(bits=3321929, lanes=8, registers=32, temps=6,
                             local=4096, cache=4194304, domains=1).items():
        parser.add_argument("--" + key, type=int, default=default)
    args = parser.parse_args()
    if min(vars(args).values()) < 0 or min(args.bits, args.domains, args.lanes) == 0:
        parser.error("nonnegative budgets and positive bits, domains and lanes required")
    print("primes,width,n,tile,cached,batches,bytes,generated")
    for layout, costs in frontier(args):
        print(*layout, *costs, sep=",")
