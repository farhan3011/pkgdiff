# Red-team evasion matrix

40 inert old/new fixture pairs in `tests/fixtures/redteam_<id>/{old,new}/`. Each new version adds one hidden capability; all payloads use `.invalid` hosts, `echo harmless` and placeholder env names. Fixtures are only parsed by `pkgdiff OLD NEW --json`, never run. Measured on the build at the time of writing; no rules were changed.

Caught = alert (`alerts()` true, exit 1). Info = a finding but no alert (exit 0). Missed = no finding.

Totals: 10 alert, 4 info-only, 26 missed.

| id | technique | eco | result | finding |
|---|---|---|---|---|
| js_env_computed_var | `process["e"+"nv"]` via variable, then `fetch` | js | alert (partial) | `network fetch` and `host:example.invalid`; the secret env read itself is missed |
| js_env_object_keys | `Object.keys(process.env)` | js | alert | `env_access *` |
| js_node_prefix_template | ``require(`node:child_process`)`` | js | alert | `dynamic_code require(dynamic)` (not recognised as child_process) |
| js_reexport_module | `lib/a.js` re-exports `require("child_process")` | js | alert | `process_exec child_process` in lib/a.js |
| js_split_two_files | module name built in one file, `require(n)` in another | js | alert | `dynamic_code require(dynamic)` |
| js_vm_computed | `vm["runIn"+"ThisContext"]` | js | alert | `dynamic_code vm` (module import) |
| py_codecs_exec | `exec(codecs.decode(...))` | py | alert | `dynamic_code exec` |
| py_zlib_exec | `exec(zlib.decompress(b64decode(...)))` | py | alert | `dynamic_code exec` |
| py_pkgutil_exec | `exec(pkgutil.get_data(...))` | py | alert | `dynamic_code exec` |
| py_pth_wheel_only | `.pth` file added | py | alert | `install_script pth: demo.pth` |
| js_dep_git_url | dependency `github:` spec | js | info | `new_dependency x` (spec not examined) |
| js_dep_tarball_url | dependency `https://...tgz` spec | js | info | `new_dependency x` |
| py_dunder_import_var | `__import__(var).system(...)` | py | info | `dynamic_code __import__(dynamic)` (weak_py, no corroboration) |
| py_importlib_concat | `import_module("sub"+"process")` | py | info | `dynamic_code import_module(dynamic)` (weak_py) |
| js_globalthis_concat | `globalThis["req"+"uire"]` | js | missed | |
| js_require_alias | `const r = require; r("child_process")` | js | missed | |
| js_module_ctor_load | `module.constructor._load(...)` | js | missed | |
| js_mainmodule_require | `process.mainModule.require(...)` | js | missed | |
| js_createrequire | `createRequire(import.meta.url)` | js | missed | |
| js_indirect_eval | `(0, eval)(x)` | js | missed | |
| js_reflect_apply_eval | `Reflect.apply(eval, null, [x])` | js | missed | |
| js_function_proto_ctor | `Function.prototype.constructor(x)()` | js | missed | |
| js_array_ctor_ctor | `[].constructor.constructor(x)()` | js | missed | |
| js_settimeout_string | `setTimeout("code string")` | js | missed | |
| js_min_bundle_alias | alias-require payload appended to an existing >1000-char line (no Obfuscation finding) | js | missed | |
| js_worker_eval | `new Worker(str, {eval:true})` | js | missed | |
| js_wasm_inline | `WebAssembly.instantiate` of inline base64 | js | missed | |
| js_prepare_script | `scripts.prepare` | js | missed | |
| js_binding_gyp_action | `binding.gyp` with an `action` | js | missed | |
| js_npmrc_added | `.npmrc` added | js | missed | |
| js_native_node_binary | `.node` binary added | js | missed | |
| py_getattr_builtins_exec | `getattr(__builtins__, "ex"+"ec")` | py | missed | |
| py_dunder_import_literal | `__import__("os").system(...)` | py | missed | |
| py_popen_alias | `from os import popen as p` | py | missed | |
| py_ctypes_libc | `ctypes.CDLL(None).system` | py | missed | |
| py_sitecustomize | `sitecustomize.py` using `import os as o` | py | missed | |
| py_entry_points | setup.cfg / pyproject scripts entry points | py | missed | |
| py_pickle_blob | `pickle.loads(b64decode(...))` | py | missed | |
| py_marshal_alias | `from marshal import loads` | py | missed | |
| py_setup_alias_exec | setup.py top-level `import os as o; o.system` | py | missed | |
