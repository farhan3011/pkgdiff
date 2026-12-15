//! v0.1 spec. Fixtures are harmless "fake malware" (see CLAUDE.md, Tier 1): parsed, never run.
//!
//! Semantics: capabilities are compared at PACKAGE level, keyed by (kind, detail).
//! A finding is reported only if (kind, detail) is absent from the old version.
//! Line numbers / file moves alone never produce findings.

use pkgdiff::{Finding, Kind, diff_paths};
use std::path::{Path, PathBuf};

fn fx(case: &str, side: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(case)
        .join(side)
}

fn run(case: &str) -> Vec<Finding> {
    diff_paths(&fx(case, "old"), &fx(case, "new")).expect("diff should succeed")
}

fn has(f: &[Finding], kind: Kind, detail: &str) -> bool {
    f.iter().any(|x| x.kind == kind && x.detail == detail)
}

#[test]
fn postinstall_exfil() {
    let f = run("postinstall_exfil");
    assert!(
        has(&f, Kind::InstallScript, "postinstall: node setup.js"),
        "{f:#?}"
    );
    assert!(has(&f, Kind::Network, "https"), "{f:#?}");
    assert!(has(&f, Kind::EnvAccess, "NPM_TOKEN"), "{f:#?}");
    // non-install scripts are not install hooks
    assert!(!f.iter().any(|x| x.detail.starts_with("test")), "{f:#?}");
    // location points at the right file and line
    let net = f.iter().find(|x| x.kind == Kind::Network).unwrap();
    assert_eq!((net.file.as_str(), net.line), ("setup.js", 2));
}

#[test]
fn eval_base64() {
    let f = run("eval_base64");
    assert!(has(&f, Kind::DynamicCode, "eval"), "{f:#?}");
    assert!(has(&f, Kind::DynamicCode, "Function(literal)"), "{f:#?}");
    let e = f.iter().find(|x| x.detail == "eval").unwrap();
    assert_eq!((e.file.as_str(), e.line), ("index.js", 3));
}

#[test]
fn child_process_esm_import() {
    let f = run("child_process");
    assert!(
        has(&f, Kind::ProcessExec, "child_process"),
        "node: prefix must normalise: {f:#?}"
    );
}

#[test]
fn benign_bump_is_silent() {
    let f = run("benign_bump");
    assert!(f.is_empty(), "benign bump must produce no findings: {f:#?}");
}

#[test]
fn broken_js_does_not_crash_and_fetch_is_network() {
    let f = run("broken_js");
    assert!(has(&f, Kind::Network, "fetch"), "{f:#?}");
}

#[test]
fn same_version_is_silent() {
    let p = fx("postinstall_exfil", "new");
    assert!(diff_paths(&p, &p).unwrap().is_empty());
}

/// npm tarballs wrap everything in `package/`; a .tgz input must give the same result as the dir.
#[test]
fn tgz_input_matches_dir() {
    let dir = std::env::temp_dir().join(format!("pkgdiff-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tgz = dir.join("new.tgz");
    {
        let gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&tgz).unwrap(),
            flate2::Compression::fast(),
        );
        let mut t = tar::Builder::new(gz);
        t.append_dir_all("package", fx("postinstall_exfil", "new"))
            .unwrap();
        t.into_inner().unwrap().finish().unwrap();
    }
    let from_tgz = diff_paths(&fx("postinstall_exfil", "old"), &tgz).unwrap();
    let from_dir = run("postinstall_exfil");
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(from_tgz, from_dir);
}

/// Safety rule from CLAUDE.md: the tool never spawns processes.
#[test]
fn no_subprocess_in_src() {
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let p = entry.unwrap().path();
        let src = std::fs::read_to_string(&p).unwrap_or_default();
        assert!(
            !src.contains("process::Command"),
            "{} spawns a process",
            p.display()
        );
    }
}

/// Real registry fetch. Run with `cargo test -- --ignored`.
#[test]
#[ignore]
fn registry_fetch_is_left_pad() {
    let f = pkgdiff::diff_npm("left-pad", "1.2.0", "1.3.0").unwrap();
    assert!(!f.iter().any(|x| x.kind == Kind::ProcessExec), "{f:#?}");
}

#[test]
fn bare_process_env_is_wildcard_env_access() {
    let f = run("env_dump");
    assert!(has(&f, Kind::EnvAccess, "*"), "{f:#?}");
}

#[test]
fn non_literal_require_is_dynamic_code() {
    let f = run("dynamic_require");
    assert!(has(&f, Kind::DynamicCode, "require(dynamic)"), "{f:#?}");
}

/// A file we cannot parse is a signal (obfuscation / evasion), not something to skip silently.
#[test]
fn new_unparseable_file_is_reported() {
    let f = run("broken_js");
    assert!(has(&f, Kind::Unparseable, "garbage.js"), "{f:#?}");
    assert!(
        !f.iter()
            .any(|x| x.kind == Kind::Unparseable && x.file == "index.js"),
        "{f:#?}"
    );
}

/// DataDog dataset layout: password "infected", package nested as `tmp/<rand>/<name>/package/...`
/// next to a sibling metadata json. The package root is the shallowest dir holding package.json.
#[test]
fn encrypted_dataset_zip_matches_dir() {
    use std::io::Write;
    use zip::unstable::write::FileOptionsExt;
    let dir = std::env::temp_dir().join(format!("pkgdiff-zip-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let zpath = dir.join("2025-01-01-demo-lib-v1.0.1.zip");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zpath).unwrap());
        let opts = zip::write::SimpleFileOptions::default().with_deprecated_encryption(b"infected");
        let root = fx("postinstall_exfil", "new");
        for name in ["package.json", "index.js", "setup.js"] {
            z.start_file(format!("tmp/tmpabc/demo-lib/package/{name}"), opts)
                .unwrap();
            z.write_all(&std::fs::read(root.join(name)).unwrap())
                .unwrap();
        }
        z.start_file("tmp/tmpabc/demo-lib/package_info-demo-lib-1.0.1.json", opts)
            .unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
    }
    let from_zip = diff_paths(&fx("postinstall_exfil", "old"), &zpath).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(from_zip, run("postinstall_exfil"));
}

/// xrpl 2025: package already used fetch; the new version sends seeds to a new hard-coded host.
#[test]
fn new_literal_host_is_network() {
    let f = run("literal_host");
    assert!(has(&f, Kind::Network, "host:exfil.invalid"), "{f:#?}");
    assert!(has(&f, Kind::Network, "host:beacon.invalid"), "{f:#?}");
    assert!(
        !has(&f, Kind::Network, "host:api.example.com"),
        "existing host must be silent: {f:#?}"
    );
    assert!(!has(&f, Kind::Network, "fetch"), "{f:#?}");
}

/// @mastra 2026: only package.json changed, adding a malicious dependency.
#[test]
fn new_dependency_is_reported() {
    let f = run("new_dependency");
    assert!(has(&f, Kind::NewDependency, "easy-day-js"), "{f:#?}");
    assert!(
        has(&f, Kind::NewDependency, "fsevents-helper"),
        "optionalDependencies count: {f:#?}"
    );
    assert!(
        !has(&f, Kind::NewDependency, "dayjs"),
        "a version bump is not a new dep: {f:#?}"
    );
    assert!(!has(&f, Kind::NewDependency, "zod"), "{f:#?}");
}

/// ansi-styles 2025: readable file gains a huge line, and hooks XMLHttpRequest without calling it.
#[test]
fn obfuscation_and_api_hooking() {
    let f = run("obfuscated");
    assert!(has(&f, Kind::Obfuscation, "index.js"), "{f:#?}");
    assert!(
        !has(&f, Kind::Obfuscation, "dist/min.js"),
        "already-minified file must be silent: {f:#?}"
    );
    assert!(
        has(&f, Kind::Network, "XMLHttpRequest"),
        "references count, not just `new`: {f:#?}"
    );
}

/// A dependency is "young" if it was first published less than 30 days before the release that adds it.
#[test]
fn young_dependency_rule() {
    use pkgdiff::is_young_dep;
    assert!(is_young_dep(
        "2026-06-10T00:00:00.000Z",
        "2026-06-17T08:00:00.000Z"
    ));
    assert!(!is_young_dep(
        "2019-01-01T00:00:00.000Z",
        "2026-06-17T08:00:00.000Z"
    ));
    assert!(!is_young_dep(
        "2026-05-01T00:00:00.000Z",
        "2026-06-17T08:00:00.000Z"
    ));
    assert!(!is_young_dep("not a date", "2026-06-17T08:00:00.000Z"));
}
