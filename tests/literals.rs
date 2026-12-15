//! Constant code strings are analysed, not just flagged: eval("...") / new Function("...") / exec("...")
//! with only literal arguments are parsed and their capabilities reported. Only non-literal
//! (computed / decoded) code is a DynamicCode alert. Long lines that are one data literal are not obfuscation.

use pkgdiff::{Finding, Kind, diff_paths, is_alert};
use std::path::{Path, PathBuf};

fn fx(case: &str, side: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(case)
        .join(side)
}
fn run(case: &str) -> Vec<Finding> {
    diff_paths(&fx(case, "old"), &fx(case, "new")).unwrap()
}

#[test]
fn literal_code_is_analysed_dynamic_code_alerts() {
    let f = run("literal_eval");
    let get = |k: Kind, d: &str| f.iter().find(|x| x.kind == k && x.detail == d);
    // capabilities hidden inside literal code strings are found (JS and Python), at the call's line
    let cp = get(Kind::ProcessExec, "child_process").expect("child_process inside eval literal");
    assert_eq!((cp.file.as_str(), cp.line), ("index.js", 4));
    assert!(get(Kind::ProcessExec, "subprocess").is_some(), "{f:#?}");
    // computed code is still a DynamicCode alert
    assert!(
        get(Kind::DynamicCode, "eval").is_some_and(is_alert),
        "{f:#?}"
    );
    // literal-only Function/eval/exec is informational
    for x in f
        .iter()
        .filter(|x| x.kind == Kind::DynamicCode && x.detail.ends_with("(literal)"))
    {
        assert!(!is_alert(x), "{x:#?}");
    }
    assert!(
        get(Kind::DynamicCode, "Function(literal)").is_some(),
        "{f:#?}"
    );
    assert!(
        get(Kind::DynamicCode, "Function").is_none(),
        "literal-only Function must not alert: {f:#?}"
    );
}

#[test]
fn long_data_literal_is_not_obfuscation() {
    let f = run("data_line");
    assert!(!f.iter().any(|x| x.kind == Kind::Obfuscation), "{f:#?}");
}
