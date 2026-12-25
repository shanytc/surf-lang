#!/usr/bin/env python3
"""Run a Markdown converter on the examples of CommonMark's specification.

    python3 scripts/commonmark.py path/to/converter spec.json [--show 5]

spec.json is https://spec.commonmark.org/0.31.2/spec.json. The converter reads the file the environment's MARKDOWN
names and writes its HTML to the one HTML names (see bench/markdown).
"""
import argparse
import collections
import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
parser.add_argument("converter")
parser.add_argument("spec")
parser.add_argument("--show", type=int, default=5, help="how many failures to show in full")
args = parser.parse_args()
sys.stdout.reconfigure(encoding="utf-8")
examples = json.load(open(args.spec, encoding="utf-8"))

with tempfile.TemporaryDirectory() as tmp:
    def run(e):
        source, target = os.path.join(tmp, f"{e['example']}.md"), os.path.join(tmp, f"{e['example']}.html")
        with open(source, "wb") as f:
            f.write(e["markdown"].encode())
        try:
            done = subprocess.run([os.path.abspath(args.converter)], env={**os.environ, "MARKDOWN": source, "HTML": target}, capture_output=True, timeout=10)
        except subprocess.TimeoutExpired:
            return "(took over 10 seconds)"
        if done.returncode or not os.path.exists(target):
            return f"(exit code {done.returncode}: {(done.stdout + done.stderr).decode(errors='replace').strip()[-400:]})"
        return open(target, "rb").read().decode(errors="replace")

    with ThreadPoolExecutor(8) as pool:
        results = list(pool.map(run, examples))

failed = [(e, r) for e, r in zip(examples, results) if r != e["html"]]
print(f"{len(examples) - len(failed)} of {len(examples)} right")
for section, n in collections.Counter(e["section"] for e, _ in failed).most_common():
    print(f"  {n} wrong: {section}")
for e, r in failed[: args.show]:
    print(f"--- {e['example']} ({e['section']})\n{e['markdown']!r}\nwant {e['html']!r}\ngot  {r!r}")
sys.exit(1 if failed else 0)
