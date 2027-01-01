// Values that don't all have a register: those that are free for a stretch of the function hold what it reads from the frame,
// and what's written on a rare way in between is read again after it. Also a function that calls itself with a way out in front,
// places in the frame that several values share, and a `switch` with numbers far apart.
#include <stdio.h>
#include <stdlib.h>

static unsigned seed = 12345;
static unsigned next(void) { seed = seed * 1103515245u + 12345u; return seed >> 16 & 0x7fff; }

static long long many(const int *a, int n, int p, int q, int r, int s, int t, int u) {
    long long x0 = 0, x1 = 1, x2 = 2, x3 = 3, x4 = 4, x5 = 5, x6 = 6;
    int w0 = p * q, w1 = q * r, w2 = r * s, w3 = s * t, w4 = t * u, w5 = u * p;
    for (int i = 0; i < n; i++) {
        int v = a[i];
        x0 += v * w0; x1 ^= v + w1; x2 += v & w2; x3 -= v | w3;
        if (v == 77) { w0 = (int)next(); w3 ^= w0; printf("rare %d %d\n", i, w0 & 7); }
        for (int k = 0; k < 4; k++) { x4 += (v >> k & 1) * w4; x5 += x4 & w5; x6 ^= x5 + k; }
        x0 += w0 - w3 + p; x1 += q - r; x2 += s * t - u;
    }
    return x0 + x1 * 3 + x2 * 5 + x3 * 7 + x4 * 11 + x5 * 13 + x6 * 17;
}

static int ack(int m, int n) {
    if (m == 0) return n + 1;
    if (n == 0) return ack(m - 1, 1);
    return ack(m - 1, ack(m, n - 1));
}

static const char *key(int c) {
    switch (c) {
    case 'w': case 72: return "up";
    case 's': case 80: return "down";
    case 'a': case 75: return "left";
    case 'd': case 77: return "right";
    case 27: case 'q': return "out";
    case 9: return "tab";
    case 13: case 10: return "enter";
    case 32: return "space";
    case 500: return "far";
    case -3: return "below";
    default: return "-";
    }
}

static double table(const double *in, int n) {
    double big[64], sum = 0;
    for (int i = 0; i < 64; i++) big[i] = in[i % n] * i;
    for (int i = 0; i < 64; i++) sum += big[63 - i] / (i + 1);
    return sum;
}
static double twice(const double *in, int n) { return table(in, n) + 1; }

int main(void) {
    int *a = malloc(1000 * sizeof *a);
    for (int i = 0; i < 1000; i++) a[i] = (int)(next() % 200);
    printf("%lld\n", many(a, 1000, 3, 5, 7, 11, 13, 17));
    printf("%lld\n", many(a, 999, -3, 50, 7, -11, 130, 1));
    for (int m = 0; m < 4; m++) printf("%d %d %d\n", ack(m, 0), ack(m, 3), ack(m, 5));
    for (int c = -5; c < 130; c++) if (key(c)[0] != '-') printf("%d %s\n", c, key(c));
    printf("%s %s %s\n", key(500), key(499), key(-2147483647 - 1));
    double d[5] = {1.5, -2.25, 3, 0.125, 8};
    printf("%.6f\n", twice(d, 5));
    free(a);
    return 0;
}
