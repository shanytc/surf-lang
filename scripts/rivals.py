#!/usr/bin/env python3
"""Compare Surf with its rivals, Rust, gcc, g++, clang, MSVC, FTLC, Blood and Zig, on the programs in bench/: each written in
Surf, C, Rust, Blood and Zig as programs in that language are, all printing the same. (gcc and g++ are MinGW's on Windows;
g++ builds the C programs as C++, and those in C++ are the same for both.)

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
    python3 scripts/rivals.py --levels O0,O1,O2,O3,Os --cpus any,avx2
    python3 scripts/rivals.py --surf path/to/surf.exe --runs 3
    python3 scripts/rivals.py --levels O2 --cpus any --readme   # and put them in README.md and docs/benchmarks.md
    python3 scripts/rivals.py --again            # the rivals measured anew too

Each rival is measured once: its numbers are kept in target/rivals_known.json and used until its compiler, its flags or
the program's source is another. Only Surf is built and run each time.

Rivals that aren't installed are left out. Only the standard library of Python 3.8 or later.
"""
import argparse
import datetime
import hashlib
import json
import math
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
# (the last run's numbers for the README)
SAVED = ROOT / "target" / "rivals.json"
# (what each rival's programs took, by `known_as`)
KNOWN = ROOT / "target" / "rivals_known.json"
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


def clang():
    """The newest clang here (`CLANG` names another), or None."""
    if os.environ.get("CLANG"):
        return os.environ["CLANG"]
    found = [shutil.which("clang")]
    if WINDOWS:
        roots = [Path(os.environ.get(p, "")) for p in ("ProgramFiles", "ProgramFiles(x86)")]
        found += [str(c) for r in roots for c in (r / "LLVM/bin/clang.exe", *r.glob("Microsoft Visual Studio/*/*/VC/Tools/Llvm/x64/bin/clang.exe")) if c.exists()]

    def version(c):
        said = subprocess.run([c, "-dumpversion"], capture_output=True, text=True).stdout.strip()
        return tuple(int(n) if n.isdigit() else 0 for n in said.split("."))
    return max((c for c in found if c), key=version, default=None)


# each level: Surf's and gcc's own flag (clang takes the same), MSVC's nearest and Rust's. (MSVC has no /O3: /O2 is its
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
# (`any`: a program that runs on every 64-bit CPU, as each compiler makes one unless told otherwise. Surf's and MSVC's look at the CPU as they run,
# and do loops with AVX2 (MSVC's with SSE4.2) where it has it; the others' use SSE2 alone. `sse2`: Surf's too)
CPUS = {
    "any": ([], [], [], [], {"BLOOD_CPU": "generic"}, ["-march=x86-64"], "x86_64"),
    "sse2": (["--cpu", "sse2"], [], [], [], {"BLOOD_CPU": "generic"}, ["-march=x86-64"], "x86_64"),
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
        # (C as C++: what's an error there and not in C is a warning, and off)
        made.append((f"g++ {gcc_level}", lambda p, v, out: ([gpp, *(["-std=c++20"] if written_in(p) == "cpp" else ["-xc++", "-fpermissive", "-Drestrict=__restrict"]), gcc_level, *gcc_cpu, "-s", "-w", f"-DVARIANT={v}", f"{p}.{written_in(p)}", "-o", out], env)))
    cl, newest = msvc(), clang()
    if newest and (cl or not WINDOWS):
        # (on Windows with MSVC's own libraries, as clang is made to; those are in no table of symbols to leave out)
        cpp = str(Path(newest).with_name(Path(newest).name.replace("clang", "clang++")))
        made.append((f"clang {gcc_level}", lambda p, v, out: ([*([cpp, "-std=c++20"] if written_in(p) == "cpp" else [newest]), gcc_level, *gcc_cpu, *([] if WINDOWS else ["-s", "-lm"]), "-w", f"-DVARIANT={v}", f"{p}.{written_in(p)}", "-o", out], cl[1] if cl else None)))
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


# (Linux says the most memory a process held since its parent made it, so a program that holds less than Python would seem to
# hold what Python does: it's started by this, which holds next to nothing)
STARTER = r"""
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
int main(int n, char **a) {
    pid_t p = vfork();
    if (p == 0) { execv(a[2], a + 2); _exit(127); }
    int status; struct rusage u;
    wait4(p, &status, 0, &u);
    FILE *f = fopen(a[1], "w");
    fprintf(f, "0 %ld %d", u.ru_maxrss, status);
    fclose(f);
    return 0;
}
"""


def starter():
    """The folder with the programs that start the others on Linux and macOS, `start` and `held` (see `start.c`), built once."""
    if not hasattr(starter, "made"):
        folder = Path(tempfile.mkdtemp())
        if sys.platform == "darwin":
            (folder / "start.c").write_text(STARTER)
            subprocess.run(["cc", "-O2", str(folder / "start.c"), "-o", str(folder / "start")], check=True)
        else:
            alone = ["-O1", "-static", "-nostdlib", "-fno-stack-protector", "-Wl,-z,noseparate-code", "-Wl,--build-id=none", "-s"]
            for name, more in (("start", []), ("held", ["-DHELD"])):
                subprocess.run(["cc", *alone, *more, str(ROOT / "scripts" / "start.c"), "-o", str(folder / name)], check=True)
        starter.made = folder
    return starter.made


def run(exe, how="start"):
    """One run: (milliseconds, most memory held in MB, what it printed), or a word for what went wrong. (With `held`, on
    Linux: what's held as it ends, to the page, which its count of the most isn't for a small program.)"""
    if not WINDOWS:
        folder = starter()
        pinned = {"preexec_fn": lambda: os.sched_setaffinity(0, {CORE})} if hasattr(os, "sched_setaffinity") else {}
        start = time.perf_counter()
        try:
            out = subprocess.run([str(folder / how), str(folder / "said"), exe], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=LIMIT, **pinned).stdout
        except subprocess.TimeoutExpired:
            return "too slow"
        took = (time.perf_counter() - start) * 1000
        own, held, status = map(int, (folder / "said").read_text().split()[:3])
        # (the program's own time, without that of starting the one that starts it)
        took = own / 1e6 or took
        # (KB on Linux, bytes on macOS)
        memory = held / 1e6 if sys.platform == "darwin" else held * 1024 / 1e6
        return (took, memory, out.decode().strip()) if status == 0 else "fails"
    start = time.perf_counter()
    p = subprocess.Popen([exe], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, creationflags=subprocess.HIGH_PRIORITY_CLASS)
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
    return (took, memory, out.decode().replace("\r\n", "\n").strip()) if code == 0 else "fails"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--surf", help="the surf executable to use")
    parser.add_argument("--only", help="these programs only, with commas between")
    parser.add_argument("--rivals", help="these rivals only (gcc,g++,clang,msvc,rust,ftlc,zig,blood), with commas between")
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--levels", default="O3,Os", help=f"of {','.join(LEVELS)}, with commas between")
    parser.add_argument("--cpus", default="any,avx2", help=f"of {','.join(CPUS)}, with commas between")
    parser.add_argument("--core", type=int, default=CORE, help="the core each run is pinned to: a quiet one")
    parser.add_argument("--readme", action="store_true", help="write the tables into docs/benchmarks.md and what they come to into README.md (every program and rival, at one level and for one kind of CPU)")
    parser.add_argument("--saved", action="store_true", help="with --readme: the numbers of the last run, not new ones")
    parser.add_argument("--again", action="store_true", help="measure the rivals anew too, not only Surf")
    args = parser.parse_args()
    if args.readme and (args.only or args.rivals or "," in args.levels + args.cpus):
        sys.exit("--readme writes every program's numbers against every rival, at one level and for one kind of CPU")
    globals()["CORE"] = args.core
    if args.readme and args.saved:
        return write_readme(**json.loads(SAVED.read_text(encoding="utf-8")))
    programs = args.only.split(",") if args.only else PROGRAMS
    surf = str(Path(args.surf).resolve()) if args.surf else None
    if not surf:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
        surf = str(Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release" / f"surf{EXE}")
    for level in args.levels.split(","):
        for cpu in args.cpus.split(","):
            measured = compare(surf, programs, level, cpu, args.runs, args.rivals and args.rivals.split(","), args.again)
            if args.readme:
                numbers = {"measured": measured, "level": level, "cpu": cpu, "times_run": args.runs}
                SAVED.write_text(json.dumps(numbers), encoding="utf-8")
                write_readme(**numbers)


def known_as(p, v, name, level, cpu, line, tmp):
    """What a rival's numbers are kept by: the program and setting, and what they'd be others with (its source, flags and compiler)."""
    compiler = Path(shutil.which(line[0])).stat()
    made_by = "\0".join([*(part.replace(str(tmp), "") for part in line[1:]), str(compiler.st_size), str(int(compiler.st_mtime))])
    return f"{known_before(sys.platform, p, v, name, level, cpu)} {hashlib.sha1(made_by.encode()).hexdigest()[:12]}"


def known_before(platform, p, v, name, level, cpu):
    """The same without the flags and the compiler: numbers from the tables made before they were kept."""
    kinds = {"Rust": ["rs"], "Zig": ["zig"], "Blood": ["blood"]}.get(name.split()[0], ["c", "cpp", "h"])
    said = hashlib.sha1()
    for source in sorted(f for kind in kinds for f in (ROOT / "bench" / p).glob(f"*.{kind}")):
        said.update(source.read_bytes().replace(b"\r\n", b"\n"))
    # (the rivals' programs for any CPU are those for SSE2)
    return f"{platform} {p} {v} {name} -{level} {'sse2' if cpu == 'any' else cpu} {said.hexdigest()[:12]}"


def compare(surf, programs, level, cpu, times_run, rivals=None, again=False):
    """The tables for one level and kind of CPU."""
    known = json.loads(KNOWN.read_text(encoding="utf-8")) if KNOWN.exists() else {}
    print(f"{level}, {cpu}", file=sys.stderr, flush=True)
    made = [m for m in builds(surf, level, cpu) if not rivals or m[0].split()[0].lower() in ["surf", *rivals]]
    times, memories, sizes, build_times = [], [], [], []
    with tempfile.TemporaryDirectory() as tmp:
        for p in programs:
            for v in (0, 1):
                exes, results, took, keys, kept = {}, {}, {}, {}, {}
                for name, command in made:
                    language = {"Blood": "blood", "Zig": "zig"}.get(name.split()[0])
                    if language and not (ROOT / "bench" / p / f"{p}.{language}").exists():
                        results[name] = "-"
                        continue
                    out = str(Path(tmp) / f"{p}{v}-{name.replace(' ', '-').replace('/', '')}{EXE}")
                    line, env, *folder = command(p, v, out)
                    if not shutil.which(line[0]):
                        results[name] = "--"
                        print(f"{p} ({name}): there's no {line[0]} here", file=sys.stderr)
                        continue
                    if not name.startswith("Surf"):
                        keys[name] = known_as(p, v, name, level, cpu, line, tmp)
                        before = known.get(keys[name]) or known.get(known_before(sys.platform, p, v, name, level, cpu))
                        if before and not again:
                            kept[name] = before
                            continue
                    # (built three times, the quickest counted: the first reads the compiler from the disk;
                    # Blood and Zig, which keep what they made, once)
                    for _ in range(1 if folder else 3):
                        start = time.perf_counter()
                        done = subprocess.run(line, cwd=folder[0] if folder else ROOT / "bench" / p, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace")
                        took[name] = min(took.get(name, 1e9), time.perf_counter() - start)
                    # (what Blood and Zig keep of a build takes up to 50 MB for each program)
                    if folder:
                        shutil.rmtree(folder[0], ignore_errors=True)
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
                memory = {name: statistics.median(r[1] for r in of) for name, of in runs.items() if of}
                if sys.platform == "linux":
                    # (Linux's count of the most leaves out up to 256 KB of each kind of memory)
                    memory.update((name, max(most, run(exes[name], "held")[1])) for name, most in memory.items() if most < 8)
                said = {name: hashlib.sha1(r[0][2].encode()).hexdigest() for name, r in runs.items() if r}
                # (the same program prints the same each time it's run: one that doesn't is wrong, whatever it printed first)
                unsteady = [name for name, r in runs.items() if len({printed for _, _, printed in r}) > 1]
                said.update((name, numbers["said"]) for name, numbers in kept.items() if numbers["said"])
                right = statistics.mode(said.values()) if said else None
                label = p + (" (variation)" if v else "")
                rows = [[label], [label], [label], [label]]
                for name, _ in made:
                    if name not in results and (name in unsteady or said.get(name, right) != right):
                        results[name] = "wrong"
                    if name in results:
                        cells = [results[name]] * 4
                    else:
                        numbers = kept.get(name) or {"ms": statistics.median(r[0] for r in runs[name]), "memory": memory[name], "size": Path(exes[name]).stat().st_size / 1000,
                                                     "build": took[name] * 1000, "said": said[name], "runs": times_run, "day": datetime.date.today().isoformat()}
                        if name in keys and name not in kept:
                            known[keys[name]] = numbers
                        ms, most, size = numbers["ms"], numbers["memory"], numbers["size"]
                        cells = [f"{ms:,.{int(ms < 10)}f}", f"{most:,.{1 + int(most < 1)}f}", f"{size:,.{int(size < 10)}f}", f"{numbers['build']:,.0f}"]
                    for row, cell in zip(rows, cells):
                        row.append(cell)
                for table, row in zip((times, memories, sizes, build_times), rows):
                    table.append(row)
                # (after each program: a run that's stopped keeps what it has)
                KNOWN.write_text(json.dumps(known, indent=0, sort_keys=True), encoding="utf-8")
                print(" | ".join(rows[0]), file=sys.stderr, flush=True)
    # (the CPU at the head of each column too: every program of a table is made for the same)
    heading = "| Program | " + " | ".join(f"{name}, {made_for(name, cpu)}" for name, _ in made) + " |\n|---|" + "---:|" * len(made)
    for title, table in (("Milliseconds", times), ("Most memory held, MB", memories), ("Executable file, KB", sizes), ("Milliseconds to build", build_times)):
        print(f"{title}, -{level}, every program made for {'any 64-bit CPU' if cpu == 'any' else cpu.upper()}:\n\n{heading}")
        print("\n".join("| " + " | ".join(row) + " |" for row in table) + "\n")
    if cpu != "avx2":
        print(f"({LOOKS})\n")
    return [name for name, _ in made], {"time": times, "memory": memories, "size": sizes, "build": build_times}


LOOKS = "SSE2+: the program runs on every 64-bit CPU, and looks as it runs whether it has more: Surf's loops then use AVX2, MSVC's SSE4.2, and its library AVX2. The other compilers' programs use SSE2 alone unless they're told of the CPU."


def made_for(name, cpu):
    """What the programs of the compiler `name` starts with use, at setting `cpu`: at the head of its column."""
    looks = name.startswith("MSVC") and cpu != "avx2" or name.startswith("Surf") and cpu == "any"
    return "SSE2+" if looks else {"any": "SSE2"}.get(cpu, cpu.upper())


def number(cell):
    """The number in a table's cell, or None (a program that isn't there, or that failed)."""
    try:
        return float(cell.replace(",", ""))
    except ValueError:
        return None


def standing(rows):
    """How many of `rows` Surf (its first numbers) wins, ties and loses against the best of the others: a tie is a difference below 1%.
    (A program that prints anything but the right result has no number, however fast it is: Surf wins against it, and loses where
    it's Surf's own.)"""
    won = tied = lost = 0
    for row in rows:
        own, others = number(row[1]), [n for n in map(number, row[2:]) if n is not None]
        if own is None or not others:
            lost += own is None
            won += own is not None and "wrong" in row[2:]
            continue
        best = min(others)
        won, tied, lost = won + (own < best * 0.99), tied + (best * 0.99 <= own <= best * 1.01), lost + (own > best * 1.01)
    return won, tied, lost


def times_surf(rows, column):
    """What the compiler in `column` takes for each 1 that Surf does: the geometric mean over the rows both have."""
    ratios = [math.log(theirs / own) for row in rows for own, theirs in [(number(row[1]), number(row[column]))] if own and theirs]
    return math.exp(sum(ratios) / len(ratios)) if ratios else None


def written_between(path, name, lines):
    """`lines` put in the file at `path` between its marks `<!-- name:start -->` and `<!-- name:end -->`."""
    text = path.read_bytes().decode()
    newline = "\r\n" if "\r\n" in text else "\n"
    text = text.replace("\r\n", "\n")
    start, end = f"<!-- {name}:start -->\n", f"<!-- {name}:end -->"
    if start not in text or end not in text:
        sys.exit(f"{path.name} has no `{start.strip()}` ... `{end}` section")
    before, rest = text.split(start, 1)
    text = before + start + "\n".join(lines) + "\n" + end + rest.split(end, 1)[1]
    path.write_bytes(text.replace("\n", newline).encode())
    print(f"(written into {path.relative_to(ROOT)})")


def write_readme(measured, level, cpu, times_run):
    """What the tables come to (what Surf loses too) and the programs' speed in README.md, and every number in docs/benchmarks.md."""
    names, tables = measured
    short = [name.split()[0] + ("+" if name.endswith("adjusted") else "") for name in names]
    flags = ", ".join(f"{s} `{n.split()[1]}`" for s, n in zip(short, names) if not s.endswith("+"))
    kinds = [("time", "Speed", "milliseconds a run takes"), ("memory", "Memory", "the most a run holds at once, MB"), ("size", "File size", "the program's file, KB"), ("build", "Build time", "milliseconds to compile it")]

    def table_of(kind, up, variations):
        lines = [f"| Program | {' | '.join(short)} |", "|---|" + "---:|" * len(short)]
        for row in tables[kind]:
            name, *varied = row[0].split(" ", 1)
            if varied and not variations:
                continue
            best = min((n for n in map(number, row[1:]) if n is not None), default=None)
            cells = [f"**{c}**" if number(c) is not None and number(c) == best else c for c in row[1:]]
            lines.append(f"| [{name}]({up}bench/{name}){' ' + varied[0] if varied else ''} | " + " | ".join(cells) + " |")
        return lines

    how = (f"Flags: {flags}, {'each as it makes a program for any 64-bit CPU. ' + LOOKS if cpu == 'any' else f'for the same kind of CPU ({cpu.upper()}).'} Each number is the median of {times_run} runs on one core of the same machine (64-bit Windows); "
           "build times are the quickest of three clean builds (Zig and Blood: one). Rust+ is Rust with what a Rust programmer would change for speed.")
    rows = len(tables["time"])
    front = [f"{rows // 2} programs, each with a variation on other data, so {rows} results for each compiler. Surf against the best of the others in each (a difference below 1% is a tie):", "",
             "| | Won | Tied | Lost |", "|---|---:|---:|---:|"]
    front += [f"| **{title}** | " + " | ".join(map(str, standing(tables[kind]))) + " |" for kind, title, _ in kinds]
    front += ["", "What each compiler's programs take for every 1.00 that Surf's do (geometric mean; above 1.00, Surf is better):", "",
              f"| | {' | '.join(short[1:])} |", "|---|" + "---:|" * (len(short) - 1)]
    for kind, title, _ in kinds:
        ratios = [times_surf(tables[kind], k) for k in range(2, len(short) + 1)]
        front.append(f"| **{title}** | " + " | ".join("-" if r is None else f"{r:.2f}" for r in ratios) + " |")
    front += ["", "Milliseconds a run takes, the quickest in bold:", "", *table_of("time", "", False), "", how]
    written_between(ROOT / "README.md", "rivals", front)
    full = [how]
    for kind, title, what in kinds:
        full += ["", f"### {title}: {what}", "", *table_of(kind, "../", True)]
    written_between(ROOT / "docs" / "benchmarks.md", "rivals", full)


if __name__ == "__main__":
    main()
