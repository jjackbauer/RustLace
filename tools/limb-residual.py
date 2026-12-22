"""Exact arithmetic check and transform lengths. Requires python-flint 0.9.0."""
import random
from flint import fmpz


def check(size, seed):
    rng = random.Random(712003 + seed)

    def sample(lead, digits):
        return fmpz(lead + "".join(rng.choices("0123456789", k=digits - 2))
                    + rng.choice("1379"))

    sample("9", size)
    d = sample("5", size)
    n = sample("7", 2 * size)
    limbs = (d.bit_length() + 63) // 64
    skip = 64 * (limbs - 1)
    width = 64 * ((n.bit_length() + 63) // 64)
    reciprocal = (fmpz(1) << width) // d
    q = ((n >> skip) * reciprocal) >> (width - skip)
    a, b = ((x.bit_length() + 31) // 32 for x in (q, d))
    full = 1 << (a + b - 2).bit_length()
    cyclic = 1 << (max(a, 2 * (limbs + 1)) - 1).bit_length()
    k = fmpz(1) << (32 * cyclic)
    modulus = k - 1
    # A reference fold using the full product, not an NTT timing.
    high, low = divmod(q * d, k)
    r = (n % modulus - (high + low)) % modulus
    assert r == n - q * d and 0 <= r < 3 * d
    assert (q + r // d, r % d) == divmod(n, d)
    return limbs, full, cyclic, int(r // d)


if __name__ == "__main__":
    print("digits,seed,divisor_limbs,linear_points,cyclic_points,corrections")
    for size in (100000, 300000, 1000000):
        for seed in ([4] if size == 1000000 else [1, 2, 3]):
            print(size, seed, *check(size, seed), sep=",")
