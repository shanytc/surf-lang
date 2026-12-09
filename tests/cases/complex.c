#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* What complex.sf must print, with a complex number as two doubles. Products and quotients are
 * written out (C99's `double complex` has library routines for them whose rounding differs
 * between gcc and clang): a product's parts as `a*c - b*d` and `a*d + b*c`, a quotient by
 * Smith's method, as Surf's `complex` does. */
typedef struct { double re, im; } cx;

static cx make(double re, double im) { cx z = {re, im}; return z; }
static double creal_(cx z) { return z.re; }
static double cimag_(cx z) { return z.im; }
static cx conj_(cx z) { return make(z.re, -z.im); }
static cx mul(cx x, cx y) {
    double a = creal_(x), b = cimag_(x), c = creal_(y), d = cimag_(y);
    return make(a * c - b * d, a * d + b * c);
}
static cx dv(cx x, cx y) {
    double a = creal_(x), b = cimag_(x), c = creal_(y), d = cimag_(y);
    if (fabs(c) >= fabs(d)) {
        double r = d / c, den = c + d * r;
        return make((a + b * r) / den, (b - a * r) / den);
    }
    double r = c / d, den = d + c * r;
    return make((a * r + b) / den, (b * r - a) / den);
}
static cx add(cx x, cx y) { return make(creal_(x) + creal_(y), cimag_(x) + cimag_(y)); }
static cx sub(cx x, cx y) { return make(creal_(x) - creal_(y), cimag_(x) - cimag_(y)); }
static cx neg(cx x) { return make(-creal_(x), -cimag_(x)); }
static cx root(cx z) {
    double re = creal_(z), im = cimag_(z);
    if (re == 0.0 && im == 0.0) return make(0.0, im);
    double t = sqrt((fabs(re) + hypot(re, im)) / 2.0);
    if (re >= 0.0) return make(t, im / (2.0 * t));
    return make(fabs(im) / (2.0 * t), im >= 0.0 ? t : -t);
}

/* a part as Python shows it: a whole number without `.0` */
static void part(char *out, double x) {
    if (x == floor(x) && fabs(x) < 1e15) sprintf(out, "%.0f", x);
    else sprintf(out, "%.17g", x);
    if (signbit(x) && x == 0.0) strcpy(out, "-0");
    /* shortest form for the numbers used here */
    char shorter[64];
    for (int p = 1; p <= 17; p++) {
        sprintf(shorter, "%.*g", p, x);
        if (strtod(shorter, NULL) == x) {
            if (!(x == floor(x) && fabs(x) < 1e15)) strcpy(out, shorter);
            break;
        }
    }
}
static const char *text(cx z) {
    static char bufs[8][96];
    static int next = 0;
    char *b = bufs[next++ % 8], re[48], im[48];
    part(re, creal_(z));
    part(im, cimag_(z));
    if (creal_(z) == 0.0 && !signbit(creal_(z))) sprintf(b, "%sj", im);
    else sprintf(b, "(%s%s%sj)", re, im[0] == '-' ? "" : "+", im);
    return b;
}
static const char *tf(int x) { return x ? "true" : "false"; }
static const char *fl(double x) {
    static char bufs[8][48];
    static int next = 0;
    char *b = bufs[next++ % 8];
    part(b, x);
    if (strchr(b, '.') == NULL && strchr(b, 'e') == NULL) strcat(b, ".0");
    return b;
}

static cx rotate(cx z, int turns) {
    cx r = z;
    for (int k = 0; k < turns; k++) r = mul(r, make(0, 1));
    return r;
}
static cx horner(cx *cs, int n, cx x) {
    cx acc = cs[0];
    for (int k = 1; k < n; k++) acc = add(mul(acc, x), cs[k]);
    return acc;
}
static int eq(cx a, cx b) { return creal_(a) == creal_(b) && cimag_(a) == cimag_(b); }

int main(void) {
    cx z = make(3, 4), w = make(1, -2);
    printf("%s %s %s %s %s %s %s\n", text(z), text(w), text(make(2, 0)), text(make(0, 0)), text(make(0, 2.5)), text(neg(z)), text(make(-0.0, 1)));
    printf("%s %s %s %s %s\n", text(add(z, w)), text(sub(z, w)), text(mul(z, w)), text(dv(z, w)), text(mul(make(0, 1), make(0, 1))));
    printf("%s %s %s %s %s %s %s\n", text(add(z, make(1, 0))), text(add(make(1, 0), z)), text(mul(make(2, 0), z)), text(mul(z, make(0.5, 0))),
           text(dv(make(10, 0), z)), text(dv(z, make(2, 0))), text(sub(make(1, 0), z)));
    printf("%s %s %s %s %s %s\n", fl(hypot(3, 4)), fl(hypot(5, -12)), text(conj_(z)), text(conj_(z)), fl(creal_(z)), fl(cimag_(z)));
    printf("%s %s %s %s %s %s %s\n", text(root(make(-4, 0))), text(root(z)), text(root(make(-3, -4))), text(root(make(8, 6))), fl(hypot(3, 4)), fl(creal_(w)), fl(cimag_(w)));
    printf("%s %s %s %s %s\n", tf(eq(z, make(3, 4))), tf(!eq(z, w)), tf(eq(make(3, 0), make(3, 0))), tf(1), tf(eq(z, w)));
    printf("%s %s %s\n", text(rotate(z, 1)), text(rotate(z, 2)), text(rotate(z, 4)));

    cx cs[3] = {make(1, 0), make(-2, 1), make(0, 3)};
    printf("%s %s\n", text(horner(cs, 3, make(2, -1))), text(horner(cs, 3, make(0, 1))));
    cx gain = make(0.5, -0.5);
    gain = mul(gain, gain);
    printf("probe: %s (%.2f%%) %s! %s and %s\n", text(gain), hypot(creal_(gain), cimag_(gain)) * 100.0, text(z), text(z), text(w));
    cx total = make(0, 0);
    for (int k = 1; k < 5; k++) total = add(total, dv(make(k, -k), make(k, 0)));
    printf("%s %.3f\n", text(total), atan2(1, 0) * 2.0);
    return 0;
}
