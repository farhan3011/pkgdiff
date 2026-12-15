//! In an sdist only installed .py files can alert: top-level modules, importable packages
//! (every dir has __init__.py, at the top or under src/), setup.py and build-backend dirs.
//! Other .py files (tooling, vendored trees) are informational. Wheels ship everything.

use pkgdiff::{Finding, diff_paths, is_alert};
use std::path::{Path, PathBuf};

fn fx(case: &str, side: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(case)
        .join(side)
}
fn alert_of(f: &[Finding], file: &str) -> bool {
    is_alert(
        f.iter()
            .find(|x| x.file == file)
            .unwrap_or_else(|| panic!("{file}: {f:#?}")),
    )
}

#[test]
fn sdist_only_installed_py_files_alert() {
    let f = diff_paths(&fx("shipped", "old"), &fx("shipped", "new")).unwrap();
    for shipped in ["pkg/__init__.py", "top.py", "_build/be.py"] {
        assert!(alert_of(&f, shipped), "{shipped}");
    }
    for tooling in ["tools/run.py", "pkg/sub/x.py"] {
        assert!(!alert_of(&f, tooling), "{tooling}");
    }
}

#[test]
fn wheel_ships_everything() {
    let f = diff_paths(&fx("shipped_wheel", "old"), &fx("shipped_wheel", "new")).unwrap();
    assert!(alert_of(&f, "tools/run.py"));
}
