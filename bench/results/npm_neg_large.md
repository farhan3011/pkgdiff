# pkgdiff benchmark (npm)

Generated 2026-12-15 17:11.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | n/a |
| **alert-false-alarm** (negatives with an `alert` finding) | 7/1451 (0.5%) |
| alert-false-alarm, 95% Wilson interval | [0.23%, 0.99%] |
| recall (positives with >=1 finding) | n/a |
| false-alarm rate (negatives with >=1 finding) | 95/1451 (6.5%) |
| recall, ignoring EnvAccess-only | n/a |
| false-alarm, ignoring EnvAccess-only | 86/1451 (5.9%) |
| recall, ignoring NewDependency-only | n/a |
| false-alarm, ignoring NewDependency-only | 40/1451 (2.8%) |
| median / p95 ms per diff | 13 / 512 |

Pairs run: 0 positive, 1451 negative. Errors (excluded): none.
Skipped positives: none.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | n/a | 3/1451 (0.2%) |
| env_access | n/a | 11/1451 (0.8%) |
| network | n/a | 1/1451 (0.1%) |
| new_dependency | n/a | 58/1451 (4.0%) |
| obfuscation | n/a | 3/1451 (0.2%) |
| provenance_drop | n/a | 21/1451 (1.4%) |
| young_dependency | n/a | 1/1451 (0.1%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|

## Top 10 benign findings (number of negative pairs)

- 10x `provenance_drop` gitHead dropped (package.json)
- 7x `provenance_drop` gitHead unchanged (package.json)
- 4x `new_dependency` es-errors (package.json)
- 4x `provenance_drop` attestation dropped (package.json)
- 3x `new_dependency` @radix-ui/utils (package.json)
- 3x `new_dependency` es-define-property (package.json)
- 2x `new_dependency` unicorn-magic (package.json)
- 2x `new_dependency` proxy-agent-negotiate (package.json)
- 2x `new_dependency` call-bind-apply-helpers (package.json)
- 2x `new_dependency` hasown (package.json)

## Missed positives (0)

