# pkgdiff benchmark (npm)

Generated 2026-12-15 17:41.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | 142/143 (99.3%) |
| **alert-false-alarm** (negatives with an `alert` finding) | 1/395 (0.3%) |
| alert-false-alarm, 95% Wilson interval | [0.04%, 1.42%] |
| recall (positives with >=1 finding) | 143/143 (100.0%) |
| false-alarm rate (negatives with >=1 finding) | 21/395 (5.3%) |
| recall, ignoring EnvAccess-only | 143/143 (100.0%) |
| false-alarm, ignoring EnvAccess-only | 19/395 (4.8%) |
| recall, ignoring NewDependency-only | 143/143 (100.0%) |
| false-alarm, ignoring NewDependency-only | 7/395 (1.8%) |
| median / p95 ms per diff | 9 / 199 |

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
| obfuscation | 6/143 (4.2%) | 1/395 (0.3%) |
| process_exec | 67/143 (46.9%) | 0/395 (0.0%) |
| provenance_drop | 102/143 (71.3%) | 3/395 (0.8%) |
| young_dependency | 8/143 (5.6%) | 0/395 (0.0%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|
| 2025-04 | 2 | 2/2 (100.0%) |
| 2025-06 | 2 | 2/2 (100.0%) |
| 2025-07 | 3 | 3/3 (100.0%) |
| 2025-08 | 1 | 1/1 (100.0%) |
| 2025-09 | 46 | 46/46 (100.0%) |
| 2025-11 | 45 | 45/45 (100.0%) |
| 2026-03 | 8 | 8/8 (100.0%) |
| 2026-04 | 4 | 4/4 (100.0%) |
| 2026-05 | 19 | 19/19 (100.0%) |
| 2026-06 | 12 | 12/12 (100.0%) |
| 2026-10 | 1 | 1/1 (100.0%) |

## Top 10 benign findings (number of negative pairs)

- 3x `provenance_drop` gitHead dropped (package.json)
- 1x `obfuscation` dist/generated/decode-data-html.js (dist/generated/decode-data-html.js)
- 1x `new_dependency` @typescript/typescript-linux-arm64 (package.json)
- 1x `new_dependency` @typescript/typescript-linux-loong64 (package.json)
- 1x `new_dependency` @typescript/typescript-win32-x64 (package.json)
- 1x `new_dependency` @typescript/typescript-openbsd-arm64 (package.json)
- 1x `new_dependency` @typescript/typescript-linux-ppc64 (package.json)
- 1x `env_access` XDG_RUNTIME_DIR (vendor/vscode-jsonrpc/lib/node/main.js)
- 1x `new_dependency` @typescript/typescript-linux-riscv64 (package.json)
- 1x `new_dependency` @typescript/typescript-linux-arm (package.json)

## Missed positives (0)

