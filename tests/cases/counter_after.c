#include <stdio.h>

static int ints(int *a, int *b, int *c, int n) { int i = 0; while (i < n) { c[i] = a[i] * 3 - b[i]; i += 1; } return i; }
static int bytes(unsigned char *a, unsigned char *b, int n) { int i = 0; while (i < n) { b[i] = a[i] ^ 85; i += 1; } return i; }
static int shorts(short *a, short *b, int n) { int i = 0; while (i < n) { b[i] = (short)(a[i] + b[i]); i += 1; } return i * 2 + 1; }
static int longs(long long *a, long long *b, int n) { int i = 0; while (i < n) { b[i] = a[i] - b[i]; i += 1; } return i; }
static int floats(double *x, double *y, int n) { int i = 0; while (i < n) { y[i] = x[i] * 2.0 + y[i]; i += 1; } return i; }
static int singles(float *x, float *y, int n) { int i = 0; while (i < n) { y[i] = x[i] + y[i]; i += 1; } return i; }

static int goes_on(int *a, int *c, int n, int all) {
    int i = 0, t = 0;
    while (i < n) { c[i] = a[i] + 1; i += 1; }
    while (i < all) { c[i] = 7; i += 1; }
    for (int k = 0; k < 80; k++) t = t * 3 + c[k];
    return t;
}

static int ended(int *a, int *c, int n) {
    int i = 0;
    while (i < n) { c[i] = a[i] & 15; i += 1; }
    c[i] = -1;
    return c[n] * 1000 + i;
}

static int from_there(int *a, int *c, int start, int n) {
    int i = start;
    if (n > start) for (; i < n; i++) c[i] = a[i] - 5;
    return i;
}

static int add_up(int *a, int n) { int i = 0, t = 0; while (i < n) { t += a[i]; i += 1; } return t * 100 + i; }

static int a[80], b[80], c[80];
static unsigned char u[80], v[80];
static short s[80], t[80];
static long long p[80], q[80];
static double x[80], y[80];
static float f[80], g[80];

int main(void) {
    for (int i = 0; i < 80; i++) {
        a[i] = i * 7 - 90; b[i] = i * i;
        u[i] = (unsigned char)(i * 3);
        s[i] = (short)i; t[i] = (short)(i * 5);
        p[i] = i * 1000000007ll; q[i] = i;
        x[i] = i * 0.5; y[i] = 1.0;
        f[i] = (float)i * 0.25f; g[i] = 2.0f;
    }
    for (int n = 0; n < 70; n++) {
        printf("%d:", n);
        printf(" %d", ints(a, b, c, n)); printf(" %d", bytes(u, v, n)); printf(" %d", shorts(s, t, n));
        printf(" %d", longs(p, q, n)); printf(" %d", floats(x, y, n)); printf(" %d", singles(f, g, n));
        printf(" %d", goes_on(a, c, n, 80)); printf(" %d", ended(a, c, n)); printf(" %d", from_there(a, c, 3, n)); printf(" %d\n", add_up(a, n));
    }
    for (int n = 0; n < 40; n++) {
        int i = 0;
        while (i < n) { c[i] = a[i] * 2 + b[i]; i += 1; }
        printf("%d %d\n", i, c[20]);
    }
    return 0;
}
