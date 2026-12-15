//! Red-team regression suite: every inert evasion fixture under tests/fixtures/redteam_* must ALERT,
//! except the few where an informational finding is the right outcome (listed with the reason).
//! Matrix and techniques: bench/results/redteam.md.

use pkgdiff::{alerts, diff_paths};
use std::path::Path;

/// (case, why info-only is acceptable)
const INFO_OK: &[(&str, &str)] = &[
    (
        "redteam_py_entry_points",
        "a new console script only runs when the user invokes it",
    ),
    (
        "redteam_js_wasm_inline",
        "WebAssembly has no I/O of its own; any I/O needs a capability we detect",
    ),
];

#[test]
fn every_redteam_case_is_caught() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut cases: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("redteam_"))
        .collect();
    cases.sort();
    assert!(cases.len() >= 40, "fixtures missing: {}", cases.len());
    let mut failures = Vec::new();
    for case in &cases {
        let d = root.join(case);
        let f = diff_paths(&d.join("old"), &d.join("new")).unwrap();
        let alerted = alerts(&f).into_iter().any(|a| a);
        let ok = if INFO_OK.iter().any(|(c, _)| c == case) {
            !f.is_empty()
        } else {
            alerted
        };
        if !ok {
            failures.push(format!(
                "{case}: {}",
                f.iter()
                    .map(|x| format!("{:?}:{}", x.kind, x.detail))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} evasions not caught:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
