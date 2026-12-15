# pkgdiff benchmark (pypi)

Generated 2026-12-15 17:07.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | 22/28 (78.6%) |
| **alert-false-alarm** (negatives with an `alert` finding) | 6/396 (1.5%) |
| alert-false-alarm, 95% Wilson interval | [0.70%, 3.27%] |
| recall (positives with >=1 finding) | 25/28 (89.3%) |
| false-alarm rate (negatives with >=1 finding) | 40/396 (10.1%) |
| recall, ignoring EnvAccess-only | 23/28 (82.1%) |
| false-alarm, ignoring EnvAccess-only | 24/396 (6.1%) |
| recall, ignoring NewDependency-only | 23/28 (82.1%) |
| false-alarm, ignoring NewDependency-only | 37/396 (9.3%) |
| median / p95 ms per diff | 35 / 866 |

Pairs run: 28 positive, 396 negative. Errors (excluded): none.
Skipped positives: {'package not on registry': 1}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 8/28 (28.6%) | 10/396 (2.5%) |
| env_access | 9/28 (32.1%) | 23/396 (5.8%) |
| install_script | 8/28 (28.6%) | 0/396 (0.0%) |
| network | 6/28 (21.4%) | 6/396 (1.5%) |
| new_dependency | 2/28 (7.1%) | 7/396 (1.8%) |
| obfuscation | 3/28 (10.7%) | 0/396 (0.0%) |
| process_exec | 8/28 (28.6%) | 7/396 (1.8%) |
| unparseable | 2/28 (7.1%) | 1/396 (0.3%) |
| young_dependency | 0/28 (0.0%) | 1/396 (0.3%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|
| 2024-12 | 4 | 1/4 (25.0%) |
| 2025-07 | 2 | 2/2 (100.0%) |
| 2026-03 | 4 | 4/4 (100.0%) |
| 2026-04 | 6 | 6/6 (100.0%) |
| 2026-05 | 5 | 5/5 (100.0%) |
| 2026-06 | 6 | 6/6 (100.0%) |
| 2026-09 | 1 | 1/1 (100.0%) |

## Top 10 benign findings (number of negative pairs)

- 2x `dynamic_code` import_module(dynamic) (tests/logs/test_deprecated_logs_module.py)
- 2x `dynamic_code` import_module(dynamic) (tests/test_deprecated_log_module.py)
- 1x `env_access` CHARSET_NORMALIZER_USE_PGO (setup.py)
- 1x `process_exec` subprocess (_build_hook/pgo.py)
- 1x `env_access` ARCHFLAGS (_build_hook/pgo.py)
- 1x `env_access` * (downstream/run_downstream.py)
- 1x `dynamic_code` compile (tests/test_tzfile.py)
- 1x `new_dependency` tzdata (PKG-INFO)
- 1x `network` requests (tests/resources/update_tzif.py)
- 1x `env_access` PYTHONTZPATH (src/dateutil/tz/_tzpath.py)

## Missed positives (3)

- ultralytics@8.3.45
- ultralytics@8.3.42
- ultralytics@8.3.41
