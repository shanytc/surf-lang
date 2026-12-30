#!/usr/bin/env python3
"""Compare what gcc and Surf make of the same programs: the examples written twice, in C and in
Surf as the C is written (examples/<name>/<name>.c and .sf, and Snake's snake.c and plain.sf).

For each program and level it measures the size of the code (the bytes of every section of
instructions in the program's object file: the program's own code, without the C library's or the
start-up code that every executable carries), the size of the executable file, and the time its
demo takes (run ROUNDS times over); and for Sorts, the time of each of its twelve sorts by itself.
A run's time is its own: the processor's cycles it takes on Windows, the processor time it takes
elsewhere (not the time that passes, which other programs take some of), the least of seven;
a program's builds, gcc's and Surf's, are run in turns, a run of each and then another, so
what the rest of the machine does meanwhile (which slows the processor's clock) falls on all alike.
It prints them as Markdown tables. With --readme it writes them into docs/benchmarks.md, between the
`<!-- compare:start -->` and `<!-- compare:end -->` lines.

    python3 scripts/compare.py              # print the tables
    python3 scripts/compare.py --readme     # and put them in docs/benchmarks.md
    python3 scripts/compare.py --sizes      # sizes only (quick)
    python3 scripts/compare.py --only Sorts # one program

It needs gcc (or the compiler in $CC) and Surf's assembler for this machine (NASM); it builds
surf with `cargo build --release` first, unless --surf names one. Only the standard
library of Python 3.8 or later.

On Windows it measures MinGW-w64's gcc too, if it finds one ($MINGW_CC, else MSYS2's in
C:/msys64/ucrt64 or C:/msys64/mingw64, else x86_64-w64-mingw32-gcc on the PATH; MINGW_CC= turns
that off): a native Windows gcc, which compiles the programs' `_WIN32` code as Surf does, where
Cygwin's gcc compiles their POSIX code. Each gcc number is then the better of the two, marked †
where it's MinGW's.
"""
import argparse
import os
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# (name in the tables, C source, Surf source, rounds of the demo to time, whether the timed build
# is the demo: crunch's own run is the timing, its demo a small one)
PROGRAMS = [
    ("Snake", "examples/snake/snake.c", "examples/snake/plain.sf", None, True),
    ("Blocks", "examples/blocks/blocks.c", "examples/blocks/blocks.sf", 40, True),
    ("Mines", "examples/mines/mines.c", "examples/mines/mines.sf", 200, True),
    ("Words", "examples/words/words.c", "examples/words/words.sf", 15000, True),
    ("Crunch", "examples/crunch/crunch.c", "examples/crunch/crunch.sf", 8, False),
    ("Sorts", "examples/sorts/sorts.c", "examples/sorts/sorts.sf", 30, True),
    ("Matrix", "examples/matrix/matrix.c", "examples/matrix/matrix.sf", 6, False),
    ("Threads", "examples/threads/threads.c", "examples/threads/threads.sf", 3, False),
    ("Bignum", "examples/bignum/bignum.c", "examples/bignum/bignum.sf", 10, False),
    ("Decimals", "examples/decimals/decimals.c", "examples/decimals/decimals.sf", 2, False),
    ("Fractions", "examples/fractions/fractions.c", "examples/fractions/fractions.sf", 3, False),
    ("Maps", "examples/maps/maps.c", "examples/maps/maps.sf", 3, False),
    ("Sets", "examples/sets/sets.c", "examples/sets/sets.sf", 3, False),
    ("Keys", "examples/keys/keys.c", "examples/keys/keys.sf", 3, False),
    ("Queues", "examples/queues/queues.c", "examples/queues/queues.sf", 3, False),
    ("Arrays", "examples/arrays/arrays.c", "examples/arrays/arrays.sf", 3, False),
    ("Numpy", "examples/numpy/numpy.c", "examples/numpy/numpy.sf", 10, False),
    ("Math", "examples/math/math.c", "examples/math/math.sf", 10, False),
]
# The programs whose Surf builds have the math functions in a library beside them
# (`--shared-runtime`), as gcc's have C's in a DLL; a table of their own says what the library
# takes, and the program with the functions in it, Surf's default (see `main`)
SHARED = {"Math"}
# Sorts' twelve sorts, each timed by itself (-D ONLY=its number): how many times it sorts the
# demo's 2,000 numbers, so that each takes long enough to measure
SORTS = [
    ("bubble", 40), ("insertion", 60), ("selection", 60), ("quick", 1500), ("merge", 1500), ("heap", 1500),
    ("counting", 6000), ("radix", 4000), ("bucket", 400), ("shell", 1500), ("comb", 2000), ("intro", 1500),
]
GCC_LEVELS = ["-O0", "-O2", "-O3", "-Os"]


def threads(c):
    """What gcc needs to link C program `c`: `-pthread` if it starts threads."""
    return ["-pthread"] if "<pthread.h>" in c.read_text() else []

# (timed: the size one isn't)
GCC_TIMED = ["-O0", "-O2", "-O3"]
# Surf's levels, each with its column's heading: at -O3 with the default --cpu (SSE2, and AVX2 in the loops
# where the program finds that the CPU has it) and with AVX2 only; and -Os, the shortest code
SURF_LEVELS = [
    (["-O2"], "Surf `-O2`"),
    (["-O3"], "Surf `-O3`"),
    (["-O3", "--cpu", "avx2"], "Surf `-O3` avx2"),
    (["-O3", "--no-checks"], "Surf `-O3 --no-checks`"),
    (["-O3", "--no-checks", "--cpu", "avx2"], "Surf `-O3 --no-checks` avx2"),
    (["-Os"], "Surf `-Os`"),
    (["-Os", "--no-checks"], "Surf `-Os --no-checks`"),
]


class Mingw(int):
    """A number of MinGW-w64's gcc's, where it's better than the other gcc's: shown with a †."""


class Compiler:
    """A C compiler: what to run, with what environment (MinGW's own folder on the PATH, where
    its compiler's DLLs are), and whether it's MinGW's."""

    def __init__(self, path, mingw):
        self.path, self.mingw = path, mingw
        self.env = dict(os.environ)
        folder = Path(path).parent if Path(path).parent != Path("") else None
        if mingw and folder:
            self.env["PATH"] = str(folder) + os.pathsep + self.env.get("PATH", "")
        self.version = run([path, "--version"], env=self.env).stdout.splitlines()[0]


def compilers():
    """The gccs to measure: $CC (else gcc), and on Windows MinGW-w64's as well (see above)."""
    cc = os.environ.get("CC", "gcc")
    found = [Compiler(cc, False)]
    found[0].mingw = any(w in found[0].version.lower() for w in ("mingw", "msys2"))
    if os.name != "nt" or found[0].mingw:
        return found
    mingw = os.environ.get("MINGW_CC")
    if mingw is None:
        candidates = [r"C:\msys64\ucrt64\bin\gcc.exe", r"C:\msys64\mingw64\bin\gcc.exe"]
        mingw = next((c for c in candidates if Path(c).exists()), None) or shutil.which("x86_64-w64-mingw32-gcc")
    if mingw:
        found.append(Compiler(mingw, True))
    return found


def best_of(ccs, measure, mingw=lambda cc: cc.mingw):
    """The smallest of what `measure(cc)` gives for each compiler (None where it gives nothing),
    marked as MinGW's where it's that one's."""
    best = None
    for cc in ccs:
        n = measure(cc)
        if n is not None and (best is None or n < best):
            best = Mingw(n) if mingw(cc) else n
    return best


def table_row(row, gcc, surf, better):
    """A table row: its name, then its numbers, a Surf one in bold with a check mark where it's
    below every one of gcc's at the levels that optimize, then Surf's best against gcc's best
    (`gcc` and `surf`: positions among the numbers; `better` and `worse`: the words for below and
    above, "smaller" or "faster"; a time that couldn't be taken, on a processor without AVX2, is
    None)."""
    numbers = row[1:]
    best = min(numbers[i] for i in gcc)
    shown = lambda i, n: "n/a" if n is None else f"**{n:,}** ✅" if i in surf and n < best else f"{n:,}†" if isinstance(n, Mingw) else f"{n:,}"
    cells = [shown(i, n) for i, n in enumerate(numbers)]
    ours = min(numbers[i] for i in surf if numbers[i] is not None)
    change = round(abs(ours - best) * 100 / best)
    if ours < best:
        verdict = f"✅ {change}% {better[0]}"
    elif ours == best:
        verdict = "the same"
    else:
        verdict = f"❌ {change}% {better[1]}"
    return "| " + " | ".join([row[0]] + cells + [verdict]) + " |"


def heading(first, gcc):
    """A table's heading lines: its first columns, gcc's levels, then Surf's."""
    names = [*first, *[f"gcc `{level}`" for level in gcc], *[name for _, name in SURF_LEVELS], "Surf's best vs gcc's best"]
    return ["| " + " | ".join(names) + " |", "|---|" + "---:|" * (len(names) - 1)]


def run(args, **kw):
    r = subprocess.run(args, capture_output=True, text=True, **kw)
    if r.returncode != 0:
        sys.exit(f"`{' '.join(map(str, args))}` failed:\n{r.stdout}{r.stderr}")
    return r


# ---------------------------------------------------------------- the code in an object file
def code_bytes(path):
    """The bytes of the sections of instructions in an object file (COFF, ELF or Mach-O)."""
    data = Path(path).read_bytes()
    if data[:4] == b"\x7fELF":
        return elf_code(data)
    if data[:4] in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe"):
        return macho_code(data)
    return coff_code(data)


def coff_code(data):
    machine, sections, _, _, _, optional, _ = struct.unpack_from("<HHIIIHH", data, 0)
    total = 0
    for i in range(sections):
        at = 20 + optional + 40 * i
        size = struct.unpack_from("<I", data, at + 16)[0]
        flags = struct.unpack_from("<I", data, at + 36)[0]
        if flags & 0x20 or flags & 0x20000000:  # code, or executable
            total += size
    return total


def elf_code(data):
    wide = data[4] == 2
    order = "<" if data[5] == 1 else ">"
    if wide:
        shoff, = struct.unpack_from(order + "Q", data, 0x28)
        shentsize, shnum = struct.unpack_from(order + "HH", data, 0x3A)
    else:
        shoff, = struct.unpack_from(order + "I", data, 0x20)
        shentsize, shnum = struct.unpack_from(order + "HH", data, 0x2E)
    total = 0
    for i in range(shnum):
        at = shoff + i * shentsize
        if wide:
            kind, flags = struct.unpack_from(order + "IQ", data, at + 4)
            size, = struct.unpack_from(order + "Q", data, at + 0x20)
        else:
            kind, flags = struct.unpack_from(order + "II", data, at + 4)
            size, = struct.unpack_from(order + "I", data, at + 0x14)
        if flags & 0x4 and kind != 8:  # instructions, not just room for them
            total += size
    return total


def macho_code(data):
    wide = data[:4] == b"\xcf\xfa\xed\xfe"
    commands, = struct.unpack_from("<I", data, 16)
    at = 32 if wide else 28
    total = 0
    for _ in range(commands):
        cmd, cmdsize = struct.unpack_from("<II", data, at)
        if cmd in (0x19, 0x1):  # a segment
            count, = struct.unpack_from("<I", data, at + (64 if wide else 48))
            section = at + (72 if wide else 56)
            for _ in range(count):
                if wide:
                    size, = struct.unpack_from("<Q", data, section + 40)
                    flags, = struct.unpack_from("<I", data, section + 64)
                    section += 80
                else:
                    size, = struct.unpack_from("<I", data, section + 36)
                    flags, = struct.unpack_from("<I", data, section + 56)
                    section += 68
                if flags & 0x80000400:  # some or only instructions
                    total += size
        at += cmdsize
    return total


# ---------------------------------------------------------------- building and timing
# (what a run costs: its own processor time, not the time that passes, which other programs and
# the system take some of too; on Windows its cycles, which also don't change with the clock rate)
CYCLES = platform.system() == "Windows"
UNIT = "millions of the processor's cycles" if CYCLES else "milliseconds of the processor's time"
RUNS = 7


def run_cost(exe, cwd):
    """What one run of `exe` costs: millions of cycles on Windows (QueryProcessCycleTime), else
    milliseconds of processor time, the program's own and the system's for it (getrusage)."""
    if CYCLES:
        import ctypes
        from ctypes import wintypes
        p = subprocess.Popen([str(exe)], stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL, cwd=cwd)
        if p.wait() != 0:
            sys.exit(f"{exe} failed")
        cycles = ctypes.c_ulonglong()
        if not ctypes.windll.kernel32.QueryProcessCycleTime(wintypes.HANDLE(int(p._handle)), ctypes.byref(cycles)):
            sys.exit("QueryProcessCycleTime failed")
        return cycles.value / 1e6
    import resource
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    subprocess.run([str(exe)], stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL, cwd=cwd, check=True)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return (after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime) * 1000


def best_times(exes, cwd):
    """Each of `exes`' least cost of RUNS runs (see `run_cost`), the runs taken in turns, a run of
    each in each round, so what the rest of the machine does while they run (another program
    using processors, which slows this one's clock) falls on all of them alike; after a run of each
    that isn't counted (a new program's first run can be held up, by a virus scanner for one).
    None for one that stops as it starts: built for AVX2 on a processor without it."""
    best = {}
    for exe in exes:
        first = subprocess.run([str(exe)], stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd=cwd)
        if first.returncode != 0 and b"this program needs a CPU with" in first.stderr:
            best[exe] = None
            continue
        first.check_returncode()
        best[exe] = float("inf")
    for _ in range(RUNS):
        for exe in exes:
            if best[exe] is not None:
                best[exe] = min(best[exe], run_cost(exe, cwd))
    return {exe: None if cost is None else round(cost) for exe, cost in best.items()}


def best_of_built(ccs, built, costs):
    """The least of `costs` of the executables `built[i]`, each made by `ccs[i]` (see `best_of`)."""
    return best_of(list(range(len(ccs))), lambda i: costs[built[i]], lambda i: ccs[i].mingw)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--readme", action="store_true", help="write the tables into docs/benchmarks.md")
    parser.add_argument("--sizes", action="store_true", help="measure sizes only")
    parser.add_argument("--surf", help="the surf executable to use")
    parser.add_argument("--only", metavar="NAME", help="measure this program only (as named in the tables)")
    args = parser.parse_args()
    programs = [p for p in PROGRAMS if not args.only or p[0].lower() == args.only.lower()]
    if not programs:
        sys.exit(f"no program is called `{args.only}`: there are {', '.join(p[0] for p in PROGRAMS)}")
    if args.only and args.readme:
        sys.exit("--readme writes every program's numbers: leave out --only")
    ccs = compilers()
    exe = ".exe" if os.name == "nt" else ""
    # (programs are built from their own folders: a path given from here still has to work there)
    surf = str(Path(args.surf).resolve()) if args.surf else None
    if not surf:
        run(["cargo", "build", "--release", "--quiet"], cwd=ROOT)
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
        surf = str(target / "release" / f"surf{exe}")
    gcc_version = " and ".join(f"{'MinGW-w64: ' if cc.mingw else ''}{cc.version}" for cc in ccs)
    # (each compiler's files apart)
    tag = lambda cc: "-mingw" if cc.mingw else ""

    sizes, files, times, sorts, shared = [], [], [], [], []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for name, c, sf, rounds, demo in programs:
            c, sf = ROOT / c, ROOT / sf
            library = ["--shared-runtime"] if name in SHARED else []
            row = [name]
            for level in GCC_LEVELS:
                def measure(cc):
                    obj = tmp / f"{name}-gcc{level}{tag(cc)}.o"
                    run([cc.path, level, "-w", "-c", c.name, "-o", str(obj)], cwd=c.parent, env=cc.env)
                    return code_bytes(obj)
                row.append(best_of(ccs, measure))
            for level, _ in SURF_LEVELS:
                obj = tmp / f"{name}-surf{''.join(level)}.obj"
                # (the file named as it is in its folder: the program's error messages say where)
                run([surf, *level, *library, "-b", "nasm", "--emit", "obj", "-o", str(obj), sf.name], cwd=sf.parent)
                row.append(code_bytes(obj))
            sizes.append(row)
            # the executable files (gcc's without its symbols, as Surf's are)
            row = [name]
            for level in GCC_LEVELS[1:]:
                def measure(cc):
                    out = tmp / f"{name}-file-gcc{level}{tag(cc)}{exe}"
                    run([cc.path, level, "-s", "-w", str(c), "-o", str(out), "-lm", *threads(c)], env=cc.env)
                    return out.stat().st_size
                row.append(best_of(ccs, measure))
            for level, _ in SURF_LEVELS:
                out = tmp / f"{name}-file-surf{''.join(level)}{exe}"
                run([surf, *level, *library, "-b", "nasm", "-o", str(out), sf.name], cwd=sf.parent)
                row.append(out.stat().st_size)
            files.append(row)
            if library:
                # the program with the functions in it, and the library's file
                inside = []
                for level, _ in SURF_LEVELS:
                    out = tmp / f"{name}-inside-surf{''.join(level)}{exe}"
                    run([surf, *level, "-b", "nasm", "-o", str(out), sf.name], cwd=sf.parent)
                    inside.append(out.stat().st_size)
                beside = lambda level: next(p.stat().st_size for p in tmp.iterdir() if p.suffix in (".dll", ".so", ".dylib") and ("avx2" in p.name) == ("avx2" in level))
                shared.append([f"{name}: bytes of the program with the functions in it", *inside])
                shared.append([f"{name}: bytes of the library beside it", *[beside(level) for level, _ in SURF_LEVELS]])
            if args.sizes or rounds is None:
                continue
            defines = ["DEMO"] if demo else []
            # (every build of the program first, then all timed in turns: see `best_times`)
            gcc_built = {}
            for level in GCC_TIMED:
                for i, cc in enumerate(ccs):
                    out = tmp / f"{name}-gcc{level}{tag(cc)}{exe}"
                    run([cc.path, level, "-w", *[f"-D{d}" for d in defines], f"-DROUNDS={rounds}", str(c), "-o", str(out), "-lm", *threads(c)], env=cc.env)
                    gcc_built[(level, i)] = out
            surf_built = []
            for level, _ in SURF_LEVELS:
                out = tmp / f"{name}-surf{''.join(level)}{exe}"
                flags = [x for d in defines for x in ("-D", d)]
                run([surf, *level, *flags, *library, "-D", f"ROUNDS={rounds}", "-b", "nasm", "-o", str(out), sf.name], cwd=sf.parent)
                surf_built.append(out)
            inside_built = []
            for level, _ in SURF_LEVELS if library else []:
                out = tmp / f"{name}-inside-timed-surf{''.join(level)}{exe}"
                run([surf, *level, *flags, "-D", f"ROUNDS={rounds}", "-b", "nasm", "-o", str(out), sf.name], cwd=sf.parent)
                inside_built.append(out)
            costs = best_times([*gcc_built.values(), *surf_built, *inside_built], tmp)
            if library:
                shared.append([f"{name}: run time with the functions in it", *[costs[out] for out in inside_built]])
            row = [name]
            for level in GCC_TIMED:
                row.append(best_of_built(ccs, [gcc_built[(level, i)] for i in range(len(ccs))], costs))
            row += [costs[out] for out in surf_built]
            times.append(row)
            if name != "Sorts":
                continue
            # each sort by itself, and the moves it makes (which the demo prints)
            for number, (sort, rounds) in enumerate(SORTS):
                defines = ["DEMO", f"ROUNDS={rounds}", f"ONLY={number}"]
                gcc_built = {}
                for level in ["-O2", "-O3"]:
                    for i, cc in enumerate(ccs):
                        out = tmp / f"sort-{sort}-gcc{level}{tag(cc)}{exe}"
                        run([cc.path, level, "-w", *[f"-D{d}" for d in defines], str(c), "-o", str(out)], env=cc.env)
                        gcc_built[(level, i)] = out
                surf_built = []
                for level, _ in SURF_LEVELS:
                    out = tmp / f"sort-{sort}-surf{''.join(level)}{exe}"
                    run([surf, *level, *[x for d in defines for x in ("-D", d)], "-b", "nasm", "-o", str(out), sf.name], cwd=sf.parent)
                    surf_built.append(out)
                costs = best_times([*gcc_built.values(), *surf_built], tmp)
                timed = [best_of_built(ccs, [gcc_built[(level, i)] for i in range(len(ccs))], costs) for level in ["-O2", "-O3"]]
                printed = run([str(tmp / f"sort-{sort}-gcc-O3{tag(ccs[0])}{exe}")]).stdout
                moves = next(int(line.split()[1]) for line in printed.splitlines() if line.split()[:1] == [sort])
                sorts.append([sort, moves, rounds, *timed, *[costs[out] for out in surf_built]])

    machine = f"{platform.system()} {platform.machine()}, {gcc_version}"
    lines = [
        "✅ and in bold: where Surf's is smaller or faster than gcc's at every level that optimizes",
        "(`-O2` and `-O3`; for sizes `-Os` too). The last column sets Surf's best against gcc's best:",
        "✅ where Surf wins, ❌ where gcc does. `avx2`: made for CPUs with AVX2 only",
        "(`--cpu avx2`). The others run on every 64-bit CPU: Surf's look as they start whether it has",
        "AVX2, for their loops; gcc's use SSE2 alone.",
        *(["Each gcc number is the better of two gccs': Cygwin's, which compiles the programs' POSIX",
           "code, and MinGW-w64's, a native Windows gcc that compiles their `_WIN32` code as Surf does",
           "(† where it's MinGW's)."] if len(ccs) > 1 else []),
        "",
        f"Code bytes ({machine}):",
        "",
        *heading(["Program"], GCC_LEVELS),
    ]
    surf = lambda first: list(range(first, first + len(SURF_LEVELS)))
    lines += [table_row(row, gcc=[1, 2, 3], surf=surf(4), better=("smaller", "larger")) for row in sizes]
    lines += [
        "",
        "Bytes of each executable file (gcc's without its symbols, `-s`):",
        "",
        *heading(["Program"], GCC_LEVELS[1:]),
    ]
    lines += [table_row(row, gcc=[0, 1, 2], surf=surf(3), better=("smaller", "larger")) for row in files]
    if times:
        lines += [
            "",
            f"Run time of each demo, many times over ({UNIT} a run takes, the least of {RUNS}, the",
            "builds of a program run in turns):",
            "",
            *heading(["Program"], GCC_TIMED),
        ]
        lines += [table_row(row, gcc=[1, 2], surf=surf(3), better=("faster", "slower")) for row in times]
    if shared:
        names = " and ".join(sorted({row[0].split(":")[0] for row in shared}))
        lines += [
            "",
            f"{names} above is built with `--shared-runtime`: its math functions are in a library beside it,",
            "as C's are in a DLL for gcc's (not counted for either). By default they're in the program:",
            "",
            "| " + " | ".join(["", *[level for _, level in SURF_LEVELS]]) + " |",
            "|---|" + "---:|" * len(SURF_LEVELS),
            *["| " + " | ".join([row[0], *["n/a" if n is None else f"{n:,}" for n in row[1:]]]) + " |" for row in shared],
        ]
    if sorts:
        lines += [
            "",
            "Each of Sorts' twelve sorts by itself: the moves it makes sorting 2,000 numbers, and the time",
            f"of sorting them that many times ({UNIT} a run takes, the least of {RUNS}, in turns; starting",
            "the program is some of each):",
            "",
            *heading(["Sort", "Moves", "Times sorted"], ["-O2", "-O3"]),
        ]
        lines += [table_row(row, gcc=[2, 3], surf=surf(4), better=("faster", "slower")) for row in sorts]
    table = "\n".join(lines)
    # (the check marks, on a console that isn't UTF-8 by default)
    sys.stdout.reconfigure(encoding="utf-8")
    print(table)
    if args.readme:
        readme = ROOT / "docs" / "benchmarks.md"
        text = readme.read_bytes().decode()
        newline = "\r\n" if "\r\n" in text else "\n"
        text = text.replace("\r\n", "\n")
        start, end = "<!-- compare:start -->\n", "<!-- compare:end -->"
        if start not in text or end not in text:
            sys.exit("docs/benchmarks.md has no `<!-- compare:start -->` ... `<!-- compare:end -->` section")
        before, rest = text.split(start, 1)
        after = rest.split(end, 1)[1]
        text = before + start + table + "\n" + end + after
        readme.write_bytes(text.replace("\n", newline).encode())
        print("\n(written into docs/benchmarks.md)")


if __name__ == "__main__":
    main()
