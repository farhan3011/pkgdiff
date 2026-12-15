# pkgdiff benchmark (pypi)

Generated 2026-12-15 17:50.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | n/a |
| **alert-false-alarm** (negatives with an `alert` finding) | 7/779 (0.9%) |
| alert-false-alarm, 95% Wilson interval | [0.44%, 1.84%] |
| recall (positives with >=1 finding) | n/a |
| false-alarm rate (negatives with >=1 finding) | 98/779 (12.6%) |
| recall, ignoring EnvAccess-only | n/a |
| false-alarm, ignoring EnvAccess-only | 59/779 (7.6%) |
| recall, ignoring NewDependency-only | n/a |
| false-alarm, ignoring NewDependency-only | 87/779 (11.2%) |
| median / p95 ms per diff | 29 / 544 |

Pairs run: 0 positive, 779 negative. Errors (excluded): {'neg': 10}.
Skipped positives: none.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | n/a | 15/779 (1.9%) |
| env_access | n/a | 58/779 (7.4%) |
| install_script | n/a | 1/779 (0.1%) |
| network | n/a | 21/779 (2.7%) |
| new_dependency | n/a | 17/779 (2.2%) |
| process_exec | n/a | 14/779 (1.8%) |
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
- 1x `env_access` CHARSET_NORMALIZER_CYTHON_ABI3 (setup.py)
- 1x `env_access` CHARSET_NORMALIZER_USE_CYTHON (_build_hook/backend.py)

## Missed positives (0)

