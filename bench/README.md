# bench

Recall / false-alarm benchmark for pkgdiff. Python 3 stdlib only.

- Positives: DataDog `malicious-software-packages-dataset`, `samples/npm/compromised_lib` (hijacked legit packages), each diffed against the latest clean stable predecessor.
- Negatives: the last `--bumps` stable version pairs of the first `--top` packages from `npm-high-impact`.
- Data lives outside the repo in `~/pkgdiff-samples/npm/{malicious,clean}`. Zips stay encrypted; pkgdiff decrypts and parses in memory. Nothing is extracted or run.

```
cargo build --release
python3 bench/bench.py --dry-run
python3 bench/bench.py [--limit-pos 150] [--top 200] [--bumps 2] [--workers 4]
```

Output: `bench/results/<timestamp>.jsonl` (gitignored) and `bench/results/latest.md` (committed). Set `GITHUB_TOKEN` to avoid API rate limits.

## Protocol

- **Headline metric**: an *alert* is a finding with `"alert": true` in pkgdiff's JSON (`is_alert` in lib.rs: not a plain new dependency, not a non-secret env read, not under a test/docs/example/benchmark path unless it is a package.json/setup.py install script). `alert-recall` and `alert-false-alarm` are the first rows of every summary; the older any-finding rows follow.
- **Pairing**: each new version is paired with the highest stable *semver-lower* version (never by publish time, so backports are not downgrades); negatives are the K most recent stable versions by time. `--name` tells pkgdiff the parent package so a young dependency from the same scope or a shared maintainer is not flagged.
- **Young-dependency lookups** hit the registry from inside `pkgdiff`; `--at` is the release time (positives: registry time of the malicious version, else the zip date at T00:00Z; negatives: registry time of the new version). Failed or 404 lookups never escalate (deleted malicious packages would leak future knowledge). Dep creation times are cached in `~/pkgdiff-samples/cache` (`PKGDIFF_CACHE`).
- **TUNING set** (rules may be tuned on it): seen positives listed in `tuning_pairs.jsonl` (dev: seed 0; held-out: seed 1) plus negatives from top 0-500.
  - `python3 bench/bench.py --out bench/results/dev.md`
  - `python3 bench/bench.py --seed 1 --exclude <dev jsonl> --top-offset 200 --top 300 --out bench/results/heldout.md`
- **FINAL TEST set** (never tuned on, run once at the end of the project): `python3 bench/bench.py --final` = all remaining compromised_lib positives not in `tuning_pairs.jsonl`, plus negatives from top-offset 500, top 500, 2 bumps. Writes `bench/results/final.md`.

## Provenance-drop metadata signal (npm)

`pkgdiff` is also given `--old-ver`, `--new-ver` and (positives only) `--new-meta <zip>`: it compares the npm version documents of OLD and NEW (`dist.attestations` and `gitHead` dropped, or `gitHead` unchanged). OLD's document comes from the registry (cached); NEW's from the dataset zip's `package_info-*.json`, read in memory, because malicious versions are often deleted from the registry. Version documents are immutable, so nothing here uses post-release knowledge. `ProvenanceDrop` is informational (not an alert): as an alert it added 0.8 (dev) to 1.9 (heldout) points of false-alarm for 4 extra recalled positives. Its trigger rates are in the per-kind table of each result.

`--ephemeral` deletes each downloaded clean tarball right after its diff (low disk). Large tuning-negative runs (negatives only, 95% Wilson interval in the summary): `bench.py --limit-pos 0 --top 500 --bumps 3 --ephemeral --out bench/results/npm_neg_large.md` and `bench.py --eco pypi --limit-pos 0 --top 200 --bumps 4 --ephemeral --out bench/results/pypi_neg_large.md`. In an sdist only installed `.py` files (importable packages, top-level modules, setup.py, build-backend dirs) can alert; `alerts()` is the diff-level judge: ProvenanceDrop alerts when the diff has any other finding; on PyPI a bare network-module import (not in `__init__.py`) or non-literal `import_module`/`__import__` alerts only when the diff also has a literal host, secret env read, process exec or non-literal eval/exec/compile; `setup.py` cmdclass keys that only build (`build_ext`, `sdist`, ...) are informational. Findings in sdist files that are not installed carry a ` (unshipped)` detail suffix and never alert. v6 results (old test/tooling-only capabilities no longer hide the same capability newly added to shipped code); `*_v5.md` are the previous run. v7 (red-team fixes): `*_v6.md` are the previous run, see `redteam.md`.

## Resumable runs, `--estimate`, and the one-time FINAL run (small disk)

- Every pair is appended to `bench/results/<stamp>.jsonl` as it finishes; the summary is computed from that jsonl. An interrupted run continues with `bench.py <same args> --resume bench/results/<stamp>.jsonl` (pairs already recorded without error are skipped; failed ones are retried and the last record wins).
- `--estimate` plans the pairs and prints pair counts and approximate download bytes (PyPI file size; npm `dist.unpackedSize`, an overestimate of the tarball) without downloading. `--final --dry-run --estimate` previews the FINAL run.
- `--ephemeral` deletes each clean tarball right after its diff; with `--final` it also deletes the positive zip.

### FREEZE procedure (before the one FINAL run)

1. Metrics, declared in advance (nothing else is the headline): **micro recall** (alert-recall over all FINAL positives); **campaign-macro recall** (positives grouped by the `audit.py` campaign key = zip month + normalised install-script finding, each campaign weighted equally); **recall on the no-install-hook slice** (positives without an `install_script` finding); **false alarm with a Wilson 95% interval**, for npm and for PyPI negatives separately.
2. Stop changing rules. `cargo test` green, tuning gates run, results committed.
3. `git tag final-freeze-1 && git rev-parse HEAD` and write the hash into the final report.
4. `cargo build --release` once; copy it: `cp target/release/pkgdiff ~/pkgdiff-samples/pkgdiff-final`.
5. Run each ecosystem once, ephemeral and resumable, with the frozen binary (resume with `--resume` after any interruption; never rerun from scratch to "fix" a result):
   `PKGDIFF_BIN=~/pkgdiff-samples/pkgdiff-final python3 bench/bench.py --final --ephemeral` and the same with `--eco pypi`.
6. Compute the declared metrics from the two jsonl files (`audit.py` campaign key for the macro and no-hook slices). Report whatever comes out; do not retune on FINAL.
