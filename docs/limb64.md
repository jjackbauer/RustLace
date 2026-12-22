# Phase 34 · Which parts of a 64-bit product does division need?

[Lean proofs](../proofs/incremental/Limb64.lean) · [Reference check](../tools/limb-residual.py) · [Phase 33 timings](limb-dispatch.md)

Two consequences matter for prepared division. One more bit of reciprocal precision can remove one worst-case correction. A cyclic product can recover the residual without representing all the high limbs of the product. Neither change is enabled in Rust. The algebra also works in other radices. The limb widths and transform choices below are specific to RustLace.

## Why two corrections are real

Let $B=2^{64}$ and $T=B^m$ for a divisor $T≤D<BT$. The implementation discards the lowest $m$ limbs of $N$ and prepares a reciprocal at scale $S=TH>N$. It uses

$$
V=⌊S/D⌋,\qquad A=T⌊N/T⌋,\qquad q=⌊AV/S⌋.
$$

Expanding the three floor errors gives the exact identity

$$
(N-qD)S=(AV\bmod S)D + A(S\bmod D) + (N-A)S.
$$

Each term is nonnegative and below $DS$, so $0≤N-qD<3D$. The bound permits two increments. The theorem `tight` checks a concrete case where both are necessary. Take $D=2B+⌊B/6⌋$, $T=B$, $S=B^4$, and $N=(⌊S/D⌋-4)D$. The true remainder is zero and the estimate is low by two.

**One extra bit.** Recompute the reciprocal with scale $2S$ and divide the high product by $2H$. When the leading divisor limb is at least two, $2T≤D$. The last two errors now each cost less than half a quotient unit. The first still costs less than one. The theorem `oneCorrection` proves the new residual is below $2D$. The example above now needs one correction. This costs a more precise reciprocal and a bit shift. None of the seven large benchmark examples needed even one increment, so the bound alone gives little reason to expect a speedup there.

## The second product can wrap

The current code computes $qD$ in full to obtain $R=N-qD$. Choose $M=B^k-1$ with $M≥3D$. One extra limb beyond the divisor suffices, and a larger transform-friendly width works as well. Then

$$
R=((N\bmod M)+M-(qD\bmod M))\bmod M.
$$

The bound makes this an exact integer identity. Since $B^k$ has residue one, the high part folds into the low part by addition. A cyclic convolution on $2k$ base-$2^{32}$ digits can exploit the same identity when both input vectors fit. Carry out of the last digit must wrap too. The correction theorem recovers the final pair $(q+⌊R/D⌋, R\bmod D)$.

The reference script used the complete product to verify folding against exact division. It checked the same seven large input pairs as Phase 33. The counts below are per transform for the second product only.

| Divisor digits | Pairs | Divisor limbs | Linear points | Cyclic points |
|---:|---:|---:|---:|---:|
| 100,000 | 3 | 5,191 | 32,768 | 16,384 |
| 300,000 | 3 | 15,572 | 65,536 | 32,768 |
| 1,000,000 | 1 | 51,906 | 262,144 | 131,072 |

This is a sizing result. Timing requires an actual cyclic kernel, coefficient bounds for its reconstruction, canonical zero handling, end-around carry and fallback tests. The first reciprocal product still has its original cost. Power-of-two rounding can erase the gain at other sizes.

## The carry used in Phase 33

The theorem `fusedCarry` verifies the local overflow invariant for Knuth division. For quotient digit $q<B$, divisor limb $x<B$, incoming carry $c≤q$ and current dividend limb $u<B$, the product $p=qx+c$ fits in 128 bits. Its high word plus the borrow from subtracting its low word from $u$ is at most $q$. This validates the numerical bound of the fused loop. The complete Rust implementation is covered by tests.

## Reproduce

Run from the repository root with Lean 4.33.1 and Python with python-flint 0.9.0 installed.

```sh
lean -DwarningAsError=true proofs/incremental/Limb64.lean
python tools/limb-residual.py
```

All nine declarations were checked with `#print axioms`. The concrete example uses no axioms. The others used only standard Lean axioms.
