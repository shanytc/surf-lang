#!/usr/bin/env python3
"""Compare Surf with its rivals, Rust, gcc, MSVC, FTLC, Blood and Zig, on the programs in bench/: each written in
Surf, C, Rust, Blood and Zig as programs in that language are, all printing the same.

For each program, and a variation of it (VARIANT=1: other data, so that a win isn't one lucky
case), it measures the time a run takes (milliseconds, the median of RUNS, pinned to one core, the
builds run in turns), the most memory it holds, and the size of the executable file, for each
compiler at the same level and for the same kind of CPU: a table for each pair of those. Rust's
second build is "adjusted": what a Rust programmer would change for speed, as each .rs file says. A build that prints something else
than the others, fails or takes longer than LIMIT seconds is shown as such. Blood is looked for in
target/rivals_src/blood/bin; it builds for CPUs with AVX2 unless BLOOD_CPU=generic is set, as it is here for
the tables of SSE2.

    python3 scripts/rivals.py                    # every program
    python3 scripts/rivals.py --only intmap,sort # some of them
    python3 scripts/rivals.py --levels O0,O1,O2,O3,Os --cpus sse2,avx2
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
PROGRAMS = ["bytes", "fib", "intmap", "sort", "strings", "wordcount", "trees", "sieve", "mandelbrot", "nbody", "heapsort", "sum", "text", "records", "queues", "algorithms", "random", "hello"]
WINDOWS = os.name == "nt"
EXE = ".exe" if WINDOWS else ""
LIMIT = 60
# (the core each run is pinned to: `--core`, or one in the last half, away from the first few, which
# the system and other programs use most, and in many CPUs with a cache of its own)
CORE = (os.cpu_count() or 4) * 5 // 8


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


# each level: Surf's and gcc's own flag, MSVC's nearest and Rust's. (MSVC has no /O3: /O2 is its
# fastest, and /O1 its smallest, so each stands for two of the others'.)
LEVELS = {
    "O0": ("-O0", "-O0", "/Od", "0", ["--dev"], "-O0", "Debug"),
    "O1": ("-O1", "-O1", "/O1", "1", ["--release", "--opt=1"], "-O3", "ReleaseFast"),
    "O2": ("-O2", "-O2", "/O2", "2", ["--release", "--opt=2"], "-O3", "ReleaseFast"),
    "O3": ("-O3", "-O3", "/O2", "3", ["--release"], "-O3", "ReleaseFast"),
    "Os": ("-Os", "-Os", "/O1", "z", ["--release", "--opt=s"], "-Os", "ReleaseSmall"),
}
# (FTLC's -O1 and -O2 are its -O3; Zig has one build for speed and one for size)
# each kind of CPU: Surf's flags, gcc's, MSVC's and Rust's, and what Blood finds in its environment. (gcc would round a multiplication and an
# addition once where the CPU can, which prints other last digits than the rest: not here)
CPUS = {
    "sse2": ([], [], [], [], {"BLOOD_CPU": "generic"}, ["-march=x86-64"], "x86_64"),
    "avx2": (["--cpu", "avx2"], ["-march=x86-64-v3", "-ffp-contract=off"], ["/arch:AVX2"], ["-Ctarget-cpu=x86-64-v3"], {}, ["-march=x86-64-v3", "-ffp-contract=off"], "x86_64_v3"),
}


def written_in(p):
    """What program `p` is for a C compiler: C, or C++ (where the job is C++'s own library's)."""
    return "cpp" if (ROOT / "bench" / p / f"{p}.cpp").exists() else "c"


def builds(surf, level, cpu):
    """The builds to compare at `level` for `cpu`: (heading, function giving the command and its environment)."""
    made = []
    (surf_level, gcc_level, cl_level, rust_level, blood_level, ftlc_level, zig_level), (surf_cpu, gcc_cpu, cl_cpu, rust_cpu, blood_cpu, ftlc_cpu, zig_cpu) = LEVELS[level], CPUS[cpu]
    made.append((f"Surf {surf_level}", lambda p, v, out: ([surf, surf_level, "--clean", *surf_cpu, "-D", f"VARIANT={v}", "-o", out, f"{p}.sf"], None)))
    gcc = os.environ.get("MINGW_CC") or (next((c for c in (r"C:\msys64\ucrt64\bin\gcc.exe", r"C:\msys64\mingw64\bin\gcc.exe") if Path(c).exists()), None) if WINDOWS else None) or shutil.which("gcc")
    if gcc:
        env = dict(os.environ, PATH=str(Path(gcc).parent) + os.pathsep + os.environ["PATH"])
        # (C++'s library is a .dll beside the program, which makes gcc's file the smallest it can be: found by this)
        os.environ["PATH"] = str(Path(gcc).parent) + os.pathsep + os.environ["PATH"]
        gpp = str(Path(gcc).with_name(Path(gcc).name.replace("gcc", "g++")))
        made.append((f"gcc {gcc_level}", lambda p, v, out: ([*([gpp, "-std=c++20"] if written_in(p) == "cpp" else [gcc]), gcc_level, *gcc_cpu, "-s", "-w", f"-DVARIANT={v}", f"{p}.{written_in(p)}", "-o", out], env)))
    cl = msvc()
    if cl:
        made.append((f"MSVC {cl_level}", lambda p, v, out: ([cl[0], "/nologo", cl_level, *cl_cpu, "/w", *(["/std:c++20", "/EHsc"] if written_in(p) == "cpp" else []), f"/DVARIANT={v}", f"{p}.{written_in(p)}", f"/Fo{out}.obj", f"/Fe{out}"], cl[1])))
    if shutil.which("rustc"):
        target = ["+stable-x86_64-pc-windows-msvc", "--target", "x86_64-pc-windows-msvc"] if WINDOWS else []
        r = lambda *flags: lambda p, v, out: (["rustc", *target, "-Awarnings", f"-Copt-level={rust_level}", "-Cstrip=symbols", *rust_cpu, *flags, *(["--cfg", "variant"] if v else []), f"{p}.rs", "-o", out], None)
        made += [(f"Rust {rust_level}", r()), (f"Rust {rust_level} adjusted", r("--cfg", "adjusted"))]
    ftlc = ROOT / "target" / "rivals_src" / "ftlc" / f"ftlc{EXE}"
    if ftlc.exists():
        made.append((f"FTLC {ftlc_level}", lambda p, v, out: ([str(ftlc), ftlc_level, *ftlc_cpu, "-w", f"-DVARIANT={v}", f"{p}.{written_in(p)}", "-o", out], None)))

    def package_of(p, v, out, language):
        """A folder of the program's own with its source, the variation's setting written in: Blood and Zig have no settings from outside."""
        package = Path(out + ".package")
        (package / "src").mkdir(parents=True, exist_ok=True)
        text = (ROOT / "bench" / p / f"{p}.{language}").read_text(encoding="utf-8")
        if v:
            text = text.replace("const VARIANT: bool = false", "const VARIANT: bool = true").replace("const VARIANT = false;", "const VARIANT = true;")
        (package / "src" / f"main.{language}").write_text(text, encoding="utf-8")
        return package

    zig = next(iter(sorted((ROOT / "target" / "rivals_src" / "zig").glob(f"*/zig{EXE}"))), None)
    if zig:
        def zig_build(p, v, out):
            # (a cache of its own, new for each program)
            package = package_of(p, v, out, "zig")
            return [str(zig), "build-exe", "src/main.zig", "-O", zig_level, "-fstrip", "-mcpu", zig_cpu, "--cache-dir", str(package / "cache"), f"-femit-bin={out}"], None, package
        made.append((f"Zig {zig_level}", zig_build))
    blood = ROOT / "target" / "rivals_src" / "blood" / "bin" / f"blood{EXE}"
    if blood.exists() and (cl or not WINDOWS):
        blood_env = {**{k: x for k, x in (cl[1] if WINDOWS else os.environ).items() if k != "BLOOD_CPU"}, **blood_cpu}

        def blood_build(p, v, out):
            # (a database of its own, made anew)
            package = package_of(p, v, out, "blood")
            (package / "package.blood").write_text('Package { name: "bench" }\n')
            return [str(blood), "build", "bench.main", *blood_level, "--db", str(package / "db"), "-o", out], blood_env, package
        made.append((f"Blood {blood_level[-1]}", blood_build))
    return made


def run(exe):
    """One run: (milliseconds, most memory held in MB, what it printed), or a word for what went wrong."""
    start = time.perf_counter()
    p = subprocess.Popen([exe], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, **({"creationflags": subprocess.HIGH_PRIORITY_CLASS} if WINDOWS else {}))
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
    return (took, memory, out.decode().replace("\r\n", "\n").strip()) if code == 0 else "fails"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--surf", help="the surf executable to use")
    parser.add_argument("--only", help="these programs only, with commas between")
    parser.add_argument("--rivals", help="these rivals only (gcc,msvc,rust,ftlc,zig,blood), with commas between")
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--levels", default="O3,Os", help=f"of {','.join(LEVELS)}, with commas between")
    parser.add_argument("--cpus", default="sse2,avx2", help=f"of {','.join(CPUS)}, with commas between")
    parser.add_argument("--core", type=int, default=CORE, help="the core each run is pinned to: a quiet one")
    args = parser.parse_args()
    globals()["CORE"] = args.core
    programs = args.only.split(",") if args.only else PROGRAMS
    surf = str(Path(args.surf).resolve()) if args.surf else None
    if not surf:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
        surf = str(Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release" / f"surf{EXE}")
    for level in args.levels.split(","):
        for cpu in args.cpus.split(","):
            compare(surf, programs, level, cpu, args.runs, args.rivals and args.rivals.split(","))


def compare(surf, programs, level, cpu, times_run, rivals=None):
    """The tables for one level and kind of CPU."""
    print(f"{level}, {cpu}", file=sys.stderr, flush=True)
    made = [m for m in builds(surf, level, cpu) if not rivals or m[0].split()[0].lower() in ["surf", *rivals]]
    times, memories, sizes, build_times = [], [], [], []
    with tempfile.TemporaryDirectory() as tmp:
        for p in programs:
            for v in (0, 1):
                exes, results, took = {}, {}, {}
                for name, command in made:
                    language = {"Blood": "blood", "Zig": "zig"}.get(name.split()[0])
                    if language and not (ROOT / "bench" / p / f"{p}.{language}").exists():
                        results[name] = "-"
                        continue
                    out = str(Path(tmp) / f"{p}{v}-{name.replace(' ', '-').replace('/', '')}{EXE}")
                    line, env, *folder = command(p, v, out)
                    # (built three times, the quickest counted: the first reads the compiler from the disk;
                    # Blood and Zig, which keep what they made, once)
                    for _ in range(1 if folder else 3):
                        start = time.perf_counter()
                        done = subprocess.run(line, cwd=folder[0] if folder else ROOT / "bench" / p, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace")
                        took[name] = min(took.get(name, 1e9), time.perf_counter() - start)
                    if done.returncode == 0:
                        exes[name] = out
                    else:
                        results[name] = "doesn't build"
                        print(f"{p} ({name}): {(done.stderr or done.stdout).strip()[:400]}", file=sys.stderr)
                # (once before: a virus scanner looks at a new program the first time it runs, in the program's own
                # time and memory)
                for exe in exes.values():
                    run(exe)
                runs = {name: [] for name in exes}
                for _ in range(times_run):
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
                rows = [[label], [label], [label], [label]]
                for name, _ in made:
                    if name not in results and said[name] != right:
                        results[name] = "wrong"
                    if name in results:
                        cells = [results[name]] * 4
                    else:
                        cells = [f"{statistics.median(r[0] for r in runs[name]):,.0f}", f"{statistics.median(r[1] for r in runs[name]):,.1f}", f"{Path(exes[name]).stat().st_size / 1000:,.0f}", f"{took[name] * 1000:,.0f}"]
                    for row, cell in zip(rows, cells):
                        row.append(cell)
                for table, row in zip((times, memories, sizes, build_times), rows):
                    table.append(row)
                print(" | ".join(rows[0]), file=sys.stderr, flush=True)
    # (the CPU at the head of each column too: every program of a table is made for the same)
    heading = "| Program | " + " | ".join(f"{name}, {cpu.upper()}" for name, _ in made) + " |\n|---|" + "---:|" * len(made)
    for title, table in (("Milliseconds", times), ("Most memory held, MB", memories), ("Executable file, KB", sizes), ("Milliseconds to build", build_times)):
        print(f"{title}, -{level}, every program made for {cpu.upper()}:\n\n{heading}")
        print("\n".join("| " + " | ".join(row) + " |" for row in table) + "\n")
    if cpu == "sse2" and any(name.startswith("MSVC") for name, _ in made):
        print("(MSVC's own library looks for AVX2 as it runs, to copy memory with; the program's code is SSE2's.)\n")


if __name__ == "__main__":
    main()
