//! Archive layouts seen in the wild (temp-dir trees with sibling roots, doubled paths, nested
//! archives) must give the same findings as the plain-directory version. Benign content only.

use pkgdiff::{Finding, diff_paths};
use std::io::Write;
use std::path::{Path, PathBuf};

const INIT: &str = "import subprocess\nimport os\nKEY = os.environ.get('TOKEN')\n";
const METADATA: &str = "Metadata-Version: 2.1\nName: pkg\nVersion: 1.0\nRequires-Dist: helper-lib>=1\nRequires-Dist: pytest; extra == 'test'\n";
const SETUP: &str =
    "from setuptools import setup\nsetup(name='pkg', cmdclass={'install': object})\n";

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pkgdiff-layout-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn zip_bytes(files: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (n, c) in files {
        z.start_file(*n, o).unwrap();
        z.write_all(c.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn write_zip(dir: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, zip_bytes(files)).unwrap();
    p
}

/// Baseline (old) version and the expected result: plain directories.
fn expected(dir: &Path) -> (PathBuf, Vec<Finding>) {
    let old = dir.join("old");
    std::fs::create_dir_all(old.join("pkg")).unwrap();
    std::fs::write(old.join("pkg/__init__.py"), "").unwrap();
    let new = dir.join("new");
    std::fs::create_dir_all(new.join("pkg")).unwrap();
    std::fs::create_dir_all(new.join("pkg-1.0.dist-info")).unwrap();
    std::fs::write(new.join("pkg/__init__.py"), INIT).unwrap();
    std::fs::write(new.join("pkg-1.0.dist-info/METADATA"), METADATA).unwrap();
    std::fs::write(new.join("setup.py"), SETUP).unwrap();
    std::fs::write(new.join("x.pth"), "import pkg\n").unwrap();
    let f = diff_paths(&old, &new).unwrap();
    assert!(f.len() >= 5, "{f:#?}");
    (old, f)
}

/// An unpacked wheel next to an sdist-like `sources/` tree, under a temp-dir prefix.
#[test]
fn sibling_roots_under_tmp_prefix() {
    let d = tmp("sib");
    let (old, want) = expected(&d);
    let z = write_zip(
        &d,
        "a.zip",
        &[
            ("tmp/tmpAB12/pkg/pkg/__init__.py", INIT),
            ("tmp/tmpAB12/pkg/pkg-1.0.dist-info/METADATA", METADATA),
            ("tmp/tmpAB12/pkg/x.pth", "import pkg\n"),
            ("tmp/tmpAB12/sources/pkg/setup.py", SETUP),
            ("tmp/tmpAB12/sources/pkg/pkg/__init__.py", INIT),
        ],
    );
    assert_eq!(diff_paths(&old, &z).unwrap(), want);
}

/// A nested `setup.py` (e.g. a trainer's helper) must not become the package root.
#[test]
fn deep_setup_py_is_not_the_root() {
    let d = tmp("deep");
    let (old, want) = expected(&d);
    let z = write_zip(
        &d,
        "a.zip",
        &[
            ("var/folders/T/tmpCD/pkg/pkg/__init__.py", INIT),
            ("var/folders/T/tmpCD/pkg/pkg/trainer/setup.py", "x = 1\n"),
            (
                "var/folders/T/tmpCD/pkg/pkg-1.0.dist-info/METADATA",
                METADATA,
            ),
            ("var/folders/T/tmpCD/pkg/x.pth", "import pkg\n"),
            ("var/folders/T/tmpCD/sources/pkg/setup.py", SETUP),
        ],
    );
    let got = diff_paths(&old, &z).unwrap();
    // the extra trainer/setup.py is benign and adds no finding
    assert_eq!(got, want);
}

/// Some zips store a file path twice: `a/b.py/a/b.py`.
#[test]
fn doubled_paths_are_collapsed() {
    let d = tmp("dbl");
    let (old, want) = expected(&d);
    let z = write_zip(
        &d,
        "a.zip",
        &[
            ("var/T/tmpEF/pkg/pkg/__init__.py/pkg/__init__.py", INIT),
            (
                "var/T/tmpEF/pkg/pkg-1.0.dist-info/METADATA/pkg-1.0.dist-info/METADATA",
                METADATA,
            ),
            ("var/T/tmpEF/pkg/x.pth", "import pkg\n"),
            ("var/T/tmpEF/sources/pkg/setup.py", SETUP),
        ],
    );
    assert_eq!(diff_paths(&old, &z).unwrap(), want);
}

/// A zip whose only content is another archive is unpacked one level, in memory.
#[test]
fn nested_archive_is_unpacked() {
    let d = tmp("nest");
    let (old, want) = expected(&d);
    let inner = zip_bytes(&[
        ("pkg/__init__.py", INIT),
        ("pkg-1.0.dist-info/METADATA", METADATA),
        ("setup.py", SETUP),
        ("x.pth", "import pkg\n"),
    ]);
    let outer = d.join("outer.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&outer).unwrap());
    z.start_file(
        "2026-01-01-pkg-v1.0.zip",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    z.write_all(&inner).unwrap();
    z.finish().unwrap();
    assert_eq!(diff_paths(&old, &outer).unwrap(), want);
}
