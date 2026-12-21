//! Exact interaction rank for two disjoint groups of Boolean variables.
//!
//! The unique multilinear polynomial over GF(2) is a change of basis from
//! the assignment table. Removing terms local to either side is equivalent
//! to centering at the all-zero row and column. The remaining coefficient
//! matrix therefore has precisely the centered table's binary rank.
use crate::{Expr, RelOp, cancel};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_TERMS: usize = 65_536;
const MAX_WORK: usize = 2_000_000;
type Terms = BTreeSet<u128>;

/// Exact properties of the supplied Boolean relation, before any projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interaction {
    /// Minimum number of separated products after removing local terms.
    pub rank: usize,
    /// Variables that can change the result, in partition order.
    pub essential: Vec<String>,
    /// Degree of the reduced Boolean polynomial (zero for constants).
    pub degree: u32,
    /// Number of distinct monomials using both sides.
    pub mixed_terms: usize,
}

/// Analysis never substitutes an estimate for an exact answer.
#[derive(Debug, PartialEq, Eq)]
pub enum AnalysisError {
    /// A name appeared twice in the partition.
    Duplicate(String),
    /// A symbol was absent from both lists.
    Missing(String),
    /// The supplied expression lies outside the Boolean polynomial fragment.
    Unsupported,
    /// A size, depth or work bound was reached.
    Limit,
    /// The caller cancelled the calculation.
    Cancelled,
}
impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate(n) => write!(f, "Repeated partition symbol '{n}'."),
            Self::Missing(n) => write!(f, "Unassigned symbol '{n}'."),
            Self::Unsupported => {
                f.write_str("Expected a Boolean polynomial, equality or logical connective.")
            }
            Self::Limit => f.write_str("Boolean interaction analysis exceeded its resource limit."),
            Self::Cancelled => f.write_str("Interaction analysis cancelled."),
        }
    }
}
impl std::error::Error for AnalysisError {}

struct Analyzer<'a> {
    variables: BTreeMap<&'a str, u128>,
    work: usize,
}

impl Analyzer<'_> {
    fn tick(&mut self) -> Result<(), AnalysisError> {
        if self.work >= MAX_WORK {
            return Err(AnalysisError::Limit);
        }
        if self.work % 256 == 0 && cancel::check() {
            return Err(AnalysisError::Cancelled);
        }
        self.work += 1;
        Ok(())
    }

    fn toggle(&mut self, out: &mut Terms, m: u128) -> Result<(), AnalysisError> {
        self.tick()?;
        if !out.remove(&m) {
            if out.len() >= MAX_TERMS {
                return Err(AnalysisError::Limit);
            }
            out.insert(m);
        }
        Ok(())
    }

    fn product(&mut self, a: &Terms, b: &Terms) -> Result<Terms, AnalysisError> {
        let mut out = Terms::new();
        for &x in a {
            for &y in b {
                // Boolean idempotence: multiplying square-free monomials
                // unions their variable sets. Duplicate terms cancel.
                self.toggle(&mut out, x | y)?;
            }
        }
        Ok(out)
    }

    fn terms(&mut self, e: &Expr, depth: usize) -> Result<Terms, AnalysisError> {
        self.tick()?;
        if depth > 128 {
            return Err(AnalysisError::Limit);
        }
        let next = depth + 1;
        match e {
            Expr::Sym(s) => Ok(Terms::from([*self
                .variables
                .get(s.as_str())
                .ok_or_else(|| AnalysisError::Missing(s.clone()))?])),
            Expr::Num(n) if n.is_integer() => {
                let odd = n
                    .numerator()
                    .magnitude()
                    .to_limbs()
                    .first()
                    .is_some_and(|v| v & 1 != 0);
                Ok(if odd { Terms::from([0]) } else { Terms::new() })
            }
            Expr::Pow(base, exp) => {
                let Expr::Num(k) = exp.as_ref() else {
                    return Err(AnalysisError::Unsupported);
                };
                if !k.is_integer() || k.is_negative() {
                    return Err(AnalysisError::Unsupported);
                }
                let t = self.terms(base, next)?;
                Ok(if k.is_zero() { Terms::from([0]) } else { t })
            }
            Expr::Add(items) => {
                let mut sum = Terms::new();
                for item in items {
                    for m in self.terms(item, next)? {
                        self.toggle(&mut sum, m)?;
                    }
                }
                Ok(sum)
            }
            Expr::Rel(op @ (RelOp::Eq | RelOp::Ne), a, b) => {
                let mut sum = self.terms(a, next)?;
                for m in self.terms(b, next)? {
                    self.toggle(&mut sum, m)?;
                }
                if *op == RelOp::Eq {
                    self.toggle(&mut sum, 0)?;
                }
                Ok(sum)
            }
            Expr::Fun(name, args) if name == "not" && args.len() == 1 => {
                let mut t = self.terms(&args[0], next)?;
                self.toggle(&mut t, 0)?;
                Ok(t)
            }
            Expr::Mul(items) => self.fold(items, next, false),
            Expr::Fun(name, args) if name == "and" || name == "or" => {
                self.fold(args, next, name == "or")
            }
            _ => Err(AnalysisError::Unsupported),
        }
    }

    fn fold(
        &mut self,
        items: &[Expr],
        depth: usize,
        disjunction: bool,
    ) -> Result<Terms, AnalysisError> {
        let mut result = Terms::from([0]);
        for item in items {
            let mut t = self.terms(item, depth)?;
            // OR is the complement of the product of complements.
            if disjunction {
                self.toggle(&mut t, 0)?;
            }
            result = self.product(&result, &t)?;
        }
        if disjunction {
            self.toggle(&mut result, 0)?;
        }
        Ok(result)
    }

    fn rank(&mut self, rows: BTreeMap<u128, Terms>) -> Result<usize, AnalysisError> {
        let mut pivots: BTreeMap<u128, Terms> = BTreeMap::new();
        for mut row in rows.into_values() {
            self.tick()?;
            while let Some(&col) = row.first() {
                if let Some(pivot) = pivots.get(&col) {
                    for &m in pivot {
                        self.toggle(&mut row, m)?;
                    }
                } else {
                    pivots.insert(col, row);
                    break;
                }
            }
        }
        Ok(pivots.len())
    }
}

// Coefficient support, degree, mixed monomial count and centered rank.
type Stats = (u128, u32, usize, usize);

// Column j represents the subset encoded by j. Group columns by the
// variables they contain and by degree to inspect a whole row at once.
const HAS_BIT: [u128; 7] = {
    let mut result = [0; 7];
    let mut i = 0;
    while i < 7 {
        result[i] = !(u128::MAX / ((1u128 << (1 << i)) + 1));
        i += 1;
    }
    result
};
const BY_DEGREE: [u128; 8] = {
    let mut result = [0; 8];
    let mut j = 0u32;
    while j < 128 {
        result[j.count_ones() as usize] |= 1u128 << j;
        j += 1;
    }
    result
};

// On each axis the subset transform sends Boolean polynomial coefficients
// to values on assignments. Over GF(2) the same transform is its inverse.
// Bit j of row i corresponds to data subset i and witness subset j.
fn transform(rows: &mut [u128], witness_bits: usize) {
    let mut step = 1;
    while step < rows.len() {
        for block in rows.chunks_exact_mut(step * 2) {
            let (low, high) = block.split_at_mut(step);
            for (a, b) in low.iter().zip(high) {
                *b ^= *a;
            }
        }
        step *= 2;
    }
    for (bit, &high) in HAS_BIT[..witness_bits].iter().enumerate() {
        let shift = 1 << bit;
        let low = !high;
        for row in &mut *rows {
            *row ^= (*row & low) << shift;
        }
    }
}

impl Analyzer<'_> {
    // Normalize each factor independently. This avoids expanding their
    // Cartesian product and shares all validation with sparse evaluation.
    fn packed(
        &mut self,
        factors: &[Expr],
        depth: usize,
        x: usize,
        w: usize,
    ) -> Result<Stats, AnalysisError> {
        let count = 1usize << x;
        let mut values = vec![u128::MAX; count];
        let mut rows = vec![0u128; count];
        for factor in factors {
            rows.fill(0);
            let terms = self.terms(factor, depth)?;
            if terms.len() <= 8 {
                // A short factor can populate its truth table directly.
                // Each monomial holds on all supersets of its variables.
                for term in terms {
                    self.tick()?;
                    let mut cols = u128::MAX >> (128 - (1usize << w));
                    let mut bits = term >> x;
                    while bits != 0 {
                        cols &= HAS_BIT[bits.trailing_zeros() as usize];
                        bits &= bits - 1;
                    }
                    let required = term as usize & (count - 1);
                    for (i, row) in rows.iter_mut().enumerate() {
                        if i & required == required {
                            *row ^= cols;
                        }
                    }
                }
            } else {
                for term in terms {
                    self.tick()?;
                    rows[term as usize & (count - 1)] |= 1u128 << (term >> x);
                }
                transform(&mut rows, w);
            }
            for (v, r) in values.iter_mut().zip(&rows) {
                *v &= *r;
            }
        }
        transform(&mut values, w);
        let mut basis = [0u128; 128];
        let (mut support, mut degree, mut mixed, mut rank) = (0, 0, 0, 0);
        let mut used_cols = 0u128;
        for (i, mut row) in values.into_iter().enumerate() {
            self.tick()?;
            if row == 0 {
                continue;
            }
            support |= i as u128;
            used_cols |= row;
            let max_w = BY_DEGREE[..=w]
                .iter()
                .rposition(|mask| row & mask != 0)
                .unwrap();
            degree = degree.max(i.count_ones() + max_w as u32);
            if i == 0 {
                continue;
            }
            row &= !1;
            mixed += row.count_ones() as usize;
            while row != 0 {
                let pivot = &mut basis[row.trailing_zeros() as usize];
                if *pivot == 0 {
                    *pivot = row;
                    rank += 1;
                    break;
                }
                row ^= *pivot;
            }
        }
        for (j, cols) in HAS_BIT[..w].iter().enumerate() {
            if used_cols & cols != 0 {
                support |= 1u128 << (x + j);
            }
        }
        Ok((support, degree, mixed, rank))
    }
}

// A bounded look at the outer product only. Sums of products such as
// dot products already have a compact representation in the sparse path.
fn prefer_packed(factors: &[Expr], x: usize, w: usize) -> bool {
    if x > 7 || w > 7 || !(2..=128).contains(&factors.len()) {
        return false;
    }
    let mut estimate = 1usize;
    for f in factors {
        let width = match f {
            Expr::Rel(RelOp::Eq, ..) => 3,
            Expr::Rel(RelOp::Ne, ..) => 2,
            Expr::Add(items) => items.len(),
            Expr::Fun(name, _) if name == "or" || name == "not" => 2,
            _ => 1,
        };
        estimate = estimate.saturating_mul(width);
        if estimate >= 16.max(1 << x) {
            return true;
        }
    }
    false
}

// Each disjoint cross-partition equality or inequality fixes one witness
// bit given one data bit. The assignment table on used bits is a permutation
// matrix. Centering removes two dimensions for even size: the even-parity
// row space has codimension one and contains the constant vector.
fn matching(tests: &[Expr], vars: &BTreeMap<&str, u128>, mask: u128) -> Option<u128> {
    if tests.is_empty() || tests.len() > vars.len() / 2 {
        return None;
    }
    let mut support = 0;
    for test in tests {
        let Expr::Rel(RelOp::Eq | RelOp::Ne, a, b) = test else {
            return None;
        };
        let (Expr::Sym(x), Expr::Sym(y)) = (a.as_ref(), b.as_ref()) else {
            return None;
        };
        let pair = *vars.get(x.as_str())? | *vars.get(y.as_str())?;
        if pair & mask == 0 || pair & !mask == 0 || pair & support != 0 {
            return None;
        }
        support |= pair;
    }
    Some(support)
}

/// Analyze the conjunction of `tests` with shared Boolean assignments.
/// Use one test for a single expression. The empty conjunction is true.
/// Integer coefficients are reduced modulo two. Partitions must be disjoint
/// and cover all symbols. At most 128 names, 65,536 terms per polynomial,
/// depth 128 and two million work units are accepted.
pub fn analyze(
    tests: &[Expr],
    data: &[&str],
    witness: &[&str],
) -> Result<Interaction, AnalysisError> {
    analyze_impl(tests, data, witness, true)
}

fn analyze_impl(
    tests: &[Expr],
    data: &[&str],
    witness: &[&str],
    adaptive: bool,
) -> Result<Interaction, AnalysisError> {
    if data.len().saturating_add(witness.len()) > 128 {
        return Err(AnalysisError::Limit);
    }
    let mut variables = BTreeMap::new();
    for (i, &name) in data.iter().chain(witness).enumerate() {
        if variables.insert(name, 1u128 << i).is_some() {
            return Err(AnalysisError::Duplicate(name.to_owned()));
        }
    }
    let mut analyzer = Analyzer { variables, work: 0 };
    analyzer.tick()?;
    let mask = if data.len() == 128 {
        u128::MAX
    } else {
        (1u128 << data.len()) - 1
    };
    let (factors, depth) = match tests {
        [Expr::Mul(items)] => (items.as_slice(), 1),
        [Expr::Fun(name, items)] if name == "and" => (items.as_slice(), 1),
        _ => (tests, 0),
    };
    let pairs = if adaptive {
        matching(factors, &analyzer.variables, mask)
    } else {
        None
    };
    let (support, degree, mixed_terms, rank) = if let Some(bits) = pairs {
        let n = factors.len() as u32;
        let eq = factors
            .iter()
            .filter(|t| matches!(t, Expr::Rel(RelOp::Eq, _, _)))
            .count() as u32;
        // Each equality contributes 1+x+w, each inequality x+w. There
        // are 2^eq local monomials on each side, overlapping only at 1
        // when all factors include a constant.
        let size = 1usize.checked_shl(n).ok_or(AnalysisError::Limit)?;
        let total = 3usize
            .checked_pow(eq)
            .and_then(|v| v.checked_mul(1usize << (n - eq)))
            .ok_or(AnalysisError::Limit)?;
        let local = 1usize << eq;
        (
            bits,
            n,
            total - local - (local - usize::from(eq == n)),
            size - 2,
        )
    } else if adaptive && prefer_packed(factors, data.len(), witness.len()) {
        analyzer.packed(factors, depth, data.len(), witness.len())?
    } else {
        let terms = match tests {
            [e] => analyzer.terms(e, 0)?,
            _ => analyzer.fold(tests, 0, false)?,
        };
        let mut rows = BTreeMap::<u128, Terms>::new();
        let mut support = 0;
        let mut degree = 0;
        let mut mixed_terms = 0;
        for term in terms {
            analyzer.tick()?;
            support |= term;
            degree = degree.max(term.count_ones());
            let (x, w) = (term & mask, term & !mask);
            if x != 0 && w != 0 {
                rows.entry(x).or_default().insert(w);
                mixed_terms += 1;
            }
        }
        (support, degree, mixed_terms, analyzer.rank(rows)?)
    };
    let essential = data
        .iter()
        .chain(witness)
        .enumerate()
        .filter(|(i, _)| support & (1u128 << i) != 0)
        .map(|(_, s)| s.to_string())
        .collect();

    Ok(Interaction {
        rank,
        essential,
        degree,
        mixed_terms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_terms_and_dependent_columns() {
        let x = Expr::sym("x");
        let w = Expr::sym("w");
        let e = Expr::Add(vec![
            Expr::mul(x.clone(), w.clone()),
            x.clone(),
            Expr::num(1),
        ]);
        let report = analyze(&[e], &["x"], &["w"]).unwrap();
        assert_eq!((report.rank, report.degree, report.mixed_terms), (1, 2, 1));
        let cancel = Expr::Add(vec![x.clone(), Expr::pow(x, Expr::num(2)), w]);
        let report = analyze(&[cancel], &["x"], &["w"]).unwrap();
        assert_eq!(report.essential, ["w"]);
        assert_eq!(report.rank, 0);
        let e = Expr::mul(
            Expr::add(Expr::sym("x"), Expr::sym("y")),
            Expr::add(Expr::sym("u"), Expr::sym("v")),
        );
        let report = analyze(&[e], &["x", "y"], &["u", "v"]).unwrap();
        assert_eq!((report.rank, report.mixed_terms), (1, 4));
    }

    #[test]
    fn equality_conjunction_attains_the_sharp_bound() {
        for n in 1..=7 {
            let x: Vec<_> = (0..n).map(|i| format!("x{i}")).collect();
            let w: Vec<_> = (0..n).map(|i| format!("w{i}")).collect();
            let data: Vec<_> = x.iter().map(String::as_str).collect();
            let witness: Vec<_> = w.iter().map(String::as_str).collect();
            let tests: Vec<_> = data
                .iter()
                .zip(&witness)
                .map(|(a, b)| Expr::relation(RelOp::Eq, Expr::sym(a), Expr::sym(b)))
                .collect();
            for test in &tests {
                assert_eq!(
                    analyze(std::slice::from_ref(test), &data, &witness)
                        .unwrap()
                        .rank,
                    0
                );
            }
            let report = analyze(&tests, &data, &witness).unwrap();
            assert_eq!(report.rank, (1 << n) - 2);
            let mut pairs = tests;
            for i in 0..=n {
                // Compare both surface forms with forced sparse elimination.
                assert_eq!(
                    analyze(&pairs, &data, &witness),
                    analyze_impl(&pairs, &data, &witness, false)
                );
                assert_eq!(
                    analyze(&pairs, &data, &witness),
                    analyze(&[Expr::Mul(pairs.clone())], &data, &witness)
                );
                if i < n {
                    pairs[i] = Expr::relation(RelOp::Ne, Expr::sym(witness[i]), Expr::sym(data[i]));
                }
            }
        }
    }

    #[test]
    fn compare_independent_centered_tables() {
        // Check low-index monomial subsets with
        // local terms, then sample higher-degree four-bit functions.
        let vars = ["x", "y", "u", "v"];
        for code in (0..256u32).chain((0..512).map(|i| (i * 40503 + 17) % 65536)) {
            let masks: Vec<_> = (0..16).filter(|m| code & (1 << m) != 0).collect();
            let poly = Expr::Add(
                masks
                    .iter()
                    .map(|m| {
                        Expr::Mul(
                            vars.iter()
                                .enumerate()
                                .filter(|(i, _)| m & (1 << i) != 0)
                                .map(|(_, s)| Expr::sym(s))
                                .collect(),
                        )
                    })
                    .collect(),
            );
            let report = analyze(&[poly], &vars[..2], &vars[2..]).unwrap();
            let f = |x: u32, w: u32| -> u32 {
                let bits = x | (w << 2);
                masks.iter().filter(|&&m| bits & m == m).count() as u32 % 2
            };
            // Count the row span directly, without using the production eliminator.
            let mut span = BTreeSet::from([0]);
            for x in 0..4 {
                let row = (0..4).fold(0, |r, w| r | ((f(x, w) ^ f(0, w) ^ f(x, 0) ^ f(0, 0)) << w));
                let extra: Vec<_> = span.iter().map(|v| v ^ row).collect();
                span.extend(extra);
            }
            assert_eq!(1 << report.rank, span.len(), "code {code}");
        }
    }

    #[test]
    fn packed_reports_match_sparse_across_all_table_sizes() {
        let names: Vec<_> = (0..14).map(|i| format!("s{i}")).collect();
        let vars: Vec<_> = names.iter().map(String::as_str).collect();
        for x in 0..=7 {
            for w in 0..=7 {
                let (data, witness) = vars[..x + w].split_at(x);
                for seed in 0..4 {
                    let symbol = |i: usize| {
                        if x + w == 0 {
                            Expr::num(1)
                        } else {
                            Expr::sym(vars[(i + seed) % (x + w)])
                        }
                    };
                    let mut factors: Vec<_> = (0..5)
                        .map(|i| {
                            Expr::Rel(
                                if (seed + i) % 3 == 0 {
                                    RelOp::Ne
                                } else {
                                    RelOp::Eq
                                },
                                Box::new(symbol(i)),
                                Box::new(Expr::Add(vec![
                                    symbol(i + x),
                                    Expr::Mul(vec![symbol(i + 1), symbol(i + 2)]),
                                ])),
                            )
                        })
                        .collect();
                    factors.push(Expr::Add(vec![
                        symbol(x + w),
                        symbol(1),
                        Expr::num(seed as i64),
                    ]));
                    assert!(prefer_packed(&factors, x, w));
                    let expected = analyze_impl(&factors, data, witness, false).unwrap();
                    assert_eq!(analyze(&factors, data, witness).unwrap(), expected);
                    assert_eq!(
                        analyze(&[Expr::Mul(factors.clone())], data, witness).unwrap(),
                        expected
                    );
                    assert_eq!(
                        analyze(&[Expr::Fun("and".into(), factors)], data, witness).unwrap(),
                        expected
                    );
                }
            }
        }
    }

    #[test]
    fn packed_dense_factor_preserves_highest_row_and_column() {
        let names: Vec<_> = (0..14).map(|i| format!("a{i}")).collect();
        let vars: Vec<_> = names.iter().map(String::as_str).collect();
        let symbols: Vec<_> = vars.iter().map(|v| Expr::sym(v)).collect();
        let mut terms = symbols.clone();
        terms.push(Expr::Mul(symbols));
        let factor = Expr::Add(terms);
        let tests = vec![factor; 2];
        assert!(prefer_packed(&tests, 7, 7));
        let (x, w) = vars.split_at(7);
        let result = analyze(&tests, x, w).unwrap();
        assert_eq!(result, analyze_impl(&tests, x, w, false).unwrap());
        assert_eq!((result.degree, result.rank, result.mixed_terms), (14, 1, 1));
        assert_eq!(result.essential, names);
    }

    #[test]
    fn packed_validates_even_after_false_and_respects_dimensions() {
        let mut factors = vec![Expr::Add(vec![Expr::sym("x"), Expr::sym("x")]); 8];
        assert!(prefer_packed(&factors, 7, 7));
        assert!(!prefer_packed(&factors, 8, 7));
        assert!(!prefer_packed(&factors, 7, 8));
        factors.push(Expr::sym("missing"));
        assert_eq!(
            analyze(&factors, &["x"], &[]),
            Err(AnalysisError::Missing("missing".into()))
        );
        factors.push(Expr::real("0.5"));
        assert_eq!(
            analyze(&factors, &["x"], &["missing"]),
            Err(AnalysisError::Unsupported)
        );
    }

    #[test]
    fn reject_ambiguous_or_unbounded_inputs() {
        use AnalysisError::*;
        assert_eq!(analyze(&[], &["x"], &["x"]), Err(Duplicate("x".into())));
        assert_eq!(
            analyze(&[Expr::sym("y")], &["x"], &[]),
            Err(Missing("y".into()))
        );
        assert_eq!(analyze(&[Expr::real("0.4")], &[], &[]), Err(Unsupported));
        assert_eq!(analyze(&[], &["x"; 129], &[]), Err(Limit));
        let names: Vec<_> = (0..128).map(|n| format!("v{n}")).collect();
        let vars: Vec<_> = names.iter().map(String::as_str).collect();
        assert_eq!(analyze(&[Expr::sym("v127")], &vars, &[]).unwrap().rank, 0);
        let factors = vars[..17]
            .iter()
            .map(|s| Expr::Add(vec![Expr::num(1), Expr::sym(s)]))
            .collect();
        assert_eq!(analyze(&[Expr::Mul(factors)], &vars, &[]), Err(Limit));
        let _guard = cancel::arm(Some(std::time::Instant::now()));
        assert_eq!(analyze(&[], &[], &[]), Err(Cancelled));
    }
}
