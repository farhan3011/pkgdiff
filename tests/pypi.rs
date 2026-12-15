//! PyPI spec. Fixtures are harmless fake malware: parsed, never run or installed.
//! Same package-level (kind, detail) semantics as npm.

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

/// ctx / torchtriton style: setup.py overrides `install` and steals secrets.
#[test]
fn py_setup_exfil() {
    let f = run("py_setup_exfil");
    assert!(
        has(&f, Kind::InstallScript, "setup.py cmdclass: install"),
        "{f:#?}"
    );
    assert!(has(&f, Kind::Network, "urllib"), "{f:#?}");
    assert!(has(&f, Kind::Network, "host:exfil.invalid"), "{f:#?}");
    assert!(has(&f, Kind::ProcessExec, "subprocess"), "{f:#?}");
    assert!(has(&f, Kind::EnvAccess, "AWS_SECRET_ACCESS_KEY"), "{f:#?}");
    assert!(
        has(&f, Kind::NewDependency, "totally-legit-helper"),
        "{f:#?}"
    );
    assert!(
        !has(&f, Kind::NewDependency, "requests"),
        "version bump is not new: {f:#?}"
    );
    let env = f.iter().find(|x| x.kind == Kind::EnvAccess).unwrap();
    assert_eq!((env.file.as_str(), env.line), ("setup.py", 11));
}

#[test]
fn py_exec_b64_and_pth() {
    let f = run("py_exec_b64");
    assert!(has(&f, Kind::DynamicCode, "exec"), "{f:#?}");
    assert!(has(&f, Kind::DynamicCode, "__import__(dynamic)"), "{f:#?}");
    assert!(has(&f, Kind::ProcessExec, "os.system"), "{f:#?}");
    // .pth files run at interpreter startup: an install-time hook.
    assert!(
        has(&f, Kind::InstallScript, "pth: demo_b64_init.pth"),
        "{f:#?}"
    );
}

#[test]
fn py_benign_bump_is_silent() {
    let f = run("py_benign");
    assert!(f.is_empty(), "{f:#?}");
}

/// Wheels are zips with `<name>.dist-info/METADATA`; sdists are `<name>-<ver>/...` tarballs.
/// Both must give the same result as the plain directory.
#[test]
fn wheel_and_sdist_inputs() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("pkgdiff-py-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let new = fx("py_setup_exfil", "new");

    let sdist = dir.join("demo_py-1.0.1.tar.gz");
    {
        let gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&sdist).unwrap(),
            flate2::Compression::fast(),
        );
        let mut t = tar::Builder::new(gz);
        t.append_dir_all("demo_py-1.0.1", &new).unwrap();
        t.into_inner().unwrap().finish().unwrap();
    }
    let from_sdist = diff_paths(&fx("py_setup_exfil", "old"), &sdist).unwrap();
    assert_eq!(from_sdist, run("py_setup_exfil"));

    // A wheel has no setup.py; METADATA lives in dist-info.
    let whl = dir.join("demo_b64-2.0.1-py3-none-any.whl");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&whl).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        let src = fx("py_exec_b64", "new");
        z.start_file("demo_b64/__init__.py", o).unwrap();
        z.write_all(&std::fs::read(src.join("demo_b64/__init__.py")).unwrap())
            .unwrap();
        z.start_file("demo_b64_init.pth", o).unwrap();
        z.write_all(&std::fs::read(src.join("demo_b64_init.pth")).unwrap())
            .unwrap();
        z.start_file("demo_b64-2.0.1.dist-info/METADATA", o)
            .unwrap();
        z.write_all(&std::fs::read(src.join("PKG-INFO")).unwrap())
            .unwrap();
        z.finish().unwrap();
    }
    let from_whl = diff_paths(&fx("py_exec_b64", "old"), &whl).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let f = run("py_exec_b64");
    assert_eq!(from_whl.len(), f.len(), "{from_whl:#?}");
}
