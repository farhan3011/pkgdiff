# Baselines: guarddog vs pkgdiff (npm, FINAL sample)

Random sample (seed 0) of the FINAL npm pairs: 150 positives, 300 negatives. Scanned: 150 positives, 300 negatives. Skipped: 0 ({}).

| tool | recall | false-alarm rate (Wilson 95%) | median scan time / pair |
|---|---|---|---|
| pkgdiff | 150/150 (100.0%) [97.50%, 100.00%] | 4/300 (1.3%) [0.52%, 3.38%] | 723 ms (incl. downloads) |
| guarddog (any rule hit, new only) | 147/150 (98.0%) [94.29%, 99.32%] | 98/300 (32.7%) [27.61%, 38.16%] | 240 ms |
| guarddog (threat-* rules only, new only) | 135/150 (90.0%) [84.16%, 93.85%] | 9/300 (3.0%) [1.59%, 5.60%] | 240 ms |
| guarddog-diff (rules hit in new, not in old) | 124/150 (82.7%) [75.81%, 87.89%] | 7/300 (2.3%) [1.13%, 4.74%] | 459 ms |
| guarddog-diff (threat-* only) | 122/150 (81.3%) [74.34%, 86.76%] | 0/300 (0.0%) [0.00%, 1.26%] | 459 ms |

- Times exclude downloads. guarddog-diff time is the scan of new plus the scan of old (two scans). pkgdiff's alert and time are reused from `20261216-000714.jsonl`, not rerun.
- guarddog 2.x was run with `--no-sandbox` on local dirs, no metadata rules (they need registry metadata), default rule set. Its `capability-*` rules are informational by design, so the any-rule row over-flags by construction; the threat-only rows are the fairer reading.
- aegis-scan v0.3.0: not run. It can only fetch and check packages from the npm registry (`aegis check name@ver`); it has no local-directory mode (`scan` reads a package.json and fetches its dependencies), and most malicious versions are deleted from the registry.

## What each misses or over-flags

- pkgdiff: caught every sampled attack (5 of 1073 missed on the full FINAL set); its false alarms are real but benign new capabilities (child_process, net, worker_threads) in clean bumps. Caveat: its rules were frozen against this dataset's attack style, guarddog's were not.
- guarddog (single version): has no notion of what changed, so with all rules about a third of clean bumps alert (capability-* rules); threat-only cuts that to about 3% but misses about 10% of attacks.
- guarddog-diff: near-zero false alarms, but misses about 17% of attacks, mostly ones that reuse a rule already firing in the old version; rules are single-version heuristics, not a capability diff.
