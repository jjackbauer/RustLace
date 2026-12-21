//! Fuse pure symbolic calls when the producer already has an admitted DAG.
//! Misses and all expressions requiring user code use normal dispatch.
use crate::{Engine, Expr, Sym, Value, builtins};
use lovelace_symbolics::{cache::Graph, cancel};
use std::borrow::Cow;

fn symbol<'a>(engine: &'a Engine, arg: &Expr) -> Option<&'a str> {
    let Expr::Var(name, _) = arg else { return None };
    let Value::Symbolic(Sym::Sym(s)) = engine.lookup(name)? else {
        return None;
    };
    Some(s)
}

fn replacement<'a>(engine: &'a Engine, arg: &Expr) -> Option<Cow<'a, Sym>> {
    match arg {
        Expr::Var(name, _) => match engine.lookup(name)? {
            Value::Symbolic(s) => Some(Cow::Borrowed(s)),
            v @ (Value::Natural(_) | Value::Integer(_)) => builtins::as_expr(v).map(Cow::Owned),
            _ => None,
        },
        Expr::Number(s) if s.bytes().all(|b| b.is_ascii_digit()) => {
            Some(Cow::Owned(Sym::num(s.parse().ok()?)))
        }
        _ => None,
    }
}

fn lookup(engine: &Engine, name: &str, args: &[Expr]) -> Option<Graph> {
    let [Expr::Var(input, _), rest @ ..] = args else {
        return None;
    };
    let Value::Symbolic(tree) = engine.lookup(input)? else {
        return None;
    };
    let cache = &engine.symbolic_cache;
    match (name, rest) {
        ("expand", []) => cache.expanded_graph(tree),
        ("diff", [var]) => cache.derivative_graph(tree, symbol(engine, var)?),
        ("subs", [var, r]) => {
            cache.substituted_graph(tree, symbol(engine, var)?, replacement(engine, r)?.as_ref())
        }
        _ => None,
    }
}

pub(super) fn evaluate(engine: &mut Engine, name: &str, args: &[Expr]) -> Option<Sym> {
    if engine.progress_sink.is_some() || engine.funcs.contains_key(name) || cancel::check() {
        return None;
    }
    let [Expr::Call(inner, inputs, _), var, rest @ ..] = args else {
        // A standalone substitution with a live replacement binding is
        // often a stream of misses. Let the builtin perform its one lookup
        // instead of hashing both trees here and again on a miss.
        if name == "subs" && matches!(args.last(), Some(Expr::Var(..))) {
            return None;
        }
        return lookup(engine, name, args).map(|graph| graph.expression());
    };
    if engine.funcs.contains_key(inner) {
        return None;
    }
    let graph = lookup(engine, inner, inputs)?;
    let variable = symbol(engine, var)?.to_owned();
    match (name, rest) {
        ("diff", []) => Some(engine.symbolic_cache.diff_graph(&graph, &variable)),
        ("subs", [r]) => {
            let r = replacement(engine, r)?.into_owned();
            Some(
                engine
                    .symbolic_cache
                    .substitute_graph(&graph, &variable, &r),
            )
        }
        _ => None,
    }
}
