//! pkgdiff: statically compare the capabilities of two versions of an npm package.
//! Package code is only parsed, never installed or executed.

mod caps;
mod source;

use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;

/// A class of capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// npm preinstall/install/postinstall hook.
    InstallScript,
    /// Network access (http, fetch, sockets...).
    Network,
    /// Spawning processes.
    ProcessExec,
    /// eval, `Function`, `vm`.
    DynamicCode,
    /// Reading an environment variable.
    EnvAccess,
    /// A JS file that failed to parse (possible obfuscation or evasion).
    Unparseable,
    /// A dependency added in package.json.
    NewDependency,
    /// A JS file whose longest line grew past 1000 chars (minified or packed).
    Obfuscation,
}

/// One capability found at a location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// What kind of capability.
    pub kind: Kind,
    /// Module, variable or script name.
    pub detail: String,
    /// Path relative to the package root.
    pub file: String,
    /// 1-based line.
    pub line: u32,
}

/// Compare two unpacked packages (directories or `.tgz`), returning capabilities new in `new`.
pub fn diff_paths(old: &Path, new: &Path) -> Result<Vec<Finding>> {
    Ok(diff(source::load(old)?, source::load(new)?))
}

fn diff(old: source::Files, new: source::Files) -> Vec<Finding> {
    let seen: HashSet<_> = caps::extract(&old)
        .into_iter()
        .map(|f| (f.kind, f.detail))
        .collect();
    let mut found: Vec<_> = caps::extract(&new)
        .into_iter()
        .filter(|f| !seen.contains(&(f.kind, f.detail.clone())))
        .collect();
    found.extend(obfuscated(&old, &new));
    found.sort_by(|a, b| (&a.file, a.line, &a.detail).cmp(&(&b.file, b.line, &b.detail)));
    let mut dup = HashSet::new();
    found.retain(|f| dup.insert((f.kind, f.detail.clone())));
    found
}

/// JS files present in both versions whose longest line went from <= 1000 to > 1000 chars.
fn obfuscated(old: &source::Files, new: &source::Files) -> Vec<Finding> {
    let longest = |b: &[u8]| {
        b.split(|&c| c == b'\n')
            .enumerate()
            .map(|(i, l)| (l.len(), i))
            .max()
            .unwrap_or((0, 0))
    };
    let mut out = Vec::new();
    for (path, nb) in new {
        if !matches!(path.rsplit('.').next(), Some("js" | "cjs" | "mjs")) {
            continue;
        }
        let Some((_, ob)) = old.iter().find(|(p, _)| p == path) else {
            continue;
        };
        let (len, line) = longest(nb);
        if len > 1000 && longest(ob).0 <= 1000 {
            out.push(Finding {
                kind: Kind::Obfuscation,
                detail: path.clone(),
                file: path.clone(),
                line: line as u32 + 1,
            });
        }
    }
    out
}

fn fetch_tarball(name: &str, ver: &str) -> Result<source::Files> {
    let meta = ureq::get(format!("https://registry.npmjs.org/{name}/{ver}"))
        .call()
        .with_context(|| format!("registry lookup for {name}@{ver}"))?
        .body_mut()
        .read_to_string()?;
    let meta: serde_json::Value = serde_json::from_str(&meta)?;
    let url = meta["dist"]["tarball"]
        .as_str()
        .context("no dist.tarball")?;
    let bytes = ureq::get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(256 << 20)
        .read_to_vec()?;
    source::unpack(bytes.as_slice())
}

/// Download both versions from the npm registry and compare them (in memory, no caching).
pub fn diff_npm(name: &str, old_ver: &str, new_ver: &str) -> Result<Vec<Finding>> {
    Ok(diff(
        fetch_tarball(name, old_ver)?,
        fetch_tarball(name, new_ver)?,
    ))
}
