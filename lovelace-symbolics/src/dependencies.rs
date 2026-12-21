//! Structural support of a canonical expression and sparse differentiation.
use crate::{Expr, cancel, diff};
use std::collections::{BTreeMap, BTreeSet};

/// Sorted free symbols and their occurrence counts on the stored tree.
/// A structural occurrence need not change every evaluation of the expression.
#[derive(Debug, PartialEq, Eq)]
pub struct Dependencies {
    /// Counts use the same binding rules as [Expr::free_symbols].
    pub occurrences: BTreeMap<String, usize>,
    /// True for the polynomial subset where missing symbols imply zero derivatives.
    pub polynomial: bool,
}

// Keep the binder rules in one walk. Returning a flag lets differentiation
// opt out of pruning for formal derivatives, guards and domain-sensitive nodes.
fn visit<'a>(expr: &'a Expr, mut symbol: impl FnMut(&'a str)) -> bool {
    let mut pending = vec![expr];
    let mut polynomial = true;
    while let Some(e) = pending.pop() {
        match e {
            Expr::Num(_) => {}
            Expr::Sym(name) => symbol(name),
            Expr::Add(items) | Expr::Mul(items) => pending.extend(items),
            Expr::Pow(a, b) => {
                polynomial &=
                    matches!(b.as_ref(), Expr::Num(n) if n.is_integer() && !n.is_negative());
                pending.extend([a.as_ref(), b.as_ref()]);
            }
            Expr::Div(a, b) | Expr::Rel(_, a, b) => {
                polynomial = false;
                pending.extend([a.as_ref(), b.as_ref()]);
            }
            Expr::Fun(name, args) => {
                polynomial = false;
                match name.as_str() {
                    "rootof" => {}
                    "derivative" => {
                        if args.len() >= 2 && args[1..].iter().all(|v| matches!(v, Expr::Sym(_))) {
                            pending.push(&args[0]);
                        }
                    }
                    _ => pending.extend(args),
                }
            }
            Expr::Real(_) | Expr::Complex(_, _) => polynomial = false,
        }
    }
    polynomial
}

fn support(expr: &Expr) -> (BTreeSet<&str>, bool) {
    let mut names = BTreeSet::new();
    let poly = visit(expr, |s| {
        names.insert(s);
    });
    (names, poly)
}

impl Expr {
    /// Every free symbol name, sorted. Only unique names are copied.
    pub fn free_symbols(&self) -> Vec<String> {
        support(self).0.into_iter().map(str::to_owned).collect()
    }

    /// Count structural occurrences, excluding bound names.
    pub fn dependencies(&self) -> Dependencies {
        let mut counts = BTreeMap::new();
        let polynomial = visit(self, |s| *counts.entry(s).or_insert(0) += 1);
        Dependencies {
            occurrences: counts.into_iter().map(|(s, n)| (s.to_owned(), n)).collect(),
            polynomial,
        }
    }
}

/// Differentiate once per requested column, keeping column order and duplicates.
/// For non-polynomials use the full derivative rules even for absent symbols.
pub fn gradient(expr: &Expr, names: &[&str]) -> Vec<Expr> {
    gradient_with(expr, names, diff)
}

pub(crate) fn gradient_with(
    expr: &Expr,
    names: &[&str],
    mut derive: impl FnMut(&Expr, &str) -> Expr,
) -> Vec<Expr> {
    let (vars, poly) = support(expr);
    names
        .iter()
        .map(|&name| {
            if poly && !vars.contains(name) && !cancel::check() {
                Expr::num(0)
            } else {
                derive(expr, name)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binding_and_occurrence_counts() {
        let x = Expr::sym("x");
        let y = Expr::sym("y");
        let expr = Expr::Add(vec![
            x.clone(),
            Expr::Mul(vec![x.clone(), y.clone()]),
            Expr::Fun("rootof".into(), vec![Expr::sym("t"), Expr::num(1)]),
            Expr::derivative(y.clone(), vec!["z".into()]),
        ]);
        assert_eq!(expr.free_symbols(), ["x", "y"]);
        let deps = expr.dependencies();
        assert_eq!(
            deps.occurrences,
            BTreeMap::from([("x".into(), 2), ("y".into(), 2)])
        );
        assert!(!deps.polynomial);
    }

    #[test]
    fn pruning_preserves_formal_derivatives_and_column_order() {
        let x = Expr::sym("x");
        let names = ["z", "x", "x", "y"];
        for e in [
            Expr::pow(x.clone(), Expr::num(3)),
            Expr::Fun("floor".into(), vec![x.clone()]),
            Expr::Fun("abs".into(), vec![x.clone()]),
            Expr::derivative(x, vec!["y".into()]),
        ] {
            assert_eq!(
                gradient(&e, &names),
                names.iter().map(|v| diff(&e, v)).collect::<Vec<_>>()
            );
        }
    }
}
