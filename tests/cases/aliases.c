#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* A float as Python shows it (Surf's `{}`): the shortest digits that read back as the same
   number (the same float if `single`), plain for exponents -4 to 15, else 1.5e+16; whole numbers
   end in `.0`. */
static const char *repr(double x, int single) {
    static char outs[16][64];
    static int next;
    char *out = outs[next++ % 16];
    char work[64];
    if (x != x) return "nan";
    if (x - x != 0) return x < 0 ? "-inf" : "inf";
    int p = 0;
    for (; p < 16; p++) {
        snprintf(work, sizeof work, "%.*e", p, x);
        double back = strtod(work, 0);
        if (single ? (float)back == (float)x : back == x) break;
    }
    snprintf(work, sizeof work, "%.*e", p, x);
    int start = work[0] == '-' ? 1 : 0, digits = 0, at = start;
    while (work[at] != 'e' && work[at] != 'E') {
        if (work[at] != '.') work[start + digits++] = work[at];
        at++;
    }
    int power = atoi(work + at + 1), o = 0;
    if (start) out[o++] = '-';
    if (-4 <= power && power < 16) {
        if (power < 0) {
            out[o++] = '0';
            out[o++] = '.';
            for (int z = 0; z < -power - 1; z++) out[o++] = '0';
            for (int d = 0; d < digits; d++) out[o++] = work[start + d];
        } else {
            for (int d = 0; d < power + 1; d++) out[o++] = d < digits ? work[start + d] : '0';
            out[o++] = '.';
            if (digits > power + 1) {
                for (int d = power + 1; d < digits; d++) out[o++] = work[start + d];
            } else {
                out[o++] = '0';
            }
        }
        out[o] = 0;
        return out;
    }
    out[o++] = work[start];
    if (digits > 1) {
        out[o++] = '.';
        for (int d = 1; d < digits; d++) out[o++] = work[start + d];
    }
    out[o++] = 'e';
    if (power < 0) {
        out[o] = '-';
        power = -power;
    } else {
        out[o] = '+';
    }
    o++;
    sprintf(out + o, "%02d", power);
    return out;
}
#define R(x) repr((x), 0)

static const char *truth(int value) { return value ? "true" : "false"; }

typedef double Meters;
typedef double Seconds;
typedef int Count;
typedef struct Point { int x, y; } Point;
typedef Point *PointRef;
typedef Point Pt;
typedef double Celsius;
typedef int Steps;
typedef const char *Label;
typedef struct { Steps steps; Celsius temp; Label place; } Reading;

static double fahrenheit(Celsius c) { return c * 9.0 / 5.0 + 32.0; }
static const char *describe(Steps s) { return s > 100 ? "far" : "near"; }
static double speed(Meters d, Seconds t) { return d / t; }
static Celsius hotter(Celsius a, Celsius b) { return a > b ? a : b; }
static Steps total(Steps *walks, Count n) {
    Steps sum = 0;
    for (int i = 0; i < n; i++) sum += walks[i];
    return sum;
}

int main(void) {
    Meters d = 100.0;
    Seconds t = 9.58;
    Count n = 3;
    double plain = d;
    printf("%.2f %d %s\n", speed(d, t), n + 1, R(plain + t));
    printf("%s%d%d%s\n", R(2), (int)2.9, 7, R(3));
    Pt p = {1, 2};
    PointRef r = &p;
    r->x = 10;
    printf("Point { x: %d, y: %d }\n", p.x, p.y);
    int late = 5;
    printf("%d\n", late * 2);

    Celsius c = 21.5, hot = 30;
    Steps s = 3;
    s += 2;
    s = s * 2 + 1;
    printf("%s%s%d\n", R(c), R(hot), s);
    printf("%.2f %s %s %8.3f|\n", c + hot, R(hotter(c, hot)), R(-c), c / 4);
    printf("%d%d%d%d%d%d%d%d%d\n", s / 2, s % 4, s & 6, s | 16, s ^ 1, ~s, s << 2, s >> 1, -s);
    printf("%s%d%d\n", R(fahrenheit(c)), s * 2, s * 2 * 2);
    c += 1.5;
    printf("%s%s%s%s%s%s\n", R(c), truth(c > 22.0), truth(c == 23.0), truth(c != hot), truth(20.0 < c && c < 25.0), truth(c <= hot));

    printf("%s%d%d%d%s%d\n", R(c + 1.0), s / 2, s, (int)c, R((double)s), (int)c);
    Steps back = s + 1;
    printf("%d%d%d\n", back, (int)sizeof(Celsius), (int)sizeof(Steps));

    Reading reading = {s, c, "lab"};
    printf("Reading { steps: %d, temp: %s, place: \"%s\" }\n", reading.steps, R(reading.temp), reading.place);
    printf("\"%s\" %s\n", reading.place, reading.place);
    reading.temp += 2.0;
    printf("%s%s\n", R(reading.temp), R(c));
    Steps *walks = malloc(sizeof(Steps) * 3);
    walks[0] = 50;
    walks[1] = s;
    walks[2] = 70;
    printf("%d\n", total(walks, 3));
    printf("%s%s%d\n", describe(s), describe(total(walks, 3)), s);
    return 0;
}
