"""Where a Surf program spends its time (Windows, x64): build it with a map of its functions, run it
several times, sample the instruction its main thread is at about every millisecond, and show
the share of the samples in each function; with --show, each named function's instructions
(objdump) with the samples at each.

    python scripts/profile.py examples/decimals/decimals.sf -O3 [--runs 10] [--show decimal_fit]

(The map is written by the msvc linker when SURF_LINK_MAP is set; see toolchain.rs.)"""
import argparse, os, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser()
parser.add_argument("source")
parser.add_argument("--runs", type=int, default=10)
parser.add_argument("--show", nargs="*", default=[])
parser.add_argument("--surf", default=str(ROOT / "target" / "release" / "surf.exe"))
args, surf_args = parser.parse_known_args()
out_dir = ROOT / "target" / "tmp" / "profile"
out_dir.mkdir(parents=True, exist_ok=True)
exe = str(out_dir / (Path(args.source).stem + ".exe"))
env = dict(os.environ, SURF_LINK_MAP="1")
subprocess.run([args.surf, args.source, *surf_args, "-o", exe], check=True, env=env, stdout=subprocess.DEVNULL)
runs = args.runs
import ctypes, sys, re, bisect, collections
from ctypes import wintypes
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi")
winmm = ctypes.WinDLL("winmm")
# the map: (address, name), sorted
syms = []
preferred = 0x140000000
for line in open(exe[:-4] + ".map", errors="replace"):
    m = re.match(r"\s*[0-9a-f]{4}:[0-9a-f]{8}\s+(\S+)\s+([0-9a-f]{16})\s", line)
    if m:
        syms.append((int(m.group(2), 16), m.group(1)))
syms.sort()
addrs = [a for a, _ in syms]

class STARTUPINFO(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("lpReserved", wintypes.LPWSTR), ("lpDesktop", wintypes.LPWSTR), ("lpTitle", wintypes.LPWSTR),
                ("dwX", wintypes.DWORD), ("dwY", wintypes.DWORD), ("dwXSize", wintypes.DWORD), ("dwYSize", wintypes.DWORD),
                ("dwXCountChars", wintypes.DWORD), ("dwYCountChars", wintypes.DWORD), ("dwFillAttribute", wintypes.DWORD),
                ("dwFlags", wintypes.DWORD), ("wShowWindow", wintypes.WORD), ("cbReserved2", wintypes.WORD),
                ("lpReserved2", ctypes.c_void_p), ("hStdInput", wintypes.HANDLE), ("hStdOutput", wintypes.HANDLE), ("hStdError", wintypes.HANDLE)]
class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [("hProcess", wintypes.HANDLE), ("hThread", wintypes.HANDLE), ("dwProcessId", wintypes.DWORD), ("dwThreadId", wintypes.DWORD)]

CONTEXT_SIZE = 1232
buf = ctypes.create_string_buffer(CONTEXT_SIZE + 16)
base_addr = (ctypes.addressof(buf) + 15) & ~15
counts = collections.Counter()
raw = collections.Counter()
total = 0
nul = k32.CreateFileW("NUL", 0x40000000, 3, None, 3, 0, None)
for run in range(runs):
    si = STARTUPINFO(); si.cb = ctypes.sizeof(si); si.dwFlags = 0x100; si.hStdOutput = nul; si.hStdError = nul
    pi = PROCESS_INFORMATION()
    ok = k32.CreateProcessW(exe, None, None, None, True, 0x4, None, None, ctypes.byref(si), ctypes.byref(pi))
    if not ok:
        raise SystemExit(f"CreateProcess failed {ctypes.get_last_error()}")
    k32.ResumeThread(pi.hThread)
    winmm.timeBeginPeriod(1)
    image = None
    while k32.WaitForSingleObject(pi.hProcess, 1) == 0x102:
        if image is None:
            mods = (ctypes.c_void_p * 1)(); need = wintypes.DWORD()
            if psapi.EnumProcessModules(pi.hProcess, mods, ctypes.sizeof(mods), ctypes.byref(need)):
                image = mods[0] or None
            continue
        if k32.SuspendThread(pi.hThread) == 0xFFFFFFFF:
            break
        ctypes.memset(base_addr, 0, CONTEXT_SIZE)
        ctypes.c_uint32.from_address(base_addr + 0x30).value = 0x100001
        if k32.GetThreadContext(pi.hThread, ctypes.c_void_p(base_addr)):
            rip = ctypes.c_uint64.from_address(base_addr + 0xF8).value
            a = rip - image + preferred
            i = bisect.bisect_right(addrs, a) - 1
            name = syms[i][1] if i >= 0 and a < preferred + 0x10000000 else "(outside: system)"
            counts[name] += 1
            raw[a] += 1
            total += 1
        k32.ResumeThread(pi.hThread)
    winmm.timeEndPeriod(1)
    k32.CloseHandle(pi.hThread); k32.CloseHandle(pi.hProcess)
print(f"{total} samples")
for name, n in counts.most_common(30):
    print(f"{100 * n / total:6.2f}%  {name}")

# each function asked for: its instructions, with the samples at each
for name in args.show:
    symbol = "sf_" + name
    found = [i for i, (_, n) in enumerate(syms) if n == symbol]
    if not found:
        print(f"no function {name}")
        continue
    lo, hi = syms[found[0]][0], syms[found[0] + 1][0]
    dis = subprocess.run(["objdump", "-d", "--no-show-raw-insn", f"--start-address={lo:#x}", f"--stop-address={hi:#x}", exe], capture_output=True, text=True).stdout
    print(f"== {name}: {sum(v for a, v in raw.items() if lo <= a < hi)} samples, {hi - lo} bytes")
    for line in dis.splitlines():
        parts = line.split(":", 1)
        try:
            a = int(parts[0].strip(), 16)
        except ValueError:
            continue
        print(f"{raw.get(a, 0):5d} {line.strip()}")
