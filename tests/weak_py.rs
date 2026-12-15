//! Diff-level demotion of weak PyPI signals (`alerts`): a bare network import, a dynamic
//! import_module or a build-only cmdclass key does not alert alone.

use pkgdiff::{Finding, Kind, alerts};

fn f(kind: Kind, detail: &str, file: &str) -> Finding {
    Finding {
        kind,
        detail: detail.into(),
        file: file.into(),
        line: 1,
    }
}

#[test]
fn weak_imports_alert_only_when_corroborated() {
    let weak = [
        f(Kind::Network, "requests", "pkg/a.py"),
        f(Kind::DynamicCode, "import_module(dynamic)", "pkg/b.py"),
    ];
    assert_eq!(alerts(&weak), [false, false]);
    for strong in [
        f(Kind::Network, "host:evil.invalid", "pkg/c.py"),
        f(Kind::EnvAccess, "AWS_SECRET_ACCESS_KEY", "pkg/c.py"),
        f(Kind::ProcessExec, "subprocess", "pkg/c.py"),
        f(Kind::DynamicCode, "exec", "pkg/c.py"),
    ] {
        let mut all = weak.to_vec();
        all.push(strong);
        assert_eq!(alerts(&all), [true, true, true]);
    }
    // literal eval, a non-secret env read, a test-path exec and a second weak finding do not corroborate
    let mut all = weak.to_vec();
    all.extend([
        f(Kind::DynamicCode, "eval(literal)", "pkg/c.py"),
        f(Kind::EnvAccess, "HOME", "pkg/c.py"),
        f(Kind::ProcessExec, "subprocess", "tests/c.py"),
    ]);
    assert_eq!(&alerts(&all)[..2], [false, false]);
}

#[test]
fn install_time_files_keep_weak_findings_alerting() {
    for file in ["setup.py", "pkg/__init__.py"] {
        assert_eq!(
            alerts(&[f(Kind::Network, "urllib", file)]),
            [true],
            "{file}"
        );
    }
    assert_eq!(
        alerts(&[f(Kind::DynamicCode, "__import__(dynamic)", "setup.py")]),
        [true]
    );
    assert_eq!(
        alerts(&[f(
            Kind::DynamicCode,
            "import_module(dynamic)",
            "pkg/__init__.py"
        )]),
        [false]
    );
    // npm module imports are unaffected
    assert_eq!(alerts(&[f(Kind::Network, "https", "lib/a.js")]), [true]);
}

#[test]
fn cmdclass_build_keys_are_informational() {
    let c = |k: &str| {
        f(
            Kind::InstallScript,
            &format!("setup.py cmdclass: {k}"),
            "setup.py",
        )
    };
    for k in ["build_ext", "build_py", "bdist_wheel", "sdist", "egg_info"] {
        assert_eq!(alerts(&[c(k)]), [false], "{k}");
    }
    for k in ["install", "develop", "weird"] {
        assert_eq!(alerts(&[c(k)]), [true], "{k}");
    }
}

#[test]
fn provenance_drop_counts_new_dependency() {
    let both = [
        f(Kind::ProvenanceDrop, "gitHead dropped", "package.json"),
        f(Kind::NewDependency, "left-pad", "package.json"),
    ];
    assert_eq!(alerts(&both), [true, false]);
    assert_eq!(alerts(&both[..1]), [false]);
}
