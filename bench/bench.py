#!/usr/bin/env python3
"""pkgdiff benchmark: malicious (DataDog compromised_lib) vs benign (top npm bumps). See README.md.

Safety: archives are only downloaded and handed to `pkgdiff`, which parses them in memory.
Nothing here extracts, installs or executes package code."""
import argparse, concurrent.futures as cf, json, os, random, re, statistics, subprocess, sys
import tarfile, io, threading, time, urllib.parse, urllib.request
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = Path(os.environ.get("PKGDIFF_BIN", ROOT / "target/release/pkgdiff"))
ECO = "npm"
DATA = Path.home() / "pkgdiff-samples/npm"
TOP_PYPI = "https://hugovk.github.io/top-pypi-packages/top-pypi-packages-30-days.min.json"
REPO = "DataDog/malicious-software-packages-dataset"
UA = {"User-Agent": "pkgdiff-bench"}
_meta = {}
EPHEMERAL = False
FINAL = False


def wilson(k, n, z=1.96):
    """95% Wilson score interval for k/n, as a string."""
    if not n:
        return "n/a"
    p, d = k / n, 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * (p * (1 - p) / n + z * z / (4 * n * n)) ** 0.5 / d
    return f"[{100 * max(0, c - h):.2f}%, {100 * (c + h):.2f}%]"


def get(url, retries=4, binary=False):
    for i in range(retries):
        try:
            req = urllib.request.Request(url, headers=UA)
            if "api.github.com" in url and os.environ.get("GITHUB_TOKEN"):
                req.add_header("Authorization", "Bearer " + os.environ["GITHUB_TOKEN"])
            data = urllib.request.urlopen(req, timeout=60).read()
            return data if binary else json.loads(data)
        except urllib.error.HTTPError as e:
            if e.code == 404 or i == retries - 1:
                raise
        except Exception:
            if i == retries - 1:
                raise
        time.sleep(2 ** i)


def registry(name):
    """Registry document for a package (cached in memory); None if not found."""
    if name not in _meta:
        try:
            _meta[name] = get(f"https://pypi.org/pypi/{name}/json" if ECO == "pypi"
                              else "https://registry.npmjs.org/" + name.replace("/", "%2f"))
        except urllib.error.HTTPError:
            _meta[name] = None
    return _meta[name]


def fetch_file(url, dest):
    if not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.with_suffix(f"{dest.suffix}.{threading.get_ident()}.part")
        tmp.write_bytes(get(url, binary=True))
        tmp.rename(dest)
    return dest


def positives_listing():
    sha = next(x["sha"] for x in get(f"https://api.github.com/repos/{REPO}/git/trees/main:samples/{ECO}")["tree"]
               if x["path"] == "compromised_lib")
    tree = get(f"https://api.github.com/repos/{REPO}/git/trees/{sha}?recursive=1")
    assert not tree["truncated"], "tree truncated"
    out = []
    for x in tree["tree"]:
        if x["type"] == "blob" and x["path"].endswith(".zip"):
            parts = x["path"].split("/")
            if len(parts) != 3:
                continue
            pkg, ver, fn = parts
            name = pkg[0] + pkg[1:].replace("@", "/", 1) if pkg.startswith("@") else pkg
            out.append(dict(path=x["path"], name=name, ver=ver, date=fn[:10], size=x.get("size", 0)))
    return out


def stable(v):
    return re.fullmatch(r"\d+(\.\d+)*" if ECO == "pypi" else r"\d+\.\d+\.\d+", v) is not None


def vkey(v):
    """Numeric tuple ordering (PEP 440-ish for stable releases)."""
    return tuple(int(x) for x in v.split("."))


def predecessor(v, times, exclude=()):
    """Highest stable version semver-LOWER than v (backports must not look like downgrades)."""
    lower = [u for u in times if stable(u) and u not in exclude and vkey(u) < vkey(v)]
    return max(lower, key=vkey, default=None)


def py_file(files):
    """sdist, else first wheel, of a PyPI release's file list."""
    return next((f for f in files if f["packagetype"] == "sdist"), files[0])


def timed_versions(doc):
    if ECO == "pypi":
        return {v: min(f["upload_time_iso_8601"] for f in fs) for v, fs in doc["releases"].items() if fs}
    t = doc.get("time", {})
    return {v: t[v] for v in doc.get("versions", {}) if v in t}


def positive_pair(p, mal_versions):
    """Returns (pair dict, None) or (None, skip reason)."""
    doc = registry(p["name"])
    if doc is None:
        return None, "package not on registry"
    times = timed_versions(doc)
    old = predecessor(p["ver"], times, mal_versions[p["name"]]) if stable(p["ver"]) else None
    if old is None:
        return None, "no clean predecessor"
    return dict(label="pos", name=p["name"], old=old, new=p["ver"], date=p["date"],
                at=times.get(p["ver"]) or p["date"] + "T00:00:00Z",
                old_url=version_url(doc, old), old_size=version_size(doc, old), new_size=p["size"],
                new_url="https://raw.githubusercontent.com/%s/main/samples/%s/compromised_lib/%s"
                        % (REPO, ECO, urllib.parse.quote(p["path"])),
                new_file=DATA / "malicious" / p["path"].replace("/", "__")), None


def version_url(doc, v):
    return py_file(doc["releases"][v])["url"] if ECO == "pypi" else doc["versions"][v]["dist"]["tarball"]


def version_size(doc, v):
    """Approximate download bytes of one version: PyPI file size; npm dist.unpackedSize (an
    overestimate of the tarball, the registry has no cheap tarball size); 0 if unknown."""
    if ECO == "pypi":
        return py_file(doc["releases"][v]).get("size", 0)
    return doc["versions"][v]["dist"].get("unpackedSize", 0)


def top_names(n):
    if ECO == "pypi":
        return [r["project"] for r in get(TOP_PYPI)["rows"][:n]]
    meta = get("https://registry.npmjs.org/npm-high-impact")
    url = meta["versions"][meta["dist-tags"]["latest"]]["dist"]["tarball"]
    # read straight from the downloaded bytes; nothing is extracted to disk
    tf = tarfile.open(fileobj=io.BytesIO(get(url, binary=True)))
    text = tf.extractfile("package/lib/top.js").read().decode()
    names = re.findall(r"^\s*['\"]([^'\"]+)['\"],?\s*$", text, re.M)
    return list(dict.fromkeys(names))[:n]


def negative_pairs(name, k):
    doc = registry(name)
    if doc is None:
        return []
    times = timed_versions(doc)
    newest = [v for _, v in sorted((t, v) for v, t in times.items() if stable(v))[-k:]]
    pairs = [(predecessor(v, times), v) for v in newest]
    return [dict(label="neg", name=name, old=o, new=v, date=None, at=times[v],
                 old_url=version_url(doc, o), new_url=version_url(doc, v),
                 old_size=version_size(doc, o), new_size=version_size(doc, v)) for o, v in pairs if o]


def tgz_path(name, ver, url=""):
    ext = ".tgz" if ECO == "npm" else "-" + urllib.parse.urlparse(url).path.rsplit("/", 1)[-1]
    return DATA / "clean" / f"{name.replace('/', '__')}-{ver}{ext}"


def prepare(pair):
    try:
        pair["old_file"] = tgz_path(pair["name"], pair["old"], pair["old_url"])
        pair.setdefault("new_file", tgz_path(pair["name"], pair["new"], pair["new_url"]))
        if EPHEMERAL:  # private copies (neighbouring pairs share versions); removed after the diff
            tag = f".eph{threading.get_ident()}"
            pair["old_file"] = pair["old_file"].with_name(pair["old_file"].name + tag)
            pair["tmp"] = [pair["old_file"]]
            if pair["label"] == "pos" and FINAL:  # --final also drops the positive zip after the diff
                pair["tmp"].append(pair["new_file"])
            if pair["label"] == "neg":
                pair["new_file"] = pair["new_file"].with_name(pair["new_file"].name + tag)
                pair["tmp"].append(pair["new_file"])
        fetch_file(pair["old_url"], pair["old_file"])
        fetch_file(pair["new_url"], pair["new_file"])
        pair["error"] = None
    except Exception as e:
        pair["error"] = f"download: {e}"
    return pair


def prepare_and_run(pair):
    """--ephemeral: download, diff, then delete the clean tarballs (positives' zips too with --final)."""
    try:
        return run_pair(prepare(pair))
    finally:
        for f in pair.get("tmp", []):
            f.unlink(missing_ok=True)


def run_pair(pair):
    rec = {k: pair[k] for k in ("label", "name", "old", "new", "date")}
    rec.update(findings=[], ms=None, status=None, error=pair.get("error"))
    if rec["error"]:
        return rec
    t = time.perf_counter()
    try:
        # npm: provenance-drop needs the versions; positives' release doc is read from the dataset
        # zip (the malicious version is often deleted from the registry)
        meta = ["--old-ver", pair["old"], "--new-ver", pair["new"]] if ECO == "npm" else []
        if ECO == "npm" and pair["label"] == "pos":
            meta += ["--new-meta", str(pair["new_file"])]
        r = subprocess.run([str(BIN), "--json", "--eco", ECO, "--at", pair["at"], "--name", pair["name"], *meta, str(pair["old_file"]), str(pair["new_file"])],
                           capture_output=True, text=True, timeout=120,
                           env={**os.environ, "PKGDIFF_CACHE": str(DATA.parent / "cache")})
        rec["status"] = r.returncode
        if r.returncode in (0, 1):
            rec["findings"] = json.loads(r.stdout)
        else:
            rec["error"] = r.stderr.strip()[:300]
    except subprocess.TimeoutExpired:
        rec["error"] = "timeout"
    except Exception as e:
        rec["error"] = str(e)
    rec["ms"] = round((time.perf_counter() - t) * 1000)
    return rec


def pct(a, b):
    return f"{a}/{b} ({100 * a / b:.1f}%)" if b else "n/a"


def key(r):
    return (r["label"], r["name"], r["old"], r["new"])


def load_jsonl(path):
    """Records of a (possibly interrupted) run: last record per pair wins, skip lines counted."""
    recs, skips = {}, Counter()
    for line in open(path):
        if line.strip():
            try:
                r = json.loads(line)
            except json.JSONDecodeError:  # truncated by a crash / full disk: that pair is simply redone
                continue
            if r["label"] == "skip":
                skips[r["why"]] += 1
            else:
                recs[key(r)] = r
    return list(recs.values()), skips


def estimate(pairs, ephemeral):
    mb = lambda b: f"{b / 1e6:.0f} MB"
    for label in ("pos", "neg"):
        ps = [p for p in pairs if p["label"] == label]
        urls = {}
        for p in ps:
            urls[p["old_url"]] = p["old_size"]
            urls[p["new_url"]] = p["new_size"]
        per = sum(p["old_size"] + p["new_size"] for p in ps)
        unknown = sum(1 for p in ps for s in (p["old_size"], p["new_size"]) if not s)
        print(f"  {label}: {len(ps)} pairs, {len(urls)} unique files; ~{mb(per)} downloaded with --ephemeral "
              f"(old+new per pair), ~{mb(sum(urls.values()))} unique; {unknown} files of unknown size")
    print(f"  total: {len(pairs)} pairs; peak disk with --ephemeral is a few workers' tarballs "
          f"(npm sizes are unpacked sizes: an overestimate)")


def summarize(recs, skips):
    ok = [r for r in recs if not r["error"]]
    pos = [r for r in ok if r["label"] == "pos"]
    neg = [r for r in ok if r["label"] == "neg"]
    hit = lambda r: bool(r["findings"])
    hit2 = lambda r: any(f["kind"] != "env_access" for f in r["findings"])
    L = [f"# pkgdiff benchmark ({ECO})", "", f"Generated {datetime.now():%Y-%m-%d %H:%M}.", ""]
    alert = lambda r: any(f["alert"] for f in r["findings"])
    L += ["| metric | value |", "|---|---|",
          f"| **alert-recall** (positives with an `alert` finding) | {pct(sum(map(alert, pos)), len(pos))} |",
          f"| **alert-false-alarm** (negatives with an `alert` finding) | {pct(sum(map(alert, neg)), len(neg))} |",
          f"| alert-false-alarm, 95% Wilson interval | {wilson(sum(map(alert, neg)), len(neg))} |",
          f"| recall (positives with >=1 finding) | {pct(sum(map(hit, pos)), len(pos))} |",
          f"| false-alarm rate (negatives with >=1 finding) | {pct(sum(map(hit, neg)), len(neg))} |",
          f"| recall, ignoring EnvAccess-only | {pct(sum(map(hit2, pos)), len(pos))} |",
          f"| false-alarm, ignoring EnvAccess-only | {pct(sum(map(hit2, neg)), len(neg))} |"]
    hit3 = lambda r: any(f["kind"] != "new_dependency" for f in r["findings"])
    L += [f"| recall, ignoring NewDependency-only | {pct(sum(map(hit3, pos)), len(pos))} |",
          f"| false-alarm, ignoring NewDependency-only | {pct(sum(map(hit3, neg)), len(neg))} |"]
    ms = sorted(r["ms"] for r in ok if r["ms"] is not None)
    if ms:
        L += [f"| median / p95 ms per diff | {statistics.median(ms):.0f} / {ms[int(0.95 * (len(ms) - 1))]} |"]
    errs = Counter(r["label"] for r in recs if r["error"])
    L += ["", f"Pairs run: {len(pos)} positive, {len(neg)} negative. Errors (excluded): {dict(errs) or 'none'}.",
          f"Skipped positives: {dict(skips) or 'none'}.", "", "## Per-kind trigger rate", "",
          "| kind | positives | negatives |", "|---|---|---|"]
    kinds = sorted({f["kind"] for r in ok for f in r["findings"]})
    for k in kinds:
        c = lambda rs: sum(any(f["kind"] == k for f in r["findings"]) for r in rs)
        L.append(f"| {k} | {pct(c(pos), len(pos))} | {pct(c(neg), len(neg))} |")
    L += ["", "## Positives by zip month", "", "| month | n | flagged |", "|---|---|---|"]
    by = defaultdict(list)
    for r in pos:
        by[r["date"][:7]].append(r)
    for m in sorted(by):
        L.append(f"| {m} | {len(by[m])} | {pct(sum(map(hit, by[m])), len(by[m]))} |")
    pat = Counter()
    for r in neg:
        for key in {(f["kind"], f["detail"][:60], f["file"]) for f in r["findings"]}:
            pat[key] += 1
    L += ["", "## Top 10 benign findings (number of negative pairs)", ""]
    L += [f"- {n}x `{k}` {d} ({f})" for (k, d, f), n in pat.most_common(10)] or ["- none"]
    missed = [f"{r['name']}@{r['new']}" for r in pos if not hit(r)]
    L += ["", f"## Missed positives ({len(missed)})", ""] + [f"- {m}" for m in missed[:100]]
    if len(missed) > 100:
        L.append(f"- ... {len(missed) - 100} more in the jsonl")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--eco", choices=["npm", "pypi"], default="npm")
    ap.add_argument("--limit-pos", type=int, default=None)
    ap.add_argument("--top", type=int, default=200)
    ap.add_argument("--bumps", type=int, default=2)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--exclude", help="jsonl of an earlier run; its positives are skipped")
    ap.add_argument("--top-offset", type=int, default=0)
    ap.add_argument("--final", action="store_true",
                    help="FINAL TEST preset: all positives not in bench/tuning_pairs.jsonl, "
                         "negatives top-offset 500, top 500, bumps 2. Run once, at the end.")
    ap.add_argument("--out", default=str(ROOT / "bench/results/latest.md"))
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--resume", help="jsonl of an interrupted run: append to it and skip pairs it already holds")
    ap.add_argument("--estimate", action="store_true",
                    help="plan the pairs and print counts and approximate download bytes; downloads nothing")
    ap.add_argument("--ephemeral", action="store_true",
                    help="delete each downloaded clean tarball right after its diff (low disk)")
    a = ap.parse_args()
    a.workers = min(a.workers, 4)
    global ECO, DATA, EPHEMERAL, FINAL
    EPHEMERAL, FINAL = a.ephemeral, a.final
    ECO, DATA = a.eco, Path.home() / "pkgdiff-samples" / a.eco
    if a.limit_pos is None:
        a.limit_pos = 10**9 if ECO == "pypi" else 150  # pypi: every compromised_lib zip
    if a.final and ECO == "pypi":
        # all pypi positives are tuning positives: the final slice is negatives only, rank 200-700
        a.exclude, a.limit_pos, a.top_offset, a.top, a.bumps = None, 0, 200, 500, 2
        if a.out.endswith("latest.md"):
            a.out = str(ROOT / "bench/results/pypi_final.md")
    elif a.final:
        a.exclude, a.limit_pos, a.top_offset, a.top, a.bumps = str(ROOT / "bench/tuning_pairs.jsonl"), 10**9, 500, 500, 2
        if a.out.endswith("latest.md"):
            a.out = str(ROOT / "bench/results/final.md")

    listing = positives_listing()
    mal_versions = defaultdict(set)
    for p in listing:
        mal_versions[p["name"]].add(p["ver"])
    if a.exclude:
        done = {(r["name"], r["new"]) for r in map(json.loads, open(a.exclude)) if r["label"] == "pos"}
        listing = [p for p in listing if (p["name"], p["ver"]) not in done]
    sample = random.Random(a.seed).sample(sorted(listing, key=lambda p: p["path"]), min(a.limit_pos, len(listing)))
    names = top_names(a.top_offset + a.top)[a.top_offset:]
    print(f"plan[{ECO}]: {len(listing)} compromised_lib zips ({len(mal_versions)} packages), sampling {len(sample)}; "
          f"top {len(names)} packages x {a.bumps} bumps")
    print("sample months:", dict(Counter(p["date"][:7] for p in sample)))
    if a.dry_run and not a.estimate:
        return
    if not BIN.exists() and not a.estimate:
        sys.exit("build first: cargo build --release")

    skips, pairs = Counter(), []
    with cf.ThreadPoolExecutor(a.workers) as ex:
        for pair, why in ex.map(lambda p: positive_pair(p, mal_versions), sample):
            if pair:
                pairs.append(pair)
            else:
                skips[why] += 1
        for ps in ex.map(lambda n: negative_pairs(n, a.bumps), names):
            pairs += ps
        if a.estimate:
            print(f"estimate[{ECO}]: skipped positives {dict(skips) or 'none'}")
            estimate(pairs, a.ephemeral)
            return

        out = ROOT / "bench/results"
        out.mkdir(exist_ok=True)
        path = Path(a.resume) if a.resume else out / f"{datetime.now():%Y%m%d-%H%M%S}.jsonl"
        done = set()
        if a.resume:
            done = {key(r) for r in load_jsonl(path)[0] if not r["error"]}
            if path.read_bytes()[-1:] not in (b"", b"\n"):
                with open(path, "a") as f:
                    f.write("\n")  # terminate a truncated last line before appending
        else:
            path.write_text("".join(json.dumps(dict(label="skip", why=w)) + "\n" for w, n in skips.items() for _ in range(n)))
        todo = [p for p in pairs if key(p) not in done]
        print(f"{len(pairs)} pairs ({len(done)} already done); {'downloading and diffing one by one' if a.ephemeral else 'downloading and diffing'}...", flush=True)
        lock = threading.Lock()

        def work(p):
            r = prepare_and_run(p) if a.ephemeral else run_pair(prepare(p))
            with lock, open(path, "a") as f:  # append as each pair finishes: an interrupted run resumes
                f.write(json.dumps(r) + "\n")
            return r
        list(ex.map(work, todo))

    print("jsonl:", path)
    recs, skips = load_jsonl(path)
    md = summarize(recs, skips)
    Path(a.out).write_text(md)
    print(md)


if __name__ == "__main__":
    main()
