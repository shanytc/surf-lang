/* The C twin of divided.sf */
#include <stdio.h>
typedef double f64; typedef float f32;
static void by_f64(f64 *c, f64 *a, f64 *b, int n) { for (int i = 0; i < n; i++) { c[i] = a[i] / b[i]; } }
static void by_f32(f32 *c, f32 *a, f32 *b, int n) { for (int i = 0; i < n; i++) { c[i] = a[i] / b[i]; } }
static void by_known(f64 *c, f64 *a, f64 *b) { for (int i = 0; i < 37; i++) { c[i] = a[i] / b[i]; } }
static void by_known32(f32 *c, f32 *a, f32 *b) { for (int i = 0; i < 45; i++) { c[i] = a[i] / (b[i] + a[i]); } }
static void by_one(f64 *c, f64 *a, int n, f64 k) { for (int i = 0; i < n; i++) { c[i] = a[i] / k; } }
static void by_one32(f32 *c, f32 *a, int n, f32 k) { for (int i = 0; i < n; i++) { c[i] = a[i] / k; } }
static void both(f64 *c, f64 *a, f64 *b, int n, f64 k) { for (int i = 0; i < n; i++) { c[i] = a[i] / b[i] - k / (a[i] + 100.0) + b[i] / k; } }
static void guarded(f64 *c, f64 *a, f64 *b, int n) { for (int i = 0; i < n; i++) { c[i] = b[i] != 0.0 ? a[i] / b[i] : -1.0; } }
static void guarded32(f32 *c, f32 *a, f32 *b, int n) { for (int i = 0; i < n; i++) { c[i] = b[i] == 0.0 ? a[i] : a[i] / b[i]; } }
static void sides(f64 *c, f64 *a, f64 *b, int n) { for (int i = 0; i < n; i++) { c[i] = a[i] > b[i] ? a[i] / (a[i] - b[i]) : b[i] / (b[i] - a[i] + 1.0); } }
static void branch(f64 *c, f64 *a, f64 *b, int n) {
    for (int i = 0; i < n; i++) {
        f64 x = a[i];
        if (b[i] > 0.0) { x = x / b[i]; } else { x = x * 2.0; }
        c[i] = x;
    }
}
static void in_place(f64 *a, f64 *b, int n) { for (int i = 0; i < n; i++) { a[i] = a[i] / b[i]; } }
static void from_the_end(f64 *c, f64 *a, f64 *b, int n) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i] / b[n - 1 - i]; } }
static f64 sum_f64(f64 *a, f64 *b, int n) { f64 s = 0.0; for (int i = 0; i < n; i++) { s += a[i] / b[i]; } return s; }
static f32 sum_f32(f32 *a, f32 *b, int n) { f32 s = 0; for (int i = 0; i < n; i++) { s += a[i] / b[i]; } return s; }
static f64 sum_guarded(f64 *a, f64 *b, int n) { f64 s = 0.0; for (int i = 0; i < n; i++) { s += b[i] != 0.0 ? a[i] / b[i] : 0.0; } return s; }
static void lists(f64 *c, f64 *a, f64 *b, int n) { for (int i = 0; i < n; i++) { c[i] = a[i] / (b[i] + 0.5); } }
static int over(f64 *a, f64 *b, int n) { int many = 0; for (int i = 0; i < n; i++) { if (a[i] / b[i] > 1.5) { many += 1; } } return many; }

static f64 shown(f64 *c, int n) { f64 s = 0.0; for (int i = 0; i < n; i++) { s = s * 0.5 + c[i]; } return s; }
static f64 shown32(f32 *c, int n) { f64 s = 0.0; for (int i = 0; i < n; i++) { s = s * 0.5 + c[i]; } return s; }

int main(void) {
    f64 a[100];
    f64 b[100];
    f64 g[100];
    f64 c[100];
    f32 p[100];
    f32 q[100];
    f32 h[100];
    f32 r[100];
    static f64 xs[100];
    static f64 ys[100];
    static f64 zs[100];
    for (int i = 0; i < 100; i++) {
        a[i] = (i * 37 % 101) * 0.25 - 9.0;
        b[i] = (i * 53 % 97) * 0.5 - 20.25;
        g[i] = i % 5 == 2 ? 0.0 : b[i];
        p[i] = a[i];
        q[i] = b[i];
        h[i] = g[i];
        xs[i] = a[i];
        ys[i] = (i * 53 % 97) * 0.5;
        zs[i] = 0.0;
    }
    for (int at = 0; at < 4; at++) {
        for (int n = 0; n < 41; n++) {
            for (int i = 0; i < 100; i++) { c[i] = 0.0; r[i] = 0.0; }
            by_f64(&c[at], &a[at], &b[0], n);
            printf("%.17g ", shown(&c[0], 50));
            by_f32(&r[at], &p[0], &q[at], n);
            printf("%.17g ", shown32(&r[0], 50));
            by_one(&c[at], &a[0], n, 3.0 + n);
            printf("%.17g ", shown(&c[0], 50));
            by_one32(&r[at], &p[at], n, 7.0);
            printf("%.17g ", shown32(&r[0], 50));
            both(&c[at], &a[1], &b[at], n, 1.0 + at);
            printf("%.17g ", shown(&c[0], 50));
            guarded(&c[at], &a[0], &g[at], n);
            printf("%.17g ", shown(&c[0], 50));
            guarded32(&r[at], &p[0], &h[at], n);
            printf("%.17g ", shown32(&r[0], 50));
            sides(&c[at], &a[at], &g[0], n);
            printf("%.17g ", shown(&c[0], 50));
            branch(&c[at], &a[at], &g[0], n);
            printf("%.17g ", shown(&c[0], 50));
            in_place(&c[at], &b[at], n);
            printf("%.17g ", shown(&c[0], 50));
            from_the_end(&c[at], &a[at], &b[0], n);
            printf("%.17g ", shown(&c[0], 50));
            printf("%.17g ", sum_f64(&a[at], &b[0], n));
            printf("%.17g ", sum_f32(&p[0], &q[at], n));
            printf("%.17g ", sum_guarded(&a[0], &g[at], n));
            printf("%d\n", over(&a[at], &b[0], n));
        }
        by_known(&c[at], &a[0], &b[at]);
        printf("%.17g ", shown(&c[0], 50));
        by_known32(&r[at], &p[0], &q[at]);
        printf("%.17g\n", shown32(&r[0], 50));
    }
    for (int n = 0; n < 100; n++) { lists(zs, xs, ys, n); }
    printf("%.17g\n", shown(&zs[0], 100));
}
