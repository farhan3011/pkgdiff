# pkgdiff benchmark (npm)

Generated 2026-12-15 16:16.

| metric | value |
|---|---|
| **alert-recall** (positives with a non-NewDependency finding outside tests/) | 142/143 (99.3%) |
| **alert-false-alarm** (negatives with a non-NewDependency finding outside tests/) | 22/395 (5.6%) |
| recall (positives with >=1 finding) | 142/143 (99.3%) |
| false-alarm rate (negatives with >=1 finding) | 41/395 (10.4%) |
| recall, ignoring EnvAccess-only | 142/143 (99.3%) |
| false-alarm, ignoring EnvAccess-only | 38/395 (9.6%) |
| recall, ignoring NewDependency-only | 142/143 (99.3%) |
| false-alarm, ignoring NewDependency-only | 22/395 (5.6%) |
| median / p95 ms per diff | 9 / 192 |

Pairs run: 143 positive, 395 negative. Errors (excluded): none.
Skipped positives: {'no clean predecessor': 5, 'package not on registry': 2}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 95/143 (66.4%) | 4/395 (1.0%) |
| env_access | 123/143 (86.0%) | 8/395 (2.0%) |
| install_script | 120/143 (83.9%) | 0/395 (0.0%) |
| network | 122/143 (85.3%) | 2/395 (0.5%) |
| new_dependency | 19/143 (13.3%) | 30/395 (7.6%) |
| obfuscation | 6/143 (4.2%) | 5/395 (1.3%) |
| process_exec | 67/143 (46.9%) | 0/395 (0.0%) |
| young_dependency | 8/143 (5.6%) | 7/395 (1.8%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|
| 2025-04 | 2 | 2/2 (100.0%) |
| 2025-06 | 2 | 2/2 (100.0%) |
| 2025-07 | 3 | 3/3 (100.0%) |
| 2025-08 | 1 | 1/1 (100.0%) |
| 2025-09 | 46 | 45/46 (97.8%) |
| 2025-11 | 45 | 45/45 (100.0%) |
| 2026-03 | 8 | 8/8 (100.0%) |
| 2026-04 | 4 | 4/4 (100.0%) |
| 2026-05 | 19 | 19/19 (100.0%) |
| 2026-06 | 12 | 12/12 (100.0%) |
| 2026-10 | 1 | 1/1 (100.0%) |

## Top 10 benign findings (number of negative pairs)

- 3x `obfuscation` lib/index.js (lib/index.js)
- 2x `new_dependency` debug (package.json)
- 2x `new_dependency` obug (package.json)
- 2x `new_dependency` verkit (package.json)
- 2x `new_dependency` semver (package.json)
- 1x `new_dependency` fast-uri (package.json)
- 1x `new_dependency` require-from-string (package.json)
- 1x `new_dependency` minipass (package.json)
- 1x `new_dependency` @typescript/typescript-aix-ppc64 (package.json)
- 1x `young_dependency` @typescript/typescript-netbsd-x64 (package.json)

## Missed positives (1)

- @duckdb/duckdb-wasm@1.29.2
