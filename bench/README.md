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
