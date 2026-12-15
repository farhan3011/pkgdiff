//! A capability that already existed only in non-shipped code (tests, tooling) must still alert
//! when it newly appears in shipped code. Otherwise an attacker can hide behind the test suite.

use pkgdiff::{Kind, alerts, diff_paths};
use std::path::Path;

fn check(case: &str, detail: &str) {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(case);
    let f = diff_paths(&d.join("old"), &d.join("new")).unwrap();
    let a = alerts(&f);
    assert!(
        f.iter()
            .zip(&a)
            .any(|(x, al)| *al && x.kind == Kind::ProcessExec && x.detail.starts_with(detail)),
        "{f:#?} {a:?}"
    );
}

#[test]
fn npm_test_only_capability_moved_into_shipped_code() {
    check("moved_to_shipped", "child_process");
}

#[test]
fn pypi_tooling_only_capability_moved_into_package() {
    check("py_moved_to_shipped", "subprocess");
}
