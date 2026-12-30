#include <stdio.h>
#include <stdint.h>
#define N 64
static void add(const int *a, const int *b, int *c, int n) { for (int i = 0; i < n; i++) c[i] = (int)((unsigned)a[i] + (unsigned)b[i]); }
static void least(const int *a, int *c, int n, int k) { for (int i = 0; i < n; i++) c[i] = a[i] < k ? a[i] : k; }
static void most(const int *a, const int *b, int *c, int n) { for (int i = 0; i < n; i++) c[i] = a[i] > b[i] ? a[i] : b[i]; }
static int apart(const int *a, const int *b, int n) {
    unsigned s = 0;
    for (int i = 0; i < n; i++) { unsigned d = (unsigned)a[i] - (unsigned)b[i]; if ((int)d < 0) d = 0u - d; s += d; }
    return (int)s;
}
static void without_sign(const int *a, int *c, int n) { for (int i = 0; i < n; i++) c[i] = a[i] > 0 ? a[i] : (int)(0u - (unsigned)a[i]); }
static void turned(const double *a, double *c, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void fill(float *c, int n, float k) { for (int i = 0; i < n; i++) c[i] = k; }
static uint32_t hash(const uint8_t *a, int from, int to) { uint32_t h = 2166136261u; for (int i = from; i < to; i++) h = (h ^ a[i]) * 16777619u; return h; }
static uint32_t far_hash(const uint8_t *a, int from, int to, int less) { uint32_t h = 2166136261u; for (int i = from; i < to; i++) h = (h ^ a[i - less]) * 16777619u; return h; }
static uint32_t sum(const int *a, int n) { uint32_t s = 0; for (int i = 0; i < n; i++) s = s * 31 + (uint32_t)a[i]; return s; }
static void moved_on(double *c, const double *a, int n, double k) { for (int i = 0; i < n; i++) c[i + 1] = a[i] * k; }
static void moved_on32(float *c, const float *a, int n, float k) { for (int i = 0; i < n; i++) c[i + 1] = a[i] * k; }
static void moved(double *c, const double *a, int n) { for (int i = 0; i < n; i++) c[i + 1] = a[i]; }
static void raised(int *c, const int *a, int n) { for (int i = 0; i < n; i++) c[i + 1] = a[i] + 3; }
static int how_far(const int *a, const int *b, int *c, int n) { int i = 0; while (i < n) { c[i] = (int)((unsigned)a[i] * 3 - (unsigned)b[i]); i++; } return i; }

int main(void) {
    int a[N], b[N], c[N]; uint8_t u[N]; double x[N], y[N]; float f[N];
    for (int i = 0; i < N; i++) {
        a[i] = (i * 7919) % 1009 - 500; b[i] = (int)((i * 104729LL) % 997) - 400; c[i] = 0;
        u[i] = (uint8_t)((i * 37) % 251); x[i] = i * 1.25 - 7.5; y[i] = 0; f[i] = 0;
    }
    int s = 0;
    for (int r = 0; r < 5000; r++) {
        s = (s * 7 + r % 1000 + 1) % 1000003;
        s = (s * 3 + r % 7 + r / 7) % 1000003;
        s = (s * 5 + (r * 401) % 641) % 1000003;
        int any = (r - 2500) * 858993;
        s = (s * 3 + any % 1000 + any % 7 - any / 1000) % 1000003;
    }
    printf("%d\n", s);
    int t = 0;
    for (int r = 0; r < 300; r++) {
        t = (t * 5 + (1199 - (r & 1)) + (255 - (r & 255)) * 3) % 1000003;
        t = (t * 5 + (6 - (r & 3)) + (-1 - (r & 7)) * 3 + (8 - (r & 7))) % 1000003;
    }
    printf("%d\n", t);
    for (int n = 0; n < 41; n++) {
        add(a, b, c, n);
        uint32_t one = sum(c, 64);
        int p[N], q[N];
        for (int i = 0; i < N; i++) { p[i] = a[i]; q[i] = b[i]; }
        add(p, q, p, n);
        uint32_t two = sum(p, 64);
        add(p, q, q, n);
        uint32_t three = sum(q, 64);
        add(p, p, p, n);
        uint32_t four = sum(p, 64);
        printf("%d: %u %u %u %u\n", n, one, two, three, four);
        least(a, c, n, 100);
        uint32_t five = sum(c, 64);
        least(p, p, n, 50);
        uint32_t six = sum(p, 64);
        most(a, b, c, n);
        uint32_t seven = sum(c, 64);
        most(p, q, q, n);
        uint32_t eight = sum(q, 64);
        most(p, p, p, n);
        printf("%u %u %u %u %u %d\n", five, six, seven, eight, sum(p, 64), apart(a, b, n));
        without_sign(a, c, n);
        uint32_t nine = sum(c, 64);
        without_sign(p, p, n);
        uint32_t ten = sum(p, 64);
        printf("%u %u %d\n", nine, ten, how_far(a, b, c, n));
        printf("%u %u %u\n", hash(u, 0, n), hash(u, n / 2, n), hash(u, n, 3));
        printf("%u\n", far_hash(u, 2147483647 - n, 2147483647, 2147483647 - n));
    }
    double t1 = 0.5, t2 = 1.5, t3 = 2.5, t4 = 3.5, t5 = 4.5, t6 = 5.5, t7 = 6.5, t8 = 7.5;
    for (int r = 0; r < 100; r++) {
        int n = r % 40 + 1;
        turned(x, y, n);
        t1 = t1 * 0.5 + y[n - 1];
        t2 = t2 * 0.25 + y[0];
        fill(f, n, (float)(r % 5));
        t3 = t3 * 0.75 + (double)f[n - 1];
        t4 = t4 + t1 * 0.125;
        most(a, b, c, n);
        t5 = t5 * 0.5 + (double)c[n - 1];
        t6 = t6 - t2;
        t7 = t7 * 0.5 + (double)apart(a, b, n);
        t8 = t8 + t3;
    }
    printf("%.9f %.9f %.9f %.9f %.9f %.9f %.9f %.9f\n", t1, t2, t3, t4, t5, t6, t7, t8);
    double v[64]; float w[64];
    for (int n = 0; n < 30; n++) {
        for (int i = 0; i < 64; i++) { v[i] = i * 1024.0 + 4096.0; w[i] = (float)i * 512.0f + 2048.0f; }
        moved_on(v, v, n, 0.5);
        moved_on32(w, w, n, 0.5f);
        for (int i = 0; i < 32; i++) printf("%.17g %.9g ", v[i], (double)w[i]);
        moved(v, v, n);
        moved_on(v + 32, v, n, 0.25);
        double r[32]; int q[32];
        for (int i = 0; i < 32; i++) { r[i] = v[i + 32] + i; q[i] = i * 100; }
        moved_on(r, r, n, 0.5);
        raised(q, q, n);
        for (int i = 0; i < 32; i++) printf("%.17g %.17g %d ", v[i], r[i], q[i]);
        printf("\n");
    }
    int e[20], g[20];
    for (int i = 0; i < 20; i++) { e[i] = -2147483647 - 1 + i / 3; g[i] = 0; }
    without_sign(e, g, 20);
    for (int i = 0; i < 20; i++) printf("%d ", g[i]);
    printf("\n");
}
