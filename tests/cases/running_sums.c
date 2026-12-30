/* The C twin of running_sums.sf */
#include <stdio.h>
static int sums(int *c, int *a, int n, int from) { int s = from; for (int i = 0; i < n; i++) { s += a[i]; c[i] = s; } return s; }
static int starts(int *c, int *a, int n) { int s = 0; for (int i = 0; i < n; i++) { c[i] = s; s += a[i]; } return s; }
static int both(int *c, int *d, int *a, int n) { int s = 5; for (int i = 0; i < n; i++) { c[i] = s; s += a[i] * 3; d[i] = s; } return s; }
static int in_place(int *a, int n) { int s = 0; for (int i = 0; i < n; i++) { int t = a[i]; a[i] = s; s += t; } return s; }
static int over(int *a, int n) { int s = 0; for (int i = 0; i < n; i++) { s += a[i]; a[i] = s; } return s; }
static int with_more(int *c, int *a, int *b, int n, int k) { int s = k; for (int i = 0; i < n; i++) { s += a[i] - b[i]; c[i] = s * 2 + (b[i] > k ? s : i); } return s; }
static int two(int *c, int *d, int *a, int *b, int n) { int s = 0; int t = 1; for (int i = 0; i < n; i++) { s += a[i]; t += b[i]; c[i] = s ^ t; d[i] = s - t; } return s + t; }
static int some(int *c, int *a, int n, int k) { int s = 0; for (int i = 0; i < n; i++) { if (a[i] > k) { s += a[i]; } c[i] = s; } return s; }
static int counted(int *c, int *a, int n, int k) { int s = 0; for (int i = 0; i < n; i++) { if (a[i] > k) { s += 1; } c[i] = s; } return s; }
static int asked(int *a, int n, int k) { int s = 0; int m = 0; for (int i = 0; i < n; i++) { s += a[i]; if (s > k) { m += 1; } } return m * 1000 + s % 1000; }
static int of_counter(int *c, int n) { int s = 0; for (int i = 0; i < n; i++) { s += i; c[i] = s; } return s; }
static int less(int *c, int *a, int n) { int s = 0; for (int i = 0; i < n; i++) { s -= a[i]; c[i] = s; } return s; }
static int from_end(int *c, int *a, int n) { int s = 0; for (int i = 0; i < n; i++) { s += a[n - 1 - i]; c[n - 1 - i] = s; } return s; }
static int back(int *c, int *a, int n) { int s = 0; for (int i = n - 1; i >= 0; i--) { s += a[i]; c[i] = s; } return s; }
static long long wide(long long *c, long long *a, int n, long long from) { long long s = from; for (int i = 0; i < n; i++) { s += a[i]; c[i] = s; } return s; }
static long long wide_starts(long long *c, long long *a, int n) { long long s = 0; for (int i = 0; i < n; i++) { c[i] = s; s += a[i]; } return s; }
static long long wide_two(long long *c, long long *a, long long *b, int n) { long long s = 0; for (int i = 0; i < n; i++) { s += a[i] ^ b[i]; c[i] = s - a[i]; } return s; }
static int after_write(int *c, int *a, int n, int k) { int s = 0; for (int i = 0; i < n; i++) { c[i] = k; s += a[i]; } return s; }
static int lists(int *c, int *a, int len) { int s = 0; for (int i = 0; i < len; i++) { c[i] = s; s += a[i]; } return s; }
static int lists_sums(int *c, int *a, int len) { int s = 0; for (int i = 0; i < len; i++) { s += a[i]; c[i] = s; } return s; }
static void shown(int *c, int n) { int s = 0; for (int i = 0; i < n; i++) { s = s * 31 + c[i]; c[i] = 0; } printf("%d ", s); }
static void wide_shown(long long *c, int n) { long long s = 0; for (int i = 0; i < n; i++) { s = s * 31 + c[i]; c[i] = 0; } printf("%lld ", s); }

int main(void) {
    int a[320];
    int b[320];
    int c[320];
    int d[320];
    long long w[320];
    long long x[320];
    long long y[320];
    for (int i = 0; i < 320; i++) { b[i] = (i * 31) % 17 - 8; c[i] = 0; d[i] = 0; w[i] = 0; x[i] = i; x[i] = (x[i] * 7919 - 300) * 4000000007; y[i] = i % 5; }
    for (int m = 0; m < 56; m++) {
        int n = m < 41 ? m : m * 5 + 40;
        for (int i = 0; i < 320; i++) { a[i] = m % 2 == 0 ? (i * 7919) % 1009 - 300 : i * 123456789; }
        printf("%d: ", n);
        printf("%d ", sums(&c[0], &a[0], n, m)); shown(&c[0], 320);
        printf("%d ", starts(&c[0], &a[0], n)); shown(&c[0], 320);
        printf("%d ", both(&c[0], &d[0], &a[0], n)); shown(&c[0], 320); shown(&d[0], 320);
        printf("%d ", with_more(&c[0], &a[0], &b[0], n, m - 20)); shown(&c[0], 320);
        printf("%d ", two(&c[0], &d[0], &a[0], &b[0], n)); shown(&c[0], 320); shown(&d[0], 320);
        printf("%d ", some(&c[0], &a[0], n, m * 10 - 200)); shown(&c[0], 320);
        printf("%d ", counted(&c[0], &a[0], n, m * 10 - 200)); shown(&c[0], 320);
        printf("%d ", asked(&a[0], n, m * 10 - 200));
        printf("%d ", of_counter(&c[0], n)); shown(&c[0], 320);
        printf("%d ", less(&c[0], &a[0], n)); shown(&c[0], 320);
        printf("%d ", from_end(&c[0], &a[0], n)); shown(&c[0], 320);
        printf("%d ", back(&c[0], &a[0], n)); shown(&c[0], 320);
        printf("%d ", after_write(&c[0], &a[0], n, m)); shown(&c[0], 320);
        printf("%lld ", wide(&w[0], &x[0], n, m)); wide_shown(&w[0], 320);
        printf("%lld ", wide_starts(&w[0], &x[0], n)); wide_shown(&w[0], 320);
        printf("%lld ", wide_two(&w[0], &x[0], &y[0], n)); wide_shown(&w[0], 320);
        // (one array, and one a little on from the other)
        printf("%d ", in_place(&a[0], n)); printf("%d ", over(&a[0], n));
        printf("%d ", starts(&a[0], &a[0], n)); printf("%d ", sums(&a[0], &a[0], n, 1));
        printf("%d ", after_write(&a[0], &a[0], n / 2, 3));
        printf("%d ", starts(&a[3], &a[0], n > 300 ? 300 : n)); printf("%d ", sums(&a[1], &a[0], n > 300 ? 300 : n, 0));
        printf("%d ", starts(&a[0], &a[2], n > 300 ? 300 : n)); shown(&a[0], 320);
        int p[320];
        int q[320];
        for (int i = 0; i < n; i++) { p[i] = b[i % 320] + i; q[i] = 0; }
        printf("%d ", lists(q, p, n)); printf("%d ", lists_sums(q, q, n)); printf("%d ", lists(q, q, n)); printf("%d ", lists_sums(q, p, n));
        int t = 0;
        for (int j = 0; j < n; j++) { int v = q[j]; t = t * 31 + v; }
        printf("%d\n", t);
    }
}
