#!/usr/bin/env python3
"""Registry-vs-git provenance eval on TUNING data only (never --final). Python 3 stdlib only.

Negatives: random new versions from the dev run's negatives (published tarball fetched by pkgdiff).
Positives: hijacked versions from the dev run's positives; the encrypted zip is read in memory by
pkgdiff (--from), the clean source comes from GitHub. Nothing is extracted or run.
"""
import os, argparse, collections, concurrent.futures as cf, glob, json, random, re, subprocess, urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = Path(os.environ.get("PKGDIFF_BIN", ROOT / "target/release/pkgdiff"))
MAL = Path.home() / "pkgdiff-samples/npm/malicious"


def registry_repo(name):
    """Repository field of the package's registry doc (for positives whose zip lacks one)."""
    try:
        url = "https://registry.npmjs.org/" + name.replace("/", "%2f")
        return json.load(urllib.request.urlopen(url, timeout=30)).get("repository")
    except Exception:
        return None


def run(args):
    r = subprocess.run([str(BIN), "--json", "--offline", "provenance", "npm", *args],
                       capture_output=True, text=True, timeout=300)
    return r.returncode, r.stdout, r.stderr


def check(rec):
    rec = {k: rec[k] for k in ("label", "name", "new")}
    name, ver = rec["name"], rec["new"]
    extra = []
    if rec["label"] == "pos":
        z = glob.glob(f"{glob.escape(str(MAL))}/{glob.escape(name.replace('/', '@'))}__{ver}__*.zip")
        if not z:
            return {**rec, "error": "no zip"}
        extra = ["--from", z[0]]
    for attempt in range(2):
        try:
            code, out, err = run([name, ver, *extra])
        except Exception as e:
            return {**rec, "error": str(e)}
        if code == 2:
            return {**rec, "error": err.strip()[:200]}
        if rec["label"] == "pos" and attempt == 0 and "no GitHub repository" in err:
            repo = registry_repo(name)
            if repo:
                extra += ["--repo", repo if isinstance(repo, str) else repo.get("url", "")]
                continue
        break
    m = re.search(r"compared against (\S+)", err)
    s = re.search(r"skipped \((.*)\)", err)
    return {**rec, "resolved": bool(m), "ref": m and m.group(1), "skip": s and s.group(1)[:80],
            "findings": json.loads(out) if m else []}


def pattern(f):
    d = f["detail"]
    return d.split(":")[0] if d.startswith(("modified", "not in repo", "script not in repo")) else d


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dev", default=str(ROOT / "bench/results/20261215-161651.jsonl"))
    ap.add_argument("--n", type=int, default=40)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--out", default=str(ROOT / "bench/results/provenance.md"))
    a = ap.parse_args()
    recs = [json.loads(l) for l in open(a.dev)]
    rnd = random.Random(a.seed)
    sets = {l: rnd.sample([r for r in recs if r["label"] == l], a.n) for l in ("neg", "pos")}
    with cf.ThreadPoolExecutor(4) as ex:
        res = {l: list(ex.map(check, v)) for l, v in sets.items()}
    L = ["# Provenance (registry vs git) on tuning data", "",
         f"{a.n} random negatives (new versions) and {a.n} hijacked positives, seed {a.seed}, from `{Path(a.dev).name}`.", "",
         "| side | checked | git ref resolved | any NotInGit finding | (of resolved) |", "|---|---|---|---|---|"]
    for l, name in (("neg", "negatives"), ("pos", "positives")):
        ok = [r for r in res[l] if not r.get("error")]
        rs = [r for r in ok if r["resolved"]]
        hit = [r for r in rs if r["findings"]]
        pc = lambda x, y: f"{x}/{y} ({100 * x / max(y, 1):.0f}%)"
        L.append(f"| {name} | {len(ok)} (errors: {len(res[l]) - len(ok)}) | {pc(len(rs), len(ok))} "
                 f"| {pc(len(hit), len(ok))} | {pc(len(hit), len(rs))} |")
    for l, name in (("neg", "negatives"), ("pos", "positives")):
        ok = [r for r in res[l] if not r.get("error")]
        c = collections.Counter(pattern(f) for r in ok for f in r.get("findings", []))
        L += ["", f"## {name}: finding patterns (count of findings)", ""] + [f"- `{k}`: {v}" for k, v in c.most_common(10)]
        L += ["", f"{name}: examples with findings", ""]
        for r in [r for r in ok if r["findings"]][:8]:
            L.append(f"- {r['name']}@{r['new']} ({r['ref']}): " + "; ".join(f["detail"] for f in r["findings"][:3]))
        sk = collections.Counter(re.sub(r"[\w@./-]*/[\w.-]+", "<repo>", r["skip"]) for r in ok if r.get("skip"))
        L += ["", f"{name}: skip reasons", ""] + [f"- {k}: {v}" for k, v in sk.most_common(6)]
        errs = [f"{r['name']}@{r['new']}: {r['error']}" for r in res[l] if r.get("error")]
        L += [f"- errors: {errs[:5]}"] if errs else []
    Path(a.out).write_text("\n".join(L) + "\n")
    json.dump(res, open(ROOT / "bench/results/provenance.json", "w"))
    print("\n".join(L))


main()
