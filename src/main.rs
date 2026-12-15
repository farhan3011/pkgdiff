use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;
use pkgdiff::{
    Eco, Finding, Kind, alerts, diff_npm, diff_npm_from, diff_paths, diff_pypi, enrich_deps,
    findings_json, lock_changes, provenance_drop_npm, provenance_from, provenance_npm,
    release_time, set_no_cache,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(about = "See what a new package version can suddenly do, before you install it")]
struct Cli {
    /// Print findings as JSON.
    #[arg(long, global = true)]
    json: bool,
    /// Release time (RFC 3339) of NEW, for the young-dependency check on local paths.
    #[arg(long, global = true)]
    at: Option<String>,
    /// Registry for the young-dependency check on local paths: npm (default) or pypi.
    #[arg(long, global = true, default_value = "npm")]
    eco: String,
    /// Name of the package being diffed (local paths only), for the same-owner dependency check.
    #[arg(long, global = true)]
    name: Option<String>,
    /// Skip registry lookups (young dependencies, provenance drop).
    #[arg(long, global = true)]
    offline: bool,
    /// Versions of OLD and NEW (local paths only), for the npm provenance-drop check (needs --name).
    #[arg(long, global = true)]
    old_ver: Option<String>,
    #[arg(long, global = true)]
    new_ver: Option<String>,
    /// Local document for NEW's release metadata: a packument/version `.json`, or a dataset `.zip`
    /// with `package_info-*.json` (for releases deleted from the registry).
    #[arg(long, global = true)]
    new_meta: Option<PathBuf>,
    /// OLD and NEW paths (directories or .tgz); omit when using a subcommand.
    #[arg(num_args = 2, value_names = ["OLD", "NEW"])]
    paths: Vec<PathBuf>,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Diff every changed package between two package-lock.json files (npm v2/v3).
    ///
    /// Exit codes: 0 clean; 1 alerts found (see `is_alert`: informational findings do not count);
    /// 2 no alerts but a registry lookup failed (fail closed), or a usage/input error.
    Lock {
        old_lock: PathBuf,
        new_lock: PathBuf,
        /// Parallel registry workers.
        #[arg(long, default_value_t = 8)]
        jobs: usize,
        /// Do not read or write the on-disk cache.
        #[arg(long)]
        no_cache: bool,
    },
    /// Fetch two versions from the npm registry and diff them.
    Npm {
        name: String,
        old_ver: String,
        new_ver: String,
        /// Also compare NEW with its GitHub source at the release tag.
        #[arg(long)]
        git: bool,
    },
    /// Compare a published npm version with its GitHub source (registry-vs-git check).
    Provenance {
        /// Only `npm` is supported.
        eco: String,
        name: String,
        ver: String,
        /// Use these local published files (.tgz/.zip/dir) instead of fetching the tarball.
        #[arg(long)]
        from: Option<PathBuf>,
        /// Repository URL, overriding the package.json field.
        #[arg(long)]
        repo: Option<String>,
    },
    /// Fetch two versions from PyPI and diff them.
    Pypi {
        name: String,
        old_ver: String,
        new_ver: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(Cmd::Lock {
        old_lock,
        new_lock,
        jobs,
        no_cache,
    }) = &cli.cmd
    {
        set_no_cache(*no_cache);
        return match lock(old_lock, new_lock, (*jobs).max(1), &cli) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("error: {e:#}");
                ExitCode::from(2)
            }
        };
    }
    let (label, res) = match (&cli.cmd, cli.paths.as_slice()) {
        (
            Some(Cmd::Npm {
                name,
                old_ver,
                new_ver,
                git,
            }),
            _,
        ) => (
            format!("{name}@{new_ver}"),
            diff_npm(name, old_ver, new_ver).and_then(|mut f| {
                if *git {
                    f.extend(provenance_npm(name, new_ver)?);
                }
                Ok(f)
            }),
        ),
        (
            Some(Cmd::Provenance {
                eco,
                name,
                ver,
                from,
                repo,
            }),
            _,
        ) => (
            format!("{name}@{ver}"),
            (|| {
                anyhow::ensure!(eco == "npm", "only npm is supported");
                match from {
                    None => provenance_npm(name, ver),
                    Some(p) => Ok(provenance_from(
                        &pkgdiff::load_files(p)?,
                        name,
                        ver,
                        repo.clone().map(Into::into),
                    )
                    .unwrap_or_default()),
                }
            })(),
        ),
        (
            Some(Cmd::Pypi {
                name,
                old_ver,
                new_ver,
            }),
            _,
        ) => (
            format!("{name}@{new_ver}"),
            diff_pypi(name, old_ver, new_ver),
        ),
        (Some(Cmd::Lock { .. }), _) => unreachable!(),
        (None, [old, new]) => (new.display().to_string(), diff_paths(old, new)),
        _ => {
            eprintln!("usage: pkgdiff <OLD> <NEW> | pkgdiff npm|pypi <NAME> <OLD_VER> <NEW_VER>");
            return ExitCode::from(2);
        }
    };
    let mut findings = match res {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e:#}");
            return ExitCode::from(2);
        }
    };
    if !cli.offline {
        let at = match (&cli.at, &cli.cmd) {
            (Some(at), _) => Some(at.clone()),
            (None, Some(Cmd::Npm { name, new_ver, .. })) => release_time(Eco::Npm, name, new_ver)
                .map_err(|e| eprintln!("note: no release time: {e}"))
                .ok(),
            (None, Some(Cmd::Pypi { name, new_ver, .. })) => release_time(Eco::Pypi, name, new_ver)
                .map_err(|e| eprintln!("note: no release time: {e}"))
                .ok(),
            _ => None,
        };
        match at {
            Some(at) => {
                let eco = if matches!(cli.cmd, Some(Cmd::Pypi { .. })) || cli.eco == "pypi" {
                    Eco::Pypi
                } else {
                    Eco::Npm
                };
                let parent = match &cli.cmd {
                    Some(Cmd::Npm { name, .. } | Cmd::Pypi { name, .. }) => Some(name),
                    _ => cli.name.as_ref(),
                };
                enrich_deps(&mut findings, &at, eco, parent.map(String::as_str))
            }
            None => eprintln!("note: skipping young-dependency check (no --at)"),
        }
    }
    if !cli.offline && cli.eco != "pypi" {
        let names = match &cli.cmd {
            Some(Cmd::Npm {
                name,
                old_ver,
                new_ver,
                ..
            }) => Some((name, old_ver, new_ver)),
            None => cli
                .name
                .as_ref()
                .zip(cli.old_ver.as_ref())
                .zip(cli.new_ver.as_ref())
                .map(|((n, o), v)| (n, o, v)),
            _ => None,
        };
        if let Some((n, o, v)) = names {
            match provenance_drop_npm(n, o, v, cli.new_meta.as_deref()) {
                Ok(f) => findings.extend(f),
                Err(e) => eprintln!("note: skipping provenance-drop check: {e:#}"),
            }
        }
    }
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&findings_json(&findings)).unwrap()
        );
    } else {
        report(&label, &findings);
    }
    ExitCode::from(u8::from(alerts(&findings).contains(&true)))
}

fn report(label: &str, findings: &[Finding]) {
    println!("{} new capabilities in {label}", findings.len());
    for (f, alert) in findings.iter().zip(alerts(findings)) {
        let tag = format!("{:?}", f.kind);
        let line = format!("+ [{}] {}  ({}:{})", snake(&tag), f.detail, f.file, f.line);
        if !alert {
            println!("{}", format!("{line} (info)").dimmed());
            continue;
        }
        match f.kind {
            Kind::ProcessExec
            | Kind::DynamicCode
            | Kind::InstallScript
            | Kind::Unparseable
            | Kind::Obfuscation
            | Kind::NotInGit
            | Kind::ProvenanceDrop => {
                println!("{}", line.red())
            }
            _ => println!("{}", line.yellow()),
        }
    }
}

/// CamelCase -> snake_case.
fn snake(s: &str) -> String {
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            o.push('_');
        }
        o.extend(c.to_lowercase());
    }
    o
}

#[derive(serde::Serialize)]
struct PkgResult {
    name: String,
    old: Option<String>,
    new: String,
    #[serde(serialize_with = "ser_findings")]
    findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ser_findings<S: serde::Serializer>(f: &[Finding], s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&findings_json(f), s)
}

fn lock(
    old_lock: &PathBuf,
    new_lock: &PathBuf,
    jobs: usize,
    cli: &Cli,
) -> anyhow::Result<ExitCode> {
    let start = std::time::Instant::now();
    let changes = lock_changes(
        &std::fs::read_to_string(old_lock)?,
        &std::fs::read_to_string(new_lock)?,
    )?;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.min(changes.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(c) = changes.get(i) else { break };
                    let r = diff_npm_from(&c.name, c.old.as_deref(), &c.new).map(|mut f| {
                        if !cli.offline && f.iter().any(|f| f.kind == Kind::NewDependency) {
                            match release_time(Eco::Npm, &c.name, &c.new) {
                                Ok(at) => enrich_deps(&mut f, &at, Eco::Npm, Some(&c.name)),
                                Err(e) => eprintln!("note: no release time for {}: {e}", c.name),
                            }
                        }
                        f
                    });
                    let r = r.map(|mut f| {
                        if !cli.offline
                            && let Some(o) = &c.old
                        {
                            match provenance_drop_npm(&c.name, o, &c.new, None) {
                                Ok(d) => f.extend(d),
                                Err(e) => {
                                    eprintln!("note: no provenance check for {}: {e:#}", c.name)
                                }
                            }
                        }
                        f
                    });
                    let (findings, error) = match r {
                        Ok(f) => (f, None),
                        Err(e) => (vec![], Some(format!("{e:#}"))),
                    };
                    results.lock().unwrap().push((
                        i,
                        PkgResult {
                            name: c.name.clone(),
                            old: c.old.clone(),
                            new: c.new.clone(),
                            findings,
                            error,
                        },
                    ));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(i, _)| *i);
    let results: Vec<_> = results.into_iter().map(|(_, r)| r).collect();
    let alerts = results
        .iter()
        .filter(|r| alerts(&r.findings).contains(&true))
        .count();
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else {
        for r in results.iter().filter(|r| !r.findings.is_empty()) {
            report(
                &format!(
                    "{}@{} (from {})",
                    r.name,
                    r.new,
                    r.old.as_deref().unwrap_or("nothing")
                ),
                &r.findings,
            );
        }
        println!(
            "\n{} packages checked, {alerts} with alerts, {:.1}s",
            results.len(),
            start.elapsed().as_secs_f64()
        );
        for r in results.iter().filter(|r| r.error.is_some()) {
            println!(
                "error: {}@{}: {}",
                r.name,
                r.new,
                r.error.as_deref().unwrap()
            );
        }
    }
    let failed = results.iter().any(|r| r.error.is_some());
    Ok(ExitCode::from(if alerts > 0 {
        1
    } else if failed {
        2
    } else {
        0
    }))
}
