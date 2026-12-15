# pkgdiff benchmark (npm)

Generated 2026-12-15 16:17.

| metric | value |
|---|---|
| **alert-recall** (positives with a non-NewDependency finding outside tests/) | 133/136 (97.8%) |
| **alert-false-alarm** (negatives with a non-NewDependency finding outside tests/) | 22/584 (3.8%) |
| recall (positives with >=1 finding) | 136/136 (100.0%) |
| false-alarm rate (negatives with >=1 finding) | 43/584 (7.4%) |
| recall, ignoring EnvAccess-only | 136/136 (100.0%) |
| false-alarm, ignoring EnvAccess-only | 39/584 (6.7%) |
| recall, ignoring NewDependency-only | 133/136 (97.8%) |
| false-alarm, ignoring NewDependency-only | 22/584 (3.8%) |
| median / p95 ms per diff | 12 / 189 |

Pairs run: 136 positive, 584 negative. Errors (excluded): none.
Skipped positives: {'package not on registry': 6, 'no clean predecessor': 8}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 78/136 (57.4%) | 3/584 (0.5%) |
| env_access | 110/136 (80.9%) | 4/584 (0.7%) |
| install_script | 108/136 (79.4%) | 0/584 (0.0%) |
| network | 110/136 (80.9%) | 1/584 (0.2%) |
| new_dependency | 34/136 (25.0%) | 32/584 (5.5%) |
| obfuscation | 3/136 (2.2%) | 2/584 (0.3%) |
| process_exec | 73/136 (53.7%) | 1/584 (0.2%) |
| young_dependency | 10/136 (7.4%) | 11/584 (1.9%) |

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
- 2x `young_dependency` es-define-property (package.json)
- 2x `new_dependency` es-define-property (package.json)
- 2x `new_dependency` @humanfs/types (package.json)
- 2x `new_dependency` @radix-ui/utils (package.json)
- 1x `dynamic_code` Function (index.js)
- 1x `new_dependency` hookified (package.json)
- 1x `new_dependency` unpipe (package.json)
- 1x `new_dependency` unicorn-magic (package.json)

## Missed positives (0)

