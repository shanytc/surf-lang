#!/usr/bin/env python3
"""How long Surf, Rust, gcc and MSVC take to build a big program, and how big the result is.

It makes the same project in Surf, C and Rust: FILES files of FUNCTIONS / FILES functions each (loops, ifs,
arithmetic, an array, calls of earlier functions), every one of them reached from `main`, so none can be left
out. For each compiler and level it measures a clean build, with nothing kept from an earlier one, and the
executable file; all of the programs must print the same. `--again` also measures Surf's own build after one
function's body has changed (what it saves its user; not a thing to compare).

    python3 scripts/build_time.py                       # 10,000 functions in 100 files
    python3 scripts/build_time.py --functions 1000 --files 10
    python3 scripts/build_time.py --surf path/to/surf.exe --levels O0,O3

C is built as a project is, a file at a time on every core (`--jobs`); Rust as one crate. Times are the median of
RUNS, in milliseconds. Only the standard library of Python 3.8 or later.
"""
import argparse
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rivals import EXE, LEVELS, ROOT, WINDOWS, msvc  # noqa: E402


def body(n, changed):
    """What function `n` does, as numbers the three languages' texts are made of."""
    calls = [n - k for k in (1, 7) if n % 100 >= k]
    return {"n": n, "rounds": 3 + n % 5, "mul": 3 + n % 11, "add": 17 + n % 101 + (1000 if changed else 0), "mask": (1 << (3 + n % 4)) - 1, "calls": calls}


def c_function(b):
    calls = "".join(f"    total += work{m}(x + {i}, (y ^ {b['n'] % 13}) & 1);\n" for i, m in enumerate(b["calls"]))
    return f"""int work{b['n']}(int x, int y) {{
    int seen[8] = {{0}};
    int total = x * {b['mul']} + y;
    for (int i = 0; i < {b['rounds']}; i++) {{
        if ((total & {b['mask']}) > i) total = (total >> 1) + {b['add']};
        else total = total - i * y;
        seen[i & 7] += total & 255;
    }}
    if (y == 0) return total + seen[{b['n'] % 3}];
{calls}    return total ^ seen[{b['n'] % 3}];
}}
"""


def surf_function(b):
    calls = "".join(f"    total += work{m}(x + {i}, (y ^ {b['n'] % 13}) & 1);\n" for i, m in enumerate(b["calls"]))
    return f"""fn work{b['n']}(x: int, y: int) -> int {{
    let seen = [0; 8];
    let total = x * {b['mul']} + y;
    for i in 0..{b['rounds']} {{
        if (total & {b['mask']}) > i {{ total = (total >> 1) + {b['add']}; }}
        else {{ total = total - i * y; }}
        seen[i & 7] += total & 255;
    }}
    if y == 0 {{ return total + seen[{b['n'] % 3}]; }}
{calls}    return total ^ seen[{b['n'] % 3}];
}}
"""


def rust_function(b):
    calls = "".join(f"    total = total.wrapping_add(work{m}(x.wrapping_add({i}), (y ^ {b['n'] % 13}) & 1));\n" for i, m in enumerate(b["calls"]))
    return f"""pub fn work{b['n']}(x: i32, y: i32) -> i32 {{
    let mut seen = [0i32; 8];
    let mut total = x.wrapping_mul({b['mul']}).wrapping_add(y);
    for i in 0..{b['rounds']}i32 {{
        if (total & {b['mask']}) > i {{ total = (total >> 1).wrapping_add({b['add']}); }}
        else {{ total = total.wrapping_sub(i.wrapping_mul(y)); }}
        seen[(i & 7) as usize] += total & 255;
    }}
    if y == 0 {{ return total.wrapping_add(seen[{b['n'] % 3}]); }}
{calls}    total ^ seen[{b['n'] % 3}]
}}
"""


def write(where, functions, files, changed=False):
    """The project in all three languages; with `changed`, only the file in the middle, one function of it other."""
    each = functions // files
    middle = files // 2
    for f in [middle] if changed else range(files):
        own = [body(n, changed and n == f * each + each // 2) for n in range(f * each, (f + 1) * each)]
        (where / f"part{f}.sf").write_text("".join(map(surf_function, own)))
        (where / f"part{f}.c").write_text('#include "parts.h"\n' + "".join(map(c_function, own)))
        (where / f"part{f}.rs").write_text("".join(map(rust_function, own)))
    if changed:
        return
    (where / "parts.h").write_text("".join(f"int work{n}(int x, int y);\n" for n in range(functions)))
    parts = range(files)
    (where / "main.sf").write_text(
        "".join(f'import "part{f}.sf";\n' for f in parts)
        + "".join(f"fn part{f}(total: int) -> int {{\n" + "".join(f"    total ^= work{n}(total & 1023, 1);\n" for n in range(f * each, (f + 1) * each)) + "    return total;\n}\n" for f in parts)
        + "fn main() {\n    let total = 1;\n" + "".join(f"    total = part{f}(total);\n" for f in parts) + "    print(total);\n}\n")
    (where / "main.c").write_text(
        '#include <stdio.h>\n#include "parts.h"\n'
        + "".join(f"static int part{f}(int total) {{\n" + "".join(f"    total ^= work{n}(total & 1023, 1);\n" for n in range(f * each, (f + 1) * each)) + "    return total;\n}\n" for f in parts)
        + "int main(void) {\n    int total = 1;\n" + "".join(f"    total = part{f}(total);\n" for f in parts) + '    printf("%d\\n", total);\n    return 0;\n}\n')
    (where / "main.rs").write_text(
        "".join(f"mod part{f};\nuse part{f}::*;\n" for f in parts)
        + "".join(f"fn all{f}(mut total: i32) -> i32 {{\n" + "".join(f"    total ^= work{n}(total & 1023, 1);\n" for n in range(f * each, (f + 1) * each)) + "    total\n}\n" for f in parts)
        + "fn main() {\n    let mut total = 1;\n" + "".join(f"    total = all{f}(total);\n" for f in parts) + '    println!("{}", total);\n}\n')


def command(line, where, env=None):
    done = subprocess.run(line, cwd=where, env=env, capture_output=True, text=True)
    if done.returncode:
        raise RuntimeError(" ".join(map(str, line[:4])) + ": " + (done.stderr or done.stdout)[:600])


def builders(surf, level, files, jobs):
    """(heading, the program, clean build, build after `part{middle}` changed or None), the builds functions of the folder."""
    surf_level, gcc_level, cl_level, rust_level, _ = LEVELS[level]
    names = [f"part{f}" for f in range(files)] + ["main"]
    made = []
    surf_build = lambda *how: lambda where: command([surf, surf_level, *how, "-o", f"surf{EXE}", "main.sf"], where)
    made.append((f"Surf {surf_level}", f"surf{EXE}", surf_build("--clean"), surf_build()))

    def c_build(cc, compile_line, link_line, env):
        def go(where):
            with ThreadPoolExecutor(jobs) as pool:
                list(pool.map(lambda n: command(compile_line(n), where, env), names))
            command(link_line(names), where, env)
        return go, None

    gcc = os.environ.get("MINGW_CC") or (next((c for c in (r"C:\msys64\ucrt64\bin\gcc.exe", r"C:\msys64\mingw64\bin\gcc.exe") if Path(c).exists()), None) if WINDOWS else None) or shutil.which("gcc")
    if gcc:
        env = dict(os.environ, PATH=str(Path(gcc).parent) + os.pathsep + os.environ["PATH"])
        made.append((f"gcc {gcc_level}", f"gcc{EXE}", *c_build(gcc, lambda n: [gcc, gcc_level, "-fwrapv", "-w", "-c", f"{n}.c", "-o", f"{n}.o"], lambda all_: [gcc, "-s", *[f"{n}.o" for n in all_], "-o", f"gcc{EXE}"], env)))
    cl = msvc()
    if cl:
        made.append((f"MSVC {cl_level}", "cl.exe", *c_build(cl[0], lambda n: [cl[0], "/nologo", cl_level, "/w", "/c", f"{n}.c", f"/Fo{n}.obj"], lambda all_: [cl[0], "/nologo", *[f"{n}.obj" for n in all_], "/Fecl.exe"], cl[1])))
    if shutil.which("rustc"):
        target = ["+stable-x86_64-pc-windows-msvc", "--target", "x86_64-pc-windows-msvc"] if WINDOWS else []
        line = ["rustc", *target, "-Awarnings", f"-Copt-level={rust_level}", "-Cstrip=symbols", "main.rs", "-o", f"rust{EXE}"]
        made.append((f"Rust {rust_level}", f"rust{EXE}", lambda where: command(line, where), None))
    return made


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--surf", help="the surf executable to use")
    parser.add_argument("--functions", type=int, default=10000)
    parser.add_argument("--files", type=int, default=100)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--jobs", type=int, default=min(os.cpu_count() or 4, 16), help="C files compiled at a time")
    parser.add_argument("--levels", default="O0,O3,Os")
    parser.add_argument("--without", default="", help="compilers to leave out (`rust`: it takes half an hour at -O3)")
    parser.add_argument("--again", action="store_true", help="also Surf's build after a change")
    args = parser.parse_args()
    surf = str(Path(args.surf).resolve()) if args.surf else None
    if not surf:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
        surf = str(Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release" / f"surf{EXE}")
    rows = []
    for level in args.levels.split(","):
        said = {}
        for name, exe, clean, again in builders(surf, level, args.files, args.jobs):
            if name.split()[0].lower() in args.without.lower().split(","):
                continue
            took, after = [], []
            with tempfile.TemporaryDirectory() as tmp:
                where = Path(tmp)
                try:
                    for _ in range(args.runs):
                        write(where, args.functions, args.files)
                        start = time.perf_counter()
                        clean(where)
                        took.append((time.perf_counter() - start) * 1000)
                        first = subprocess.run([str(where / exe)], capture_output=True, text=True).stdout.strip()
                        second = first
                        if not again or not args.again:
                            continue
                        write(where, args.functions, args.files, changed=True)
                        start = time.perf_counter()
                        again(where)
                        after.append((time.perf_counter() - start) * 1000)
                        second = subprocess.run([str(where / exe)], capture_output=True, text=True).stdout.strip()
                    said[name] = (first, second)
                    row = [name, f"{statistics.median(took):,.0f}", f"{statistics.median(after):,.0f}" if after else "", f"{(where / exe).stat().st_size / 1000:,.0f}"]
                except RuntimeError as e:
                    print(e, file=sys.stderr)
                    row = [name, "doesn't build", "", ""]
            rows.append(row)
            print(" | ".join(row), said.get(name, ""), file=sys.stderr, flush=True)
        right = statistics.mode(said.values())
        for name, out in said.items():
            if out != right:
                next(r for r in rows if r[0] == name)[0] += " (prints something else!)"
    print(f"{args.functions:,} functions in {args.files} files:\n\n| Compiler | Clean build, ms | After a change, ms | Executable file, KB |\n|---|---:|---:|---:|")
    print("\n".join("| " + " | ".join(row) + " |" for row in rows))


if __name__ == "__main__":
    main()
