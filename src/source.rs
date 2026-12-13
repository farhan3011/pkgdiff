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
        unpack(f)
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

/// Unpack a gzipped tarball in memory, stripping the single top-level directory if there is one.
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
    let top = |p: &str| p.split('/').next().unwrap_or("").to_string();
    if let Some((first, _)) = files.first() {
        let t = top(first);
        if files.iter().all(|(p, _)| p.contains('/') && top(p) == t) {
            for (p, _) in &mut files {
                *p = p[t.len() + 1..].to_string();
            }
        }
    }
    files.retain(|(p, _)| !p.starts_with("node_modules/") && !p.contains("/node_modules/"));
    Ok(files)
}
