"""Runs a program again and again until it hangs, then shows what each of its threads does (Windows).

  python scripts/hang_hunt.py --surf surf.exe --case atomics --minutes 10

Built with each assembler here at three levels; each run is of a copy made for it, as the tests' are.
Windows' debugger (cdb, of the Windows SDK) shows the threads."""
import argparse, os, shutil, subprocess, sys, tempfile, threading, time

parser = argparse.ArgumentParser()
parser.add_argument("--surf", required=True)
parser.add_argument("--case", default="atomics")
parser.add_argument("--minutes", type=float, default=10)
parser.add_argument("--side", type=int, default=8, help="how many run at once")
parser.add_argument("--stop", type=int, default=3, help="stop after this many hangs")
args = parser.parse_args()

here = tempfile.mkdtemp(prefix="hunt")
programs = []
for backend in ["masm", "nasm", "fasm"]:
    for level in ["-O1", "-O3", "-Os"]:
        exe = os.path.join(here, f"{args.case}_{backend}{level}.exe")
        built = subprocess.run([args.surf, level, "-b", backend, "-o", exe, f"tests/cases/{args.case}.sf"], capture_output=True, text=True)
        if built.returncode == 0:
            programs.append(exe)
        else:
            print("not built:", backend, level, (built.stdout + built.stderr).strip()[:200])

CDB = r"C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"
symbols = "srv*" + os.path.join(here, "symbols") + "*https://msdl.microsoft.com/download/symbols"
lock, runs, hangs, slowest, results = threading.Lock(), 0, 0, 0.0, {}
end = time.time() + args.minutes * 60


def show(process, exe, printed):
    print(f"\n===== HUNG after 10 s: {exe}, process {process.pid}; written so far: {len(printed)} bytes", flush=True)
    if os.path.exists(CDB):
        asked = subprocess.run([CDB, "-pv", "-p", str(process.pid), "-y", symbols, "-c", "~*kn 40; !locks; lm; qd"], capture_output=True, text=True, timeout=300)
        print(asked.stdout[-30000:], flush=True)
    else:
        print("no cdb here", flush=True)


def work(turn):
    global runs, hangs, slowest
    while time.time() < end and hangs < args.stop:
        program = programs[turn % len(programs)]
        turn += 1
        exe = os.path.join(here, f"run{threading.get_ident()}_{turn}.exe")
        shutil.copyfile(program, exe)
        started, printed = time.time(), bytearray()
        process = subprocess.Popen([exe], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        reader = threading.Thread(target=lambda: printed.extend(process.stdout.read()))
        reader.start()
        try:
            process.wait(10)
        except subprocess.TimeoutExpired:
            with lock:
                hangs += 1
                show(process, program, printed)
            process.kill()
        reader.join()
        with lock:
            runs += 1
            slowest = max(slowest, time.time() - started)
            result = (process.returncode, bytes(printed))
            results[result] = results.get(result, 0) + 1
        try:
            os.remove(exe)
        except OSError:
            pass


threads = [threading.Thread(target=work, args=(i,)) for i in range(args.side)]
[t.start() for t in threads]
[t.join() for t in threads]
print(f"\n{runs} runs, {hangs} hung, the slowest {slowest:.2f} s, {len(results)} different results")
for (code, text), n in sorted(results.items(), key=lambda r: -r[1]):
    print(f"  {n} times: exit code {code}, {len(text)} bytes")
