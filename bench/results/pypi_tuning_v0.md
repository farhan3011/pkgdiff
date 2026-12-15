# pkgdiff benchmark (pypi)

Generated 2026-12-15 16:08.

| metric | value |
|---|---|
| **alert-recall** (positives with a non-NewDependency finding) | 15/28 (53.6%) |
| **alert-false-alarm** (negatives with a non-NewDependency finding) | 38/396 (9.6%) |
| recall (positives with >=1 finding) | 18/28 (64.3%) |
| false-alarm rate (negatives with >=1 finding) | 55/396 (13.9%) |
| recall, ignoring EnvAccess-only | 16/28 (57.1%) |
| false-alarm, ignoring EnvAccess-only | 40/396 (10.1%) |
| recall, ignoring NewDependency-only | 15/28 (53.6%) |
| false-alarm, ignoring NewDependency-only | 38/396 (9.6%) |
| median / p95 ms per diff | 34 / 1192 |

Pairs run: 28 positive, 396 negative. Errors (excluded): none.
Skipped positives: {'package not on registry': 1}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 4/28 (14.3%) | 8/396 (2.0%) |
| env_access | 6/28 (21.4%) | 24/396 (6.1%) |
| install_script | 5/28 (17.9%) | 0/396 (0.0%) |
| network | 4/28 (14.3%) | 5/396 (1.3%) |
| new_dependency | 3/28 (10.7%) | 27/396 (6.8%) |
| obfuscation | 1/28 (3.6%) | 0/396 (0.0%) |
| process_exec | 3/28 (10.7%) | 6/396 (1.5%) |
| unparseable | 0/28 (0.0%) | 1/396 (0.3%) |
| young_dependency | 0/28 (0.0%) | 2/396 (0.5%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|
| 2024-12 | 4 | 1/4 (25.0%) |
| 2025-07 | 2 | 0/2 (0.0%) |
| 2026-03 | 4 | 3/4 (75.0%) |
| 2026-04 | 6 | 4/6 (66.7%) |
| 2026-05 | 5 | 5/5 (100.0%) |
| 2026-06 | 6 | 4/6 (66.7%) |
| 2026-09 | 1 | 1/1 (100.0%) |

## Top 10 benign findings (number of negative pairs)

- 3x `new_dependency` numpy (PKG-INFO)
- 3x `new_dependency` pytest-xdist (PKG-INFO)
- 3x `new_dependency` pytest (PKG-INFO)
- 3x `new_dependency` matplotlib (PKG-INFO)
- 2x `new_dependency` coverage (PKG-INFO)
- 2x `new_dependency` pexpect (PKG-INFO)
- 2x `dynamic_code` import_module(dynamic) (tests/logs/test_deprecated_logs_module.py)
- 2x `new_dependency` pandas (PKG-INFO)
- 2x `new_dependency` psutil (PKG-INFO)
- 2x `new_dependency` pre-commit (PKG-INFO)

## Missed positives (10)

- mflux-streamlit@0.0.3
- ultralytics@8.3.45
- mflux-streamlit@0.0.4
- lightning@2.6.3
- num2words@0.5.15
- ultralytics@8.3.42
- lightning@2.6.2
- ultralytics@8.3.41
- num2words@0.5.16
- litellm@1.82.8
