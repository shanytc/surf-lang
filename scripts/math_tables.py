"""Makes the tables and constants of Surf's own math (src/frontend/math.sf) with mpmath, and writes
them over those at the end of math.sf: each a double-double (hi, lo) unless it says, written so
Surf reads them back exactly (Python's repr round-trips).

usage: python scripts/math_tables.py"""
import os
import mpmath as mp

mp.mp.prec = 400


def dd(v):
    hi = float(v)
    lo = float(v - mp.mpf(hi))
    return hi, lo


def lit(x):
    r = repr(float(x))
    if r in ("inf", "-inf", "nan"):
        raise ValueError(r)
    if "e" not in r and "." not in r:
        r += ".0"
    return r


def table(name, values, per_line=4):
    out = [f"let {name}: [float; {len(values)}] = ["]
    for k in range(0, len(values), per_line):
        out.append("    " + ", ".join(lit(v) for v in values[k:k + per_line]) + ",")
    out[-1] = out[-1].rstrip(",")
    out.append("];")
    return "\n".join(out)


def split_bits(v, bits):
    """v rounded to `bits` significant bits (as a double), and the rest."""
    e = mp.floor(mp.log(abs(v), 2))
    scale = mp.mpf(2) ** (bits - 1 - e)
    head = mp.nint(v * scale) / scale
    return float(head), v - head


out = []
# exp: 2^(j/32), j = 0..31
vals = []
for j in range(32):
    vals += dd(mp.mpf(2) ** (mp.mpf(j) / 32))
out.append("// 2^(j/32) for j = 0..31, each as a double-double (hi, lo)\n" + table("__sf_exp_table", vals))
# log: for c = j/32, j = 22..46: 32/j and log(j/32), each a double-double
vals = []
for j in range(22, 47):
    vals += dd(mp.mpf(32) / j)
    vals += dd(mp.log(mp.mpf(j) / 32))
out.append("// for c = j/32, j = 22..46: 1/c and log(c), each a double-double (4 values for each j)\n" + table("__sf_log_table", vals))
# atan: atan(j/16), j = 0..16
vals = []
for j in range(17):
    vals += dd(mp.atan(mp.mpf(j) / 16))
out.append("// atan(j/16) for j = 0..16, each a double-double\n" + table("__sf_atan_table", vals))
# sin and cos at j/32, j = 0..26 (r = j/32 + u for |r| <= pi/4)
vals = []
for j in range(27):
    vals += dd(mp.sin(mp.mpf(j) / 32))
    vals += dd(mp.cos(mp.mpf(j) / 32))
out.append("// sin(j/32) and cos(j/32) for j = 0..26, each a double-double (4 values for each j)\n" + table("__sf_sincos_table", vals))

# 2/pi's bits after the point, 24 at a time, each as a whole number
chunks = []
with mp.workprec(2000):
    f = 2 / mp.pi
    for k in range(66):
        f *= 2 ** 24
        w = int(mp.floor(f))
        f -= w
        chunks.append(float(w))
out.append("// 2/pi's bits after the point, 24 at a time as whole numbers (for reducing big angles, as\n// Payne and Hanek do)\n" + table("__sf_two_over_pi", chunks, 6))

consts = []
def const(name, v):
    hi, lo = dd(v)
    consts.append(f"const {name}_HI: float = {lit(hi)};")
    consts.append(f"const {name}_LO: float = {lit(lo)};")

const("__SF_LN2", mp.log(2))
const("__SF_INV_LN2", 1 / mp.log(2))
const("__SF_INV_LN10", 1 / mp.log(10))
const("__SF_PI", mp.pi)
const("__SF_PI_2", mp.pi / 2)
# ln2/32 in three parts, the first two of 37 bits (k * part exact for |k| < 2^16)
L = mp.log(2) / 32
l1, rest = split_bits(L, 37)
l2, rest = split_bits(rest, 37)
l3 = float(rest)
consts.append(f"const __SF_EXP_L1: float = {lit(l1)};")
consts.append(f"const __SF_EXP_L2: float = {lit(l2)};")
consts.append(f"const __SF_EXP_L3: float = {lit(l3)};")
consts.append(f"const __SF_EXP_N: float = {lit(32 / mp.log(2))};")
consts.append(f"const __SF_3PI_4: float = {lit(3 * mp.pi / 4)};")
# ln2 in two parts, the first of 42 bits (k ln2's first part exact for |k| < 2^11)
h42, rest = split_bits(mp.log(2), 42)
consts.append(f"const __SF_LN2_42: float = {lit(h42)};")
consts.append(f"const __SF_LN2_42_LO: float = {lit(rest)};")
# pi/2 in three parts, the first two of 33 bits (n times each exact for n < 2^20)
p1, rest = split_bits(mp.pi / 2, 33)
p2, rest = split_bits(rest, 33)
consts.append(f"const __SF_PIO2_1: float = {lit(p1)};")
consts.append(f"const __SF_PIO2_2: float = {lit(p2)};")
consts.append(f"const __SF_PIO2_3: float = {lit(rest)};")
out.append("// constants, as double-doubles\n" + "\n".join(consts))

MARK = "// Made by scripts/math_tables.py"
path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "frontend", "math.sf")
source = open(path, newline="", encoding="utf-8").read().replace("\r\n", "\n")
start = source.index("\n\n", source.index(MARK)) + 2
source = source[:start] + "\n\n".join(out) + "\n"
open(path, "w", newline="", encoding="utf-8").write(source.replace("\n", "\r\n"))
print("wrote", os.path.normpath(path))
