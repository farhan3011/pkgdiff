# pkgdiff

See what a new npm/PyPI release can suddenly do, before you install it.

```
$ pkgdiff --offline tests/fixtures/postinstall_exfil/old tests/fixtures/postinstall_exfil/new
4 new capabilities in tests/fixtures/postinstall_exfil/new
+ [install_script] postinstall: node setup.js  (package.json:2)
+ [network] https  (setup.js:2)
+ [env_access] NPM_TOKEN  (setup.js:3)
+ [network] host:example.invalid  (setup.js:4)
$ pkgdiff npm debug 4.4.1 4.4.3        # a normal bump
0 new capabilities in debug@4.4.3
$ pkgdiff lock old.json new.json       # every changed dependency in a lockfile
1 packages checked, 0 with alerts, 0.0s
```

pkgdiff downloads two versions of a package, parses their code, and reports the capabilities that are new in the later one: install hooks, network access, process execution, `eval`, secret-looking env reads, obfuscation, and a few registry-metadata signals. It never installs or runs anything.

## Install

Release binaries (Linux x86_64, macOS arm64/x86_64, Windows x86_64) with `SHA256SUMS` are attached to each GitHub release.

```
cargo install --git https://github.com/farhan3011/pkgdiff
```

Or build from source (needs a recent stable Rust, edition 2024):

```
git clone https://github.com/farhan3011/pkgdiff && cd pkgdiff
cargo build --release   # binary at target/release/pkgdiff
```

It is not on crates.io: the Python parser (`ruff_python_parser`) is a git dependency.

## Usage

```
pkgdiff npm  <name> <old> <new> [--git]     # fetch both from the npm registry
pkgdiff pypi <name> <old> <new>             # fetch both from PyPI (sdist and wheels)
pkgdiff <OLD> <NEW>                         # local directories, .tgz, .zip, wheels
pkgdiff lock <old-lock.json> <new-lock.json> [--jobs 8] [--no-cache]
pkgdiff provenance npm <name> <ver> [--from <path>] [--repo <url>]
```

- `lock` diffs every package that changed between two npm `package-lock.json` files (v2/v3) in parallel.
- `provenance` (and `npm --git`) compares the published package with its GitHub source at the release tag, the xz lesson: code that ships in the tarball but is not in git is reported as `not_in_git`. npm only.
- `--json` prints findings as JSON; each finding has an `alert` boolean.
- `--offline` skips registry lookups (young dependencies, provenance drop).
- For local paths, `--name`, `--old-ver`, `--new-ver`, `--at` and `--eco` supply the context the registry commands get for free.

Exit codes: `0` no alerts, `1` at least one alert, `2` usage or input error, or (for `lock`) no alerts but a registry lookup failed (fail closed). Informational findings never set exit 1, so the tool can gate CI.

## How it works

1. Unpack both versions in memory (npm tarball; PyPI sdist/wheel).
2. Parse every JS/TS file with [oxc](https://oxc.rs) and every Python file with ruff's parser; extract capabilities with file and line.
3. Diff the capability sets of the new version against the previous release; only what is new is reported.
4. Classify each finding as alert or informational.

| kind | what it is |
|---|---|
| `install_script` | npm `preinstall`/`install`/`postinstall`; `setup.py` install-time code and `cmdclass` overrides |
| `network` | http/https/net/fetch/sockets, `requests`/`urllib`, and literal hosts |
| `process_exec` | `child_process`, `subprocess`, `os.system`, `exec*` |
| `dynamic_code` | `eval`, `new Function`, `vm`, `exec`/`compile`, dynamic `__import__`/`import_module` |
| `env_access` | environment variable reads |
| `obfuscation` | a new line over 1000 chars that is not one big string/regex literal |
| `unparseable` | a file that fails to parse |
| `new_dependency`, `young_dependency` | added dependency; one first published under 30 days before the release |
| `not_in_git` | published code that differs from, or is missing in, git at the tag |
| `provenance_drop` | npm attestation or `gitHead` dropped, or `gitHead` reused |

Informational (printed dimmed, do not fail CI), because on benign bumps they are common: a plain `new_dependency`; `env_access` whose name is not secret-like (token, key, secret, `AWS_*`, `SSH*`...); `dynamic_code` on a literal argument; `provenance_drop` on its own (it alerts when the diff has any other finding); `setup.py` build-only `cmdclass` keys; and anything under test, docs, example or benchmark paths or in sdist files that are not installed (install scripts excepted). Details are in `is_alert` in `src/lib.rs`.

## Benchmark

**These are TUNING-set numbers.** The rules were adjusted while looking at these pairs, so they are optimistic. A frozen, final held-out run (positives and negatives never used for tuning) is pending; its procedure is in [bench/README.md](bench/README.md).

Positives are real malicious releases from DataDog's `malicious-software-packages-dataset` (compromised legitimate npm packages), each diffed against the previous clean release. Negatives are recent version bumps of top npm/PyPI packages. An alert is a finding with `alert: true`.

| ecosystem | metric | result |
|---|---|---|
| npm | alert-recall, micro (dev 142/143 + held-out 136/136) | 275/279 (98.6%) |
| npm | alert-recall, campaign-macro (22 campaigns, equal weight) | 96.2% |
| npm | recall on positives with no install hook | 48/52 (92.3%) |
| npm | false alarm, 1451 bumps of the top 500 packages | 7/1451 (0.5%), 95% Wilson [0.23%, 0.99%] |
| npm | false alarm, held-out negatives | 5/583 (0.9%), [0.37%, 1.99%] |
| PyPI | alert-recall (n=28, tuning only) | 22/28 (78.6%) |
| PyPI | false alarm, 779 bumps of the top 200 packages | 7/779 (0.9%), [0.44%, 1.84%] |
| PyPI | false alarm, tuning negatives | 4/396 (1.0%), [0.39%, 2.57%] |

Notes: the npm positives are dominated by a few mass campaigns (two account for over half), so micro recall flatters; read the macro number. PyPI positives are few; treat that recall as a rough indicator. Median time per diff is 9-32 ms (p95 under 1 s), excluding downloads. Reports: [bench/results/dev.md](bench/results/dev.md), [heldout.md](bench/results/heldout.md), [pypi_tuning.md](bench/results/pypi_tuning.md), [npm_neg_large.md](bench/results/npm_neg_large.md), [pypi_neg_large.md](bench/results/pypi_neg_large.md), [audit.md](bench/results/audit.md) (per-kind ablation, hard slices, campaigns).

## Limitations and known evasions

- Adversarial results: [bench/results/redteam.md](bench/results/redteam.md).
- It reports what is new. A package that already had network or exec capability and abuses it in a later release shows nothing (the ultralytics compromise is this case).
- Malicious code hidden inside a large minified bundle that was already minified is missed (`@duckdb/duckdb-wasm@1.29.2`).
- Static analysis only: code built at runtime from fragments, fetched later, or run from a native binary is not seen as such.
- The registry-vs-git and provenance-drop checks are npm-centric; PyPI has no equivalent yet.
- Benign bumps still produce informational noise (about 6% of npm and 10-13% of PyPI bumps have some finding); only about 1% raise an alert.

## Safety

pkgdiff only reads archives and parses text. It never installs, imports or executes package code, and there are no subprocess calls in `src/`; a test (`no_subprocess_in_src` in `tests/diff.rs`) fails if one appears. Benchmark malware samples stay in their encrypted zips and are decrypted in memory.

## Prior art

- [guarddog](https://github.com/DataDog/guarddog) (DataDog): rule-based heuristics on a single version, no version-to-version diff.
- [Socket](https://socket.dev): commercial and closed; does capability analysis and release comparison, so the idea here is not new.
- [aegis-scan](https://github.com/z8run/aegis): open-source Rust npm scanner that also has a version `--compare` and a tarball-vs-GitHub check; npm only, young project, no published benchmark that I found. Overlaps most with this tool.
- [OpenSSF package-analysis](https://github.com/ossf/package-analysis): runs packages dynamically in a sandbox, which sees runtime behaviour static analysis cannot, at much higher cost.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
