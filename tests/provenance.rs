//! Registry-vs-git check (the xz lesson): code that ships in the published package but not in the
//! source repo at the release tag. Offline spec over in-memory file lists.

use pkgdiff::{Kind, git_mismatch};

fn files(v: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
    v.iter()
        .map(|(p, c)| (p.to_string(), c.as_bytes().to_vec()))
        .collect()
}

const PKG: &str = r#"{ "name": "demo", "version": "1.0.1", "main": "index.js",
  "scripts": { "postinstall": "node setup.js", "build": "tsc" } }"#;

#[test]
fn flags_modified_and_hook_only_files() {
    let git = files(&[
        ("package.json", PKG),
        ("index.js", "module.exports = 1;\n"),
        ("src/util.ts", "export const x = 1;\n"),
        ("lib/helper.js", "exports.h = 1;\n"),
    ]);
    let published = files(&[
        ("package.json", PKG),
        ("index.js", "module.exports = 1;\r\n"), // CRLF only: same
        ("dist/util.js", "exports.x = 1;\n"),    // build output, not in git: fine
        ("setup.js", "require('https').get('https://x.invalid')"), // hook target missing from git
        ("lib/helper.js", "exports.h = 1; eval(atob('...'))\n"), // differs from git
        ("README.md", "changed docs"),           // non-code: ignored
    ]);
    let mut f = git_mismatch(&published, &git);
    f.sort_by(|a, b| a.detail.cmp(&b.detail));
    let got: Vec<_> = f
        .iter()
        .map(|x| (x.kind, x.detail.as_str(), x.file.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            (Kind::NotInGit, "modified: lib/helper.js", "lib/helper.js"),
            (Kind::NotInGit, "not in repo: setup.js", "setup.js"),
        ]
    );
}

#[test]
fn identical_is_silent() {
    let git = files(&[("package.json", PKG), ("setup.js", "x"), ("index.js", "y")]);
    assert!(git_mismatch(&git, &git).is_empty());
}

/// package.json is rewritten by publish tooling (version, gitHead...), so only its scripts matter.
#[test]
fn package_json_scripts_mismatch() {
    let git = files(&[(
        "package.json",
        r#"{"name":"demo","version":"0.0.0-dev","scripts":{"test":"x"}}"#,
    )]);
    let published = files(&[
        (
            "package.json",
            r#"{"name":"demo","version":"1.0.1","gitHead":"abc","scripts":{"test":"x","preinstall":"node a.js"}}"#,
        ),
        ("a.js", "1"),
    ]);
    let f = git_mismatch(&published, &git);
    assert!(
        f.iter()
            .any(|x| x.kind == Kind::NotInGit && x.detail == "script not in repo: preinstall"),
        "{f:#?}"
    );
    assert!(f.iter().any(|x| x.detail == "not in repo: a.js"), "{f:#?}");
    assert!(!f.iter().any(|x| x.detail.contains("version")), "{f:#?}");
}
