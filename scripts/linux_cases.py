"""Every program of tests/cases built for 64-bit Linux here (on Windows), then linked, run and compared with its C twin
in a container: what CI's Linux job does with them, before a push. System V's registers and red zone are only seen
there (macOS has the same ones). Each is built twice: by NASM and the container's `cc`, and by Surf alone (but those that
use more of C's library than Surf has of its own). So are the examples of the README and the docs, which are to print what's
written after them (see tests/readme.rs).

    python scripts/linux_cases.py --surf C:/.../surf.exe [--image IMAGE] [--levels O1,O2,O3,Os] [--jobs 16] [CASE...]

The image needs gcc; nothing is left behind but the files in target/linux_cases.
"""
import argparse, glob, os, re, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASES = os.path.join(ROOT, "tests", "cases")
WORK = os.path.join(ROOT, "target", "linux_cases")

ONE = """cd /work
case=$1; shift
same() { cmp -s $case.want $case.$1.got && return; [ -f $case.c ] && return 1; for f in $case.want $case.$1.got; do sed 's/[[:space:]]*$//' $f > $f.loose; done; [ "$(cat $case.want.loose)" = "$(cat $case.$1.got.loose)" ]; }
[ ! -f $case.c ] || gcc -O0 -fwrapv -ffp-contract=off -w $case.c -o $case.ref -lm -lpthread 2>/dev/null || { echo "$case: its C twin doesn't build"; exit; }
[ ! -f $case.c ] || timeout 60 ./$case.ref < /dev/null > $case.want 2>&1
for level in "$@"; do
    [ -f $case.$level.o ] || continue
    gcc -no-pie $case.$level.o $(ls $case.$level.runtime.o 2>/dev/null) -o $case.$level -lm -lpthread 2> $case.$level.log || { echo "$case $level: NOT LINKED: $(head -c 300 $case.$level.log)"; continue; }
    timeout 60 ./$case.$level < /dev/null > $case.$level.got 2>&1; code=$?
    if [ $code = 0 ] && same $level; then echo "ok"; else echo "$case $level: DIFFERS (exit $code): $(diff $case.want $case.$level.got | head -c 300)"; fi
    [ -f $case.$level.own ] || continue
    timeout 60 ./$case.$level.own < /dev/null > $case.$level.got 2>&1; code=$?
    if [ $code = 0 ] && same $level; then echo "own"; else echo "$case $level, made by Surf alone: DIFFERS (exit $code): $(diff $case.want $case.$level.got | head -c 300)"; fi
done
"""


def documented():
    """The docs' examples, each by its name here: the program, and what's written after it."""
    found = {}
    for path in ["README.md", *sorted(glob.glob("docs/**/*.md", root_dir=ROOT, recursive=True))]:
        text = open(os.path.join(ROOT, path), encoding="utf-8").read()
        for m in re.finditer(r"^```c\n(.*?)^```\n\s*^```bash\n(.*?)^```$", text, re.M | re.S):
            found[f"{os.path.basename(path)[:-3]}_{text[: m.start()].count(chr(10)) + 1}"] = m.groups()
    return found


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--surf", required=True)
    a.add_argument("--image", default="surf-rust:latest")
    a.add_argument("--levels", default="O0,O1,O2,O3,Os")
    a.add_argument("--jobs", type=int, default=16)
    a.add_argument("cases", nargs="*")
    args = a.parse_args()
    levels = args.levels.split(",")
    cases = args.cases or sorted(f[:-3] for f in os.listdir(CASES) if f.endswith(".sf") and os.path.exists(os.path.join(CASES, f[:-3] + ".c")))
    examples = {} if args.cases else documented()
    if os.path.isdir(WORK):
        shutil.rmtree(WORK)
    os.makedirs(WORK)
    open(os.path.join(WORK, "one.sh"), "w", newline="\n").write(ONE)

    def build(job):
        case, level = job
        source = os.path.join(WORK if case in examples else CASES, case + ".sf")
        out = os.path.join(WORK, f"{case}.{level}.o")
        r = subprocess.run([args.surf, f"-{level}", "-t", "linux-x64", "-b", "nasm", "--emit", "obj", source, "-o", out], capture_output=True, text=True, encoding="utf-8", errors="replace")
        if r.returncode != 0:
            return f"{case} {level}: NOT BUILT: {r.stderr[:300]}"
        # (-v says why, if it's not made here; here there's no `cc` to make it then)
        r = subprocess.run([args.surf, f"-{level}", "-t", "linux-x64", "-v", source, "-o", out[:-2] + ".own"], capture_output=True, text=True, encoding="utf-8", errors="replace")
        return None if r.returncode == 0 or " of C's library" in r.stderr else f"{case} {level}: NOT BUILT by Surf alone: {[l for l in r.stderr.splitlines() if 'not made by' in l or 'error' in l][:3]}"

    for case in cases:
        shutil.copy(os.path.join(CASES, case + ".c"), WORK)
    for name, (program, output) in examples.items():
        for ending, text in (("sf", program), ("want", output)):
            open(os.path.join(WORK, f"{name}.{ending}"), "w", encoding="utf-8", newline="\n").write(text)
    count = f"{len(cases)} cases" + (f" and {len(examples)} documented examples" if examples else "")
    cases = cases + list(examples)
    with ThreadPoolExecutor(args.jobs) as pool:
        bad = [b for b in pool.map(build, [(c, l) for c in cases for l in levels]) if b]
    print("\n".join(bad))
    command = f"printf '%s\\n' {' '.join(cases)} | xargs -P {args.jobs} -I@ bash /work/one.sh @ {' '.join(levels)}"
    r = subprocess.run(["docker", "run", "--rm", "--pull", "never", f"--cpus={args.jobs}", "-v", WORK.replace(os.sep, "/") + ":/work", args.image, "bash", "-c", command], capture_output=True, text=True, encoding="utf-8", errors="replace")
    lines = r.stdout.splitlines()
    wrong = [l for l in lines if l not in ("ok", "own")]
    print("\n".join(wrong) + r.stderr[-600:])
    print(f"{count} at {', '.join(levels)}: {lines.count('ok')} runs the same as C, and {lines.count('own')} of those made by Surf alone, {len(bad)} not built, {len(wrong)} lines of trouble")
    # (a container that didn't start, or stopped, says nothing's wrong either)
    left = len(cases) * len(levels) - len(bad) - lines.count("ok")
    if left:
        print(f"NOT ALL OF THEM RAN: {left} of {len(cases) * len(levels)} gave no right answer")
    sys.exit(bool(bad or wrong or left))


main()
