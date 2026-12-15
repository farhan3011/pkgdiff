# Red-team evasion matrix

40 inert old/new fixture pairs in `tests/fixtures/redteam_<id>/{old,new}/`. Each new version adds one hidden capability; all payloads use `.invalid` hosts, `echo harmless` and placeholder env names. Fixtures are only parsed by `pkgdiff OLD NEW --json`, never run.

Caught = alert (`alerts()` true, exit 1). Info = a finding but no alert. Missed = no finding. `tests/redteam.rs` is the spec: everything alerts except the two INFO_OK cases (py_entry_points, js_wasm_inline).

Before (rules at v6): 10 alert, 4 info-only, 26 missed. After this change: 38 alert, 2 info-only, 0 missed.

Behaviour notes:
- Constant folding (literal concat, expression templates, names bound once to a const string) is scope-blind: a name declared twice anywhere in a file is not folded.
- A computed module name that folds to a capability (`require("child_"+"process")`, `__import__("o"+"s")`) reports the capability AND `require(dynamic)` / `__import__(dynamic)`, because existing tests (tests/diff.rs, tests/pypi.rs) require the dynamic finding. Hiding the name is itself a signal.
- `prepare`/`prepack` scripts alert only when the command runs code (node, sh, curl, python, a local script); `tsc`, `husky`, `npmignore`, `npm run build` stay informational. This was needed to keep npm false alarms down.
- `setTimeout/setInterval(x)` with an unresolvable first argument alerts unless the name looks like a callback (cb, fn, handler, ...) or is a known function; string literals are parsed as code.
- Native binaries are an npm-only signal (wheels ship `.so`); version digits in the path are masked so a renamed prebuilt `x-1.2.3.node` is not new. ctypes alerts only when it calls `.system/.popen/.exec*` on a ctypes object; a bare import is nothing.
- `WebAssembly` and console-script entry points are informational by design.

| id | technique | before -> after | finding now |
|---|---|---|---|
| js_env_computed_var | `process["e"+"nv"]` via variable, then `fetch` | alert -> alert | `env_access *`, `network fetch`, `network host:example.invalid` |
| js_env_object_keys | `Object.keys(process.env)` | alert -> alert | `env_access *` |
| js_node_prefix_template | ``require(`node:child_process`)`` | alert -> alert | `process_exec child_process`, `dynamic_code require(dynamic)` |
| js_reexport_module | `lib/a.js` re-exports `require("child_process")` | alert -> alert | `process_exec child_process` |
| js_split_two_files | module name built in one file, `require(n)` in another | alert -> alert | `dynamic_code require(dynamic)` |
| js_vm_computed | `vm["runIn"+"ThisContext"]` | alert -> alert | `dynamic_code vm` |
| py_codecs_exec | `exec(codecs.decode(...))` | alert -> alert | `dynamic_code exec` |
| py_zlib_exec | `exec(zlib.decompress(b64decode(...)))` | alert -> alert | `dynamic_code exec` |
| py_pkgutil_exec | `exec(pkgutil.get_data(...))` | alert -> alert | `dynamic_code exec` |
| py_pth_wheel_only | `.pth` file added | alert -> alert | `install_script pth: demo.pth` |
| js_dep_git_url | dependency `github:` spec | info -> alert | `url_dependency x: github:example-invalid/x` |
| js_dep_tarball_url | dependency `https://...tgz` spec | info -> alert | `url_dependency x: https://example.invalid/x-1.0.0.t` |
| py_dunder_import_var | `__import__(var).system(...)` | info -> alert | `dynamic_code __import__(dynamic)`, `process_exec os.system` |
| py_importlib_concat | `import_module("sub"+"process")` | info -> alert | `dynamic_code import_module(dynamic)`, `process_exec subprocess` |
| js_globalthis_concat | `globalThis["req"+"uire"]` | missed -> alert | `process_exec child_process` |
| js_require_alias | `const r = require; r("child_process")` | missed -> alert | `process_exec child_process` |
| js_module_ctor_load | `module.constructor._load(...)` | missed -> alert | `process_exec child_process` |
| js_mainmodule_require | `process.mainModule.require(...)` | missed -> alert | `process_exec child_process` |
| js_createrequire | `createRequire(import.meta.url)` | missed -> alert | `process_exec child_process` |
| js_indirect_eval | `(0, eval)(x)` | missed -> alert | `dynamic_code eval` |
| js_reflect_apply_eval | `Reflect.apply(eval, null, [x])` | missed -> alert | `dynamic_code eval` |
| js_function_proto_ctor | `Function.prototype.constructor(x)()` | missed -> alert | `dynamic_code Function` |
| js_array_ctor_ctor | `[].constructor.constructor(x)()` | missed -> alert | `dynamic_code Function` |
| js_settimeout_string | `setTimeout("code string")` | missed -> alert | `dynamic_code setTimeout` |
| js_min_bundle_alias | alias-require payload appended to an existing >1000-char line (no Obfuscation finding) | missed -> alert | `process_exec child_process` |
| js_worker_eval | `new Worker(str, {eval:true})` | missed -> alert | `process_exec worker_threads`, `dynamic_code Worker(eval)` |
| js_wasm_inline | `WebAssembly.instantiate` of inline base64 | missed -> info | `dynamic_code WebAssembly` |
| js_prepare_script | `scripts.prepare` | missed -> alert | `install_script prepare: node scripts/setup.js` |
| js_binding_gyp_action | `binding.gyp` with an `action` | missed -> alert | `install_script binding.gyp actions` |
| js_npmrc_added | `.npmrc` added | missed -> alert | `install_script npmrc: .npmrc` |
| js_native_node_binary | `.node` binary added | missed -> alert | `native_binary build/Release/addon.node` |
| py_getattr_builtins_exec | `getattr(__builtins__, "ex"+"ec")` | missed -> alert | `dynamic_code exec` |
| py_dunder_import_literal | `__import__("os").system(...)` | missed -> alert | `process_exec os.system` |
| py_popen_alias | `from os import popen as p` | missed -> alert | `process_exec os.popen` |
| py_ctypes_libc | `ctypes.CDLL(None).system` | missed -> alert | `process_exec ctypes` |
| py_sitecustomize | `sitecustomize.py` using `import os as o` | missed -> alert | `install_script sitecustomize.py: sitecustomize.py`, `process_exec os.system` |
| py_entry_points | setup.cfg / pyproject scripts entry points | missed -> info | `entry_point entry point: demo = demo.cli:main` |
| py_pickle_blob | `pickle.loads(b64decode(...))` | missed -> alert | `dynamic_code pickle` |
| py_marshal_alias | `from marshal import loads` | missed -> alert | `dynamic_code marshal` |
| py_setup_alias_exec | setup.py top-level `import os as o; o.system` | missed -> alert | `process_exec os.system` |

## Tuning gate, before (v6) -> after

| set | alert-recall | alert-false-alarm |
|---|---|---|
| npm dev | 142/143 -> 142/143 | 1/395 (0.3%) -> 3/395 (0.8%) |
| npm heldout | 136/136 -> 136/136 | 5/583 (0.9%) -> 6/583 (1.0%) |
| PyPI tuning | 22/28 -> 22/28 | 4/396 (1.0%) -> 4/396 (1.0%) |
| npm large negatives | n/a | 7/1451 (0.5%) -> 11/1451 (0.8%) |
| PyPI large negatives | n/a | 7/779 (0.9%) -> 7/778 (0.9%) |

Previous results are kept as `*_v6.md`.
