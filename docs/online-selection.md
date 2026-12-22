# Phase 30 mathematics — When should a stream change representation?

[Phase 29](selection.md) · [Sample windows](../proofs/incremental/Window.lean) · [Stopping times](../proofs/incremental/Stopping.lean) · [Retention costs](../proofs/incremental/Retention.lean) · [Cost drift](../proofs/incremental/Drift.lean)

The caller asks for one more value at a time. An evaluator returning exact polynomial samples can wait before collecting the values needed to switch to integer differences. Under the flat cost model, the best deterministic delay can often be found by comparing **two adjacent integers**. The adversary needs just **two stopping times** to test any proposed delay, even when collecting samples costs work.

These are mathematical results. The coefficients in the examples come from a forecast model, with an illustrative retention charge. This study makes no latency claims and changes no Rust behavior.

## 1. What information must survive?

Let f(i) be the rational output of a polynomial graph along a fixed affine input grid. Let d be a certified upper bound on the degree of that sequence, and set w = d + 1. The premise used in Lean is that the d-th forward difference is constant. For reduced denominators, write

$$
D_s=\operatorname{lcm}_{0\le i\le d}\operatorname{den}(f(s+i)).
$$

**Window theorem.** For every nonnegative start s, Dₛ = D₀. To see why, the Phase 28 certificate shows that clearing a window clears the entire tail starting there. To recover the preceding missing output, apply the same argument inductively to the first differences and use f(0) = f(1) − Δf(0). Repeating this step clears the entire sequence. Thus every window admits exactly the same integer scales. Their least positive elements agree.

**Restart without replay.** A forward difference triangle has two useful edges. Phase 28 starts at the left edge. For a switch after the last retained output at t = s + d, take the right edge,

$$
R_k(t)=D_s\,\Delta^k f(t-k),\qquad 0\le k\le d.
$$

The highest entry remains constant. Update from high order down to low order using

$$
R_k(t+1)=R_k(t)+R_{k+1}(t+1).
$$

The updated head gives the next output after dividing by the scale. Using the old higher difference here would change the result. The proof connects a triangle built from the retained samples to every future output. No earlier sample needs to be evaluated a second time.

**Sharpness.** With only d outputs and no additional information about the function, the zero sequence and the following sequence agree on indices 0 through d−1.

$$
g(i)=\frac{\prod_{a=0}^{d-1}(i-a)}{2\prod_{a=0}^{d-1}(d-a)}.
$$

At d the latter gives one half. Even the question of whether scale one suffices remains undecided. This is a sample-only information bound. Access to the graph, known coefficients, additional structure or an existing sufficient statistic changes the problem. It supplies no lower bound of d+1 separately allocated rational objects.

Lean anchors are Window.scaleInvariant, Window.exactResume and Window.insufficient.

## 2. Name the oracle before comparing costs

All requests are indexed from one, so request one emits f(0). The adversary chooses when to stop. The offline oracle knows the stopping time and has the same two representations, the same sample requirement and the same costs as the online evaluator. Only a single irreversible transition is allowed. The model excludes free access to the graph's polynomial coefficients, replay, reversible switching, partial updates to the difference triangle and randomization.

| Symbol | Meaning |
|---|---|
| w | Samples needed to seed a row |
| ℓ | Cost of emitting a lifted sample, including normalization |
| g | Additional direct cost, so direct work costs ℓ + g |
| h | One-time cost per saved output, charged even on an early stop |
| K | Remaining conversion cost once the window exists |
| j | Direct outputs discarded before starting to save |
| T | Last saved request, j + w |
| H | Total cost to save one complete window, wh |

The parameters are nonnegative integer work units. For ratios take a positive oracle bill. Lean checks inequalities by cross multiplication, also covering zero-cost prefixes.

Phase 29's illustrative setup cost was 96w + d(d+1) + 128. Directly emitted seed outputs now serve the caller. **The reusable conversion charge is K = d(d+1)+128**, provided that all other work fits this allowance. Charging 96w again would count those evaluations twice. Measuring scale discovery, retention, conversion and output separately is necessary before treating that allocation as realistic.

The oracle either stays direct or saves the first window and converts as soon as another request arrives. With nonnegative g delaying a completed conversion cannot improve the offline cost. Write C = wg + H + K. The exact optimum is

$$
O(n)=n\ell+\min(ng,C).
$$

For n ≤ w, the direct term wins even though conversion may be unavailable. The expression is a lower envelope valid for every n. Lean proves both a lower bound and attainability.

## 3. Two stopping times suffice

For a fixed first conversion at request T+1, delaying capture as long as possible minimizes every prior retention bill. By request n ≤ T at most T−n future slots remain. Any feasible strategy must already have saved at least max(0,n−j) values. The final consecutive window attains this bound and is sufficient by Section 1. Under the stated sample-only rules, a deterministic sequence of decisions on a fixed input path therefore reduces to a delay j or never switching.

$$
A_j(n)=
\begin{cases}
n(\ell+g)+h\max(0,n-j),&n\le T,\\
n\ell+jg+C,&n>T.
\end{cases}
$$

**Exact adversarial test.** For positive costs and w ≥ 1,

$$
\sup_{n\ge1}\frac{A_j(n)}{O(n)}=
\max\left\{\frac{A_j(T)}{O(T)},\frac{A_j(T+1)}{O(T+1)}\right\}.
$$

Before conversion the fraction of samples saved is nondecreasing while the oracle's average cost is nonincreasing. After conversion the excess over the oracle cannot grow, and the denominator cannot shrink. Lean proves the equivalent inequality for every rational target ratio. This reduces an infinite family of possible stops to two adjacent requests.

There is a useful warning here. Take w = 5, ℓ = 0, g = h = 1, K = 0 and j = 4. The ratio on request ten is 14/10, but on request nine it is 14/9. Checking only conversion day would certify a false 1.4 guarantee.

## 4. Exact minimax selection

For target ratio 1 + p/q with q > 0, set R = ℓ + g. The two-stop test yields four simultaneous inequalities.

$$
\begin{aligned}
qH &\le pTR,\\
q(H+K)&\le qg+p(T+1)R,\\
jqg &\le qK+p(w\ell+C)+jp\ell,\\
jqg &\le p(w\ell+\ell+C)+jp\ell.
\end{aligned}
$$

The first two become easier as j grows. The last two become harder or hold automatically. Thus all feasible integer delays form an interval, possibly empty. This criterion also covers small conversion charges and expensive retention.

**Two-candidate theorem.** If K ≥ g + h, the constraints at conversion imply those at the last capture. For g > 0 and H+K > 0, define

$$
r=\left\lceil\frac{H+K}{g}\right\rceil-1.
$$

For any attainable competitive ratio, at least one of j = max(0,r−1) and j = r attains that ratio or better. Here r counts discarded samples, and the switch request is w+j+1. The theorem allows ties with other delays. Before the crossing the direct comparison improves with delay. After the crossing the lost premium relative to the converted oracle becomes more expensive. The paid-window proof shifts the clock by w and shows equivalence to the common-prefix model for every target ratio. A policy that never converts cannot improve the resulting bound.

For example, w = 33, ℓ = 32, g = 64 and K = 1184 give the following exact certificates.

| Retention h | Skip | Save requests | Convert on request | Worst ratio |
|---:|---:|---|---:|---:|
| 0 | 17 | 18–50 | 51 | 188/153 ≈ 1.2288 |
| 8 | 21 | 22–54 | 55 | 833/660 ≈ 1.2621 |

In the free case the triggering bill is 50·96 + 1184 + 32 = 6016. The offline bill is 51·96 = 4896. Saving the first 33 values immediately would be unnecessary. A larger saving charge makes a later switch optimal because it also changes the cost faced by the oracle. Lean proves the upper bound for every horizon and a matching adversarial witness for **every** alternative delay and for never switching. These are exact model optima.

Lean anchors are Retention.latest, Retention.twoStops, Retention.cuts, Retention.interval, Retention.twoDelays, Retention.degree32 and Retention.degree32paid.

## 5. Why the competitive factor can fall below two

With history freely available after the initial window, let B(n) include the common prefix and cumulative lifted cost. Let G(n) be the sum of nonnegative direct premiums. At the first request where G would reach K, convert before paying that request's premium. This requires observing or bounding the current premium in advance. If the crossing never arrives, remaining direct is optimal.

The oracle pays B + min(G,K). After conversion the online excess equals the premium already paid, strictly less than K. This gives a factor of two, even for nonuniform nonnegative premiums. If G(n) ≤ 2B(n) for every prefix, then the previous premium is bounded by both K and twice the common cost. The ratio is at most **5/3**. The Phase 29 proxy satisfies this floor because 96−32 = 2·32. With paid capture the same bound holds in the flat model when K ≥ g + h and g ≤ 2ℓ.

**Tightness over the family.** Normalize the direct cost to three and lifted cost to one, take common prefix s and K = 2(r+1). The exact best deterministic ratio is

$$
1+\frac{2r}{s+3(r+1)}.
$$

Waiting r requests achieves it, and for every finite alternative the first converted request forces at least that ratio. Never converting approaches three. Holding s fixed and increasing r gives the limiting 5/3. This is a uniform bound over a family of cost instances. A fixed degree and a fixed resource cap can admit a smaller bound.

Lean anchors are Stopping.crossGuarantee, Stopping.fiveThirds, Flat.tightUpper, Flat.tightLower and Retention.paidFiveThirds.

## 6. When measured costs drift

Two failure modes constrain any future performance claim.

- **Blind current costs.** With shared prefix cost one, a switch can waste an arbitrarily expensive setup on a zero-premium request. Waiting can incur a single even larger premium. If the current price is hidden and unbounded before the choice, no finite uniform deterministic factor covers both possibilities.
- **Reversals.** Even with current prices visible, the adversary can offer cheap lifted execution until the policy converts and then impose an arbitrarily expensive lifted step while direct execution becomes cheap. If the policy never converts, the adversary stops after a long run favoring conversion. A bound needs restrictions on reversals or an additional escape action.

A quantitative alternative permits bounded reversals. Let B accumulate the cheaper per-step costs plus the shared prefix, G the positive direct premiums, V a bound on the total positive lifted premiums after conversion, E the extra instrumentation and retention bill, and [L,U] a conversion price range. The online trigger tests an estimate of cumulative G against L. Let e₋ and e₊ bound cumulative underestimation and overestimation at the decision points. The common lower bound on the oracle is B + min(G,L). The proven guarantee is

$$
A\le 2O+(U-L)+V+E+\max(e_-,e_+).
$$

It becomes a 2+ε ratio if the additive terms total at most εO. This concerns cumulative forecasting error. A per-operation error tolerance cannot be substituted without bounding its accumulation. The bound does not assert that real RustLace costs satisfy these hypotheses.

## 7. Scope and verification

The mathematical ingredients have precedents in [Newton interpolation](https://dlmf.nist.gov/3.3) and [online rent-or-buy analysis](https://arxiv.org/abs/0802.2832). The question examined here joins a minimal scale certificate, delayed retention and discrete conversion deadlines under one explicit comparator. No claim of literature priority is made.

Lean 4.33.1 checked 64 new theorem declarations across four files, with warnings treated as errors. The dependency audit found only standard Lean axioms. Reproduce from the repository root with the following commands.

```bash
cd proofs/incremental
export LEAN_PATH=.
for module in Foundations Lifting Window Stopping Retention Drift; do
    lean -DwarningAsError=true -o "$module.olean" "$module.lean" || exit 1
done
```

No execution policy follows automatically from these results. The key open empirical question is how often the common-work floor, retention charge and bounded reversal assumptions hold for real numerator and denominator widths.

[Reversible representation selection](reversible-selection.md) removes the one-way restriction and derives an exact quadratic migration graph.
