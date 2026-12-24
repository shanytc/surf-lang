"""Makes the tables and constants of Surf's own math (src/frontend/math.sf) with mpmath, and writes
them over those at the end of math.sf: each a double-double (hi, lo) unless it says, written so
Surf reads them back exactly (Python's repr round-trips).

usage: python scripts/math_tables.py"""
import os
import struct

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


def bits_of(x):
    return struct.unpack("<Q", struct.pack("<d", float(x)))[0]


def double_of(b):
    return struct.unpack("<d", struct.pack("<Q", b & (1 << 64) - 1))[0]


def multiple(v, bits):
    """v's nearest multiple of 2^-bits, and the rest."""
    head = mp.nint(v * mp.mpf(2) ** bits) / mp.mpf(2) ** bits
    return float(head), v - head


def number(name, v):
    return f"const {name}: float = {lit(v)};"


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
# log(1 + t)/t's and atan(t)/t's series
out.append("// log(1 + t)/t's series, each a double-double\n" + table("__sf_log_series", [v for i in range(20) for v in dd(mp.mpf((-1) ** i) / (i + 1))]))
out.append("// atan(t)/t's in t^2, so\n" + table("__sf_atan_series", [v for i in range(12) for v in dd(mp.mpf((-1) ** i) / (2 * i + 1))]))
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

# the first stages' tables (see math.sf: the cheap way nearly every call takes)
def log_rows(base, error, part):
    """For each 128th from 1 to 2, z in it and c in its middle: r near 1/(z base), of few enough bits that
    t = z r - 1/base is exact, c r - 1/base, -log(r base) (over base) less 1023 log(2)'s first part, a
    multiple of 2^-42, and the rest, less 1023 times the second's."""
    rows = []
    one = mp.mpf(float(1 / base))
    for i in range(128):
        ends = [1 + mp.mpf(i + e) / 128 for e in (0, 1)]
        c = (ends[0] + ends[1]) / 2
        best = None
        for bits in range(7, 12):
            unit = mp.mpf(2) ** -bits
            for k in range(-1, 3):
                r = (mp.floor(1 / (base * c) / unit) + k) * unit
                most = max(abs(e * r - one) for e in ends)
                if most <= 2 * unit and r <= 512 * unit and (best is None or most < best[0]):
                    best = (most, r)
        r = best[1]
        hi, rest = multiple(-mp.log(r * base) / base, 42)
        rows += [r, c * r - one, mp.mpf(hi) - 1023 * mp.mpf(part[0]), rest - 1023 * mp.mpf(part[1]) - (1 / base - one) + mp.mpf(error)]
    return rows


vals = []
for n in range(128):
    s = mp.sin(n * mp.pi / 64) if n % 64 else mp.mpf(0)
    hi, rest = multiple(s, 25)
    vals += [hi, rest]
out.append("// sin of n pi/64 for n = 0..127, the whole circle: a multiple of 2^-25 and the rest (its cosine 32\n// further on)\n" + table("__sf_circle", vals))
sines, tans = [], []
for i in range(105):
    c = mp.mpf(i) / 128
    t = mp.tan(c)
    for v, into in ((mp.sin(c), sines), (mp.cos(c), sines), (t, tans), (1 + t * t, tans)):
        into.extend(multiple(v, 25))
out.append("// sin and cos of c = 0, 1/128 ... 104/128, each a multiple of 2^-25 and the rest\n" + table("__sf_sine_short", sines))
out.append("// tan c and 1 + tan^2 c, so\n" + table("__sf_tan_short", tans))
near = []
for i in range(16, 113):
    c = mp.mpf(i) / 256
    near.extend(multiple(mp.atan(c), 25) + (float(1 / (1 + c * c)),))
out.append("// atan c and 1/(1 + c^2) for c = 16/256, 17/256 ... 112/256, atan c a multiple of 2^-25 and\n// the rest\n" + table("__sf_atan_near", near))
step = mp.pi / 64
first, rest = split_bits(step, 32)
second, rest = split_bits(rest, 32)
out.append("// 64/pi, and pi/64 in three parts, n times the first two exact for n below 2^21\n" + "\n".join(number(f"__SF_CIRCLE_{k}", v) for k, v in (("N", 1 / step), ("1", first), ("2", second), ("3", rest))))


def arc_row(c,w,n,odd):
    """p2.. (n of them): asin(c + u) = A + G u + u^2 p(u) on |u| <= w, by interpolation at Chebyshev's points"""
    A=mp.asin(c);G=1/mp.sqrt(1-c*c)
    f=lambda u:(mp.asin(c+u)-A-G*u)/u**2
    pts=[w*mp.cos(mp.pi*(2*k+1)/(2*n)) for k in range(n)]
    pts=[p if abs(p)>w*mp.mpf(10)**-6 else w*mp.mpf(10)**-6 for p in pts]
    M=mp.matrix(n,n);b=mp.matrix(n,1)
    for i,p in enumerate(pts):
        for j in range(n):M[i,j]=p**j
        b[i]=f(p)
    q=mp.lu_solve(M,b)
    q=[mp.mpf(float(q[j])) for j in range(n)]
    e=max(abs((mp.polyval(q[::-1],u)-f(u))*u*u) for u in [w*mp.mpf(k)/40+mp.mpf(10)**-7 for k in range(-40,40)])
    return A,G,q,e


rows = []
for i in range(33):
    a, g, q, _ = arc_row(mp.mpf(i) / 64, mp.mpf(1) / 128, 7, 0)
    a, g = multiple(a, 25), multiple(g, 25)
    rows += [mp.mpf(a[0]) - mp.mpf(g[0]) * i / 64, a[1], *g, *q, *[0] * 5]
out.append("// asin's and acos's first stage: for c = 0, 1/64 ... 1/2, asin(c) = A and its slope G, each a multiple of\n// 2^-25 and the rest, A less G c for the first, and the rest of asin(c + u) over u^2 for |u| to 1/128\n" + table("__sf_arc_short", rows, 16))
half = multiple(mp.pi / 2, 25)
ends = [(0.0, 0.0, 1.0), (*half, -2.0), (0.0, 0.0, 1.0), (0.0, 0.0, 1.0), (*half, -1.0), (0.0, 0.0, 2.0), (*half, 1.0), (*multiple(mp.pi, 25), -2.0)]
out.append("// where from and how many times that is the result: asin to 1/2, above it; (none); acos of x to 1/2, above\n// it, of -x so\n" + table("__sf_arc_ends", [v for e in ends for v in e], 3))
vals = []
for n in range(128):
    vals += dd(mp.sin(n * mp.pi / 64)) if n % 64 else (0.0, 0.0)
out.append("// sin of n pi/64 as double-doubles, for the circle where multiplying and adding is one step, and\n// pi/64 less its first part\n" + table("__sf_circle_whole", vals) + "\n" + number("__SF_CIRCLE_23", mp.pi / 64 - mp.mpf(first)))


def middles(count):
    """The middles of each 16th of an octave from 2^-4 up."""
    return [mp.mpf(2) ** (i // 16 - 4) * (1 + (mp.mpf(i % 16) + mp.mpf(1) / 2) / 16) for i in range(count)]


out.append("// atan's first stage: atan(c), as a double-double, for c in the middle of each 16th of an octave\n// from 7/16 to 2^8\n" + table("__sf_atan_short", [v for c in middles(192)[44:] for v in dd(mp.atan(c))]))
first = [float(v) for v in multiple(mp.log(2), 42)]
out.append("// log's first stage: for each 128th from 1 to 2, z in it and c in its middle, r near 1/z of so few bits that\n// z r - 1 is exact, c r - 1, and -log(r) - 1023 ln2 in two parts as ln2's, a multiple of 2^-42 and the rest, with\n// the stage's error, 1.1e-20, in it\n" + table("__sf_ln_short", log_rows(mp.mpf(1), 1.1e-20, first)))
out.append("// log2's, as log's: r near 1/(z ln 2), c r - 1/ln 2, and -log2(r ln 2) - 1023, its rest with the error, 1.2e-19\n" + table("__sf_log2_short", log_rows(mp.log(2), 1.2e-19, (1, 0))))
second = [float(v) for v in multiple(mp.log(2) / mp.log(10), 42)]
out.append("// log10's, as log's, the error 6.5e-20\n" + table("__sf_log10_short", log_rows(mp.log(10), 6.5e-20, second)))
out.append(number("__SF_LG2_42", second[0]) + "\n" + number("__SF_LG2_42_LO", second[1]))
vals = []
for i in range(128):
    # (1 and 1/2 at the ends, where log x may be 0)
    r = mp.mpf(1) if i == 0 else mp.mpf(1) / 2 if i == 127 else mp.nint(256 / (1 + (mp.mpf(i) + mp.mpf(1) / 2) / 128)) / 256
    hi, rest = multiple(-mp.log(r), 42)
    c = mp.nint(4096 / r) / 4096
    vals += [r, hi, rest, c, c * r - 1]
out.append("// pow's first stage, its logarithm: for each 128th from 1 to 2, r near 1/z in 8 bits, -log(r) as a\n// multiple of 2^-42 and the rest, and for z r - 1 = (z - c) r + d (see `__sf_off_one`) c, 1/r in 12\n// bits after the point, and d\n" + table("__sf_log_short", vals, 5))
step = mp.log(2) / 1024
powers = [float(mp.mpf(2) ** (mp.mpf(j) / 1024)) for j in range(1024)]
more = mp.mpf(5) / 2**65
tails = [mp.mpf(2) ** (mp.mpf(j) / 1024) / mp.mpf(t) - 1 + more for j, t in enumerate(powers)]
tails[0] = double_of(0x43B0000000000001)
last = [double_of(bits_of(t) - (j << 42) - (994 << 52)) for j, t in enumerate(powers)]
out.append("// exp's and exp2's first stage: 2^(j/1024) for j = 0..1023, then the rest of\n// each over it and `__SF_FINE_MORE`; for j = 0, whose sums may be below 1, a number that makes `low` say what can't be told there;\n// then the first's bits less j 2^43 and 1.5 2^-8's, for `__sf_rounded`\n" + table("__sf_exp_fine", powers + tails + last))
first, rest = split_bits(step, 33)
out.append("// 1024/ln2, and ln2/1024 in two parts, k times the first exact for k below 2^20\n" + "\n".join(number(f"__SF_FINE_{k}", v) for k, v in (("N", 1 / step), ("1", first), ("2", rest), ("MORE", more))))
out.append("// the cube roots of 1, 2 and 4\n" + table("__sf_cbrt_two", [mp.cbrt(k) for k in (1, 2, 4)], 3))
out.append("// tanh's first stage: tanh(c), as a double-double, and 1 - tanh(c)^2, for c in the middle of each 16th\n// of an octave from 2^-4 to 8\n" + table("__sf_tanh_short", [v for c in middles(112) for v in (*dd(mp.tanh(c)), 1 - mp.tanh(c) ** 2)], 3))

MARK = "// Made by scripts/math_tables.py"
path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "frontend", "math.sf")
source = open(path, newline="", encoding="utf-8").read().replace("\r\n", "\n")
start = source.index("\n\n", source.index(MARK)) + 2
source = source[:start] + "\n\n".join(out) + "\n"
open(path, "w", newline="", encoding="utf-8").write(source.replace("\n", "\r\n"))
print("wrote", os.path.normpath(path))
