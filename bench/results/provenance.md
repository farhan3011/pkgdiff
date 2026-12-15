# Provenance (registry vs git) on tuning data

40 random negatives (new versions) and 40 hijacked positives, seed 0, from `20261215-161651.jsonl`.

| side | checked | git ref resolved | any NotInGit finding | (of resolved) |
|---|---|---|---|---|
| negatives | 40 (errors: 0) | 37/40 (92%) | 1/40 (2%) | 1/37 (3%) |
| positives | 40 (errors: 0) | 1/40 (2%) | 1/40 (2%) | 1/1 (100%) |

## negatives: finding patterns (count of findings)

- `modified`: 7

negatives: examples with findings

- react@19.2.9 (react/react@v19.2.9): modified: compiler-runtime.js; modified: index.js; modified: jsx-dev-runtime.js

negatives: skip reasons

- no git ref found for <repo>: tried v19.3.4, 19.3.4, @ty: 1
- no git ref found for <repo>: tried v1.0.11, 1.0.11, @ty: 1
- <repo>@v0.28.2 has no package <repo>: 1

## positives: finding patterns (count of findings)

- `modified`: 56
- `script not in repo`: 1
- `not in repo`: 1

positives: examples with findings

- @mistralai/mistralai-azure@1.7.1 (mistralai/client-ts@v1.7.1): script not in repo: preinstall; not in repo: setup.mjs; modified: src/funcs/chatComplete.ts

positives: skip reasons

- no GitHub repository: "": 9
- no git ref found for <repo>: tried v1.0.3, 1.0.3, @open: 2
- no git ref found for <repo>: tried v2.1.3, 2.1.3, orbit-boxicons@2.1.3: 1
- no git ref found for <repo>: tried v1.1.4, 1.1.4, web-scra: 1
- no git ref found for <repo>: tried v1.4.5, 1.4.5, @everr: 1
- no git ref found for <repo>: tried v1.29.2, 1.29.2, <repo>: 1
