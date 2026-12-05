#!/usr/bin/env python3
"""Compare what gcc and Sulfur make of the same programs: the examples written twice, in C and in
Surf as the C is written (examples/<name>/<name>.c and .sf, and Snake's snake.c and plain.sf).

For each program and level it measures the size of the code (the bytes of every section of
instructions in the program's object file: the program's own code, without the C library's or the
start-up code that every executable carries) and the time its demo takes (run ROUNDS times over),
then prints two Markdown tables. With --readme it writes them into README.md, between the
`<!-- compare:start -->` and `<!-- compare:end -->` lines.

    python3 scripts/compare.py              # print the tables
    python3 scripts/compare.py --readme     # and put them in README.md
    python3 scripts/compare.py --sizes      # sizes only (quick)

It needs gcc (or the compiler in $CC) and Sulfur's assembler for this machine (NASM); it builds
sulfur-lang with `cargo build --release` first, unless --sulfur names one. Only the standard
library of Python 3.8 or later.
"""
import argparse
import os
import platform
import struct
import subprocess
import sys
import tempfile
import time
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
]
GCC_LEVELS = ["-O0", "-O2", "-Os"]
SURF_LEVELS = [["-O2"], ["-O3"], ["-O3", "--no-checks"]]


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
def best_time(exe, cwd):
    """The shortest of three runs, in milliseconds."""
    times = []
    for _ in range(3):
        start = time.perf_counter()
        subprocess.run([str(exe)], stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL, cwd=cwd, check=True)
        times.append(time.perf_counter() - start)
    return round(min(times) * 1000)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--readme", action="store_true", help="write the tables into README.md")
    parser.add_argument("--sizes", action="store_true", help="measure sizes only")
    parser.add_argument("--sulfur", help="the sulfur-lang executable to use")
    args = parser.parse_args()
    cc = os.environ.get("CC", "gcc")
    exe = ".exe" if os.name == "nt" else ""
    sulfur = args.sulfur
    if not sulfur:
        run(["cargo", "build", "--release", "--quiet"], cwd=ROOT)
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
        sulfur = str(target / "release" / f"sulfur-lang{exe}")
    gcc_version = run([cc, "--version"]).stdout.splitlines()[0]

    sizes, times = [], []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for name, c, sf, rounds, demo in PROGRAMS:
            c, sf = ROOT / c, ROOT / sf
            row = [name]
            for level in GCC_LEVELS:
                obj = tmp / f"{name}-gcc{level}.o"
                run([cc, level, "-w", "-c", c.name, "-o", str(obj)], cwd=c.parent)
                row.append(code_bytes(obj))
            for level in SURF_LEVELS:
                obj = tmp / f"{name}-surf{''.join(level)}.obj"
                # (the file named as it is in its folder: the program's error messages say where)
                run([sulfur, *level, "-b", "nasm", "--emit", "obj", "-o", str(obj), sf.name], cwd=sf.parent)
                row.append(code_bytes(obj))
            sizes.append(row)
            if args.sizes or rounds is None:
                continue
            defines = ["DEMO"] if demo else []
            row = [name]
            for level in GCC_LEVELS[:2]:
                out = tmp / f"{name}-gcc{level}{exe}"
                run([cc, level, "-w", *[f"-D{d}" for d in defines], f"-DROUNDS={rounds}", str(c), "-o", str(out), "-lm"])
                row.append(best_time(out, tmp))
            for level in SURF_LEVELS:
                out = tmp / f"{name}-surf{''.join(level)}{exe}"
                flags = [x for d in defines for x in ("-D", d)]
                run([sulfur, *level, *flags, "-D", f"ROUNDS={rounds}", "-b", "nasm", "-o", str(out), sf.name], cwd=sf.parent)
                row.append(best_time(out, tmp))
            times.append(row)

    machine = f"{platform.system()} {platform.machine()}, {gcc_version}"
    lines = [
        f"Code bytes ({machine}):",
        "",
        "| Program | gcc `-O0` | gcc `-O2` | gcc `-Os` | Surf `-O2` | Surf `-O3` | Surf `-O3 --no-checks` |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    lines += ["| " + " | ".join([row[0]] + [f"{n:,}" for n in row[1:]]) + " |" for row in sizes]
    if times:
        lines += [
            "",
            "Run time of each demo, many times over (milliseconds, the best of three):",
            "",
            "| Program | gcc `-O0` | gcc `-O2` | Surf `-O2` | Surf `-O3` | Surf `-O3 --no-checks` |",
            "|---|---:|---:|---:|---:|---:|",
        ]
        lines += ["| " + " | ".join([row[0]] + [f"{n:,}" for n in row[1:]]) + " |" for row in times]
    table = "\n".join(lines)
    print(table)
    if args.readme:
        readme = ROOT / "README.md"
        text = readme.read_bytes().decode()
        newline = "\r\n" if "\r\n" in text else "\n"
        text = text.replace("\r\n", "\n")
        start, end = "<!-- compare:start -->\n", "<!-- compare:end -->"
        if start not in text or end not in text:
            sys.exit("README.md has no `<!-- compare:start -->` ... `<!-- compare:end -->` section")
        before, rest = text.split(start, 1)
        after = rest.split(end, 1)[1]
        text = before + start + table + "\n" + end + after
        readme.write_bytes(text.replace("\n", newline).encode())
        print("\n(written into README.md)")


if __name__ == "__main__":
    main()
