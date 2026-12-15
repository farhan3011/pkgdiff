//! Network test (run with `cargo test -- --ignored`).

#[test]
#[ignore]
fn requests_2_31_to_2_32_has_no_exec() {
    let f = pkgdiff::diff_pypi("requests", "2.31.0", "2.32.0").unwrap();
    assert!(
        !f.iter().any(|x| x.kind == pkgdiff::Kind::ProcessExec),
        "{f:#?}"
    );
}
