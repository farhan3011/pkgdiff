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
    /// A JS/Python file that gained a line over 1000 chars that is not one big string/regex literal.
    Obfuscation,
    /// A new dependency first published less than 30 days before the release adding it.
    YoungDependency,
    /// Published code that differs from, or is absent from, the git source at the release tag.
    NotInGit,
    /// npm release metadata lost its CI provenance: attestation or gitHead dropped, or gitHead reused.
    ProvenanceDrop,
    /// A dependency spec that is a git, URL or file source instead of a registry version.
    UrlDependency,
    /// A native binary (`.node`, ELF, Mach-O, PE...) in the package.
    NativeBinary,
    /// A console script / entry point (informational).
    EntryPoint,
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
    if f.detail.ends_with(UNSHIPPED) {
        return false;
    }
    match f.kind {
        Kind::NewDependency | Kind::EntryPoint => false,
        // no I/O of its own: any I/O needs a capability we detect separately
        Kind::DynamicCode if f.detail == "WebAssembly" => false,
        // Alone it costs 0.8..1.9 points of false-alarm; `alerts` promotes it when corroborated.
        Kind::ProvenanceDrop => false,
        Kind::DynamicCode if f.detail.ends_with("(literal)") => false,
        Kind::EnvAccess if !secret_like(&f.detail) => false,
        // build-only cmdclass overrides are routine for C extensions; install/develop are not
        Kind::InstallScript
            if f.file == "setup.py"
                && BUILD_ONLY
                    .iter()
                    .any(|k| f.detail == format!("setup.py cmdclass: {k}")) =>
        {
            false
        }
        // prepare/prepack are routine build steps (tsc, husky, npmignore): alert only if they run code
        Kind::InstallScript if f.file == "package.json" && build_hook(&f.detail).is_some() => {
            build_hook(&f.detail).is_some_and(runs_code)
        }
        Kind::InstallScript if matches!(f.file.as_str(), "package.json" | "setup.py") => true,
        _ => shipped_path(&f.file),
    }
}

/// The command of a `prepare`-family script finding (`name: cmd`).
fn build_hook(detail: &str) -> Option<&str> {
    let (n, cmd) = detail.split_once(": ")?;
    matches!(n, "prepare" | "prepack" | "preprepare" | "postprepare").then_some(cmd)
}

/// A shell command that starts an interpreter, downloader or local script.
fn runs_code(cmd: &str) -> bool {
    cmd.split(['&', '|', ';']).any(|seg| {
        let w = seg
            .split_whitespace()
            .find(|w| !w.contains('='))
            .unwrap_or("");
        matches!(
            w,
            "node"
                | "sh"
                | "bash"
                | "zsh"
                | "curl"
                | "wget"
                | "python"
                | "python3"
                | "perl"
                | "ruby"
                | "pwsh"
                | "powershell"
                | "deno"
                | "bun"
                | "eval"
        ) || w.starts_with(['.', '/'])
            || w.ends_with(".sh")
    })
}

/// False for test, docs, example, benchmark and CI paths.
fn shipped_path(file: &str) -> bool {
    !file.to_lowercase().split('/').any(|s| {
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
    })
}

/// Detail suffix of a finding in a `.py` file that an sdist does not install (see `unshipped_py`).
const UNSHIPPED: &str = " (unshipped)";

/// `setup.py` cmdclass keys that only affect building.
const BUILD_ONLY: [&str; 8] = [
    "build_ext",
    "build_py",
    "build_clib",
    "sdist",
    "bdist_wheel",
    "egg_info",
    "test",
    "build",
];

/// PyPI findings too common in healthy libraries to alert alone: a new network MODULE import
/// (not a host) or a non-literal `import_module`/`__import__`, in a shipped `.py` that is not
/// setup.py; a network import in a package `__init__.py` (import-time code) also still alerts.
fn weak_py(f: &Finding) -> bool {
    f.file.ends_with(".py")
        && f.file != "setup.py"
        && match f.kind {
            Kind::Network => !f.detail.starts_with("host:") && !f.file.ends_with("__init__.py"),
            Kind::DynamicCode => matches!(
                f.detail.trim_end_matches(UNSHIPPED),
                "import_module(dynamic)" | "__import__(dynamic)"
            ),
            _ => false,
        }
}

/// Alert flags for the findings of one diff. Like `is_alert`, but diff-level:
/// - a `ProvenanceDrop` also alerts when the diff has any other new finding (two independent
///   weak signals);
/// - a `weak_py` finding alerts only when the diff also has an alerting literal host, secret
///   env read, process exec or non-literal eval/exec/compile/marshal.
pub fn alerts(findings: &[Finding]) -> Vec<bool> {
    let corroborated = findings.iter().any(|f| f.kind != Kind::ProvenanceDrop);
    let strong = findings.iter().any(|f| {
        is_alert(f)
            && !weak_py(f)
            && match f.kind {
                Kind::Network => f.detail.starts_with("host:"),
                Kind::EnvAccess | Kind::ProcessExec => true,
                Kind::DynamicCode => {
                    !f.detail.ends_with("(literal)") && !f.detail.ends_with("(dynamic)")
                }
                _ => false,
            }
    });
    findings
        .iter()
        .map(|f| {
            (is_alert(f) && (strong || !weak_py(f)))
                || (f.kind == Kind::ProvenanceDrop && corroborated)
        })
        .collect()
}

/// The findings as JSON, with `alert` from `alerts`.
pub fn findings_json(findings: &[Finding]) -> serde_json::Value {
    let mut v = serde_json::to_value(findings).unwrap_or_default();
    for (j, a) in v.as_array_mut().into_iter().flatten().zip(alerts(findings)) {
        j["alert"] = a.into();
    }
    v
}

/// In an sdist (it has a top-level PKG-INFO) the `.py` files that are not installed: those not
/// in an importable package (every dir up to the top or `src/` has `__init__.py`), not a
/// top-level module, and not under a `build-system.backend-path` dir. Wheels and plain trees:
/// everything is shipped.
fn unshipped_py(new: &source::Files) -> HashSet<String> {
    let has = |p: &str| new.iter().any(|(q, _)| q == p);
    if !has("PKG-INFO") {
        return HashSet::new();
    }
    let backend: Vec<String> = new
        .iter()
        .find(|(p, _)| p == "pyproject.toml")
        .and_then(|(_, b)| std::str::from_utf8(b).ok()?.parse::<toml::Table>().ok())
        .and_then(|t| {
            let a = t
                .get("build-system")?
                .get("backend-path")?
                .as_array()?
                .clone();
            Some(
                a.iter()
                    .filter_map(|d| d.as_str())
                    .map(|d| format!("{}/", d.trim_matches(&['.', '/'][..])))
                    .collect(),
            )
        })
        .unwrap_or_default();
    let importable = |path: &str, base: &str| {
        let Some(rest) = path.strip_prefix(base) else {
            return false;
        };
        let mut dir = base.to_string();
        let parts: Vec<_> = rest.split('/').collect();
        parts[..parts.len() - 1].iter().all(|d| {
            dir = format!("{dir}{d}/");
            has(&format!("{dir}__init__.py"))
        })
    };
    new.iter()
        .map(|(p, _)| p)
        .filter(|p| p.ends_with(".py") && p.contains('/'))
        .filter(|p| {
            !(importable(p, "")
                || importable(p, "src/")
                || backend
                    .iter()
                    .any(|d| d != "/" && p.starts_with(d.as_str())))
        })
        .cloned()
        .collect()
}

/// Compare two unpacked packages (directories or `.tgz`), returning capabilities new in `new`.
pub fn diff_paths(old: &Path, new: &Path) -> Result<Vec<Finding>> {
    Ok(diff(source::load(old)?, source::load(new)?))
}

fn diff(old: source::Files, new: source::Files) -> Vec<Finding> {
    // A new finding in a shipped location is hidden only by the same capability in a shipped
    // location of the old version: a capability that lived in old test/tooling code must not mask
    // it. New findings in non-shipped locations are hidden by any old occurrence.
    let old_unshipped = unshipped_py(&old);
    let old_found = caps::extract(&old);
    let eligible = |f: &Finding, unshipped: &HashSet<String>| {
        matches!(f.file.as_str(), "package.json" | "setup.py")
            || (shipped_path(&f.file) && !unshipped.contains(&f.file))
    };
    let seen_all: HashSet<_> = old_found
        .iter()
        .map(|f| (f.kind, f.detail.clone()))
        .collect();
    let seen_shipped: HashSet<_> = old_found
        .iter()
        .filter(|f| eligible(f, &old_unshipped))
        .map(|f| (f.kind, f.detail.clone()))
        .collect();
    let new_unshipped = unshipped_py(&new);
    let mut found: Vec<_> = caps::extract(&new)
        .into_iter()
        .filter(|f| {
            let k = (f.kind, f.detail.clone());
            !(if eligible(f, &new_unshipped) {
                seen_shipped.contains(&k)
            } else {
                seen_all.contains(&k)
            })
        })
        .collect();
    found.extend(obfuscated(&old, &new));
    for f in found.iter_mut().filter(|f| new_unshipped.contains(&f.file)) {
        f.detail += UNSHIPPED;
    }
    // the same capability in several files is reported once, preferring an alerting location
    found.sort_by(|a, b| {
        (!is_alert(a), &a.file, a.line, &a.detail).cmp(&(!is_alert(b), &b.file, b.line, &b.detail))
    });
    let mut dup = HashSet::new();
    found.retain(|f| dup.insert((f.kind, f.detail.trim_end_matches(UNSHIPPED).to_string())));
    found.sort_by(|a, b| (&a.file, a.line, &a.detail).cmp(&(&b.file, b.line, &b.detail)));
    found
}

/// A quoted base64-looking blob (no spaces or punctuation, high entropy): a packed payload,
/// unlike data tables, regexes or prose.
fn blob(lit: &str) -> bool {
    let body = lit.trim_matches(['"', '\'', '`']);
    if body.is_empty()
        || !body
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"+/=_-".contains(&c))
    {
        return false;
    }
    let mut n = [0f64; 256];
    body.bytes().for_each(|c| n[c as usize] += 1.0);
    let len = body.len() as f64;
    n.iter()
        .filter(|&&c| c > 0.0)
        .map(|c| -(c / len) * (c / len).log2())
        .sum::<f64>()
        > 4.5
}

/// Lines over 1000 chars that are not (>= 80%) one string/template/regex literal: (len, 0-based
/// line). A base64-like blob literal still counts. Invalid UTF-8 or a parse failure means no
/// literal info, so every long line counts.
fn long_lines(path: &str, bytes: &[u8]) -> Vec<(usize, usize)> {
    let text = std::str::from_utf8(bytes).ok();
    let mut spans = None; // parsed lazily, only when a long line exists
    let mut out = Vec::new();
    let mut start = 0;
    for (i, l) in bytes.split(|&c| c == b'\n').enumerate() {
        let end = start + l.len();
        if l.len() > 1000 {
            let sp = spans.get_or_insert_with(|| text.and_then(|t| caps::literal_spans(path, t)));
            let best = sp
                .iter()
                .flatten()
                .map(|&(a, b)| (b.min(end).saturating_sub(a.max(start)), a, b))
                .max();
            let data = best.is_some_and(|(c, a, b)| {
                c * 5 >= l.len() * 4 && !blob(text.map_or("", |t| &t[a..b]))
            });
            if !data {
                out.push((l.len(), i));
            }
        }
        start = end + 1;
    }
    out
}

/// JS/Python files present in both versions that gained a long non-literal line (minified or packed).
fn obfuscated(old: &source::Files, new: &source::Files) -> Vec<Finding> {
    let mut out = Vec::new();
    for (path, nb) in new {
        if !matches!(path.rsplit('.').next(), Some("js" | "cjs" | "mjs" | "py")) {
            continue;
        }
        let Some((_, ob)) = old.iter().find(|(p, _)| p == path) else {
            continue;
        };
        if let Some(&(_, line)) = long_lines(path, nb).iter().max()
            && long_lines(path, ob).is_empty()
        {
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

/// The registry document of one npm version (immutable, so cached in the cache dir).
fn version_doc(name: &str, ver: &str) -> Result<String> {
    let cached =
        cache_dir().map(|d| d.join(format!("vdoc__{}@{ver}.json", name.replace('/', "__"))));
    if let Some(c) = cached
        .as_ref()
        .and_then(|c| std::fs::read_to_string(c).ok())
    {
        return Ok(c);
    }
    let doc = ureq::get(format!("https://registry.npmjs.org/{name}/{ver}"))
        .call()
        .with_context(|| format!("registry lookup for {name}@{ver}"))?
        .body_mut()
        .read_to_string()?;
    if let Some(c) = cached {
        std::fs::create_dir_all(c.parent().unwrap()).ok();
        std::fs::write(c, &doc).ok();
    }
    Ok(doc)
}

/// Release-metadata signals from the npm version documents of OLD and NEW: the attestation or
/// `gitHead` that OLD had is gone, or `gitHead` is the same commit (a republish of old code).
/// A publisher change is deliberately not a signal (common in healthy projects).
pub fn provenance_drop(old_doc: &str, new_doc: &str) -> Result<Vec<Finding>> {
    let (o, n): (serde_json::Value, serde_json::Value) = (
        serde_json::from_str(old_doc)?,
        serde_json::from_str(new_doc)?,
    );
    let att = |v: &serde_json::Value| !v["dist"]["attestations"].is_null();
    let head = |v: &serde_json::Value| {
        v["gitHead"]
            .as_str()
            .filter(|h| !h.is_empty())
            .map(String::from)
    };
    let mut out = Vec::new();
    let mut add = |d: &str| {
        out.push(Finding {
            kind: Kind::ProvenanceDrop,
            detail: d.into(),
            file: "package.json".into(),
            line: 1,
        })
    };
    if att(&o) && !att(&n) {
        add("attestation dropped");
    }
    match (head(&o), head(&n)) {
        (Some(_), None) => add("gitHead dropped"),
        (Some(a), Some(b)) if a == b => add("gitHead unchanged"),
        _ => {}
    }
    Ok(out)
}

/// `provenance_drop` for `name` OLD -> NEW from the registry (cached). `new_meta` is a local
/// document for NEW instead (a `.json` packument or version doc, or a dataset `.zip` holding
/// `package_info-*.json`), for releases deleted from the registry.
pub fn provenance_drop_npm(
    name: &str,
    old_ver: &str,
    new_ver: &str,
    new_meta: Option<&Path>,
) -> Result<Vec<Finding>> {
    let new = match new_meta {
        Some(p) => prov::meta_doc(p, new_ver)?,
        None => version_doc(name, new_ver)?,
    };
    provenance_drop(&version_doc(name, old_ver)?, &new)
}

fn fetch_tarball(name: &str, ver: &str) -> Result<source::Files> {
    let cached = cache_dir().map(|d| d.join(format!("{}@{ver}.tgz", name.replace('/', "__"))));
    if let Some(b) = cached.as_ref().and_then(|c| std::fs::read(c).ok())
        && let Ok(f) = source::unpack(b.as_slice())
    {
        return Ok(f);
    }
    let meta: serde_json::Value = serde_json::from_str(&version_doc(name, ver)?)?;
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

/// PyPI author identities: lowercased `e:<full email>` (author_email / maintainer_email, which may
/// list several) and `a:<author>`. `UNKNOWN`-style placeholders are dropped. Cached.
fn pypi_owner(name: &str) -> Result<Vec<String>> {
    let cache = cache_dir().map(|d| d.join(format!("pyowner__{name}")));
    if let Some(c) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
        return Ok(c.lines().map(String::from).collect());
    }
    let info = get_json(format!("https://pypi.org/pypi/{name}/json"))?["info"].clone();
    let field = |k: &str| info[k].as_str().unwrap_or("").trim().to_lowercase();
    let junk = |s: &str| matches!(s, "" | "unknown" | "none" | "null");
    let mut ids = Vec::new();
    for k in ["author_email", "maintainer_email"] {
        for part in field(k).split(',') {
            let a = part
                .rsplit_once('<')
                .map_or(part, |p| p.1.trim_end_matches(['>', ' ']));
            if a.contains('@') && !junk(a) {
                ids.push(format!("e:{}", a.trim()));
            }
        }
    }
    if !junk(&field("author")) {
        ids.push(format!("a:{}", field("author")));
    }
    if let Some(c) = cache {
        std::fs::create_dir_all(c.parent().unwrap()).ok();
        std::fs::write(c, ids.join("\n")).ok();
    }
    Ok(ids)
}

/// True if `dep` has the same owner as `parent`. npm: same scope, a dep scope equal to an
/// unscoped parent's name, or a shared maintainer. PyPI: a shared author email or author name.
fn same_owner(eco: Eco, parent: &str, dep: &str) -> bool {
    if eco == Eco::Pypi {
        return match (pypi_owner(parent), pypi_owner(dep)) {
            (Ok(a), Ok(b)) => a.iter().any(|m| b.contains(m)),
            _ => false,
        };
    }
    let scope = |n: &str| {
        n.strip_prefix('@')
            .and_then(|r| r.split_once('/'))
            .map(|s| s.0.to_string())
    };
    let ps = scope(parent);
    if let Some(d) = scope(dep)
        && (ps.as_ref() == Some(&d) || (ps.is_none() && parent == d))
    {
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
                if parent.is_some_and(|p| same_owner(eco, p, &f.detail)) {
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
