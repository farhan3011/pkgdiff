# pkgdiff benchmark (pypi)

Generated 2026-12-15 23:31.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | n/a |
| **alert-false-alarm** (negatives with an `alert` finding) | 7/778 (0.9%) |
| alert-false-alarm, 95% Wilson interval | [0.44%, 1.85%] |
| recall (positives with >=1 finding) | n/a |
| false-alarm rate (negatives with >=1 finding) | 109/778 (14.0%) |
| recall, ignoring EnvAccess-only | n/a |
| false-alarm, ignoring EnvAccess-only | 73/778 (9.4%) |
| recall, ignoring NewDependency-only | n/a |
| false-alarm, ignoring NewDependency-only | 98/778 (12.6%) |
| median / p95 ms per diff | 34 / 600 |

Pairs run: 0 positive, 778 negative. Errors (excluded): {'neg': 11}.
Skipped positives: none.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | n/a | 22/778 (2.8%) |
| entry_point | n/a | 9/778 (1.2%) |
| env_access | n/a | 58/778 (7.5%) |
| install_script | n/a | 1/778 (0.1%) |
| network | n/a | 22/778 (2.8%) |
| new_dependency | n/a | 17/778 (2.2%) |
| process_exec | n/a | 14/778 (1.8%) |
| unparseable | n/a | 4/778 (0.5%) |
| young_dependency | n/a | 1/778 (0.1%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|

## Top 10 benign findings (number of negative pairs)

- 3x `new_dependency` typing-extensions (PKG-INFO)
- 2x `new_dependency` markupsafe (PKG-INFO)
- 2x `network` host:example.com (tests/test_compliance_fixes.py)
- 2x `dynamic_code` import_module(dynamic) (tests/test_deprecated_log_module.py)
- 2x `new_dependency` pluggy (PKG-INFO)
- 1x `network` urllib (src/packaging/direct_url.py)
- 1x `dynamic_code` pickle (tests/test_idna_errors.py)
- 1x `env_access` PYTHON_GIL (tests/test_idna_concurrency.py)
- 1x `env_access` HYPOTHESIS_PROFILE (tests/test_idna_properties.py)
- 1x `env_access` CHARSET_NORMALIZER_CYTHON_ABI3 (setup.py)

## Missed positives (0)

