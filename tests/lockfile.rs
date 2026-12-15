//! Lockfile mode spec: which (name, old, new) triples a package-lock.json change implies. Offline.

use pkgdiff::{LockChange, lock_changes};

const OLD: &str = r#"{
  "name": "app", "lockfileVersion": 3,
  "packages": {
    "": { "name": "app", "dependencies": { "debug": "^4.4.0", "chalk": "^5.0.0" } },
    "node_modules/debug": { "version": "4.4.1", "resolved": "https://registry.npmjs.org/debug/-/debug-4.4.1.tgz" },
    "node_modules/ms": { "version": "2.1.3" },
    "node_modules/chalk": { "version": "5.6.0" },
    "node_modules/foo/node_modules/ms": { "version": "2.0.0" },
    "node_modules/@scope/pkg": { "version": "1.0.0" },
    "node_modules/gone": { "version": "1.0.0" },
    "node_modules/local-thing": { "version": "1.0.0", "resolved": "file:../local-thing", "link": true }
  }
}"#;

const NEW: &str = r#"{
  "name": "app", "lockfileVersion": 3,
  "packages": {
    "": { "name": "app", "dependencies": { "debug": "^4.4.0", "chalk": "^5.0.0" } },
    "node_modules/debug": { "version": "4.4.2" },
    "node_modules/ms": { "version": "2.1.3" },
    "node_modules/chalk": { "version": "5.6.1" },
    "node_modules/foo/node_modules/ms": { "version": "2.0.1" },
    "node_modules/@scope/pkg": { "version": "1.0.0" },
    "node_modules/easy-day-js": { "version": "1.11.21" },
    "node_modules/local-thing": { "version": "1.0.1", "resolved": "file:../local-thing", "link": true }
  }
}"#;

fn c(name: &str, old: Option<&str>, new: &str) -> LockChange {
    LockChange {
        name: name.into(),
        old: old.map(Into::into),
        new: new.into(),
    }
}

#[test]
fn lockfile_changes() {
    let got = lock_changes(OLD, NEW).unwrap();
    // Sorted by (name, old, new); nested paths count; unchanged, removed and linked/local entries are ignored.
    assert_eq!(
        got,
        vec![
            c("chalk", Some("5.6.0"), "5.6.1"),
            c("debug", Some("4.4.1"), "4.4.2"),
            c("easy-day-js", None, "1.11.21"),
            c("ms", Some("2.0.0"), "2.0.1"),
        ]
    );
}

#[test]
fn identical_lockfiles_have_no_changes() {
    assert!(lock_changes(OLD, OLD).unwrap().is_empty());
}

#[test]
fn garbage_lockfile_is_an_error() {
    assert!(lock_changes("not json", NEW).is_err());
}

/// npm re-hoists packages between lockfiles; a package that moved path is an update, not an addition.
#[test]
fn hoisted_package_pairs_by_name() {
    let old = r#"{"lockfileVersion":3,"packages":{"":{},
        "node_modules/a/node_modules/ms":{"version":"2.1.2"}}}"#;
    let new = r#"{"lockfileVersion":3,"packages":{"":{},
        "node_modules/ms":{"version":"2.1.3"}}}"#;
    assert_eq!(
        lock_changes(old, new).unwrap(),
        vec![c("ms", Some("2.1.2"), "2.1.3")]
    );
    // moved but same version: no change at all
    let moved = new.replace("2.1.3", "2.1.2");
    assert!(lock_changes(old, &moved).unwrap().is_empty());
}
