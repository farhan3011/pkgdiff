//! pkgdiff: statically compare the capabilities of two versions of an npm package.
//! Package code is only parsed, never installed or executed.

mod caps;
mod prov;
mod py;
mod source;

pub use prov::{git_mismatch, provenance_from, provenance_npm};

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
    /// Published code that differs from, or is absent from, the git source at the release tag.
    NotInGit,
}

/// One capability found at a location.
#[derive(Debug, Clone, PartialEq, Eq)]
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

// JSON adds a derived `alert` field to every finding.
impl Serialize for Finding {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("Finding", 5)?;
        st.serialize_field("kind", &self.kind)?;
        st.serialize_field("detail", &self.detail)?;
        st.serialize_field("file", &self.file)?;
        st.serialize_field("line", &self.line)?;
        st.serialize_field("alert", &is_alert(self))?;
        st.end()
    }
}

/// Env var names that look like secrets (or `*`, a whole-environment dump).
fn secret_like(name: &str) -> bool {
    let n = name.to_uppercase();
    n == "*"
        || [
            "TOKEN",
            "SECRET",
            "PASSW",
            "PRIVATE",
            "CREDENTIAL",
            "AUTH",
            "SESSION",
            "COOKIE",
            "MNEMONIC",
            "WALLET",
            "SEED_PHRASE",
            "API_KEY",
            "APIKEY",
        ]
        .iter()
        .any(|k| n.contains(k))
        || [
            "AWS_",
            "NPM_",
            "GITHUB_",
            "GH_",
            "PYPI",
            "TWINE_",
            "AZURE_",
            "GCP_",
            "GOOGLE_APPLICATION",
            "SSH",
        ]
        .iter()
        .any(|p| n.starts_with(p))
}

/// Alert vs informational. Informational findings are still reported but do not fail CI.
pub fn is_alert(f: &Finding) -> bool {
    match f.kind {
        Kind::NewDependency => false,
        Kind::EnvAccess if !secret_like(&f.detail) => false,
        Kind::InstallScript if matches!(f.file.as_str(), "package.json" | "setup.py") => true,
        _ => !f.file.to_lowercase().split('/').any(|s| {
            matches!(
                s,
                "test"
                    | "tests"
                    | "testing"
                    | ".github"
                    | "example"
                    | "examples"
                    | "doc"
                    | "docs"
                    | "benchmark"
                    | "benchmarks"
            )
        }),
    }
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
        if !matches!(path.rsplit('.').next(), Some("js" | "cjs" | "mjs" | "py")) {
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

static NO_CACHE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Disable the on-disk cache (tarballs and first-publish times) for this process.
pub fn set_no_cache(v: bool) {
    NO_CACHE.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// `$PKGDIFF_CACHE`, else `~/.cache/pkgdiff`; None when caching is off.
fn cache_dir() -> Option<std::path::PathBuf> {
    if NO_CACHE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    std::env::var_os("PKGDIFF_CACHE")
        .map(Into::into)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache/pkgdiff")))
}

fn fetch_tarball(name: &str, ver: &str) -> Result<source::Files> {
    let cached = cache_dir().map(|d| d.join(format!("{}@{ver}.tgz", name.replace('/', "__"))));
    if let Some(b) = cached.as_ref().and_then(|c| std::fs::read(c).ok())
        && let Ok(f) = source::unpack(b.as_slice())
    {
        return Ok(f);
    }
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
    let files = source::unpack(bytes.as_slice())?;
    if let Some(c) = cached {
        std::fs::create_dir_all(c.parent().unwrap()).ok();
        std::fs::write(c, &bytes).ok(); // raw .tgz, never extracted to disk
    }
    Ok(files)
}

/// Package registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eco {
    Npm,
    Pypi,
}

fn get_json(url: String) -> Result<serde_json::Value> {
    let doc = ureq::get(url).call()?.body_mut().read_to_string()?;
    Ok(serde_json::from_str(&doc)?)
}

/// The sdist (else first wheel) of a PyPI release: (its JSON entry).
fn pypi_file(name: &str, ver: &str) -> Result<serde_json::Value> {
    let meta = get_json(format!("https://pypi.org/pypi/{name}/{ver}/json"))
        .with_context(|| format!("registry lookup for {name}=={ver}"))?;
    let urls = meta["urls"].as_array().context("no urls")?;
    urls.iter()
        .find(|u| u["packagetype"] == "sdist")
        .or_else(|| urls.first())
        .cloned()
        .context("release has no files")
}

fn fetch_pypi(name: &str, ver: &str) -> Result<source::Files> {
    let f = pypi_file(name, ver)?;
    let bytes = ureq::get(f["url"].as_str().context("no url")?)
        .call()?
        .body_mut()
        .with_config()
        .limit(256 << 20)
        .read_to_vec()?;
    if f["filename"]
        .as_str()
        .is_some_and(|n| n.ends_with(".whl") || n.ends_with(".zip"))
    {
        source::unzip(std::io::Cursor::new(bytes))
    } else {
        source::unpack(bytes.as_slice())
    }
}

/// Download both versions from PyPI (sdist preferred) and compare them in memory.
pub fn diff_pypi(name: &str, old_ver: &str, new_ver: &str) -> Result<Vec<Finding>> {
    Ok(diff(fetch_pypi(name, old_ver)?, fetch_pypi(name, new_ver)?))
}

/// Download both versions from the npm registry and compare them (in memory, no caching).
pub fn diff_npm(name: &str, old_ver: &str, new_ver: &str) -> Result<Vec<Finding>> {
    diff_npm_from(name, Some(old_ver), new_ver)
}

/// Like `diff_npm`; `old_ver: None` diffs against an empty package (every capability is new).
pub fn diff_npm_from(name: &str, old_ver: Option<&str>, new_ver: &str) -> Result<Vec<Finding>> {
    let old = match old_ver {
        Some(v) => fetch_tarball(name, v)?,
        None => Vec::new(),
    };
    Ok(diff(old, fetch_tarball(name, new_ver)?))
}

/// One package version change implied by a lockfile change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockChange {
    pub name: String,
    pub old: Option<String>,
    pub new: String,
}

/// (path, name, version) of every registry package in a package-lock.json v2/v3.
fn lock_entries(lock: &str) -> Result<Vec<(String, String, String)>> {
    let v: serde_json::Value = serde_json::from_str(lock).context("invalid lockfile JSON")?;
    let pk = v["packages"]
        .as_object()
        .context("lockfile has no `packages` (need v2/v3)")?;
    Ok(pk
        .iter()
        .filter(|(_, e)| {
            e["link"] != true
                && !e["resolved"]
                    .as_str()
                    .is_some_and(|r| r.starts_with("file:"))
        })
        .filter_map(|(path, e)| {
            let name = path.rsplit_once("node_modules/")?.1;
            Some((
                path.clone(),
                name.to_string(),
                e["version"].as_str()?.to_string(),
            ))
        })
        .collect())
}

/// Packages added or re-versioned between two package-lock.json files (removals ignored).
pub fn lock_changes(old: &str, new: &str) -> Result<Vec<LockChange>> {
    let old = lock_entries(old)?;
    let by_path: std::collections::HashMap<_, _> = old
        .iter()
        .map(|(p, _, v)| (p.as_str(), v.as_str()))
        .collect();
    // Numeric major.minor.patch, prerelease sorts below its release.
    let key = |v: &str| {
        let (core, pre) = v.split_once('-').unwrap_or((v, "~"));
        let n: Vec<u64> = core.split('.').map(|x| x.parse().unwrap_or(0)).collect();
        (n, pre.to_string())
    };
    let mut out: Vec<_> = lock_entries(new)?
        .into_iter()
        .filter_map(|(path, name, new)| {
            let old = match by_path.get(path.as_str()) {
                Some(v) => Some(v.to_string()),
                None => {
                    // Hoisted or moved: pair by name.
                    let vs: Vec<_> = old
                        .iter()
                        .filter(|(_, n, _)| *n == name)
                        .map(|e| &e.2)
                        .collect();
                    if vs.contains(&&new) {
                        return None;
                    }
                    vs.into_iter().max_by_key(|v| key(v)).cloned()
                }
            };
            (old.as_ref() != Some(&new)).then_some((name, old, new))
        })
        .collect();
    out.sort();
    out.dedup();
    Ok(out
        .into_iter()
        .map(|(name, old, new)| LockChange { name, old, new })
        .collect())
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

/// First-publish time of an npm package, cached in the cache dir. Failures are
/// never treated as evidence (deleted malicious packages would leak future knowledge).
fn created_time(eco: Eco, name: &str) -> Result<String> {
    let prefix = if eco == Eco::Pypi { "pypi__" } else { "" };
    let cache = cache_dir().map(|d| d.join(format!("{prefix}{}", name.replace('/', "__"))));
    if let Some(c) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
        return Ok(c);
    }
    let created = if eco == Eco::Pypi {
        let v = get_json(format!("https://pypi.org/pypi/{name}/json"))?;
        let t = v["releases"]
            .as_object()
            .context("no releases")?
            .values()
            .flat_map(|r| r.as_array().into_iter().flatten())
            .filter_map(|f| f["upload_time_iso_8601"].as_str())
            .min() // RFC 3339 UTC strings sort chronologically
            .context("no uploads")?;
        t.to_string()
    } else {
        let v = get_json(format!(
            "https://registry.npmjs.org/{}",
            name.replace('/', "%2f")
        ))?;
        v["time"]["created"]
            .as_str()
            .context("no time.created")?
            .to_string()
    };
    if let Some(c) = cache {
        std::fs::create_dir_all(c.parent().unwrap()).ok();
        std::fs::write(c, &created).ok();
    }
    Ok(created)
}

/// npm maintainer names of a package (cached like `created_time`).
fn npm_maintainers(name: &str) -> Result<Vec<String>> {
    let cache = cache_dir().map(|d| d.join(format!("maint__{}", name.replace('/', "__"))));
    if let Some(c) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
        return Ok(c.lines().map(String::from).collect());
    }
    let v = get_json(format!(
        "https://registry.npmjs.org/{}",
        name.replace('/', "%2f")
    ))?;
    let m: Vec<String> = v["maintainers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["name"].as_str().map(String::from))
        .collect();
    if let Some(c) = cache {
        std::fs::create_dir_all(c.parent().unwrap()).ok();
        std::fs::write(c, m.join("\n")).ok();
    }
    Ok(m)
}

/// True if npm package `dep` has the same scope or a shared maintainer with `parent`.
/// ponytail: PyPI has no check (author strings are free text), so it never counts as same-owner.
fn same_owner(parent: &str, dep: &str) -> bool {
    let scope = |n: &str| {
        n.strip_prefix('@')
            .and_then(|r| r.split_once('/'))
            .map(|s| s.0.to_string())
    };
    if scope(parent).is_some() && scope(parent) == scope(dep) {
        return true;
    }
    match (npm_maintainers(parent), npm_maintainers(dep)) {
        (Ok(a), Ok(b)) => a.iter().any(|m| b.contains(m)),
        _ => false,
    }
}

/// Network step: add a `YoungDependency` finding for each `NewDependency` first published
/// less than 30 days before `at` (RFC 3339 release time), unless it is owned by the same
/// scope or a shared maintainer as `parent` (the package being diffed, if known).
/// Lookup failures only print a note.
pub fn enrich_deps(findings: &mut Vec<Finding>, at: &str, eco: Eco, parent: Option<&str>) {
    let mut young = Vec::new();
    for f in findings.iter().filter(|f| f.kind == Kind::NewDependency) {
        match created_time(eco, &f.detail) {
            Ok(c) if is_young_dep(&c, at) => {
                if eco == Eco::Npm && parent.is_some_and(|p| same_owner(p, &f.detail)) {
                    continue;
                }
                young.push(Finding {
                    kind: Kind::YoungDependency,
                    ..f.clone()
                })
            }
            Ok(_) => {}
            Err(e) => eprintln!("note: no registry data for dependency {}: {e}", f.detail),
        }
    }
    findings.extend(young);
    findings.sort_by(|a, b| (&a.file, a.line, &a.detail).cmp(&(&b.file, b.line, &b.detail)));
}

/// Registry publish time of `name@ver` (RFC 3339). For PyPI, the upload time of the diffed file.
pub fn release_time(eco: Eco, name: &str, ver: &str) -> Result<String> {
    if eco == Eco::Pypi {
        return Ok(pypi_file(name, ver)?["upload_time_iso_8601"]
            .as_str()
            .context("file has no upload time")?
            .to_string());
    }
    let v = get_json(format!(
        "https://registry.npmjs.org/{}",
        name.replace('/', "%2f")
    ))?;
    Ok(v["time"][ver]
        .as_str()
        .context("version has no publish time")?
        .to_string())
}

/// Load a package from a directory, `.tgz` or `.zip` into memory (never executed).
pub fn load_files(path: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    source::load(path)
}
