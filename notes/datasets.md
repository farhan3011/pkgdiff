# Malicious-package datasets for the pkgdiff benchmark

Checked 2026-12-14 via GitHub API, raw manifests, npm/PyPI registry metadata and READMEs. Nothing was downloaded except manifest.json files and registry JSON. No sample was fetched.
Anything marked UNVERIFIED was not confirmed.

## 1. ossf/malicious-packages
- URL: https://github.com/ossf/malicious-packages (licence Apache-2.0, GitHub API; repo size about 375 MB; pushed 2026-12-13).
- Format: OSV-schema JSON, one file per report, e.g. `osv/malicious/npm/flatmap-stream/MAL-2025-20690.json`
  (https://raw.githubusercontent.com/ossf/malicious-packages/main/osv/malicious/npm/flatmap-stream/MAL-2025-20690.json). IDs are `MAL-YYYY-N`.
- Contains reports ONLY, not package code (README: "a collection of reports of malicious packages"). Fields: id, summary, details, affected[package, versions or ranges], credits, database_specific.
- That example has `versions: null` and a range `introduced: 0`, meaning "all versions". Version precision varies per report.
- Scale: `osv/malicious/pypi` has 12,157 package dirs. The npm dir tree is truncated by the API at 100,000 entries, so npm is at least that. Ecosystems: npm, pypi, crates.io, go, maven, nuget, packagist, rubygems, vscode.
- Stats page (JSON/CSV download): https://ossf.github.io/malicious-packages/stats
- Use: the label and metadata source (is X@v malicious, when reported). It is not a code source.
- Known gap: legit packages that were hijacked (e.g. PyPI ultralytics) are not guaranteed to be in it. I found no `pypi/ultralytics` dir. event-stream was not found under `osv/malicious/npm` either (UNVERIFIED, quick check only).

## 2. DataDog/malicious-software-packages-dataset
- URL: https://github.com/DataDog/malicious-software-packages-dataset (Apache-2.0, "use with attribution"; original package licences still apply). Repo size about 78 GB per the GitHub API (`size` is in KB, 78,438,271). Last push 2026-12-11.
- Format: encrypted zips, password `infected`. Example path: `samples/pypi/malicious_intent/pydefender/1.0.0/2023-03-20-pydefender-v1.0.0.zip`. The date in the filename is the discovery date, not the publication date. Extract with `unzip -P infected`, or use `scripts/extract.sh`.
- Layout: `samples/{npm,pypi,...}/{compromised_lib,malicious_intent}/<pkg>/<version>/<date>-<pkg>-v<ver>.zip`, plus `samples/<eco>/manifest.json`.
  - `compromised_lib` = a legit package that was hijacked.
  - `malicious_intent` = a package that was malicious from the start.
- Ecosystems: npm, PyPI, IDE extensions, AI Skills.
- Counts: README total is 29,847 packages ("and counting"). No per-ecosystem count is stated.
  - From the manifests: npm lists 50,348 names (48,271 are `null`, i.e. all versions malicious); PyPI lists 1,836 names (1,817 `null`).
  - Manifests list more names than there are samples, so do not read these as sample counts.
- Before/after pairs: NO. Samples are the malicious versions only (ultralytics holds only 8.3.41, 42, 45 and 46). The benign predecessor must come from the registry. For `compromised_lib` packages it usually still exists (ultralytics 8.3.40 is live). For `malicious_intent` packages there is no predecessor, so they only test single-version heuristics. The diff is against an empty baseline.
- Caveat from the README: selection bias, since most entries were found by GuardDog. This matters when comparing against guarddog.
- `compromised_lib` pypi dirs (17 seen): durabletask, elementary-data, embiggen, gpsea, guardrails-ai, lightning, litellm, memoryos, mflux-streamlit, mistralai, nhmpy, num2words, ppkt2synergy, pyphetools, telnyx, ultralytics, xinference.

## 3. Other sources
- Backstabber's Knife Collection (Ohm et al., 2020; npm, PyPI, RubyGems; attacks from 2015 on): free for verified research, but you must email ohm[at]cs.uni-bonn.de from an institutional address with your research objectives and institutional GitHub username. Gmail/Yahoo are rejected. https://dasfreak.github.io/Backstabbers-Knife-Collection/. Size, last update and whether it has benign pairs are UNVERIFIED. Worth emailing from a BITS address. It is the best chance for the 2018-2021 famous cases.
- MalOSS: not checked (UNVERIFIED).
- Registry mirrors (Software Heritage, deps.dev, npm tarball caches) for removed versions: not checked.
- Fallback for removed versions: write EICAR-style recreations from public write-ups (Tier 1 in CLAUDE.md).

## 4. Famous cases (registry checked 2026-12-14)
"Registry" = metadata call to registry.npmjs.org or pypi.org/pypi. "DD" = DataDog dataset.

| Case | Malicious version on registry? | Previous version on registry? | Code in DD? |
|---|---|---|---|
| event-stream 3.3.6 | No: "version not found", though a publish time still appears in `time` | 3.3.5 yes | No (not in npm manifest; no sample dir) |
| flatmap-stream 0.1.1 | No: only `0.0.1-security` placeholder remains | No: 0.1.0 also gone (malicious_intent, no benign predecessor) | No (not in manifest). OSSF has a report, MAL-2025-20690 |
| ua-parser-js 0.7.29 | No (versions go 0.7.28, 0.7.30) | 0.7.28 yes | No |
| coa 2.0.3 | No (only 2.0.2 left in the 2.0.x range) | 2.0.2 yes | No |
| rc 1.2.9 | No (1.2.7, 1.2.8 only) | 1.2.8 yes | No |
| node-ipc 10.1.1 | No (10.1.0 live) | 10.1.0 yes | No. DD has other node-ipc versions: manifest lists 9.1.6, 9.2.3, 12.0.1; zip seen for 12.0.1 (2026-05-14). 10.1.1-10.1.3 not listed |
| ctx (PyPI, 2022) | No: pypi.org/pypi/ctx returns 404, project gone | n/a, all releases gone | No (not in pypi manifest) |
| torchtriton (PyPI, Dec 2022) | No: pypi.org/pypi/torchtriton returns 404 and the simple index is empty | n/a | No (not in pypi manifest) |
| ultralytics 8.3.41 | No: `releases["8.3.41"]` is null. 8.3.42, 45 and 46 (also in DD) are gone from the 8.3.39-46 range | 8.3.40 yes | Yes: `compromised_lib/ultralytics/8.3.41/2024-12-04-ultralytics-v8.3.41.zip` (also 42, 45, 46) |
| chalk 5.6.1 (Sept 2025) | No (5.6.0 and 5.6.2 exist) | 5.6.0 yes | Manifest lists chalk 5.6.1 but no sample dir found (404). Other affected packages are present: debug 4.4.2 (`2025-09-08-debug-v4.4.2.zip`) and color-name 2.0.1 |
| debug 4.4.2 | No (4.4.1, 4.4.3 exist) | 4.4.1 yes | Yes |
| Shai-Hulud 2025 (e.g. @ctrl/tinycolor 4.1.1/4.1.2) | No (only 4.1.0 left) | 4.1.0 yes | Manifest lists 4.1.1 and 4.1.2. I did not find a sample dir for it (scoped-name path handling UNVERIFIED) |

Takeaways: the old famous cases (event-stream, ua-parser-js, coa, rc, node-ipc 10.1.1, ctx, torchtriton) are all gone from the registries and absent from DD. Their code needs Backstabber's, or registry mirrors, or hand-built replicas. The 2024-2025 cases (ultralytics, debug, color-name) are in DD, and their benign predecessors are still fetchable.
Whether DD samples include the full tarball or only a subset of files is UNVERIFIED (not opened).

## 5. Implication
Yes: accept local tarball/zip/dir paths as first-class input (`pkgdiff local old.tgz new.tgz`), because most malicious versions are deleted from the registries and exist only as dataset zips.
