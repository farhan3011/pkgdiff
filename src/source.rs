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

/// `a/b/x.py/b/x.py` (a file path repeated after itself, an artefact of some dataset zips)
/// -> `a/b/x.py`: the last k >= 2 segments repeat the k before them.
fn dedouble(p: &str) -> &str {
    let segs: Vec<&str> = p.split('/').collect();
    let n = segs.len();
    for k in 2..=n / 2 {
        if segs[n - k..] == segs[n - 2 * k..n - k] {
            let end: usize = segs[..n - k].iter().map(|s| s.len() + 1).sum();
            return &p[..end - 1];
        }
    }
    p
}

fn is_archive(p: &str) -> bool {
    [".zip", ".whl", ".tar.gz", ".tgz"]
        .iter()
        .any(|e| p.ends_with(e))
}

const MARKERS: [&str; 4] = ["package.json", "PKG-INFO", "setup.py", "pyproject.toml"];

/// Find the package root(s) in an archive tree and return the files under them, with paths
/// relative to the root, so they match the layout of a plain sdist, wheel or npm tarball.
///
/// Roots, in priority order:
/// 1. every dir holding a `<x>.dist-info/METADATA` (an installed/wheel tree; the top level of
///    a real wheel gives the empty prefix);
/// 2. the shallowest dir holding package.json, PKG-INFO, setup.py or pyproject.toml outside
///    the roots above (an sdist-like tree, e.g. a `sources/` sibling);
/// 3. with no root at all, the single shared top-level directory, if any.
///
/// Files from several roots are merged, the first one winning on a path clash. A package that
/// is just one nested archive (and nothing else) is unpacked one level, in memory.
fn normalize(mut files: Files) -> Files {
    let in_nm = |p: &str| p.starts_with("node_modules/") || p.contains("/node_modules/");
    files.retain(|(p, _)| !in_nm(p));
    for (p, _) in &mut files {
        *p = dedouble(p).to_string();
    }
    if !files.is_empty() && files.iter().all(|(p, _)| is_archive(p)) {
        let inner: Files = files
            .iter()
            .filter_map(|(p, b)| {
                let r = if p.ends_with(".zip") || p.ends_with(".whl") {
                    unzip(std::io::Cursor::new(b.as_slice()))
                } else {
                    unpack(b.as_slice())
                };
                r.ok()
            })
            .flatten()
            .collect();
        if !inner.is_empty() {
            return inner; // already normalized by unzip/unpack
        }
    }
    let dir_of = |p: &str| p[..p.len() - p.rsplit('/').next().unwrap_or(p).len()].to_string();
    let mut roots: Vec<String> = files
        .iter()
        .filter(|(p, _)| p.ends_with(".dist-info/METADATA"))
        .map(|(p, _)| dir_of(dir_of(p).trim_end_matches('/')))
        .collect();
    roots.sort();
    roots.dedup();
    let outside = |p: &str, roots: &[String]| !roots.iter().any(|r| p.starts_with(r.as_str()));
    let marker = files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| MARKERS.contains(&p.rsplit('/').next().unwrap_or(p)) && outside(p, &roots))
        .min_by_key(|p| p.matches('/').count())
        .map(dir_of);
    roots.extend(marker);
    if roots.is_empty() {
        let top = files
            .first()
            .and_then(|(p, _)| p.split('/').next())
            .map(|t| t.to_string() + "/");
        match top {
            Some(t) if files.iter().all(|(p, _)| p.starts_with(&t)) => roots.push(t),
            _ => return files,
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Files::new();
    for r in &roots {
        for (p, b) in &files {
            if let Some(rel) = p.strip_prefix(r.as_str())
                && !rel.is_empty()
                && seen.insert(rel.to_string())
            {
                out.push((rel.to_string(), b.clone()));
            }
        }
    }
    out
}
