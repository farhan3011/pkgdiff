# pkgdiff benchmark (pypi)

Generated 2026-12-16 00:52.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | n/a |
| **alert-false-alarm** (negatives with an `alert` finding) | 21/918 (2.3%) |
| alert-false-alarm, 95% Wilson interval | [1.50%, 3.47%] |
| recall (positives with >=1 finding) | n/a |
| false-alarm rate (negatives with >=1 finding) | 135/918 (14.7%) |
| recall, ignoring EnvAccess-only | n/a |
| false-alarm, ignoring EnvAccess-only | 92/918 (10.0%) |
| recall, ignoring NewDependency-only | n/a |
| false-alarm, ignoring NewDependency-only | 118/918 (12.9%) |
| median / p95 ms per diff | 40 / 515 |

Pairs run: 0 positive, 918 negative. Errors (excluded): {'neg': 45}.
Skipped positives: none.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | n/a | 24/918 (2.6%) |
| entry_point | n/a | 8/918 (0.9%) |
| env_access | n/a | 73/918 (8.0%) |
| install_script | n/a | 1/918 (0.1%) |
| network | n/a | 23/918 (2.5%) |
| new_dependency | n/a | 25/918 (2.7%) |
| process_exec | n/a | 18/918 (2.0%) |
| unparseable | n/a | 4/918 (0.4%) |
| young_dependency | n/a | 2/918 (0.2%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|

## Top 10 benign findings (number of negative pairs)

- 4x `new_dependency` typing-extensions (PKG-INFO)
- 2x `env_access` * (setup.py)
- 2x `young_dependency` meteorjson (PKG-INFO)
- 2x `new_dependency` meteorjson (PKG-INFO)
- 2x `new_dependency` packaging (PKG-INFO)
- 1x `env_access` MAKE (setup.py)
- 1x `process_exec` subprocess (tests/no_imports_test.py)
- 1x `env_access` HATCH_BUILD_HOOK_ENABLE_MYPYC (hatch_build_cython.py)
- 1x `process_exec` subprocess (hatch_build_cython.py)
- 1x `env_access` CHARDET_FULL_CORPUS_PARITY (tests/test_statistical.py)

## Missed positives (0)

