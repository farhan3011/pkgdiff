use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;
use pkgdiff::{Eco, Finding, Kind, diff_npm, diff_paths, diff_pypi, enrich_deps, release_time};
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
    /// Skip registry lookups for new dependencies.
    #[arg(long, global = true)]
    offline: bool,
    /// OLD and NEW paths (directories or .tgz); omit when using a subcommand.
    #[arg(num_args = 2, value_names = ["OLD", "NEW"])]
    paths: Vec<PathBuf>,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Fetch two versions from the npm registry and diff them.
    Npm {
        name: String,
        old_ver: String,
        new_ver: String,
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
    let (label, res) = match (&cli.cmd, cli.paths.as_slice()) {
        (
            Some(Cmd::Npm {
                name,
                old_ver,
                new_ver,
            }),
            _,
        ) => (
            format!("{name}@{new_ver}"),
            diff_npm(name, old_ver, new_ver),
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
                enrich_deps(&mut findings, &at, eco)
            }
            None => eprintln!("note: skipping young-dependency check (no --at)"),
        }
    }
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&findings).unwrap());
    } else {
        report(&label, &findings);
    }
    ExitCode::from(u8::from(!findings.is_empty()))
}

fn report(label: &str, findings: &[Finding]) {
    println!("{} new capabilities in {label}", findings.len());
    for f in findings {
        let tag = format!("{:?}", f.kind);
        let line = format!("+ [{}] {}  ({}:{})", snake(&tag), f.detail, f.file, f.line);
        match f.kind {
            Kind::ProcessExec
            | Kind::DynamicCode
            | Kind::InstallScript
            | Kind::Unparseable
            | Kind::Obfuscation => {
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
