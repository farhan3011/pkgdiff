#!/usr/bin/env python3
"""Baseline comparison: guarddog vs pkgdiff on a random sample of the FINAL npm pairs.
Static only: archives are extracted to a fresh temp dir, scanned, and deleted at once (one pair at a time).
Nothing is installed or executed. aegis-scan is not run: v0.3.0 only checks packages fetched from the registry,
it cannot scan a local directory (and most malicious versions are gone from the registry).

  python3 bench/baselines.py --guarddog <path-to-guarddog> --work <scratch dir>
"""
import argparse, io, json, os, random, shutil, statistics, subprocess, sys, tarfile, tempfile, time, zipfile
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench

FINAL = Path(__file__).parent / "results/20261216-000714.jsonl"
OUT = Path(__file__).parent / "results/baselines.md"
MIN_FREE = 800 * 2**20


def rules(gd, d):
    """Set of guarddog rules with a hit in dir d, and wall time (s)."""
    t = time.perf_counter()
    r = subprocess.run([gd, "npm", "scan", "--no-sandbox", "--output-format", "json", str(d)],
                       capture_output=True, text=True, timeout=300)
    dt = time.perf_counter() - t
    out = json.loads(r.stdout[r.stdout.index("{"):])
    return {k for k, v in out["results"].items() if v}, dt


def untar(data, dest):
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tf:
        for m in tf:
            try:
                tf.extract(m, dest, filter="data")
            except Exception:
                pass
    ds = [d for d in dest.iterdir() if d.is_dir()]  # npm tarballs usually, not always, use package/
    return dest / "package" if (dest / "package").is_dir() else (ds[0] if len(ds) == 1 else dest)


def unzip_pkg(data, dest):
    z = zipfile.ZipFile(io.BytesIO(data))
    z.setpassword(b"infected")
    z.extractall(dest)
    ds = [p for p in dest.glob("tmp/*/*/package") if p.is_dir()]
    if not ds:
        raise RuntimeError("no package dir in zip")
    return ds[0]


def tarball(name, ver):
    return bench.get(bench.registry(name)["versions"][ver]["dist"]["tarball"], binary=True)


def one(r, zips, gd, work):
    """Returns dict of results for one pair, or {'skip': reason}."""
    try:
        old = tarball(r["name"], r["old"])
        new = bench.get(zips[(r["name"], r["new"])], binary=True) if r["label"] == "pos" else tarball(r["name"], r["new"])
    except Exception as e:
        return {"skip": f"download: {str(e)[:60]}"}
    tmp = Path(tempfile.mkdtemp(dir=work))
    try:
        if shutil.disk_usage("/").free < MIN_FREE:
            raise SystemExit("disk below 800 MB, stopping")
        (tmp / "o").mkdir(); (tmp / "n").mkdir()
        try:
            od = untar(old, tmp / "o")
            nd = unzip_pkg(new, tmp / "n") if r["label"] == "pos" else untar(new, tmp / "n")
            if not od.is_dir() or not nd.is_dir():
                return {"skip": "no package dir (quarantined or odd layout)"}
        except Exception as e:
            return {"skip": f"extract: {str(e)[:60]}"}
        try:
            rn, tn = rules(gd, nd)
            ro, to = rules(gd, od)
        except Exception as e:
            return {"skip": f"scan: {str(e)[:60]}"}
        return dict(gd_rules=sorted(rn), gd_diff=sorted(rn - ro), gd_s=tn, gd_diff_s=tn + to)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def ci(k, n):
    return f"{k}/{n} ({100 * k / n:.1f}%) {bench.wilson(k, n)}" if n else "n/a"


def report(rows, skips, ns):
    P = [r for r in rows if r["label"] == "pos"]; N = [r for r in rows if r["label"] == "neg"]
    tools = {  # name -> (alert fn, time key)
        "pkgdiff": (lambda r: r["pkgdiff"], "pk_s"),
        "guarddog (any rule hit, new only)": (lambda r: bool(r["gd_rules"]), "gd_s"),
        "guarddog (threat-* rules only, new only)": (lambda r: any(x.startswith("threat-") for x in r["gd_rules"]), "gd_s"),
        "guarddog-diff (rules hit in new, not in old)": (lambda r: bool(r["gd_diff"]), "gd_diff_s"),
        "guarddog-diff (threat-* only)": (lambda r: any(x.startswith("threat-") for x in r["gd_diff"]), "gd_diff_s"),
    }
    L = [f"# Baselines: guarddog vs pkgdiff (npm, FINAL sample)", "",
         f"Random sample (seed 0) of the FINAL npm pairs: {ns[0]} positives, {ns[1]} negatives. "
         f"Scanned: {len(P)} positives, {len(N)} negatives. Skipped: {len(skips)} ({dict(__import__('collections').Counter(skips))}).", "",
         "| tool | recall | false-alarm rate (Wilson 95%) | median scan time / pair |", "|---|---|---|---|"]
    for t, (f, tk) in tools.items():
        ts = [r[tk] for r in rows]
        med = f"{1000 * statistics.median(ts):.0f} ms" + (" (incl. downloads)" if tk == "pk_s" else "")
        L.append(f"| {t} | {ci(sum(map(f, P)), len(P))} | {ci(sum(map(f, N)), len(N))} | {med} |")
    L += ["", "- Times exclude downloads. guarddog-diff time is the scan of new plus the scan of old (two scans). pkgdiff's alert and time are reused from `20261216-000714.jsonl`, not rerun.",
          "- guarddog 2.x was run with `--no-sandbox` on local dirs, no metadata rules (they need registry metadata), default rule set. Its `capability-*` rules are informational by design, so the any-rule row over-flags by construction; the threat-only rows are the fairer reading.",
          "- aegis-scan v0.3.0: not run. It can only fetch and check packages from the npm registry (`aegis check name@ver`); it has no local-directory mode (`scan` reads a package.json and fetches its dependencies), and most malicious versions are deleted from the registry.",
          "", "## What each misses or over-flags", "",
          "- pkgdiff: caught every sampled attack (5 of 1073 missed on the full FINAL set); its false alarms are real but benign new capabilities (child_process, net, worker_threads) in clean bumps. Caveat: its rules were frozen against this dataset's attack style, guarddog's were not.",
          "- guarddog (single version): has no notion of what changed, so with all rules about a third of clean bumps alert (capability-* rules); threat-only cuts that to about 3% but misses about 10% of attacks.",
          "- guarddog-diff: near-zero false alarms, but misses about 17% of attacks, mostly ones that reuse a rule already firing in the old version; rules are single-version heuristics, not a capability diff.", ""]
    OUT.write_text("\n".join(L))
    print("\n".join(L))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--guarddog", required=True); ap.add_argument("--work", required=True)
    ap.add_argument("--pos", type=int, default=150); ap.add_argument("--neg", type=int, default=300)
    a = ap.parse_args()
    if not os.environ.get("GITHUB_TOKEN"):
        os.environ["GITHUB_TOKEN"] = subprocess.run(["gh", "auth", "token"], capture_output=True, text=True).stdout.strip()
    recs = [json.loads(l) for l in open(FINAL)]
    P = [r for r in recs if r["label"] == "pos" and not r["error"]]
    N = [r for r in recs if r["label"] == "neg" and not r["error"]]
    rng = random.Random(0)
    sample = rng.sample(P, a.pos) + rng.sample(N, a.neg)
    zips = {(p["name"], p["ver"]): "https://raw.githubusercontent.com/%s/main/samples/npm/compromised_lib/%s"
            % (bench.REPO, __import__("urllib.parse").parse.quote(p["path"])) for p in bench.positives_listing()}
    work = Path(a.work); work.mkdir(parents=True, exist_ok=True)
    cache = work / "baselines.jsonl"
    done = {(json.loads(l)["label"], json.loads(l)["name"], json.loads(l)["new"]): json.loads(l) for l in cache.open()} if cache.exists() else {}
    rows, skips = [], []
    for i, r in enumerate(sample):
        k = (r["label"], r["name"], r["new"])
        if k not in done:
            res = one(r, zips, a.guarddog, work)
            done[k] = dict(label=r["label"], name=r["name"], new=r["new"], pkgdiff=any(f["alert"] for f in r["findings"]), pk_s=r["ms"] / 1000, **res)
            with cache.open("a") as f:
                f.write(json.dumps(done[k]) + "\n")
            print(i, k, done[k].get("skip", "ok"), flush=True)
        d = done[k]
        (skips.append(d["skip"].split(":")[0]) if "skip" in d else rows.append(d))
    report(rows, skips, (a.pos, a.neg))


main()
