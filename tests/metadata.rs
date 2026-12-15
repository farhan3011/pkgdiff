//! Registry-metadata provenance signals, from the npm version documents of old and new.
//! Measured on tuning data (2026-12-15): some signal on 53/80 hijacks vs 2/200 clean updates.

use pkgdiff::{Kind, provenance_drop};

const SIGNED: &str = r#"{"version":"1.0.0","gitHead":"aaa111","_npmUser":{"name":"alice"},
  "dist":{"tarball":"x","attestations":{"url":"https://registry.npmjs.org/-/npm/v1/attestations/x@1.0.0","provenance":{"predicateType":"https://slsa.dev/provenance/v1"}}}}"#;

fn details(old: &str, new: &str) -> Vec<String> {
    let f = provenance_drop(old, new).unwrap();
    assert!(
        f.iter()
            .all(|x| x.kind == Kind::ProvenanceDrop && x.file == "package.json"),
        "{f:#?}"
    );
    let mut d: Vec<_> = f.into_iter().map(|x| x.detail).collect();
    d.sort();
    d
}

#[test]
fn normal_ci_release_is_silent() {
    let new = SIGNED.replace("1.0.0", "1.0.1").replace("aaa111", "bbb222");
    assert!(details(SIGNED, &new).is_empty());
}

#[test]
fn hijack_published_from_a_laptop() {
    // no attestation, no gitHead
    let new = r#"{"version":"1.0.1","_npmUser":{"name":"alice"},"dist":{"tarball":"x"}}"#;
    assert_eq!(
        details(SIGNED, new),
        vec!["attestation dropped", "gitHead dropped"]
    );
}

#[test]
fn republished_without_a_new_commit() {
    let new = SIGNED.replace("1.0.0", "1.0.1");
    assert_eq!(details(SIGNED, &new), vec!["gitHead unchanged"]);
}

/// Publisher changes are common in healthy projects (25/200 clean updates): never a finding.
#[test]
fn publisher_change_alone_is_silent() {
    let new = SIGNED
        .replace("1.0.0", "1.0.1")
        .replace("aaa111", "bbb222")
        .replace("alice", "bob");
    assert!(details(SIGNED, &new).is_empty());
}

#[test]
fn never_signed_never_had_githead_is_silent() {
    let old = r#"{"version":"1.0.0","dist":{"tarball":"x"}}"#;
    let new = r#"{"version":"1.0.1","dist":{"tarball":"x"}}"#;
    assert!(details(old, new).is_empty());
}
