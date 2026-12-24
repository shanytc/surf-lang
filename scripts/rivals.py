#!/usr/bin/env python3
"""Compare Surf with its rivals, Rust, gcc and MSVC, on the programs in bench/: each written in
Surf, C and Rust as programs in that language are, all printing the same.

For each program, and a variation of it (VARIANT=1: other data, so that a win isn't one lucky
case), it measures the time a run takes (milliseconds, the median of RUNS, pinned to one core, the
builds run in turns), the most memory it holds, and the size of the executable file, for each
compiler's plain build and one for CPUs with AVX2. Rust's second build is also "adjusted": what a
Rust programmer would change for speed, as each .rs file says. A build that prints something else
than the others, fails or takes longer than LIMIT seconds is shown as such.

    python3 scripts/rivals.py                    # every program
    python3 scripts/rivals.py --only intmap,sort # some of them
    python3 scripts/rivals.py --surf path/to/surf.exe --runs 3

Rivals that aren't installed are left out. Only the standard library of Python 3.8 or later.
"""
import argparse
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ["bytes", "intmap", "sort", "strings", "wordcount", "trees", "sieve", "mandelbrot", "nbody", "heapsort", "sum", "text", "hello"]
WINDOWS = os.name == "nt"
EXE = ".exe" if WINDOWS else ""
LIMIT = 60
CORE = 2


def msvc():
    """MSVC's cl and the environment it needs, or None."""
    if not WINDOWS:
        return None
    where = Path(os.environ.get("ProgramFiles(x86)", "")) / "Microsoft Visual Studio/Installer/vswhere.exe"
    if not where.exists():
        return None
    found = subprocess.run([str(where), "-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"], capture_output=True, text=True).stdout.split("\n")[0].strip()
    script = Path(found) / "VC/Auxiliary/Build/vcvars64.bat"
    if not found or not script.exists():
        return None
    out = subprocess.run(f'"{script}" >nul && set', shell=True, capture_output=True, text=True).stdout
    env = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
    cl = shutil.which("cl", path=env.get("Path") or env.get("PATH"))
    return (cl, env) if cl else None


def builds(surf):
    """The builds to compare: (heading, function giving the command and its environment)."""
    made = []

    def surf_build(*flags):
        return lambda p, v, out: ([surf, "-O3", *flags, "-D", f"VARIANT={v}", "-o", out, f"{p}.sf"], None)

    made.append(("Surf", surf_build()))
    made.append(("Surf avx2", surf_build("--cpu", "avx2")))
    gcc = os.environ.get("MINGW_CC") or (next((c for c in (r"C:\msys64\ucrt64\bin\gcc.exe", r"C:\msys64\mingw64\bin\gcc.exe") if Path(c).exists()), None) if WINDOWS else None) or shutil.which("gcc")
    if gcc:
        env = dict(os.environ, PATH=str(Path(gcc).parent) + os.pathsep + os.environ["PATH"])
        c = lambda *flags: lambda p, v, out: ([gcc, "-O3", *flags, "-s", "-w", f"-DVARIANT={v}", f"{p}.c", "-o", out], env)
        made += [("gcc", c()), ("gcc avx2", c("-march=x86-64-v3"))]
    cl = msvc()
    if cl:
        m = lambda *flags: lambda p, v, out: ([cl[0], "/nologo", "/O2", *flags, "/w", f"/DVARIANT={v}", f"{p}.c", f"/Fo{out}.obj", f"/Fe{out}"], cl[1])
        made += [("MSVC", m()), ("MSVC avx2", m("/arch:AVX2"))]
    if shutil.which("rustc"):
        target = ["+stable-x86_64-pc-windows-msvc", "--target", "x86_64-pc-windows-msvc"] if WINDOWS else []
        r = lambda *flags: lambda p, v, out: (["rustc", *target, "-Awarnings", "-Copt-level=3", "-Cstrip=symbols", *flags, *(["--cfg", "variant"] if v else []), f"{p}.rs", "-o", out], None)
        made += [("Rust", r()), ("Rust adjusted", r("-Ctarget-cpu=x86-64-v3", "--cfg", "adjusted"))]
    return made


def run(exe):
    """One run: (milliseconds, most memory held in MB, what it printed), or a word for what went wrong."""
    start = time.perf_counter()
    p = subprocess.Popen([exe], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    if WINDOWS:
        import ctypes
        from ctypes import wintypes
        ctypes.windll.kernel32.SetProcessAffinityMask(wintypes.HANDLE(int(p._handle)), ctypes.c_size_t(1 << CORE))
        try:
            out, _ = p.communicate(timeout=LIMIT)
        except subprocess.TimeoutExpired:
            p.kill()
            p.communicate()
            return "too slow"
        took = (time.perf_counter() - start) * 1000

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [(n, ctypes.c_size_t) for n in ("peak", "now", "a", "b", "c", "d", "page", "peak_page")]
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        ctypes.windll.psapi.GetProcessMemoryInfo(wintypes.HANDLE(int(p._handle)), ctypes.byref(counters), counters.cb)
        memory = counters.peak / 1e6
        code = p.returncode
    else:
        os.sched_setaffinity(p.pid, {CORE})
        out = p.stdout.read()
        _, status, usage = os.wait4(p.pid, 0)
        took = (time.perf_counter() - start) * 1000
        memory, code = usage.ru_maxrss * 1024 / 1e6, status
    return (took, memory, out.decode().strip()) if code == 0 else "fails"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--surf", help="the surf executable to use")
    parser.add_argument("--only", help="these programs only, with commas between")
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    programs = args.only.split(",") if args.only else PROGRAMS
    surf = str(Path(args.surf).resolve()) if args.surf else None
    if not surf:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
        surf = str(Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release" / f"surf{EXE}")
    made = builds(surf)
    times, memories, sizes = [], [], []
    with tempfile.TemporaryDirectory() as tmp:
        for p in programs:
            for v in (0, 1):
                exes, results = {}, {}
                for name, command in made:
                    out = str(Path(tmp) / f"{p}{v}-{name.replace(' ', '-')}{EXE}")
                    line, env = command(p, v, out)
                    done = subprocess.run(line, cwd=ROOT / "bench" / p, env=env, capture_output=True, text=True)
                    if done.returncode == 0:
                        exes[name] = out
                    else:
                        results[name] = "doesn't build"
                        print(f"{p} ({name}): {(done.stderr or done.stdout).strip()[:400]}", file=sys.stderr)
                runs = {name: [] for name in exes}
                for _ in range(args.runs):
                    for name, exe in exes.items():
                        if name not in results:
                            r = run(exe)
                            if isinstance(r, str):
                                results[name] = r
                            else:
                                runs[name].append(r)
                said = {name: r[0][2] for name, r in runs.items() if r}
                right = statistics.mode(said.values())
                label = p + (" (variation)" if v else "")
                rows = [[label], [label], [label]]
                for name, _ in made:
                    if name not in results and said[name] != right:
                        results[name] = "wrong"
                    if name in results:
                        cells = [results[name]] * 3
                    else:
                        cells = [f"{statistics.median(r[0] for r in runs[name]):,.0f}", f"{max(r[1] for r in runs[name]):,.0f}", f"{Path(exes[name]).stat().st_size / 1000:,.0f}"]
                    for row, cell in zip(rows, cells):
                        row.append(cell)
                for table, row in zip((times, memories, sizes), rows):
                    table.append(row)
                print(" | ".join(rows[0]), file=sys.stderr, flush=True)
    heading = "| Program | " + " | ".join(name for name, _ in made) + " |\n|---|" + "---:|" * len(made)
    for title, table in (("Milliseconds", times), ("Most memory held, MB", memories), ("Executable file, KB", sizes)):
        print(f"{title}:\n\n{heading}")
        print("\n".join("| " + " | ".join(row) + " |" for row in table) + "\n")


if __name__ == "__main__":
    main()
