/* The C twin of products.sf */
#include <stdio.h>
static long long dot(int *a, int *b, int n) { long long s = 0; for (int i = 0; i < n; i++) { s += (long long)a[i] * (long long)b[i]; } return s; }
static unsigned long long dot_u32(unsigned *a, unsigned *b, int n) { unsigned long long s = 0; for (int i = 0; i < n; i++) { s += (unsigned long long)a[i] * (unsigned long long)b[i]; } return s; }
static long long squares(int *a, int n) { long long s = 0; for (int i = 0; i < n; i++) { s += (long long)a[i] * (long long)a[i]; } return s; }
static long long scaled(int *a, int n, int k) { long long s = 5; for (int i = 0; i < n; i++) { s += (long long)k * (long long)a[i]; } return s; }
static long long mixed(int *a, unsigned *b, int n) { long long s = 0; for (int i = 0; i < n; i++) { s += (long long)a[i] * (long long)b[i]; } return s; }
static long long known(int *a, int *b) { long long s = 0; for (int i = 0; i < 43; i++) { s += (long long)a[i] * (long long)b[i]; } return s; }
static long long from_the_end(int *a, int *b, int n) { long long s = 0; for (int i = 0; i < n; i++) { s += (long long)a[i] * (long long)b[n - 1 - i]; } return s; }
static long long less(int *a, int *b, int n) { long long s = 0; for (int i = 0; i < n; i++) { s -= (long long)a[i] * (long long)b[i]; } return s; }
static void add_times(long long *c, long long *a, int n, long long k) { for (int i = 0; i < n; i++) { c[i] += k * a[i]; } }
static void add_less(long long *c, long long *a, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = a[i] * k - c[i]; } }
static void add_big(long long *c, long long *a, int n, long long k) { for (int i = 0; i < n; i++) { c[i] += k * a[i]; } }
static void own(long long *c, long long *a, int n) {
    long long k = 50;
    long long j = 7;
    for (int i = 0; i < n; i++) { c[i] += k * a[i] ^ j; }
    j = 9;
    for (int i = 0; i < n; i++) { c[i] += j * a[i]; }
}
static void later(long long *c, long long *a, int n, int turn) {
    long long k = 3;
    if (turn > 1) { k = 1000003; }
    for (int i = 0; i < n; i++) { c[i] += k * a[i]; }
}
static void after(long long *c, long long *a, int n) {
    for (int t = 0; t < 3; t++) {
        long long k = 11;
        for (int i = 0; i < n; i++) { c[i] = c[i] * k + a[i]; }
        k = k + 1;
        for (int i = 0; i < n; i++) { c[i] = c[i] * k + a[i]; }
    }
}

int main(void) {
    int a[80];
    int b[80];
    unsigned p[80];
    unsigned q[80];
    long long x[80];
    long long y[80];
    unsigned r = 12345;
    for (int i = 0; i < 80; i++) {
        r = r * 1664525 + 1013904223;
        p[i] = r;
        a[i] = (int)r;
        x[i] = (long long)r * 77777 - 1000000007;
        r = r * 1664525 + 1013904223;
        q[i] = r;
        b[i] = (int)r;
        y[i] = i;
    }
    a[3] = (-2147483647 - 1);
    b[3] = (-2147483647 - 1);
    a[9] = 2147483647;
    b[9] = (-2147483647 - 1);
    p[5] = 4294967295;
    q[5] = 4294967295;
    for (int at = 0; at < 5; at++) {
        for (int n = 0; n < 70; n++) {
            printf("%lld ", dot(&a[at], &b[0], n));
            printf("%llu ", dot_u32(&p[at], &q[0], n));
            printf("%lld ", squares(&a[at], n));
            printf("%lld ", scaled(&a[at], n, a[n]));
            printf("%lld ", mixed(&a[at], &q[0], n));
            printf("%lld ", from_the_end(&a[at], &b[1], n));
            printf("%lld\n", less(&a[at], &b[0], n));
            add_times(&y[at], &x[0], n, 50);
            add_less(&y[at], &x[1], n, -12);
            add_big(&y[0], &x[at], n, 1234567890123);
            own(&y[at], &x[2], n);
            later(&y[at], &x[0], n, n % 4);
            after(&y[at], &x[0], n);
            long long s = 0;
            for (int i = 0; i < 80; i++) { s = s * 31 + y[i]; }
            printf("%lld\n", s);
        }
        printf("%lld\n", known(&a[at], &b[at]));
    }
}
