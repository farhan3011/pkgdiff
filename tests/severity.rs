//! Alert vs informational. Every finding is still printed; only alerts fail CI / count in the benchmark.
//! Rules are generic (no package names): secret-looking env names, non-shipped paths, plain new deps.

use pkgdiff::{Finding, Kind, is_alert};

fn f(kind: Kind, detail: &str, file: &str) -> Finding {
    Finding {
        kind,
        detail: detail.into(),
        file: file.into(),
        line: 1,
    }
}

#[test]
fn env_reads_alert_only_when_secret_like_or_dump() {
    for name in [
        "NPM_TOKEN",
        "AWS_SECRET_ACCESS_KEY",
        "GITHUB_TOKEN",
        "api_key",
        "DB_PASSWORD",
        "PRIVATE_KEY",
        "TWINE_PASSWORD",
        "WALLET_MNEMONIC",
        "*",
    ] {
        assert!(is_alert(&f(Kind::EnvAccess, name, "index.js")), "{name}");
    }
    for name in [
        "FORCE_COLOR",
        "TERM",
        "PATHEXT",
        "NODE_DEBUG",
        "HOME",
        "GOOGLE_CLOUD_UNIVERSE_DOMAIN",
        "BABEL_TYPES_8_BREAKING",
        "CPPFLAGS",
    ] {
        assert!(!is_alert(&f(Kind::EnvAccess, name, "index.js")), "{name}");
    }
}

#[test]
fn non_shipped_paths_are_informational() {
    for file in [
        "tests/a.js",
        "test/a.js",
        "Tests/bench.py",
        "testing/x.py",
        ".github/scripts/gate.js",
        "examples/demo.py",
        "example/a.js",
        "docs/conf.py",
        "doc/build/conf.py",
        "benchmark/index.js",
        "benchmarks/run.py",
    ] {
        assert!(
            !is_alert(&f(Kind::ProcessExec, "child_process", file)),
            "{file}"
        );
    }
    for file in [
        "index.js",
        "src/test_utils_helper.js",
        "lib/contest.js",
        "dist/bundle.js",
        "setup.py",
    ] {
        assert!(
            is_alert(&f(Kind::ProcessExec, "child_process", file)),
            "{file}"
        );
    }
}

#[test]
fn kinds() {
    assert!(!is_alert(&f(
        Kind::NewDependency,
        "left-pad",
        "package.json"
    )));
    assert!(is_alert(&f(
        Kind::YoungDependency,
        "easy-day-js",
        "package.json"
    )));
    assert!(is_alert(&f(
        Kind::InstallScript,
        "postinstall: node x.js",
        "package.json"
    )));
    assert!(is_alert(&f(
        Kind::Network,
        "host:exfil.invalid",
        "lib/a.js"
    )));
}

#[test]
fn npm_config_env_is_not_secret_unless_token() {
    assert!(!is_alert(&f(
        Kind::EnvAccess,
        "npm_config_loglevel",
        "node.js"
    )));
    assert!(is_alert(&f(
        Kind::EnvAccess,
        "npm_config__authToken",
        "node.js"
    )));
}
