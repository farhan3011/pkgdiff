# pkgdiff benchmark

Generated 2026-12-14 14:30.

| metric | value |
|---|---|
| recall (positives with >=1 finding) | 136/136 (100.0%) |
| false-alarm rate (negatives with >=1 finding) | 41/584 (7.0%) |
| recall, ignoring EnvAccess-only | 136/136 (100.0%) |
| false-alarm, ignoring EnvAccess-only | 38/584 (6.5%) |
| recall, ignoring NewDependency-only | 123/136 (90.4%) |
| false-alarm, ignoring NewDependency-only | 10/584 (1.7%) |
| median / p95 ms per diff | 7 / 170 |

Pairs run: 136 positive, 584 negative. Errors (excluded): none.
Skipped positives: {'package not on registry': 6, 'no clean predecessor': 8}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 78/136 (57.4%) | 3/584 (0.5%) |
| env_access | 110/136 (80.9%) | 3/584 (0.5%) |
| install_script | 108/136 (79.4%) | 0/584 (0.0%) |
| network | 110/136 (80.9%) | 1/584 (0.2%) |
| new_dependency | 34/136 (25.0%) | 31/584 (5.3%) |
| obfuscation | 3/136 (2.2%) | 2/584 (0.3%) |
| process_exec | 73/136 (53.7%) | 1/584 (0.2%) |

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

- 2x `new_dependency` mime-types (package.json)
- 2x `new_dependency` es-errors (package.json)
- 2x `new_dependency` es-define-property (package.json)
- 2x `new_dependency` @humanfs/types (package.json)
- 2x `new_dependency` @radix-ui/utils (package.json)
- 1x `dynamic_code` Function (index.js)
- 1x `new_dependency` hookified (package.json)
- 1x `new_dependency` unpipe (package.json)
- 1x `new_dependency` unicorn-magic (package.json)
- 1x `new_dependency` mime (package.json)

## Missed positives (0)

