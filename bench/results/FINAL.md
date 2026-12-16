# FINAL held-out benchmark (run once, 2026-12-16)

- **Frozen code:** tag `final-freeze-1`, commit `e10ff19c9f2f5c5e70959cdb19a89d3a3f6f4272`. One release build of that commit was used for every pair.
- **Data:** none of it was used during development.
  - npm positives: every DataDog `compromised_lib` release not in the tuning sets, paired with its clean semver predecessor from the registry.
  - npm negatives: npm-high-impact packages ranked 500–1000, last 2 stable bumps each.
  - PyPI negatives: top-PyPI packages ranked 200–700.
  - No PyPI positives are left (all 28 were used in tuning).
- **Metrics:** declared in advance in `bench/README.md`. Nothing was retuned after this run.
- **Raw records:** `20261216-000714.jsonl` (npm) and `20261216-002540.jsonl` (PyPI). Summaries: `final_npm.md`, `final_pypi.md`.

## npm

| metric | value |
|---|---|
| **recall** (attacks with an alert) | **1068/1073 (99.5%)** |
| campaign-macro recall (36 campaigns, each weighted equally) | 95.4% |
| recall on attacks with **no install hook** | 246/251 (98.0%) |
| **false alarms** on clean updates | **10/980 (1.0%)**, Wilson 95% [0.56%, 1.87%] |

- **Skipped positives:** 64 had no clean predecessor and 32 are no longer on the registry.
- **Missed (5):** `@emilgroup/numbergenerator-sdk-node@1.3.2`, `@emilgroup/task-sdk@1.0.3`, `@emilgroup/setting-sdk@0.2.2`, `@rxap/ngx-bootstrap@19.0.3`, `@rxap/ngx-bootstrap@19.0.4`.
- **Campaign skew:** the two largest campaigns (2025-11 `setup_bun.js`: 323 attacks; 2025-09 `bundle.js`: 278) are 56% of the positives. That's why the macro figure is reported too.
- **False alarms (10):** each is a real new capability or a noisy rule.
  - a `prepare` script that runs bash;
  - `child_process` added by two macOS helper packages;
  - `worker_threads`;
  - `net`;
  - `Function`;
  - `require(dynamic)`;
  - the `setTimeout` callback-name rule (flagged as fragile before the freeze);
  - one corroborated release-fingerprint drop;
  - one obfuscation hit on a major-version rewrite.

## PyPI (negatives only)

| metric | value |
|---|---|
| **false alarms** on clean updates | **21/918 (2.3%)**, Wilson 95% [1.50%, 3.47%] |

- **Errors:** 45 pairs errored (download or parse) and are excluded.
- **Result:** this **misses the under-1% target**. Tuning gave 0.9%, so the PyPI rules over-fit the tuning packages.
- **By kind:** env reads 10 (several with genuinely secret-like names in test-container or cloud SDKs), network 6, dynamic code 6, process exec 4, young dependency 2.
- **Caveat:** PyPI recall (22/28) is a tuning-only number, so treat PyPI support as less validated than npm.

## Timing

Median 633 ms and p95 1.5 s per pair, end to end on an M2 laptop. That includes downloading both versions, the registry metadata lookups, and the diff itself. With the tarballs cached, a diff alone takes milliseconds (about 9 ms median on the tuning sets).
