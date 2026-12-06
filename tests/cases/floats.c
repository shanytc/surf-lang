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
#define RS(x) repr((x), 1)

static const char *truth(int value) { return value ? "true" : "false"; }

double area(double r) { return 3.14159 * r * r; }
double half(double x) { return x / 2; }
float third(float x) { return x / 3; }
double mean(double a, double b, double c, double d, double e) { return (a + b + c + d + e) / 5; }
double mix(int a, double x, int b, double y, int c, double z, int d, double w, int e, double v) {
    return a + x + b + y + c + z + d + w + e + v;
}

int main(void) {
    printf("%s %d %d %d\n", R(7.0 / 2), 7 / 2, 7 / 2, (int)(7.0 / 2));
    printf("%s %d %d %d\n", R(-7.0 / 2), -7 / 2, -7 / 2, -7 % 2);
    printf("%s %s\n", R(1.0 / 3), R(2.0 / 3));

    printf("%s %s %s %s\n", R(0.1 + 0.2), R(2.5), R(3.0), R(-0.0));
    printf("%s %s %s %s\n", R(1e16), R(1.5e-7), R(123456789.0), R(0.0001));
    printf("%s %s %s\n", R(1e300 * 1e10), R(-1e300 * 1e10), R(sqrt(-1.0)));
    printf("%s %s %s %s\n", R(1e15), R(1e-4), R(123456789012345680.0), R(5e-324));
    printf("%s %s\n", R(1e23), R(1e22 * 10));

    double nan = sqrt(-1.0);
    printf("%s %s %s %d\n", truth(nan == nan), truth(nan != nan), truth(nan < 1), nan ? 1 : 0);

    int x = 3;
    double y = x;
    y += 0.5;
    printf("%s %s %s\n", R(y), R(x * 1.5), truth(y > x));
    double total = 0.0;
    for (int i = 0; i < 10; i++) total += 0.1;
    printf("%s %s %s\n", R(total), truth(total == 1.0), truth(0.99 < total && total < 1.01));

    printf("%d %d %d %d %s %s\n", (int)2.9, (int)-2.9, (int)2.9, (int)7.99, R(5.0), R(1.0 / 4));

    float s = 0.1f;
    printf("%s %s %s %d %d\n", RS(s), RS(s * 3), RS(third(1)), (int)sizeof(float), (int)sizeof(double));
    float ss = 16777216.0f;
    printf("%s %s\n", RS(ss + 1), RS(ss + 2));
    printf("%s %s\n", RS(ss + 1 + 1), RS(ss * 1.0000001f * 1.0000001f));

    printf("%s %s %s %s %s\n", R(sqrt(2)), R(pow(2, 10)), R(floor(-2.5)), R(ceil(2.1)), R(fabs(-3.5)));
    printf("%.4f %.4f %.4f %.6f %.6f\n", sin(1), cos(0), atan2(1, 1) * 4, exp(1), log(10));
    printf("%s %s %s\n", R(fmod(7.5, 2)), R(fmod(-7.5, 2.0)), R(fmod(7.5, -2.0)));

    printf("%.2f|%8.3f|%-8.1f|%e|%g|\n", area(2), 1.0 / 7, 2.5, 12345.678, 0.0001);
    printf("%.2f|%8.3f|%.0f|%6s|%.1f|\n", area(2), 1.0 / 7, 2.5, R(1.5), 7.0);
    printf("%s %s\n", R(mean(1, 2, 3, 4, 5)), R(mix(1, 0.5, 2, 0.25, 3, 0.125, 4, 0.0625, 5, 0.03125)));

    double *fs = malloc(3 * sizeof(double));
    fs[0] = 1.5;
    fs[1] = fs[0] * 2;
    fs[2] = half(fs[1]);
    printf("%s %s\n", R(fs[0] + fs[1] + fs[2]), R(*(fs + 2)));
    float *gs = malloc(2 * sizeof(float));
    gs[0] = 0.1;
    gs[1] = gs[0] + 0.2;
    printf("%s %s\n", RS(gs[1]), RS(gs[1] - gs[0]));

    if (0.0) printf("never\n");
    if (0.5 && !0.0) printf("0.5 is true\n");
    double t = 2.5;
    printf("%d %s %s\n", t ? 1 : 0, truth(!t), t < 3 ? "small" : "big");
    return 0;
}
