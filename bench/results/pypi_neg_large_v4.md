# pkgdiff benchmark (pypi)

Generated 2026-12-15 17:17.

| metric | value |
|---|---|
| **alert-recall** (positives with an `alert` finding) | n/a |
| **alert-false-alarm** (negatives with an `alert` finding) | 14/779 (1.8%) |
| alert-false-alarm, 95% Wilson interval | [1.07%, 2.99%] |
| recall (positives with >=1 finding) | n/a |
| false-alarm rate (negatives with >=1 finding) | 95/779 (12.2%) |
| recall, ignoring EnvAccess-only | n/a |
| false-alarm, ignoring EnvAccess-only | 56/779 (7.2%) |
| recall, ignoring NewDependency-only | n/a |
| false-alarm, ignoring NewDependency-only | 84/779 (10.8%) |
| median / p95 ms per diff | 34 / 741 |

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
- 2x `dynamic_code` import_module(dynamic) (tests/logs/test_deprecated_logs_module.py)
- 2x `new_dependency` markupsafe (PKG-INFO)
- 2x `env_access` OAUTHLIB_INSECURE_TRANSPORT (tests/examples/test_native_spa_pkce_auth0.py)
- 2x `env_access` AUTH0_PASSWORD (tests/examples/base.py)
- 2x `env_access` AUTH0_USERNAME (tests/examples/base.py)
- 2x `network` host:example.com (tests/test_compliance_fixes.py)
- 2x `process_exec` subprocess (tests/examples/base.py)
- 2x `env_access` AUTH0_DOMAIN (tests/examples/test_native_spa_pkce_auth0.py)
- 2x `env_access` AUTH0_PKCE_CLIENT_ID (tests/examples/test_native_spa_pkce_auth0.py)

## Missed positives (0)

