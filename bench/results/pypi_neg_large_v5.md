# pkgdiff benchmark (pypi)

Generated 2026-12-15 17:32.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | n/a |
| **alert-false-alarm** (negatives with an `alert` finding) | 5/779 (0.6%) |
| alert-false-alarm, 95% Wilson interval | [0.27%, 1.49%] |
| recall (positives with >=1 finding) | n/a |
| false-alarm rate (negatives with >=1 finding) | 95/779 (12.2%) |
| recall, ignoring EnvAccess-only | n/a |
| false-alarm, ignoring EnvAccess-only | 56/779 (7.2%) |
| recall, ignoring NewDependency-only | n/a |
| false-alarm, ignoring NewDependency-only | 84/779 (10.8%) |
| median / p95 ms per diff | 32 / 553 |

Pairs run: 0 positive, 779 negative. Errors (excluded): {'neg': 10}.
Skipped positives: none.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | n/a | 15/779 (1.9%) |
| env_access | n/a | 58/779 (7.4%) |
| install_script | n/a | 1/779 (0.1%) |
| network | n/a | 19/779 (2.4%) |
| new_dependency | n/a | 17/779 (2.2%) |
| process_exec | n/a | 12/779 (1.5%) |
| unparseable | n/a | 4/779 (0.5%) |
| young_dependency | n/a | 1/779 (0.1%) |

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
- 1x `env_access` PYTHON_GIL (tests/test_idna_concurrency.py)
- 1x `env_access` HYPOTHESIS_PROFILE (tests/test_idna_properties.py)
- 1x `env_access` CHARSET_NORMALIZER_USE_CYTHON (_build_hook/backend.py)
- 1x `env_access` CHARSET_NORMALIZER_CYTHON_ABI3 (setup.py)

## Missed positives (0)

