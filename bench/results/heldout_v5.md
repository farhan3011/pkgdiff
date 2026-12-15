# pkgdiff benchmark (npm)

Generated 2026-12-15 17:24.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | 136/136 (100.0%) |
| **alert-false-alarm** (negatives with an `alert` finding) | 5/583 (0.9%) |
| alert-false-alarm, 95% Wilson interval | [0.37%, 1.99%] |
| recall (positives with >=1 finding) | 136/136 (100.0%) |
| false-alarm rate (negatives with >=1 finding) | 48/583 (8.2%) |
| recall, ignoring EnvAccess-only | 136/136 (100.0%) |
| false-alarm, ignoring EnvAccess-only | 43/583 (7.4%) |
| recall, ignoring NewDependency-only | 136/136 (100.0%) |
| false-alarm, ignoring NewDependency-only | 22/583 (3.8%) |
| median / p95 ms per diff | 13 / 203 |

Pairs run: 136 positive, 583 negative. Errors (excluded): none.
Skipped positives: {'package not on registry': 6, 'no clean predecessor': 8}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 78/136 (57.4%) | 3/583 (0.5%) |
| env_access | 109/136 (80.1%) | 5/583 (0.9%) |
| install_script | 107/136 (78.7%) | 0/583 (0.0%) |
| network | 109/136 (80.1%) | 1/583 (0.2%) |
| new_dependency | 34/136 (25.0%) | 27/583 (4.6%) |
| obfuscation | 4/136 (2.9%) | 1/583 (0.2%) |
| process_exec | 72/136 (52.9%) | 0/583 (0.0%) |
| provenance_drop | 100/136 (73.5%) | 11/583 (1.9%) |
| young_dependency | 10/136 (7.4%) | 1/583 (0.2%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|
| 2024-12 | 1 | 1/1 (100.0%) |
| 2025-06 | 1 | 1/1 (100.0%) |
| 2025-07 | 3 | 3/3 (100.0%) |
| 2025-09 | 32 | 32/32 (100.0%) |
| 2025-11 | 40 | 40/40 (100.0%) |
| 2026-03 | 10 | 10/10 (100.0%) |
| 2026-04 | 3 | 3/3 (100.0%) |
| 2026-05 | 30 | 30/30 (100.0%) |
| 2026-06 | 16 | 16/16 (100.0%) |

## Top 10 benign findings (number of negative pairs)

- 5x `provenance_drop` gitHead unchanged (package.json)
- 4x `provenance_drop` attestation dropped (package.json)
- 2x `new_dependency` es-errors (package.json)
- 2x `provenance_drop` gitHead dropped (package.json)
- 2x `new_dependency` es-define-property (package.json)
- 2x `new_dependency` @humanfs/types (package.json)
- 2x `new_dependency` @radix-ui/utils (package.json)
- 1x `dynamic_code` Function (index.js)
- 1x `new_dependency` hookified (package.json)
- 1x `new_dependency` unicorn-magic (package.json)

## Missed positives (0)

