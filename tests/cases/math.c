#include <math.h>
#include <stdio.h>
#include <stdlib.h>

/* Python's text for a double (Surf's `{}`): see floats.c */
static const char *repr(double x) {
    static char outs[16][64];
    static int next;
    char *out = outs[next++ % 16];
    char work[64];
    if (x != x) return "nan";
    if (x - x != 0) return x < 0 ? "-inf" : "inf";
    int p = 0;
    for (; p < 16; p++) {
        snprintf(work, sizeof work, "%.*e", p, x);
        if (strtod(work, 0) == x) break;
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
    out[o++] = power < 0 ? '-' : '+';
    sprintf(out + o, "%02d", power < 0 ? -power : power);
    return out;
}
#define R(x) repr(x)

static const char *truth(int value) { return value ? "true" : "false"; }

double hypotenuse(double a, double b) { return sqrt(a * a + b * b); }

int main(void) {
    double a = 3.0, b = 4.0;
    printf("%s %s %s %s %s %s\n", R(sqrt(a * a + b * b)), R(pow(2, 10)), R(floor(-2.5)), R(ceil(-2.5)), R(fabs(-0.0)), R(fmod(-7.5, 2)));
    printf("%.6f %.6f %.6f %.6f %.6f %.6f\n", sin(0.5), cos(0.5), tan(0.5), atan2(1, 2), exp(1.5), log(2));
    printf("%s %s\n", R(trunc(-2.7)), R(trunc(2.7)));

    printf("%s %s %s %s\n", R(hypotenuse(a, b)), R(sqrt(9.0)), R(pow(2.0, 10.0)), R(pow(2.0, 3)));
    printf("%s %s %s %s %s\n", R(floor(-2.5)), R(ceil(-2.5)), R(round(-2.5)), R(round(2.5)), R(round(-0.3)));
    printf("%s %s %s %s\n", R(trunc(-2.7)), R(fabs(-7.5)), R(1.5), R(3.0));
    printf("%.6f %.6f %.6f\n", exp(1.0), log(10.0), log10(100.0));
    printf("%s %s\n", truth(log(8.0) / log(2.0) > 2.99), truth(180.0 * (M_PI / 180) > 3.14));

    printf("%s %s %d %d\n", R(sqrt(2)), R(pow(3, 2)), (int)floor(-2.5), (int)ceil(-2.5));
    printf("%d %s\n", (int)trunc(-2.7), R(fabs(-1.25)));
    printf("%.6f %.6f %.6f %.6f\n", M_PI, M_E, 2 * M_PI, log(100) / log(10));
    printf("%s %s true true\n", R(INFINITY), R(-INFINITY));
    printf("%.6f %.6f\n", 1 * (180 / M_PI), 90 * (M_PI / 180));

    printf("%d %s %d %d\n", abs(-7), R(fabs(-2.5)), abs(7), abs(0));
    printf("%d %d %s %s\n", 1, 3, R(1.5), R(-1.0));
    printf("%d %d %d %d %d %d\n", (int)rint(0.5), (int)rint(1.5), (int)rint(2.5), (int)rint(-2.5), (int)rint(2.6), (int)rint(-2.6));
    int r = (int)rint(7.5) + 1;
    printf("%d\n", r);
    return 0;
}
