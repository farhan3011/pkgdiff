//! Loading a package (directory or tarball) into memory. Nothing is ever written to disk or run.

use anyhow::{Context, Result};
use std::io::Read;
use std::path::Path;

/// A package's files: (path relative to the package root, bytes).
pub type Files = Vec<(String, Vec<u8>)>;

/// Load a directory or `.tgz`/`.tar.gz` file.
pub fn load(path: &Path) -> Result<Files> {
    if path.is_dir() {
        let mut out = Vec::new();
        walk(path, path, &mut out)?;
        Ok(out)
    } else {
        let f = std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
        if path.extension().is_some_and(|e| e == "zip" || e == "whl") {
            unzip(f)
        } else {
            unpack(f)
        }
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Files) -> Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let ty = e.file_type()?; // does not follow symlinks; symlinks are skipped
        if ty.is_dir() {
            if e.file_name() != "node_modules" {
                walk(root, &p, out)?;
            }
        } else if ty.is_file() {
            let rel = p.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            out.push((rel, std::fs::read(&p)?));
        }
    }
    Ok(())
}

/// Unpack a gzipped tarball in memory (see [`normalize`] for the package root).
pub fn unpack(gz: impl Read) -> Result<Files> {
    let mut files = Files::new();
    for e in tar::Archive::new(flate2::read::GzDecoder::new(gz)).entries()? {
        let mut e = e?;
        if !e.header().entry_type().is_file() {
            continue;
        }
        let path = e.path()?.to_string_lossy().replace('\\', "/");
        let mut buf = Vec::new();
        e.read_to_end(&mut buf)?;
        files.push((path, buf));
    }
    Ok(normalize(files))
}

/// Unpack a zip in memory. Entries are decrypted with the dataset password if encrypted.
pub fn unzip(f: impl Read + std::io::Seek) -> Result<Files> {
    let mut z = zip::ZipArchive::new(f)?;
    let mut files = Files::new();
    for i in 0..z.len() {
        let mut buf = Vec::new();
        // Plain entries ignore the password; encrypted ones need it.
        let mut e = z.by_index_decrypt(i, b"infected")?;
        if e.is_dir() {
            continue;
        }
        let name = e.name().replace('\\', "/");
        e.read_to_end(&mut buf)?;
        files.push((name, buf));
    }
    Ok(normalize(files))
}

/// Make the package root the directory of the shallowest package.json, PKG-INFO, setup.py or
/// pyproject.toml (outside node_modules), dropping files outside it. Without one, strip a single
/// shared top-level directory. A wheel has no marker, so its root is the top level.
fn normalize(mut files: Files) -> Files {
    let in_nm = |p: &str| p.starts_with("node_modules/") || p.contains("/node_modules/");
    files.retain(|(p, _)| !in_nm(p));
    let root = files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| {
            let base = p.rsplit('/').next().unwrap_or(p);
            matches!(
                base,
                "package.json" | "PKG-INFO" | "setup.py" | "pyproject.toml"
            )
        })
        .min_by_key(|p| p.matches('/').count())
        .map(|p| p[..p.len() - p.rsplit('/').next().unwrap_or(p).len()].to_string());
    let is_wheel = files.iter().any(|(p, _)| p.contains(".dist-info/METADATA"));
    let prefix = root.or_else(|| {
        if is_wheel {
            return None;
        }
        let top = files.first()?.0.split('/').next()?.to_string() + "/";
        files
            .iter()
            .all(|(p, _)| p.starts_with(&top))
            .then_some(top)
    });
    if let Some(prefix) = prefix {
        files.retain(|(p, _)| p.starts_with(&prefix));
        for (p, _) in &mut files {
            p.drain(..prefix.len());
        }
    }
    files
}
