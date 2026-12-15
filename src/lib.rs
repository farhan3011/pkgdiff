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
    /// A new dependency first published less than 30 days before the release adding it.
    YoungDependency,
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

/// True iff `created` is 0..30 days before `at` (both RFC 3339); false if either fails to parse.
pub fn is_young_dep(created: &str, at: &str) -> bool {
    let (Ok(c), Ok(a)) = (
        created.parse::<jiff::Timestamp>(),
        at.parse::<jiff::Timestamp>(),
    ) else {
        return false;
    };
    (0..30 * 86400).contains(&(a.as_second() - c.as_second()))
}

/// First-publish time of an npm package, cached in `$PKGDIFF_CACHE` if set. Failures are
/// never treated as evidence (deleted malicious packages would leak future knowledge).
fn created_time(name: &str) -> Result<String> {
    let cache = std::env::var_os("PKGDIFF_CACHE")
        .map(|d| std::path::Path::new(&d).join(name.replace('/', "__")));
    if let Some(c) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
        return Ok(c);
    }
    let doc = ureq::get(format!(
        "https://registry.npmjs.org/{}",
        name.replace('/', "%2f")
    ))
    .call()?
    .body_mut()
    .read_to_string()?;
    let v: serde_json::Value = serde_json::from_str(&doc)?;
    let created = v["time"]["created"]
        .as_str()
        .context("no time.created")?
        .to_string();
    if let Some(c) = cache {
        std::fs::create_dir_all(c.parent().unwrap()).ok();
        std::fs::write(c, &created).ok();
    }
    Ok(created)
}

/// Network step: add a `YoungDependency` finding for each `NewDependency` first published
/// less than 30 days before `at` (RFC 3339 release time). Lookup failures only print a note.
pub fn enrich_deps(findings: &mut Vec<Finding>, at: &str) {
    let mut young = Vec::new();
    for f in findings.iter().filter(|f| f.kind == Kind::NewDependency) {
        match created_time(&f.detail) {
            Ok(c) if is_young_dep(&c, at) => young.push(Finding {
                kind: Kind::YoungDependency,
                ..f.clone()
            }),
            Ok(_) => {}
            Err(e) => eprintln!("note: no registry data for dependency {}: {e}", f.detail),
        }
    }
    findings.extend(young);
    findings.sort_by(|a, b| (&a.file, a.line, &a.detail).cmp(&(&b.file, b.line, &b.detail)));
}

/// Registry publish time of `name@ver` (RFC 3339).
pub fn release_time(name: &str, ver: &str) -> Result<String> {
    let doc = ureq::get(format!(
        "https://registry.npmjs.org/{}",
        name.replace('/', "%2f")
    ))
    .call()?
    .body_mut()
    .read_to_string()?;
    let v: serde_json::Value = serde_json::from_str(&doc)?;
    Ok(v["time"][ver]
        .as_str()
        .context("version has no publish time")?
        .to_string())
}
