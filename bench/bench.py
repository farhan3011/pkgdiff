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
BIN = ROOT / "target/release/pkgdiff"
DATA = Path.home() / "pkgdiff-samples/npm"
REPO = "DataDog/malicious-software-packages-dataset"
UA = {"User-Agent": "pkgdiff-bench"}
_meta = {}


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
            _meta[name] = get("https://registry.npmjs.org/" + name.replace("/", "%2f"))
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
    sha = next(x["sha"] for x in get(f"https://api.github.com/repos/{REPO}/git/trees/main:samples/npm")["tree"]
               if x["path"] == "compromised_lib")
    tree = get(f"https://api.github.com/repos/{REPO}/git/trees/{sha}?recursive=1")
    assert not tree["truncated"], "tree truncated"
    out = []
    for x in tree["tree"]:
        if x["type"] == "blob" and x["path"].endswith(".zip"):
            pkg, ver, fn = x["path"].split("/")
            name = pkg[0] + pkg[1:].replace("@", "/", 1) if pkg.startswith("@") else pkg
            out.append(dict(path=x["path"], name=name, ver=ver, date=fn[:10]))
    return out


def stable(v):
    return re.fullmatch(r"\d+\.\d+\.\d+", v) is not None


def timed_versions(doc):
    t = doc.get("time", {})
    return {v: t[v] for v in doc.get("versions", {}) if v in t}


def positive_pair(p, mal_versions):
    """Returns (pair dict, None) or (None, skip reason)."""
    doc = registry(p["name"])
    if doc is None:
        return None, "package not on registry"
    times = timed_versions(doc)
    cutoff = times.get(p["ver"]) or p["date"]
    cands = [(t, v) for v, t in times.items() if t < cutoff and stable(v) and v not in mal_versions[p["name"]]]
    if not cands:
        return None, "no clean predecessor"
    old = max(cands)[1]
    return dict(label="pos", name=p["name"], old=old, new=p["ver"], date=p["date"],
                at=times.get(p["ver"]) or p["date"] + "T00:00:00Z",
                old_url=doc["versions"][old]["dist"]["tarball"],
                new_url="https://raw.githubusercontent.com/%s/main/samples/npm/compromised_lib/%s"
                        % (REPO, urllib.parse.quote(p["path"])),
                new_file=DATA / "malicious" / p["path"].replace("/", "__")), None


def top_names(n):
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
    vs = sorted((t, v) for v, t in times.items() if stable(v))[-(k + 1):]
    return [dict(label="neg", name=name, old=a[1], new=b[1], date=None, at=times[b[1]],
                 old_url=doc["versions"][a[1]]["dist"]["tarball"],
                 new_url=doc["versions"][b[1]]["dist"]["tarball"]) for a, b in zip(vs, vs[1:])]


def tgz_path(name, ver):
    return DATA / "clean" / f"{name.replace('/', '__')}-{ver}.tgz"


def prepare(pair):
    try:
        pair["old_file"] = tgz_path(pair["name"], pair["old"])
        fetch_file(pair["old_url"], pair["old_file"])
        pair.setdefault("new_file", tgz_path(pair["name"], pair["new"]))
        fetch_file(pair["new_url"], pair["new_file"])
        pair["error"] = None
    except Exception as e:
        pair["error"] = f"download: {e}"
    return pair


def run_pair(pair):
    rec = {k: pair[k] for k in ("label", "name", "old", "new", "date")}
    rec.update(findings=[], ms=None, status=None, error=pair.get("error"))
    if rec["error"]:
        return rec
    t = time.perf_counter()
    try:
        r = subprocess.run([str(BIN), "--json", "--at", pair["at"], str(pair["old_file"]), str(pair["new_file"])],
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


def summarize(recs, skips):
    ok = [r for r in recs if not r["error"]]
    pos = [r for r in ok if r["label"] == "pos"]
    neg = [r for r in ok if r["label"] == "neg"]
    hit = lambda r: bool(r["findings"])
    hit2 = lambda r: any(f["kind"] != "env_access" for f in r["findings"])
    L = ["# pkgdiff benchmark", "", f"Generated {datetime.now():%Y-%m-%d %H:%M}.", ""]
    alert = lambda r: any(f["kind"] != "new_dependency" for f in r["findings"])
    L += ["| metric | value |", "|---|---|",
          f"| **alert-recall** (positives with a non-NewDependency finding) | {pct(sum(map(alert, pos)), len(pos))} |",
          f"| **alert-false-alarm** (negatives with a non-NewDependency finding) | {pct(sum(map(alert, neg)), len(neg))} |",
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
    ap.add_argument("--limit-pos", type=int, default=150)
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
    a = ap.parse_args()
    a.workers = min(a.workers, 4)
    if a.final:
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
    print(f"plan: {len(listing)} compromised_lib zips ({len(mal_versions)} packages), sampling {len(sample)}; "
          f"top {len(names)} packages x {a.bumps} bumps")
    print("sample months:", dict(Counter(p["date"][:7] for p in sample)))
    if a.dry_run:
        return
    if not BIN.exists():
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
        print(f"{len(pairs)} pairs; downloading...", flush=True)
        pairs = list(ex.map(prepare, pairs))
    recs = []
    with cf.ThreadPoolExecutor(a.workers) as ex:
        recs = list(ex.map(run_pair, pairs))

    out = ROOT / "bench/results"
    out.mkdir(exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    (out / f"{stamp}.jsonl").write_text("".join(json.dumps(r) + "\n" for r in recs))
    print("jsonl:", out / f"{stamp}.jsonl")
    md = summarize(recs, skips)
    Path(a.out).write_text(md)
    print(md)


if __name__ == "__main__":
    main()
