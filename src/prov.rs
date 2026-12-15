//! Registry-vs-git provenance (the xz lesson): code that ships in the published package but not
//! in the source repo at the release tag. Everything is in memory; nothing is run.

use crate::{Finding, Kind, fetch_tarball, get_json, source};
use anyhow::Result;
use serde_json::Value;
use std::collections::HashMap;

const HOOKS: [&str; 3] = ["preinstall", "install", "postinstall"];

fn is_code(p: &str) -> bool {
    matches!(
        p.rsplit('.').next(),
        Some("js" | "cjs" | "mjs" | "ts" | "py" | "sh")
    )
}

fn scripts(files: &[(String, Vec<u8>)]) -> Vec<(String, String)> {
    let pj = files.iter().find(|(p, _)| p == "package.json");
    let v: Value = pj
        .and_then(|(_, b)| serde_json::from_slice(b).ok())
        .unwrap_or_default();
    v["scripts"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, c)| Some((k.clone(), c.as_str()?.to_string())))
        .collect()
}

fn finding(detail: String, file: &str) -> Finding {
    Finding {
        kind: Kind::NotInGit,
        detail,
        file: file.into(),
        line: 1,
    }
}

/// Code in the published package that differs from, or is missing in, the git tree.
/// Only install-hook targets count as "missing" (build output is normally absent from git).
pub fn git_mismatch(published: &[(String, Vec<u8>)], git: &[(String, Vec<u8>)]) -> Vec<Finding> {
    let strip = |b: &[u8]| {
        b.iter()
            .copied()
            .filter(|&c| c != b'\r')
            .collect::<Vec<u8>>()
    };
    let gitmap: HashMap<&str, &[u8]> = git
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let git_scripts = scripts(git);
    let hooks: Vec<(String, String)> = scripts(published)
        .into_iter()
        .filter(|(k, _)| HOOKS.contains(&k.as_str()))
        .collect();
    let mut out = Vec::new();
    for (name, _) in &hooks {
        if !git_scripts.iter().any(|(k, _)| k == name) {
            out.push(finding(
                format!("script not in repo: {name}"),
                "package.json",
            ));
        }
    }
    let referenced = |path: &str| {
        hooks.iter().any(|(_, cmd)| {
            cmd.split(|c: char| c.is_whitespace() || "\"'`;&|()".contains(c))
                .any(|t| t.trim_start_matches("./") == path)
        })
    };
    for (path, bytes) in published {
        if !is_code(path) {
            continue;
        }
        match gitmap.get(path.as_str()) {
            Some(g) if strip(g) != strip(bytes) => {
                out.push(finding(format!("modified: {path}"), path))
            }
            Some(_) => {}
            None if referenced(path) => out.push(finding(format!("not in repo: {path}"), path)),
            None => {}
        }
    }
    out
}

/// `owner/repo` of a GitHub repository URL or shorthand; None for other hosts.
fn github(url: &str) -> Option<(String, String)> {
    let u = url.trim().trim_start_matches("git+");
    let rest = if let Some(r) = u.strip_prefix("github:") {
        r
    } else if let Some((_, r)) = u.split_once("github.com") {
        r.trim_start_matches([':', '/'])
    } else if !u.contains(':') && u.matches('/').count() == 1 {
        u // "owner/repo" shorthand
    } else {
        return None;
    };
    let mut it = rest.split('/');
    let (o, r) = (it.next()?, it.next()?);
    let r = r.trim_end_matches(".git");
    (!o.is_empty() && !r.is_empty()).then(|| (o.into(), r.into()))
}

/// Files of the package inside a repo tree: `dir` if given, else the dir whose package.json
/// has this `name`. Paths are relative to that dir.
fn package_dir(tree: source::Files, name: &str, dir: Option<&str>) -> Option<source::Files> {
    let prefix = match dir {
        Some(d) => format!("{}/", d.trim_matches('/').trim_start_matches("./")),
        None => {
            let named =
                |b: &[u8]| serde_json::from_slice::<Value>(b).is_ok_and(|v| v["name"] == name);
            let p = tree
                .iter()
                .filter(|(p, b)| (p == "package.json" || p.ends_with("/package.json")) && named(b))
                .map(|(p, _)| p.as_str())
                .min_by_key(|p| p.matches('/').count())?;
            p[..p.len() - "package.json".len()].to_string()
        }
    };
    let files: source::Files = tree
        .into_iter()
        .filter_map(|(p, b)| Some((p.strip_prefix(&prefix)?.to_string(), b)))
        .collect();
    (!files.is_empty()).then_some(files)
}

fn codeload(owner: &str, repo: &str, r: &str) -> Option<source::Files> {
    let mut resp = ureq::get(format!(
        "https://codeload.github.com/{owner}/{repo}/tar.gz/{r}"
    ))
    .call()
    .ok()?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(128 << 20)
        .read_to_vec()
        .ok()?;
    source::unpack(bytes.as_slice()).ok()
}

/// Core of the network check, given the published files. `repository` overrides the field in
/// the published package.json. `None` = could not compare (reason already printed to stderr).
pub fn provenance_from(
    published: &[(String, Vec<u8>)],
    name: &str,
    ver: &str,
    repository: Option<Value>,
) -> Option<Vec<Finding>> {
    let skip = |why: String| {
        eprintln!("provenance: skipped ({why})");
        None
    };
    let pj: Value = published
        .iter()
        .find(|(p, _)| p == "package.json")
        .and_then(|(_, b)| serde_json::from_slice(b).ok())
        .unwrap_or_default();
    let repo = repository.unwrap_or_else(|| pj["repository"].clone());
    let (url, dir) = match &repo {
        Value::String(s) => (s.as_str(), None),
        v => (v["url"].as_str().unwrap_or(""), v["directory"].as_str()),
    };
    let Some((owner, r)) = github(url) else {
        return skip(format!("no GitHub repository: {url:?}"));
    };
    let mut refs = vec![format!("v{ver}"), ver.to_string(), format!("{name}@{ver}")];
    let head = pj["gitHead"].as_str().map(String::from).or_else(|| {
        let doc = get_json(format!(
            "https://registry.npmjs.org/{}/{ver}",
            name.replace('/', "%2f")
        ))
        .ok()?;
        doc["gitHead"].as_str().map(String::from)
    });
    refs.extend(head);
    for gref in &refs {
        let Some(tree) = codeload(&owner, &r, gref) else {
            continue;
        };
        let Some(git) = package_dir(tree, name, dir) else {
            return skip(format!("{owner}/{r}@{gref} has no package {name}"));
        };
        eprintln!("provenance: compared against {owner}/{r}@{gref}");
        return Some(git_mismatch(published, &git));
    }
    skip(format!(
        "no git ref found for {owner}/{r}: tried {}",
        refs.join(", ")
    ))
}

/// Compare the published npm tarball of `name@ver` with its GitHub source at the release tag.
/// Empty (with a stderr note) when the repo or tag cannot be found: that is common and benign.
pub fn provenance_npm(name: &str, ver: &str) -> Result<Vec<Finding>> {
    let published = fetch_tarball(name, ver)?;
    Ok(provenance_from(&published, name, ver, None).unwrap_or_default())
}

/// NEW's version document from a local file: a `.json` packument (`versions[ver]`) or version
/// doc, or a dataset `.zip` holding `package_info-*.json` (decrypted in memory, never extracted).
pub fn meta_doc(path: &std::path::Path, ver: &str) -> Result<String> {
    use std::io::Read;
    let f = std::fs::File::open(path)?;
    let text = if path.extension().is_some_and(|e| e == "zip") {
        let mut z = zip::ZipArchive::new(f)?;
        let i = (0..z.len())
            .find(|&i| {
                z.name_for_index(i).is_some_and(|n| {
                    let b = n.rsplit('/').next().unwrap_or(n);
                    b.starts_with("package_info-") && b.ends_with(".json")
                })
            })
            .ok_or_else(|| anyhow::anyhow!("no package_info-*.json in {}", path.display()))?;
        let mut s = String::new();
        z.by_index_decrypt(i, b"infected")?.read_to_string(&mut s)?;
        s
    } else {
        std::fs::read_to_string(path)?
    };
    let v: Value = serde_json::from_str(&text)?;
    match v["versions"].get(ver) {
        Some(d) => Ok(d.to_string()),
        None if v["versions"].is_object() => anyhow::bail!("{ver} not in packument"),
        None => Ok(text),
    }
}
