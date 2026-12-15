# pkgdiff benchmark (npm)

Generated 2026-12-15 16:33.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | 142/143 (99.3%) |
| **alert-false-alarm** (negatives with an `alert` finding) | 2/395 (0.5%) |
| recall (positives with >=1 finding) | 142/143 (99.3%) |
| false-alarm rate (negatives with >=1 finding) | 17/395 (4.3%) |
| recall, ignoring EnvAccess-only | 142/143 (99.3%) |
| false-alarm, ignoring EnvAccess-only | 15/395 (3.8%) |
| recall, ignoring NewDependency-only | 142/143 (99.3%) |
| false-alarm, ignoring NewDependency-only | 3/395 (0.8%) |
| median / p95 ms per diff | 6 / 352 |

Pairs run: 143 positive, 395 negative. Errors (excluded): none.
Skipped positives: {'no clean predecessor': 5, 'package not on registry': 2}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 96/143 (67.1%) | 0/395 (0.0%) |
| env_access | 123/143 (86.0%) | 3/395 (0.8%) |
| install_script | 120/143 (83.9%) | 0/395 (0.0%) |
| network | 122/143 (85.3%) | 0/395 (0.0%) |
| new_dependency | 17/143 (11.9%) | 15/395 (3.8%) |
| obfuscation | 6/143 (4.2%) | 0/395 (0.0%) |
| process_exec | 67/143 (46.9%) | 0/395 (0.0%) |
| young_dependency | 8/143 (5.6%) | 1/395 (0.3%) |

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

- 1x `young_dependency` @typescript/typescript-linux-loong64 (package.json)
- 1x `young_dependency` @typescript/typescript-openbsd-x64 (package.json)
- 1x `new_dependency` @typescript/typescript-openbsd-x64 (package.json)
- 1x `young_dependency` @typescript/typescript-openbsd-arm64 (package.json)
- 1x `young_dependency` @typescript/typescript-linux-ppc64 (package.json)
- 1x `young_dependency` @typescript/typescript-linux-riscv64 (package.json)
- 1x `new_dependency` @typescript/typescript-linux-riscv64 (package.json)
- 1x `young_dependency` @typescript/typescript-linux-arm64 (package.json)
- 1x `new_dependency` @typescript/typescript-linux-arm64 (package.json)
- 1x `new_dependency` @typescript/typescript-linux-mips64el (package.json)

## Missed positives (1)

- @duckdb/duckdb-wasm@1.29.2
