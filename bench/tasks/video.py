"""A video of what run.py measured: python bench/tasks/video.py RESULTS.json OUT.mp4 [--cpu avx2] [--still FOLDER]

Every number, winner and sentence about who won is worked out from RESULTS.json (run.py --out): nothing is typed in here.
Less than TIE apart is called a tie. Needs Pillow and ffmpeg. `--still` writes one picture of each slide instead."""
import argparse
import json
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

W, H, FPS = 1920, 1080, 60
TIE = 0.02
BACK, INK, SOFT, FAINT, TRACK, SURF, RIVAL = "#101216", "#f4f5f7", "#a9afb9", "#6f7682", "#1b1e25", "#3987e5", "#7b818c"
C_BUILDS = ["gcc", "gcc (MinGW)", "clang", "MSVC"]
TESTS = [
    ("ints", "Read 5 million numbers", "decimal text in memory, added up", {}),
    ("json", "JSON: read it, write it back", "30,000 objects, 6.6 MB, into a document and out again", {"C": "yyjson", "Rust": "sonic-rs", "Surf": "our own code", "Blood": "std.json"}),
    ("sort", "Sort 5 million numbers", "random 64-bit, the same radix sort in all four", {}),
    ("csv", "Add up 10 million CSV rows", "count, sum, least and most of 154 stations", {}),
]
LENGTHS = [5.0, 7.5, 7.5, 7.5, 7.5, 7.5, 8.5]


def font(weight, size, cache={}):
    if (weight, size) not in cache:
        for name in ({"b": "Inter-SemiBold.ttf", "m": "Inter-Medium.ttf", "r": "Inter-Regular.ttf"}[weight], {"b": "segoeuib.ttf"}.get(weight, "segoeui.ttf"), "DejaVuSans.ttf"):
            try:
                cache[weight, size] = ImageFont.truetype(name, size)
                break
            except OSError:
                continue
    return cache[weight, size]


def eased(x):
    x = min(1.0, max(0.0, x))
    return 1 - (1 - x) ** 3


def mixed(color, part, back=BACK):
    a, b = [[int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in (color, back)]
    return tuple(round(y + (x - y) * part) for x, y in zip(a, b))


def rows_of(numbers):
    """The four languages' numbers, the least first: (language, which build, number). C's is its best compiler's."""
    c = min((n for n in C_BUILDS if n in numbers), key=lambda n: numbers[n])
    rows = [("Surf", "", numbers["Surf"]), ("C", c.replace(" (MinGW)", ""), numbers[c]), ("Rust", "", numbers["Rust"]), ("Blood", "", numbers["Blood"])]
    return sorted(rows, key=lambda r: r[2])


def outcome(rows):
    """Who is first: the languages less than TIE from the least."""
    return [r[0] for r in rows if r[2] <= rows[0][2] * (1 + TIE)]


def said(rows, better):
    first = outcome(rows)
    if len(first) > 1:
        return " and ".join([", ".join(first[:-1]), first[-1]]) + f" tie (less than {TIE:.0%} apart)"
    times = rows[1][2] / rows[0][2]
    by = f"{times:.1f}×" if times >= 1.5 else f"{(times - 1) * 100:.0f}%"
    return f"{rows[0][0]} is {better} than {rows[1][0]} by {by}" if times < 1.5 else f"{rows[0][0]}: {by} {better} than {rows[1][0]}"


def shown(v, unit):
    return f"{v:.1f} ms" if unit == "ms" else f"{v:.2f} s" if unit == "s" else f"{v / 1000:,.0f} KB"


def bars(d, rows, unit, notes, top, step, t, height, left=430, right=1560):
    """Bars that all grow at the same speed: the least is done first. `t`: 0 to 1, when the longest is done."""
    most = max(r[2] for r in rows)
    first = outcome(rows)
    for i, (name, build, v) in enumerate(rows):
        y = top + i * step
        full = (right - left) * v / most
        now = min(full, (right - left) * t)
        note = notes.get(name) or build
        thin = height < 80
        if thin and note:
            name_shown, note = f"{name} ({note})", ""
        else:
            name_shown = name
        d.text((left - 40, y + height / 2 - (18 if note else 0)), name_shown, font=font("b", 36 if thin else 46), fill=INK, anchor="rm")
        if note:
            d.text((left - 40, y + height / 2 + 28), note, font=font("r", 25), fill=SOFT, anchor="rm")
        d.rounded_rectangle((left, y, right, y + height), 6, fill=TRACK)
        if now >= 1:
            d.rounded_rectangle((left, y, left + max(now, 8), y + height), 6, fill=SURF if name == "Surf" else RIVAL)
        d.text((right + 30, y + height / 2), shown(v * now / full, unit), font=font("b", 42), fill=INK if now >= full else SOFT, anchor="lm")
        if now >= full and name in first:
            tag, inside = "FIRST" if len(first) == 1 else "TIED FIRST", full > 190
            d.text((left + (22 if inside else full + 18), y + height / 2), tag, font=font("b", 24), fill=INK if not inside else "#ffffff" if name == "Surf" else BACK, anchor="lm")


def head(d, title, under, a):
    d.text((120, 120), title, font=font("b", 74), fill=mixed(INK, a), anchor="lm")
    d.text((122, 196), under, font=font("r", 34), fill=mixed(SOFT, a), anchor="lm")


def draw(slide, t, data):
    im = Image.new("RGB", (W, H), BACK)
    d = ImageDraw.Draw(im)
    a = eased(t / 0.5)
    foot = "One core of an AMD Ryzen 9 5950X, Windows 11. Median of the runs, all checked to give the same results. Lower is better."
    if slide == 0:
        d.text((W / 2, 380), "Surf", font=font("b", 190), fill=mixed(SURF, a), anchor="mm")
        d.text((W / 2, 540), "against C, Rust and Blood", font=font("b", 70), fill=mixed(INK, eased((t - 0.4) / 0.6)), anchor="mm")
        d.text((W / 2, 660), "The same four jobs on the same machine, measured by us.", font=font("r", 38), fill=mixed(SOFT, eased((t - 0.9) / 0.6)), anchor="mm")
        d.text((W / 2, 716), "C is the best of gcc, clang and MSVC. We show where Surf loses, too.", font=font("r", 38), fill=mixed(SOFT, eased((t - 0.9) / 0.6)), anchor="mm")
        return im
    if slide <= len(TESTS):
        key, title, under, notes = TESTS[slide - 1]
        rows = rows_of({n: v["median"] for n, v in data["times"][key].items()})
        head(d, title, under, a)
        bars(d, rows, "ms", notes, 300, 150, (t - 0.6) / 3.0 if t > 0.6 else 0, 104)
        if t > 4.0:
            d.text((120, 950), said(rows, "faster"), font=font("b", 48), fill=mixed(INK, eased((t - 4.0) / 0.5)), anchor="lm")
        d.text((120, 1032), foot, font=font("r", 25), fill=FAINT, anchor="lm")
        return im
    build = rows_of(data["build"])
    size = rows_of({n: data["size"][f"{n} tasks"] for n in data["build"]})
    if slide == len(TESTS) + 1:
        head(d, "Build it, and what comes out", "the program of the number, sort and CSV tests, optimized, from nothing", a)
        g = (t - 0.6) / 2.5 if t > 0.6 else 0
        d.text((120, 278), "Build time", font=font("m", 34), fill=INK, anchor="lm")
        bars(d, build, "s", {}, 310, 74, g, 56)
        d.text((120, 648), "Size of the program", font=font("m", 34), fill=INK, anchor="lm")
        bars(d, size, "b", {}, 680, 74, g, 56)
        d.text((120, 1032), "All four use a C library outside the program; Rust's and Blood's also hold their own standard library. Lower is better.", font=font("r", 25), fill=FAINT, anchor="lm")
        return im
    head(d, "The result", "who came first, by test", a)
    lines = [(title, rows_of({n: v["median"] for n, v in data["times"][key].items()}), "faster", "ms") for key, title, _, _ in TESTS] + [("Build time", build, "faster", "s"), ("Program size", size, "smaller", "b")]
    for i, (title, rows, _, unit) in enumerate(lines):
        a = eased((t - 0.5 - i * 0.35) / 0.4)
        y = 310 + i * 100
        first = outcome(rows)
        mine = next(r for r in rows if r[0] == "Surf")
        d.text((120, y), title, font=font("m", 40), fill=mixed(INK, a), anchor="lm")
        d.text((900, y), (" = ".join(first) if len(first) < 4 else "All four tie"), font=font("b", 44), fill=mixed(INK, a), anchor="lm")
        if "Surf" in first:
            d.rounded_rectangle((866, y - 24, 874, y + 24), 4, fill=mixed(SURF, a))
        rest = next((r for r in rows if r[0] != "Surf"))
        d.text((1800, y), f"Surf {shown(mine[2], unit)}, {rest[0]} {shown(rest[2], unit)}", font=font("r", 32), fill=mixed(SOFT, a), anchor="rm")
        d.line((120, y + 50, 1800, y + 50), fill=mixed("#262a33", a), width=2)
    won = sum("Surf" in outcome(r) for _, r, _, _ in lines)
    alone = sum(outcome(r) == ["Surf"] for _, r, _, _ in lines)
    if t > 3.2:
        text = f"Surf: first in {alone} of {len(lines)}" + (f", tied for first in {won - alone}" if won > alone else "") + (f", behind in {len(lines) - won}" if won < len(lines) else "")
        d.text((120, 965), text, font=font("b", 50), fill=mixed(INK, eased((t - 3.2) / 0.5)), anchor="lm")
    d.text((120, 1036), "Programs, script and settings: bench/tasks in github.com/shanytc/surf-lang", font=font("r", 25), fill=FAINT, anchor="lm")
    return im


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("results")
    a.add_argument("out", nargs="?")
    a.add_argument("--cpu", default="avx2")
    a.add_argument("--still")
    a = a.parse_args()
    data = json.loads(Path(a.results).read_text(encoding="utf-8"))[a.cpu]
    if a.still:
        Path(a.still).mkdir(parents=True, exist_ok=True)
        for i, length in enumerate(LENGTHS):
            draw(i, length - 0.5, data).save(Path(a.still) / f"slide{i}.png")
        return
    video = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", "-c:v", "libx264", "-preset", "medium", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", a.out], stdin=subprocess.PIPE)
    for i, length in enumerate(LENGTHS):
        last, still = None, None
        for f in range(round(length * FPS)):
            t = f / FPS
            # (nothing moves after five seconds, until the slide fades)
            if t < 5.2 or still is None:
                still = draw(i, t, data)
            left = length - t
            frame = Image.blend(Image.new("RGB", (W, H), BACK), still, left / 0.3) if left < 0.3 else still
            video.stdin.write(frame.tobytes())
    video.stdin.close()
    if video.wait():
        raise SystemExit("ffmpeg failed")


if __name__ == "__main__":
    main()
