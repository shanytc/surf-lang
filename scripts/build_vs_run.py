#!/usr/bin/env python3
"""How long programs take to build against how long they take to run: Surf, gcc, MSVC and Rust, on the
programs in bench/ (see rivals.py, whose builds these are), with gcc = 1.

Both are processor time, of all threads and of every program the compiler starts (its assembler, its
linker), so that a compiler using many threads isn't favoured: a build is given 4 processors, a run 1.
Each is the mean of RUNS, the builds and runs taken in turns: Windows counts a process's time in ticks
of 15.6 ms, which only a mean sees through. The time to build as a clock shows it is there too.

    python3 scripts/build_vs_run.py                      # -O3 and -Os, for any CPU and for AVX2
    python3 scripts/build_vs_run.py --only sort,trees --levels O2 --cpus any --runs 5
    python3 scripts/build_vs_run.py --surf path/to/surf.exe

The summary's numbers are the geometric means of the programs' ratios to gcc's (`hello` is built only).
Only the standard library of Python 3.8 or later.
"""
import argparse
import math
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import rivals

WINDOWS = os.name == "nt"
BUILD_CORES = [rivals.CORE + i for i in range(4)] if rivals.CORE + 4 <= (os.cpu_count() or 4) else list(range(min(4, os.cpu_count() or 1)))

if WINDOWS:
    import ctypes
    from ctypes import wintypes
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.CreateJobObjectW.restype = wintypes.HANDLE
    kernel32.CreateJobObjectW.argtypes = [ctypes.c_void_p, ctypes.c_wchar_p]
    kernel32.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    kernel32.QueryInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.c_void_p]
    kernel32.SetProcessAffinityMask.argtypes = [wintypes.HANDLE, ctypes.c_size_t]
    kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
    ctypes.WinDLL("ntdll").NtResumeProcess.argtypes = [wintypes.HANDLE]

    class Accounting(ctypes.Structure):
        _fields_ = [(n, ctypes.c_int64) for n in ("user", "kernel", "period_user", "period_kernel")] + [(n, wintypes.DWORD) for n in ("faults", "processes", "active", "terminated")]


def cost(line, cores, cwd=None, env=None):
    """(milliseconds of processor time, milliseconds by the clock, exit code, output) of `line` and all it starts."""
    start = time.perf_counter()
    if WINDOWS:
        CREATE_SUSPENDED = 4
        p = subprocess.Popen(line, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=CREATE_SUSPENDED)
        handle, job = int(p._handle), kernel32.CreateJobObjectW(None, None)
        kernel32.SetProcessAffinityMask(handle, sum(1 << c for c in cores))
        if not kernel32.AssignProcessToJobObject(job, handle):
            sys.exit("a job for the processes couldn't be made")
        ctypes.WinDLL("ntdll").NtResumeProcess(handle)
        out, _ = p.communicate()
        took = (time.perf_counter() - start) * 1000
        used = Accounting()
        kernel32.QueryInformationJobObject(job, 1, ctypes.byref(used), ctypes.sizeof(used), None)
        kernel32.CloseHandle(job)
        return (used.user + used.kernel) / 1e4, took, p.returncode, out
    import resource
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    done = subprocess.run(line, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, preexec_fn=lambda: os.sched_setaffinity(0, set(cores)))
    took = (time.perf_counter() - start) * 1000
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return (after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime) * 1000, took, done.returncode, done.stdout


def compare(surf, programs, level, cpu, runs):
    made = rivals.builds(surf, level, cpu)
    names = [name for name, _ in made]
    base = next((i for i, n in enumerate(names) if n.startswith("gcc")), 0)
    builds, clocks, times = {}, {}, {}
    with tempfile.TemporaryDirectory() as tmp:
        for p in programs:
            exes, said = {}, {}
            for i, (name, command) in enumerate(made):
                exes[i] = str(Path(tmp) / f"{p}-{i}{rivals.EXE}")
            spent = {i: ([], [], []) for i in exes}
            # (once first, not counted: files read for the first time)
            for turn in range(-1, runs):
                for i, (name, command) in enumerate(made):
                    line, env = command(p, 0, exes[i])
                    used, took, code, out = cost(line, BUILD_CORES, rivals.ROOT / "bench" / p, env)
                    if code != 0:
                        sys.exit(f"{p} ({name}) doesn't build: {out.decode(errors='replace')[:400]}")
                    if turn >= 0:
                        spent[i][0].append(used)
                        spent[i][1].append(took)
                for i in exes:
                    used, took, code, out = cost([exes[i]], [rivals.CORE])
                    if code != 0:
                        sys.exit(f"{p} ({names[i]}) fails")
                    said[i] = out.decode().replace("\r\n", "\n").strip()
                    if turn >= 0:
                        spent[i][2].append(used)
            if len(set(said.values())) != 1:
                sys.exit(f"{p}: not all print the same")
            mean = lambda k: [sum(spent[i][k]) / runs for i in sorted(exes)]
            builds[p], clocks[p], times[p] = mean(0), mean(1), mean(2)
            print(f"{level} {cpu} {p}: build {[round(b) for b in builds[p]]} run {[round(t) for t in times[p]]}", file=sys.stderr, flush=True)

    def middle(table, i, over):
        """The geometric mean of a compiler's ratios to gcc's."""
        return math.exp(sum(math.log(max(table[p][i], 0.1) / max(table[p][base], 0.1)) for p in over) / len(over))
    ran = [p for p in programs if p != "hello"]
    print(f"### -{level}, every program made for {cpu.upper()}\n")
    print("| | Build, processor time | Build, by the clock | Run |\n|---|---:|---:|---:|")
    for i, name in enumerate(names):
        print(f"| {name} | {middle(builds, i, programs):.2f}x | {middle(clocks, i, programs):.2f}x | {middle(times, i, ran):.2f}x |" if ran else f"| {name} | {middle(builds, i, programs):.2f}x | {middle(clocks, i, programs):.2f}x | |")
    print("\nBuild / run, ms of processor time:\n\n| Program | " + " | ".join(names) + " |\n|---|" + "---:|" * len(names))
    for p in programs:
        print(f"| {p} | " + " | ".join(f"{b:,.0f} / " + ("-" if p == "hello" else f"{t:,.0f}") for b, t in zip(builds[p], times[p])) + " |")
    print(flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--surf", help="the surf executable to use")
    parser.add_argument("--only", help="these programs only, with commas between")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--levels", default="O3,Os", help=f"of {','.join(rivals.LEVELS)}, with commas between")
    parser.add_argument("--cpus", default="any,avx2", help=f"of {','.join(rivals.CPUS)}, with commas between")
    args = parser.parse_args()
    programs = args.only.split(",") if args.only else rivals.PROGRAMS
    surf = str(Path(args.surf).resolve()) if args.surf else None
    if not surf:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=rivals.ROOT, check=True)
        surf = str(Path(os.environ.get("CARGO_TARGET_DIR", rivals.ROOT / "target")) / "release" / f"surf{rivals.EXE}")
    for level in args.levels.split(","):
        for cpu in args.cpus.split(","):
            compare(surf, programs, level, cpu, args.runs)


if __name__ == "__main__":
    main()
