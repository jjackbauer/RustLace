//! Interpreter bindings remain live across memoized symbolic operations.
use lovelace_lang::{Engine, Value};
use lovelace_symbolics::Expr;

#[test]
fn rebinding_deletion_and_replacement_are_observed() {
    let mut e = Engine::new();
    e.eval(r#"x=symbol("x"); y=symbol("y"); f=x^2+y; a=2"#)
        .unwrap();
    for (source, expected) in [
        ("diff(f,x)", "2*x"),
        ("a=3; diff(f,x)", "2*x"),
        ("diff(f,y)", "1"),
        ("subs(f,x,a)", "y + 9"),
        ("a=4; subs(f,x,a)", "y + 16"),
        ("f=x^3; diff(f,x)", "3*x^2"),
        ("diff(f,x)", "3*x^2"),
    ] {
        let value = e.eval(source).unwrap();
        assert_eq!(
            e.format_typed(&value),
            format!("{expected} (Symbolic)"),
            "{source}"
        );
    }
    let revision = e.revision();
    e.clear_symbolic_cache();
    assert_eq!(e.revision(), revision);
    e.set_variable("f", Value::Symbolic(Expr::sym("y")));
    let result = e.eval("diff(f,x)").unwrap();
    assert_eq!(e.format_typed(&result), "0 (Symbolic)");
    assert!(e.remove_variable("f"));
    assert!(e.eval("diff(f,x)").is_err());
}

#[test]
fn warm_calls_still_execute_argument_code_and_validate_types() {
    let mut e = Engine::new();
    e.eval(r#"x=symbol("x"); f=x^3; func tap(v){ print(v); return v }"#)
        .unwrap();
    for _ in 0..2 {
        let result = e.eval("diff(tap(f),x)").unwrap();
        assert_eq!(e.take_output(), ["x^3"]);
        assert_eq!(e.format_typed(&result), "3*x^2 (Symbolic)");
        assert!(e.eval("diff(f,1)").is_err());
    }
}

#[test]
fn nested_graph_calls_follow_live_bindings_and_preserve_side_effects() {
    let mut e = Engine::new();
    e.eval(r#"x=symbol("x"); y=symbol("y"); f=(x+1)^4; func tap(v){print(v);return v}"#)
        .unwrap();
    for _ in 0..5 {
        let v = e.eval("subs(expand(f),x,2)").unwrap();
        assert_eq!(e.format_typed(&v), "81 (Symbolic)");
    }
    for k in [3, 4, 2] {
        e.set_variable("k", Value::Symbolic(Expr::num(k)));
        let v = e.eval("subs(expand(f),x,k)").unwrap();
        assert_eq!(e.format_typed(&v), format!("{} (Symbolic)", (k + 1).pow(4)));
    }
    e.eval("subs(expand(f),x,tap(3))").unwrap();
    assert_eq!(e.take_output(), ["3"]);
    let v = e.eval("f=(x+2)^4; subs(expand(f),x,2)").unwrap();
    assert_eq!(e.format_typed(&v), "256 (Symbolic)");
    for _ in 0..4 {
        let v = e.eval("subs(diff(f,x),x,3)").unwrap();
        assert_eq!(e.format_typed(&v), "500 (Symbolic)");
        let v = e.eval("diff(subs(f,x,y),x)").unwrap();
        assert_eq!(e.format_typed(&v), "0 (Symbolic)");
    }
    assert!(e.eval("diff(expand(f),1)").is_err());
    assert!(e.eval("subs(expand(f),x)").is_err());
}
