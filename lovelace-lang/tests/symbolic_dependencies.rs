//! Script coverage of Boolean rank and partition validation.
use lovelace_lang::Engine;

#[test]
fn symbolic_partitions_and_cancellation() {
    let mut engine = Engine::new();
    engine
        .eval(r#"x=symbol("x");y=symbol("y");u=symbol("u");v=symbol("v")"#)
        .unwrap();
    for (test, rank) in [
        ("x*u+y*v", 2),
        ("(x+y)*(u+v)", 1),
        ("x^2*u+x*u", 0),
        ("x+y+u+v", 0),
        ("[x==u,y==v]", 2),
        ("[x==u,y==u]", 1),
    ] {
        let value = engine
            .eval(&format!("interaction_rank({test},[x,y],[u,v])"))
            .unwrap();
        assert_eq!(
            engine.format_typed(&value),
            format!("{rank} (Natural)"),
            "{test}"
        );
    }
    for args in [
        "x*u,[x],[x,u]",
        "x*y,[x],[u]",
        "sin(x),[x],[u]",
        "x,[1],[u]",
        "x/u,[x],[u]",
    ] {
        assert!(
            engine.eval(&format!("interaction_rank({args})")).is_err(),
            "{args}"
        );
    }
}
