use super::*;

#[test]
fn indexed_period_preserves_the_budget_boundary_and_preperiod() {
    let one = Nat::from_u64(1);
    for (den, prefix) in [(97, 0), (194, 1)] {
        let d = Nat::from_u64(den);
        let truncated = Real::from_fraction(&one, &d, 96 + prefix).unwrap();
        assert!(!truncated.is_exact());
        assert_eq!(truncated.period_length(), 0);
        let exact = Real::from_fraction(&one, &d, 97 + prefix).unwrap();
        assert!(exact.is_exact());
        assert_eq!(exact.period_length(), 96);
        assert_eq!(exact.period_start(), prefix as i64);
    }
}
