"""Enumerate small exact query games. Run with Python 3.9 or later."""
from functools import lru_cache


def check(base, width):
    limit = base**width
    weights = [base**j for j in range(width)]

    @lru_cache(None)
    def feasible(values, budget):
        """Can we finish within budget, and can any such tree stop early?"""
        if len(set(values)) == 1:
            return True, budget > 0
        if budget == 0:
            return False, False
        fits = False
        weight = 1
        while weight < len(values):
            # Fix one free digit. The order of the others is preserved.
            children = [feasible(tuple(v for x, v in enumerate(values)
                                       if x // weight % base == digit), budget - 1)
                        for digit in range(base)]
            if all(ok for ok, _ in children):
                fits = True
                if any(early for _, early in children):
                    return True, True
            weight *= base
        return fits, False

    for k in range(1, limit + 2):
        values = tuple(x // k % base for x in range(limit))
        observed = {w for w in weights if any(
            v != values[x - x // w % base * w] for x, v in enumerate(values))}
        predicted = {w for w in weights if k < limit and k % (base*w)
                     and w % (base*k)}
        assert observed == predicted, (base, width, k)
        depth = len(observed)
        reduced = k
        while reduced % base == 0:
            reduced //= base
        assert feasible(values, depth) == (True, k < limit and reduced >= base)
        if depth:
            assert not feasible(values, depth - 1)[0]
        # Compare the partition by prefix signatures with actual suffix rows.
        for h in weights + [limit]:
            signatures, rows = {}, {}
            for x in range(0, limit, h):
                key = (values[x], min(h, k - x % k))
                row = values[x:x+h]
                assert signatures.setdefault(key, row) == row
                assert rows.setdefault(row, key) == key
    feasible.cache_clear()
    return limit + 1


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O so assertions are enabled")
    bounds = [(2, 8), (3, 5), (4, 4), (5, 3), (6, 3), (10, 2)]
    count = sum(check(b, n) for b, last in bounds for n in range(last + 1))
    print(f"Checked {count} games")
    x = int("84721" * 200)
    for d in (125, 99):
        digit = x // d // 10 % 10
        assert digit == x % (100 * d) // (10 * d)
        if d == 125:
            assert digit == int(str(x)[-5:-1]) // d % 10
        print(f"D = {d}, tens digit = {digit}")
