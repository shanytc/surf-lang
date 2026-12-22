"""Makes tests/math: a Surf program (values.sf) that prints C's math functions' results for chosen
inputs, and what it must print (expected.txt): each result's bits, the double nearest the true
value, worked out with mpmath (the C libraries' own functions aren't correctly rounded, so no C
program can be the reference). The inputs: each function's extremes and special values, halfway
and exact cases, angles next to multiples of pi/2, and values drawn at random (seeded).

usage: python scripts/math_values.py"""
import math, os, random, struct
from fractions import Fraction
import mpmath as mp

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "tests", "math")


def bits(x):
    return struct.unpack("<Q", struct.pack("<d", x))[0]


def from_bits(b):
    return struct.unpack("<d", struct.pack("<Q", b))[0]


def nearest(v):
    """The double nearest mpf v (halves to even)."""
    if mp.isnan(v):
        return math.nan
    if mp.isinf(v):
        return math.inf if v > 0 else -math.inf
    if v == 0:
        return 0.0
    sign, man, exp, bc = v._mpf_
    if exp + bc > 1100:
        return -math.inf if sign else math.inf
    if exp + bc < -1200:
        return -0.0 if sign else 0.0
    f = Fraction(int(man)) * Fraction(2) ** int(exp)
    try:
        r = float(f)
    except OverflowError:
        r = math.inf
    return -r if sign else r


def rounded(fn, *args):
    """fn(*args) rounded to a double, at more precision until two agree."""
    last = None
    for prec in (160, 260, 400, 800):
        with mp.workprec(prec):
            v = fn(*[mp.mpf(a) for a in args])
            if isinstance(v, mp.mpc):
                if v.imag != 0:
                    return math.nan
                v = v.real
            r = nearest(v)
        if last is not None and (r == last or (r != r and last != last)):
            return r
        last = r
    raise ValueError(f"no agreement for {args}")


def exact_sqrt(s):
    """sqrt of a Fraction, rounded to the nearest double exactly (halfway cases too)."""
    if s == 0:
        return 0.0
    num, den, k = s.numerator, s.denominator, 0
    while num < den << 240:
        num <<= 2
        k += 1
    while num > den << 260:
        den <<= 2
        k -= 1
    q = num // den
    r = math.isqrt(q)
    exact = q * den == num and r * r == q
    v = (Fraction(r) if exact else Fraction(2 * r + 1, 2)) / Fraction(2) ** k
    try:
        return float(v)
    except OverflowError:
        return math.inf


def special(name, args):
    """C99's result where an input is infinite or nan, or the result isn't a finite real."""
    x = args[0]
    nan, inf = math.nan, math.inf
    if name == "pow":
        y = args[1]
        if y == 0 or x == 1:
            return 1.0
        if x != x or y != y:
            return nan
        odd = abs(y) < 2 ** 53 and y == int(y) and int(y) % 2 == 1
        if x == 0:
            if y < 0:
                return math.copysign(inf, x) if odd else inf
            return x if odd else 0.0
        if math.isinf(x):
            if x > 0:
                return 0.0 if y < 0 else inf
            if y < 0:
                return -0.0 if odd else 0.0
            return -inf if odd else inf
        if math.isinf(y):
            if x == -1:
                return 1.0
            return inf if (abs(x) < 1) == (y < 0) else 0.0
        if x < 0 and y != int(y):
            return nan
        return None
    if name == "atan2":
        y, x = args
        if x != x or y != y:
            return nan
        if y == 0 or math.isinf(x) or math.isinf(y) or x == 0:
            return math.atan2(y, x)
        return None
    if name == "hypot":
        if math.isinf(x) or math.isinf(args[1]):
            return inf
        if x != x or args[1] != args[1]:
            return nan
        return None
    if x != x:
        return nan
    if math.isinf(x):
        table = {"exp": (inf, 0.0), "exp2": (inf, 0.0), "expm1": (inf, -1.0), "log": (inf, nan), "log2": (inf, nan),
                 "log10": (inf, nan), "log1p": (inf, nan), "sin": (nan, nan), "cos": (nan, nan), "tan": (nan, nan),
                 "asin": (nan, nan), "acos": (nan, nan), "atan": (math.pi / 2, -math.pi / 2), "sinh": (inf, -inf),
                 "cosh": (inf, inf), "tanh": (1.0, -1.0), "asinh": (inf, -inf), "acosh": (inf, nan), "atanh": (nan, nan),
                 "cbrt": (inf, -inf), "rint": (inf, -inf)}
        return table[name][0 if x > 0 else 1]
    if name in ("log", "log2", "log10") and x <= 0:
        return -inf if x == 0 else nan
    if name == "log1p" and x <= -1:
        return -inf if x == -1 else nan
    if name in ("asin", "acos", "atanh") and abs(x) > 1:
        return nan
    if name == "atanh" and abs(x) == 1:
        return math.copysign(inf, x)
    if name == "acosh" and x < 1:
        return nan
    if x == 0 and name in ("sin", "tan", "asin", "atan", "sinh", "tanh", "asinh", "atanh", "cbrt", "expm1", "log1p", "rint"):
        return x
    return None


MPF = {
    "exp": mp.exp, "exp2": lambda x: mp.power(2, x), "expm1": mp.expm1, "log": mp.log, "log2": lambda x: mp.log(x, 2),
    "log10": mp.log10, "log1p": mp.log1p, "sin": mp.sin, "cos": mp.cos, "tan": mp.tan, "asin": mp.asin, "acos": mp.acos,
    "atan": mp.atan, "sinh": mp.sinh, "cosh": mp.cosh, "tanh": mp.tanh, "asinh": mp.asinh, "acosh": mp.acosh, "atanh": mp.atanh,
    "atan2": mp.atan2,
}


def reference(name, args):
    s = special(name, args)
    if s is not None:
        return s
    x = args[0]
    if name == "rint":
        return math.copysign(float(round(Fraction(x))), x)
    if name == "cbrt":
        f = Fraction(abs(x))
        c = round(abs(x) ** (1 / 3))
        if Fraction(c) ** 3 == f:
            return math.copysign(float(c), x)
        return math.copysign(rounded(mp.cbrt, abs(x)), x)
    if name == "hypot":
        return exact_sqrt(Fraction(x) ** 2 + Fraction(args[1]) ** 2)
    if name == "pow":
        y = args[1]
        if x > 0 and math.frexp(x)[0] == 0.5:
            e = Fraction(y) * (math.frexp(x)[1] - 1)
            if e.denominator == 1 and abs(e) < 5000:
                return float(Fraction(2) ** int(e)) if e < 1024 else inf
        if y == int(y) and abs(y) <= 4096:
            f = Fraction(x) ** int(y)
            try:
                return float(f)
            except OverflowError:
                return math.inf if f > 0 else -math.inf
        if y * 2 == int(y * 2) and abs(y) <= 4096 and x > 0:
            # x^(n/2): exactly where x is a square
            root = exact_sqrt(Fraction(x))
            if Fraction(root) ** 2 == Fraction(x):
                f = Fraction(root) ** int(y * 2)
                try:
                    return float(f)
                except OverflowError:
                    return math.inf
        return rounded(mp.power, abs(x), y) * (-1 if x < 0 and y == int(y) and int(y) % 2 else 1)
    return rounded(MPF[name], *args)


SPECIALS = [0.0, -0.0, math.inf, -math.inf, math.nan, 1.0, -1.0, 0.5, 2.0, 5e-324, -5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, -1.7976931348623157e308]


def log_uniform(rng, lo, hi, signed=False):
    x = from_bits(bits(2.0 ** rng.uniform(lo, hi)) ^ rng.getrandbits(20))
    return -x if signed and rng.random() < 0.5 else x


def inputs(name, rng, n):
    xs = list(SPECIALS)
    u = rng.uniform
    for _ in range(n):
        r = rng.random()
        if name == "exp":
            x = u(-745.5, 709.9) if r < 0.4 else u(-1, 1) if r < 0.7 else log_uniform(rng, -60, 0, True)
        elif name == "exp2":
            x = u(-1080, 1024) if r < 0.5 else u(-1, 1) if r < 0.8 else rng.randint(-1080, 1024) / rng.choice([1, 2, 128])
        elif name == "expm1":
            x = u(-40, 710) if r < 0.4 else u(-1, 1) if r < 0.7 else log_uniform(rng, -60, 0, True)
        elif name in ("log", "log2", "log10"):
            x = from_bits(rng.getrandbits(62)) if r < 0.4 else 1 + u(-0.02, 0.02) if r < 0.7 else log_uniform(rng, -60, 60) if r < 0.9 else from_bits(rng.getrandbits(52))
        elif name == "log1p":
            x = log_uniform(rng, -60, 0, True) if r < 0.5 else log_uniform(rng, -60, 1000) if r < 0.8 else u(-1, 1)
        elif name in ("sin", "cos", "tan"):
            x = u(-10, 10) if r < 0.4 else log_uniform(rng, -40, 1023, True) if r < 0.8 else rng.randint(1, 10 ** 6) * math.pi / 2
        elif name in ("asin", "acos", "atanh"):
            x = u(-1, 1) if r < 0.5 else (1 - log_uniform(rng, -53, -1)) * rng.choice([1, -1]) if r < 0.8 else log_uniform(rng, -60, 0, True)
        elif name == "atan":
            x = log_uniform(rng, -40, 80, True)
        elif name in ("sinh", "cosh", "tanh"):
            x = u(-720, 720) if r < 0.3 else u(-25, 25) if r < 0.6 else log_uniform(rng, -40, 2, True)
        elif name == "asinh":
            x = log_uniform(rng, -40, 1000, True)
        elif name == "acosh":
            x = 1 + log_uniform(rng, -52, 1000)
        elif name == "cbrt":
            x = log_uniform(rng, -1070, 1020, True) if r < 0.7 else float(rng.randint(1, 2 ** 17) ** 3) * rng.choice([1, -1, 0.125])
        elif name == "rint":
            x = u(-1e6, 1e6) if r < 0.5 else rng.randint(-1000, 1000) / 2
        xs.append(x)
    if name in ("sin", "cos", "tan"):
        # the double nearest a multiple of pi/2 (Payne and Hanek's hardest), and the largest
        xs += [6381956970095103 * 2.0 ** 797, -6381956970095103 * 2.0 ** 797, 0.7853981633974483, 1e22, 1e300, 1.5707963267948966]
    if name == "exp":
        xs += [709.782712893384, 709.7827128933841, -708.3964185322641, -745.1332191019411, -745.1332191019412]
    if name == "log":
        xs += [1.0000000000000002, 0.9999999999999999, math.e, 10.0]
    return xs


def pairs(name, rng, n):
    ps = [(a, b) for a in SPECIALS[:9] for b in SPECIALS[:9]]
    u = rng.uniform
    for _ in range(n):
        r = rng.random()
        if name == "pow":
            if r < 0.3:
                p = (log_uniform(rng, -20, 20), u(-50, 50))
            elif r < 0.45:
                p = (1 + u(-1e-3, 1e-3), u(-1e5, 1e5))
            elif r < 0.6:
                p = (-log_uniform(rng, -10, 10), float(rng.randint(-60, 60)))
            elif r < 0.8:
                # whole powers: exact results and halfway ones
                p = (float(rng.randint(1, 2 ** 26)) * 2.0 ** rng.randint(-30, 30), float(rng.randint(1, 4)))
            else:
                q = float(rng.randint(1, 2 ** 20))
                p = (q * q, rng.choice([0.5, 1.5, 2.5, -0.5, -1.5]))
        elif name == "atan2":
            p = (log_uniform(rng, -80, 80, True), log_uniform(rng, -80, 80, True))
        else:
            if r < 0.6:
                p = (log_uniform(rng, -80, 80, True), log_uniform(rng, -80, 80, True))
            else:
                # Pythagorean triples scaled to 53 bits: some exactly halfway between two doubles
                a, b = rng.randint(2 ** 25, 2 ** 26), rng.randint(1, 2 ** 26)
                s = 2.0 ** rng.randint(-40, 40)
                p = ((a * a - b * b) * s, 2 * a * b * s)
        ps.append(p)
    if name == "pow":
        ps += [(2.0, -1075.0), (2.0, -1074.5), (0.5, 1074.0), (3.0, 33.0), (3.0, 34.0), (10.0, 22.0), (10.0, 23.0), (2.0, 1023.5), (134217727.0, 2.0), (-1.0, 1e300)]
    if name == "pow":
        # powers of 2 to a multiple of 1/128 or less: exact, down to halfway between 0 and the
        # smallest double (2^-1075), which no number of digits decides
        ps += [(2.0 ** 128, -1075 / 128), (2.0 ** 128, -1074 / 128), (2.0 ** 512, -1075 / 512), (2.0 ** 512, -1073 / 512), (2.0 ** 256, 1.99609375), (2.0 ** -128, 1075 / 128), (2.0 ** 512, -1075 / 512 - 2.0 ** -40)]
    return ps


ONE = ["exp", "exp2", "expm1", "log", "log2", "log10", "log1p", "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "cbrt", "rint"]
TWO = ["pow", "atan2", "hypot"]
N = 24


def table(name, values):
    lines = [f"let {name}: [u64; {len(values)}] = ["]
    for k in range(0, len(values), 4):
        lines.append("    " + ", ".join(f"0x{bits(v):016X}" for v in values[k:k + 4]) + ",")
    lines[-1] = lines[-1].rstrip(",")
    lines.append("];")
    return "\n".join(lines)


def main():
    src = ["// Made by scripts/math_values.py: C's math functions' results for chosen inputs, as their bits",
           "// (a nan as `nan`), which tests/math.rs compares with expected.txt on every target.", "",
           "fn bits_of(x: float) -> u64 {", "    return ((&x) as *u64)[0];", "}", "",
           "fn value(b: u64) -> float {", "    return ((&b) as *float)[0];", "}", "",
           "fn show(name: str, x: float) {", "    if x != x {", "        print(\"{} nan\", name);", "    } else {",
           "        print(\"{} {}\", name, bits_of(x));", "    }", "}", ""]
    body = ["fn main() {"]
    expected = []
    for name in ONE + TWO:
        rng = random.Random(f"surf-math-{name}")
        args_list = pairs(name, rng, N) if name in TWO else [(x,) for x in inputs(name, rng, N)]
        src.append(table(f"{name}_x", [a[0] for a in args_list]))
        if name in TWO:
            src.append(table(f"{name}_y", [a[1] for a in args_list]))
        src.append("")
        call = f"{name}(value({name}_x[i]), value({name}_y[i]))" if name in TWO else f"{name}(value({name}_x[i]))"
        body += [f"    for i in 0..{len(args_list)} {{", f"        show(\"{name}\", {call});", "    }"]
        for args in args_list:
            want = reference(name, args)
            expected.append(f"{name} nan" if want != want else f"{name} {bits(want)}")
    body.append("}")
    os.makedirs(OUT, exist_ok=True)
    open(os.path.join(OUT, "values.sf"), "w", newline="", encoding="utf-8").write(("\n".join(src + body) + "\n").replace("\n", "\r\n"))
    open(os.path.join(OUT, "expected.txt"), "w", newline="", encoding="utf-8").write("\r\n".join(expected) + "\r\n")
    print(f"wrote tests/math/values.sf and expected.txt ({len(expected)} values)")


main()
