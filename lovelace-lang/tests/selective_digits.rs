//! Exact decimal windows through the public interpreter.
use lovelace_lang::Engine;

#[test]
fn signed_positions_leading_zeros_and_periods() {
    let mut e = Engine::new();
    for (source, expected) in [
        ("digit(1,-1000000,97)", "5 (Natural)"),
        ("digits(-1,-1,6,97)", "010309"),
        ("digits(1/7,-1,8)", "14285714"),
        ("digits(-12.5,3,7)", "0012500"),
        ("digit(12345678,1,125)", "6 (Natural)"),
        ("digits(1,-2,4,8)", "2500"),
    ] {
        let v = e.eval(source).unwrap();
        assert_eq!(e.format_typed(&v), expected);
    }
    e.set_precision(3);
    assert!(
        e.eval("digit(1/97,-4)")
            .unwrap_err()
            .message
            .contains("exact numeric")
    );
    for source in [
        "digit(1,-1,0)",
        "digits(1,0,0)",
        "digits(1,0,1000001)",
        "digit(1,0.5)",
    ] {
        assert!(e.eval(source).is_err(), "{source}");
    }
}
