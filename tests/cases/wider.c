#include <stdio.h>
typedef unsigned char u8; typedef short i16; typedef long long i64; typedef unsigned long long u64;
// (one that goes past the greatest wraps, as Surf's do)
static int gi[320];
static double gd[320];

static int sum8(u8 *a, int n) { int s = 0; for (int i = 0; i < n; i++) s += a[i]; return s; }
static int most8(u8 *a, int n) { u8 m = 0; for (int i = 0; i < n; i++) if (a[i] > m) m = a[i]; return m; }
static int count8(u8 *a, int n, u8 k) { int s = 0; for (int i = 0; i < n; i++) if (a[i] == k) s += 1; return s; }
static void add16(i16 *a, i16 *b, i16 *c, int n) { for (int i = 0; i < n; i++) c[i] = (i16)(a[i] + b[i]); }
static int dot16(i16 *a, i16 *b, int n) { unsigned s = 0; for (int i = 0; i < n; i++) s += (unsigned)(a[i] * b[i]); return (int)s; }
static int sum32(int *a, int n) { unsigned s = 0; for (int i = 0; i < n; i++) s += (unsigned)a[i]; return (int)s; }
static int most32(int *a, int n) { int m = a[0]; for (int i = 0; i < n; i++) if (a[i] > m) m = a[i]; return m; }
static void times32(int *a, int *c, int n, int k) { for (int i = 0; i < n; i++) c[i] = (int)((unsigned)a[i] * (unsigned)k + (unsigned)c[i]); }
static void triple(int *a, int *c, int n) { for (int i = 0; i < n; i++) c[i] = (int)((unsigned)a[i] * 3u + 1u); }
static void shorts(i16 *a, i16 *c, int n) { for (int i = 0; i < n; i++) c[i] = (i16)(a[i] * 5); }
static void back32(int *a, int *c, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static i64 least64(i64 *a, int n) { i64 m = a[0]; for (int i = 0; i < n; i++) if (a[i] < m) m = a[i]; return m; }
static i64 above64(i64 *a, int n, i64 k) { i64 s = 0; for (int i = 0; i < n; i++) if (a[i] > k) s += a[i]; return s; }
static void limit64(i64 *a, i64 *c, int n, i64 k) { for (int i = 0; i < n; i++) { i64 x = a[i]; if (x > k) x = k; c[i] = x; } }
static float mostf(float *a, int n) { float m = a[0]; for (int i = 0; i < n; i++) if (a[i] > m) m = a[i]; return m; }
static void axpyf(float *a, float *c, int n, float k) { for (int i = 0; i < n; i++) c[i] = a[i] * k + c[i]; }
static void limitd(double *a, double *c, int n, double k) { for (int i = 0; i < n; i++) { double x = a[i]; if (x > k) x = k; c[i] = x; } }
static int countd(double *a, int n, double k) { int s = 0; for (int i = 0; i < n; i++) if (a[i] > k) s += 1; return s; }
static void filld(double *c, int n, double k) { for (int i = 0; i < n; i++) c[i] = k; }

int main(void) {
    static u8 a8[320]; static i16 a16[320], b16[320], c16[320]; static int a32[320], c32[320]; static i64 a64[320], c64[320];
    static float af[320], cf[320]; static double ad[320], cd[320];
    int x = 12345;
    for (int i = 0; i < 320; i++) {
        x = (x * 1103 + 12289) % 65521;
        a8[i] = (u8)(x % 251); a16[i] = (i16)(x - 30000); b16[i] = (i16)(x % 777 - 300); c16[i] = 0;
        a32[i] = (x - 32000) * 30011; c32[i] = i; a64[i] = ((i64)x - 32000) * 4000000007LL; c64[i] = 0;
        af[i] = (float)((x - 32000) * 0.25); cf[i] = 1.0f; ad[i] = (double)(x - 32000) * 0.125; cd[i] = 0.0;
        gi[i] = x; gd[i] = (double)x;
    }
    u64 h = 7;
    double d = 0.0;
    for (int n = 0; n < 301; n++) {
        h = h * 31 + (u64)(i64)sum8(a8, n);
        h = h * 31 + (u64)(i64)most8(a8, n);
        h = h * 31 + (u64)(i64)count8(a8, n, a8[5]);
        add16(a16, b16, c16, n);
        h = h * 31 + (u64)(i64)dot16(c16, b16, n);
        h = h * 31 + (u64)(i64)sum32(a32, n);
        h = h * 31 + (u64)(i64)most32(a32, n);
        times32(a32, c32, n, n);
        h = h * 31 + (u64)(i64)sum32(c32, 320);
        back32(a32, c32, n);
        h = h * 31 + (u64)(i64)(c32[0] ^ c32[n / 2] ^ c32[n]);
        triple(a32, c32, n);
        triple(c32, c32, n);
        triple(c32, c32 + 1 + n % 19, n - n % 19);
        triple(c32 + 1 + n % 17, c32, n - n % 17);
        h = h * 31 + (u64)(i64)(sum32(c32, 320) ^ c32[n]);
        shorts(a16 + 1, c16 + n % 3, n);
        shorts(c16, c16, n);
        shorts(c16, c16 + n % 19, n);
        h = h * 31 + (u64)(i64)dot16(c16, b16, 320);
        h = h * 31 + (u64)least64(a64, n);
        h = h * 31 + (u64)above64(a64, n, 1000000007LL);
        limit64(a64, c64, n, ((i64)n - 100) * 100000000003LL);
        h = h * 31 + (u64)above64(c64, 320, 0);
        d = d * 0.5 + (double)mostf(af, n);
        axpyf(af, cf, n, 0.5f);
        d = d * 0.5 + (double)mostf(cf, 320);
        limitd(ad, cd, n, (double)n * 3.5 - 100.0);
        d = d * 0.5 + cd[0] + cd[n] + (double)countd(cd, 320, 20.0);
        filld(cd, n, d);
        d = d * 0.5 + cd[n] + (double)countd(cd, 320, d - 1.0);
        if (n % 50 == 0) printf("%d %llu %.17g\n", n, h, d);
    }
    int s = 0;
    for (int i = 0; i < 64; i++) s += gi[i];
    for (int i = 0; i < 67; i++) s ^= gi[i];
    for (int i = 3; i < 300; i++) gi[i] = gi[i] * 3 + 1;
    for (int i = 0; i < 320; i++) s += gi[i];
    for (int i = 0; i < 320; i++) if (gd[i] > 60000.0) gd[i] = 60000.0;
    double m = 0.0;
    for (int i = 0; i < 320; i++) if (gd[i] > m) m = gd[i];
    printf("%d %.17g\n", s, m);
    return 0;
}
