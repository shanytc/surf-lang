"""The common tasks (reading numbers, JSON, sorting, CSV) in Surf, C, Rust and Blood, measured the same way.

    python bench/tasks/run.py --surf PATH [--runs 5] [--core 24] [--cpus any,avx2] [--out FILE.json]

Each program works on text or numbers it makes itself in memory (no files, no network), does its work once untimed and then
some times over, and prints a checksum of what came out: they must all print the same. The programs run in turns, pinned to
one core; the table has the median of each. C is built by every C compiler found (Cygwin's or the system's gcc, MinGW-w64's,
clang, Visual Studio's): what counts is the best of them. The rivals' JSON libraries aren't in this repository: yyjson (yyjson.c, yyjson.h)
is looked for in target/rivals_src/yyjson, a Cargo project with sonic-rs in target/rivals_src/sonic, and Blood in
target/rivals_src/blood/bin; what isn't there is left out, and said so.

Build times are of a build from nothing (no cache, no incremental state) of tasks.*, the median of --runs."""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import rivals  # noqa: E402

FETCHED = ROOT / "target" / "rivals_src"
OUT = ROOT / "target" / "tasks_run"
WORK = [("ints", "tasks", ["ints", "5000000", "9"]), ("json", "json", ["30000", "20"]), ("sort", "tasks", ["sort", "5000000", "5"]), ("csv", "tasks", ["csv", "10000000", "3"])]
WINDOWS = os.name == "nt"
EXE = ".exe" if WINDOWS else ""


def builds(surf, cpu):
    """What to build: name -> (command for tasks, command for json, environment, folder to run in); a command may be None."""
    made = {}
    # (`any`: as each compiler makes a program for every 64-bit CPU. Surf's looks whether the CPU has AVX2, as MSVC's does for SSE4.2)
    surf_cpu = {"any": [], "sse2": ["--cpu", "sse2"], "avx2": ["--cpu", "avx2"]}[cpu]
    c_cpu = {"any": [], "sse2": [], "avx2": ["-march=native"]}[cpu]
    rust_cpu = {"any": [], "sse2": [], "avx2": ["-Ctarget-cpu=native"]}[cpu]

    def surf_build(*flags):
        return lambda p, out: [surf, "--clean", *flags, *surf_cpu, "-o", out, str(HERE / f"{p}.sf")]
    made["Surf"] = (surf_build("-O3"), None, None)
    made["Surf -Os"] = (surf_build("-Os"), None, None)
    yyjson = FETCHED / "yyjson"
    msvc = rivals.msvc()

    def c_build(cc, *flags):
        def command(p, out):
            extra = []
            if p == "json":
                if not (yyjson / "yyjson.c").exists():
                    return None
                extra = [f"-I{yyjson}", str(yyjson / "yyjson.c")]
            return [cc, "-O3", *c_cpu, *flags, "-w", "-o", out, str(HERE / f"{p}.c"), *extra]
        return command
    found = shutil.which("gcc")
    if found:
        made["gcc"] = (c_build(found, "-flto", "-s"), None, None)
    for path in (r"C:\msys64\ucrt64\bin\gcc.exe", r"C:\msys64\mingw64\bin\gcc.exe"):
        if Path(path).exists():
            made["gcc (MinGW)"] = (c_build(path, "-flto", "-s"), dict(os.environ, PATH=str(Path(path).parent) + os.pathsep + os.environ["PATH"]), None)
            break
    clang = r"C:\Program Files\LLVM\bin\clang.exe" if WINDOWS else shutil.which("clang")
    if clang and Path(clang).exists() and (msvc or not WINDOWS):
        made["clang"] = (c_build(clang, *(["-flto", "-fuse-ld=lld"] if WINDOWS else ["-flto", "-s"])), msvc[1] if WINDOWS else None, None)
    if msvc:
        # (/O2 is its fastest, /GL and /LTCG see all of the program at once as the others' -flto; it compiles for this very CPU at
        # best by naming AVX2)
        def msvc_build(p, out):
            command = c_build(msvc[0])(p, out)
            if command is None:
                return None
            sources = [x for x in command if x.endswith(".c")]
            objects = OUT / f"msvc_{p}_{cpu}"
            objects.mkdir(exist_ok=True)
            return [msvc[0], "/nologo", "/O2", "/GL", *(["/arch:AVX2"] if cpu == "avx2" else []), "/w", f"/I{yyjson}", *sources, f"/Fo{objects}{os.sep}", f"/Fe{out}", "/link", "/LTCG"]
        made["MSVC"] = (msvc_build, msvc[1], None)

    def rust_build(p, out):
        target = ["+stable-x86_64-pc-windows-msvc"] if WINDOWS else []
        if p == "tasks":
            return ["rustc", *target, "-Awarnings", "--edition=2021", "-Copt-level=3", "-Clto=fat", "-Ccodegen-units=1", "-Cpanic=abort", "-Cstrip=symbols", *rust_cpu, "-o", out, str(HERE / "tasks.rs")]
        project = FETCHED / "sonic"
        if not (project / "Cargo.toml").exists():
            return None
        shutil.copy(HERE / "json.rs", project / "src" / "main.rs")
        return ["cargo", *target, "build", "--release", "--offline", "--manifest-path", str(project / "Cargo.toml"), "--target-dir", str(OUT / f"sonic_{cpu}")]
    if shutil.which("rustc"):
        made["Rust"] = (rust_build, dict(os.environ, RUSTFLAGS=" ".join(rust_cpu)), None)
    blood = FETCHED / "blood" / "bin" / f"blood{EXE}"
    if blood.exists() and (msvc or not WINDOWS):
        def blood_build(p, out):
            # (a database of its own, made anew: a build from nothing, like the others')
            db = OUT / "blood_db"
            shutil.rmtree(db, ignore_errors=True)
            return [str(blood), "build", "tasks.main" if p == "tasks" else "json_task.main", "--release", "--db", str(db), "-o", out]
        # (it builds for CPUs with AVX2 unless told otherwise)
        env = {k: x for k, x in (msvc[1] if WINDOWS else os.environ).items() if k != "BLOOD_CPU"}
        made["Blood"] = (blood_build, env if cpu == "avx2" else {**env, "BLOOD_CPU": "generic"}, {"tasks": HERE / "blood", "json": HERE / "blood_json"})
    return made


def build(command, env, folder, p, out):
    """Builds one program: the seconds it took, or None if it isn't there to build."""
    made = command(p, str(out))
    if made is None:
        return None
    out.unlink(missing_ok=True)
    start = time.perf_counter()
    r = subprocess.run(made, env=env, cwd=folder[p] if folder else None, capture_output=True, text=True, encoding="utf-8", errors="replace")
    took = time.perf_counter() - start
    if made[0] == "cargo" and r.returncode == 0:
        shutil.copy(Path(made[-1]) / "release" / f"json{EXE}", out)
    if r.returncode or not out.exists():
        sys.exit(f"{' '.join(made)}\n{(r.stdout + r.stderr)[-3000:]}")
    return took


def run(exe, args, core):
    """One run: (milliseconds a pass took, most memory held in MB, the checksum's line)."""
    p = subprocess.Popen([str(exe), *args], stdout=subprocess.PIPE, **({"creationflags": subprocess.HIGH_PRIORITY_CLASS} if WINDOWS else {}))
    memory = 0.0
    if WINDOWS:
        import ctypes
        from ctypes import wintypes
        ctypes.windll.kernel32.SetProcessAffinityMask(wintypes.HANDLE(int(p._handle)), ctypes.c_size_t(1 << core))
        text = p.communicate()[0].decode()

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [(n, ctypes.c_size_t) for n in ("peak", "now", "a", "b", "c", "d", "page", "peak_page")]
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        ctypes.windll.psapi.GetProcessMemoryInfo(wintypes.HANDLE(int(p._handle)), ctypes.byref(counters), counters.cb)
        memory = counters.peak / 1e6
    else:
        os.sched_setaffinity(p.pid, {core})
        text = p.communicate()[0].decode()
    if p.returncode:
        sys.exit(f"{exe} {' '.join(args)}: exit code {p.returncode}")
    lines = text.replace("\r\n", "\n").split("\n")
    number, unit = lines[1].split()[:2]
    return float(number) / (1000 if unit == "us" else 1), memory, lines[0]


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--surf", required=True)
    a.add_argument("--runs", type=int, default=5)
    a.add_argument("--core", type=int, default=24)
    a.add_argument("--cpus", default="any,avx2")
    a.add_argument("--out")
    a = a.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    surf = str(Path(a.surf).resolve())
    results = {}
    for cpu in a.cpus.split(","):
        made = builds(surf, cpu)
        times, memories, seconds, sizes, exes = {}, {}, {}, {}, {}
        for name, (command, env, folder) in made.items():
            for p in ("tasks", "json"):
                out = OUT / f"{p}_{cpu}_{''.join(c for c in name if c.isalnum())}{EXE}"
                took = [build(command, env, folder, p, out) for _ in range(a.runs if p == "tasks" else 1)]
                if took[0] is None:
                    print(f"({name}: no {p}, its library isn't here)")
                    continue
                exes[name, p] = out
                sizes[f"{name} {p}"] = out.stat().st_size
                if p == "tasks":
                    seconds[name] = statistics.median(took)
        for work, p, args in WORK:
            who = [n for n in made if (n, p) in exes]
            took, said = {n: [] for n in who}, {}
            for _ in range(a.runs):
                for n in who:
                    ms, mb, line = run(exes[n, p], args, a.core)
                    took[n].append(ms)
                    memories[f"{n} {work}"] = mb
                    said[n] = line
            if len(set(said.values())) != 1:
                sys.exit(f"{work}: not the same results: {said}")
            times[work] = {n: {"median": statistics.median(t), "best": min(t)} for n, t in took.items()}
        results[cpu] = {"times": times, "memory": memories, "build": seconds, "size": sizes}
        print(f"\nEvery program made for {cpu.upper()}: milliseconds a pass, the median of {a.runs} (in brackets the best)\n")
        print("| Task | " + " | ".join(f"{name}, {cpu.upper()}" for name in made) + " |\n|---|" + "---:|" * len(made))
        for work, _, _ in WORK:
            t = times[work]
            least = min(v["median"] for v in t.values())
            print(f"| {work} | " + " | ".join("-" if n not in t else f"{'**' if t[n]['median'] == least else ''}{t[n]['median']:.1f}{'**' if t[n]['median'] == least else ''} ({t[n]['best']:.1f})" for n in made) + " |")
        print("| build tasks, s | " + " | ".join(f"{seconds[n]:.2f}" for n in made) + " |")
        for p in ("tasks", "json"):
            print(f"| {p}, bytes | " + " | ".join(f"{sizes[f'{n} {p}']:,}" if f"{n} {p}" in sizes else "-" for n in made) + " |")
        for work, _, _ in WORK:
            print(f"| {work}, MB held | " + " | ".join(f"{memories[f'{n} {work}']:.0f}" if f"{n} {work}" in memories else "-" for n in made) + " |")
    if a.out:
        Path(a.out).write_text(json.dumps(results, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
