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
    let (support, degree, mixed_terms, rank) =
        if let Some(bits) = matching(tests, &analyzer.variables, mask) {
            let n = tests.len() as u32;
            let eq = tests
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
                // A single product forces generic polynomial elimination.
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
