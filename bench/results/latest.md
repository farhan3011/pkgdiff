# pkgdiff benchmark

Generated 2026-12-14 14:22.

| metric | value |
|---|---|
| recall (positives with >=1 finding) | 130/143 (90.9%) |
| false-alarm rate (negatives with >=1 finding) | 12/395 (3.0%) |
| recall, ignoring EnvAccess-only | 129/143 (90.2%) |
| false-alarm, ignoring EnvAccess-only | 5/395 (1.3%) |
| median / p95 ms per diff | 9 / 171 |

Pairs run: 143 positive, 395 negative. Errors (excluded): none.
Skipped positives: {'no clean predecessor': 5, 'package not on registry': 2}.

## Per-kind trigger rate

| kind | positives | negatives |
|---|---|---|
| dynamic_code | 95/143 (66.4%) | 4/395 (1.0%) |
| env_access | 123/143 (86.0%) | 8/395 (2.0%) |
| install_script | 120/143 (83.9%) | 0/395 (0.0%) |
| network | 119/143 (83.2%) | 2/395 (0.5%) |
| process_exec | 67/143 (46.9%) | 0/395 (0.0%) |

## Positives by zip month

| month | n | flagged |
|---|---|---|
| 2025-04 | 2 | 0/2 (0.0%) |
| 2025-06 | 2 | 0/2 (0.0%) |
| 2025-07 | 3 | 3/3 (100.0%) |
| 2025-08 | 1 | 1/1 (100.0%) |
| 2025-09 | 46 | 44/46 (95.7%) |
| 2025-11 | 45 | 45/45 (100.0%) |
| 2026-03 | 8 | 8/8 (100.0%) |
| 2026-04 | 4 | 4/4 (100.0%) |
| 2026-05 | 19 | 19/19 (100.0%) |
| 2026-06 | 12 | 5/12 (41.7%) |
| 2026-10 | 1 | 1/1 (100.0%) |

## Top 10 benign findings (number of negative pairs)

- 1x `env_access` XDG_RUNTIME_DIR (vendor/vscode-jsonrpc/lib/node/main.js)
- 1x `network` WebSocket (lib/websocket-server.js)
- 1x `dynamic_code` Function (dist/js-yaml.js)
- 1x `env_access` BABEL_TYPES_8_BREAKING (lib/definitions/core.js)
- 1x `env_access` PATHEXT (src/util/command.js)
- 1x `env_access` FORCE_COLOR (lib/index.js)
- 1x `env_access` PNP_DEBUG_LEVEL (dist/pnpm.cjs)
- 1x `env_access` ZSH_VERSION (dist/pnpm.cjs)
- 1x `env_access` TABTAB_DEBUG (dist/pnpm.cjs)
- 1x `env_access` NU_VERSION (dist/pnpm.cjs)

## Missed positives (13)

- @react-native-aria/combobox@0.2.8
- @duckdb/duckdb-wasm@1.29.2
- @mastra/vectorize@1.0.3
- @mastra/pinecone@1.0.2
- @mastra/mcp@1.10.1
- @mastra/otel-bridge@1.2.3
- @mastra/node-audio@0.1.8
- xrpl@4.2.2
- ansi-styles@6.2.2
- xrpl@4.2.4
- @react-native-aria/button@0.2.11
- @mastra/perplexity@0.1.1
- @mastra/couchbase@1.0.4
