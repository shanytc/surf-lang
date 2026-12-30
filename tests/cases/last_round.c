/* The C twin of last_round.sf */
#include <stdio.h>
#include <string.h>
static __attribute__((noinline)) void int_filled(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void int_copied(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void int_added(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = (int)(a[i] + b[i]); } }
static __attribute__((noinline)) void int_less(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = (int)(a[i] - k); } }
static __attribute__((noinline)) void int_either(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void int_turned(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = (int)(0 - a[i]); } }
static __attribute__((noinline)) void int_back(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void int_two(int *c, int *d, int *a, int *b, int n, int k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) int int_most(int *a, int n, int s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) int int_least(int *a, int n, int s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) int int_most_of(int *a, int n, int s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int int_any(int *a, int n, int k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) int int_known(int *a, int s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void int_run() {
    int m[320]; int o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_filled(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_filled(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_copied(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_copied(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_added(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_added(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_less(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_less(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_either(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_either(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_turned(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_turned(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_back(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_back(&m[100], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } int_two(&m[200], &o[0], &m[100], &o[90], n, (int)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } h = h * 31 + (unsigned)(long long)(int_most(&m[n], n, (int)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } h = h * 31 + (unsigned)(long long)(int_most(&m[n], n, (int)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } h = h * 31 + (unsigned)(long long)(int_least(&m[n], n, (int)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } h = h * 31 + (unsigned)(long long)(int_least(&m[n], n, (int)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } h = h * 31 + (unsigned)(long long)(int_most_of(&m[n], n, (int)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (int)(x - 120); o[i] = (int)(x + i % 3); } h = h * 31 + (unsigned)(long long)(int_most_of(&m[n], n, (int)200));
        h = h * 31 + (unsigned)int_any(&m[3], n, m[n + 2]) + (unsigned)int_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(int_known(&m[n], (int)1));
        if (n % 10 == 9 || n < 3) { printf("int %d %u\n", n, h); }
    }
}
static __attribute__((noinline)) void i64_filled(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void i64_copied(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void i64_added(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = (long long)(a[i] + b[i]); } }
static __attribute__((noinline)) void i64_less(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = (long long)(a[i] - k); } }
static __attribute__((noinline)) void i64_either(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void i64_turned(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = (long long)(0 - a[i]); } }
static __attribute__((noinline)) void i64_back(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void i64_two(long long *c, long long *d, long long *a, long long *b, int n, long long k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) long long i64_most(long long *a, int n, long long s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) long long i64_least(long long *a, int n, long long s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) long long i64_most_of(long long *a, int n, long long s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i64_any(long long *a, int n, long long k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) long long i64_known(long long *a, long long s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void i64_run() {
    long long m[320]; long long o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_filled(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_filled(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_copied(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_copied(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_added(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_added(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_less(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_less(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_either(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_either(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_turned(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_turned(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_back(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_back(&m[100], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } i64_two(&m[200], &o[0], &m[100], &o[90], n, (long long)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i64_most(&m[n], n, (long long)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i64_most(&m[n], n, (long long)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i64_least(&m[n], n, (long long)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i64_least(&m[n], n, (long long)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i64_most_of(&m[n], n, (long long)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (long long)(x - 120); o[i] = (long long)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i64_most_of(&m[n], n, (long long)200));
        h = h * 31 + (unsigned)i64_any(&m[3], n, m[n + 2]) + (unsigned)i64_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(i64_known(&m[n], (long long)1));
        if (n % 10 == 9 || n < 3) { printf("i64 %d %u\n", n, h); }
    }
}
static __attribute__((noinline)) void f32_filled(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void f32_copied(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void f32_added(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = (float)(a[i] + b[i]); } }
static __attribute__((noinline)) void f32_less(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = (float)(a[i] - k); } }
static __attribute__((noinline)) void f32_either(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void f32_turned(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = (float)(0 - a[i]); } }
static __attribute__((noinline)) void f32_back(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void f32_two(float *c, float *d, float *a, float *b, int n, float k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) float f32_most(float *a, int n, float s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) float f32_least(float *a, int n, float s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) float f32_most_of(float *a, int n, float s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int f32_any(float *a, int n, float k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) float f32_known(float *a, float s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void f32_run() {
    float m[320]; float o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_filled(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_filled(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_copied(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_copied(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_added(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_added(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_less(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_less(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_either(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_either(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_turned(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_turned(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_back(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_back(&m[100], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } f32_two(&m[200], &o[0], &m[100], &o[90], n, (float)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } h = h * 31 + (unsigned)(long long)(f32_most(&m[n], n, (float)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } h = h * 31 + (unsigned)(long long)(f32_most(&m[n], n, (float)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } h = h * 31 + (unsigned)(long long)(f32_least(&m[n], n, (float)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } h = h * 31 + (unsigned)(long long)(f32_least(&m[n], n, (float)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } h = h * 31 + (unsigned)(long long)(f32_most_of(&m[n], n, (float)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (float)(x - 120); o[i] = (float)(x + i % 3); } h = h * 31 + (unsigned)(long long)(f32_most_of(&m[n], n, (float)200));
        h = h * 31 + (unsigned)f32_any(&m[3], n, m[n + 2]) + (unsigned)f32_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(f32_known(&m[n], (float)1));
        if (n % 10 == 9 || n < 3) { printf("f32 %d %u\n", n, h); }
    }
}
static __attribute__((noinline)) void float_filled(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void float_copied(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void float_added(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = (double)(a[i] + b[i]); } }
static __attribute__((noinline)) void float_less(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = (double)(a[i] - k); } }
static __attribute__((noinline)) void float_either(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void float_turned(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = (double)(0 - a[i]); } }
static __attribute__((noinline)) void float_back(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void float_two(double *c, double *d, double *a, double *b, int n, double k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) double float_most(double *a, int n, double s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) double float_least(double *a, int n, double s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) double float_most_of(double *a, int n, double s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int float_any(double *a, int n, double k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) double float_known(double *a, double s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void float_run() {
    double m[320]; double o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_filled(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_filled(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_copied(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_copied(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_added(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_added(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_less(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_less(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_either(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_either(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_turned(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_turned(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_back(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_back(&m[100], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } float_two(&m[200], &o[0], &m[100], &o[90], n, (double)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } h = h * 31 + (unsigned)(long long)(float_most(&m[n], n, (double)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } h = h * 31 + (unsigned)(long long)(float_most(&m[n], n, (double)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } h = h * 31 + (unsigned)(long long)(float_least(&m[n], n, (double)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } h = h * 31 + (unsigned)(long long)(float_least(&m[n], n, (double)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } h = h * 31 + (unsigned)(long long)(float_most_of(&m[n], n, (double)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (double)(x - 120); o[i] = (double)(x + i % 3); } h = h * 31 + (unsigned)(long long)(float_most_of(&m[n], n, (double)200));
        h = h * 31 + (unsigned)float_any(&m[3], n, m[n + 2]) + (unsigned)float_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(float_known(&m[n], (double)1));
        if (n % 10 == 9 || n < 3) { printf("float %d %u\n", n, h); }
    }
}
static __attribute__((noinline)) void u32_filled(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void u32_copied(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void u32_added(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = (unsigned)(a[i] + b[i]); } }
static __attribute__((noinline)) void u32_less(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = (unsigned)(a[i] - k); } }
static __attribute__((noinline)) void u32_either(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void u32_turned(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = (unsigned)(0 - a[i]); } }
static __attribute__((noinline)) void u32_back(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void u32_two(unsigned *c, unsigned *d, unsigned *a, unsigned *b, int n, unsigned k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) unsigned u32_most(unsigned *a, int n, unsigned s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) unsigned u32_least(unsigned *a, int n, unsigned s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) unsigned u32_most_of(unsigned *a, int n, unsigned s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u32_any(unsigned *a, int n, unsigned k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) unsigned u32_known(unsigned *a, unsigned s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void u32_run() {
    unsigned m[320]; unsigned o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_filled(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_filled(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_copied(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_copied(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_added(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_added(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_less(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_less(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_either(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_either(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_turned(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_turned(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_back(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_back(&m[100], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } u32_two(&m[200], &o[0], &m[100], &o[90], n, (unsigned)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u32_most(&m[n], n, (unsigned)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u32_most(&m[n], n, (unsigned)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u32_least(&m[n], n, (unsigned)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u32_least(&m[n], n, (unsigned)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u32_most_of(&m[n], n, (unsigned)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned)(x - 0); o[i] = (unsigned)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u32_most_of(&m[n], n, (unsigned)200));
        h = h * 31 + (unsigned)u32_any(&m[3], n, m[n + 2]) + (unsigned)u32_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(u32_known(&m[n], (unsigned)1));
        if (n % 10 == 9 || n < 3) { printf("u32 %d %u\n", n, h); }
    }
}
static __attribute__((noinline)) void u8_filled(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void u8_copied(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void u8_added(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = (unsigned char)(a[i] + b[i]); } }
static __attribute__((noinline)) void u8_less(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = (unsigned char)(a[i] - k); } }
static __attribute__((noinline)) void u8_either(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void u8_turned(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = (unsigned char)(0 - a[i]); } }
static __attribute__((noinline)) void u8_back(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void u8_two(unsigned char *c, unsigned char *d, unsigned char *a, unsigned char *b, int n, unsigned char k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) unsigned char u8_most(unsigned char *a, int n, unsigned char s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) unsigned char u8_least(unsigned char *a, int n, unsigned char s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) unsigned char u8_most_of(unsigned char *a, int n, unsigned char s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u8_any(unsigned char *a, int n, unsigned char k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) unsigned char u8_known(unsigned char *a, unsigned char s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void u8_run() {
    unsigned char m[320]; unsigned char o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_filled(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_filled(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_copied(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_copied(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_added(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_added(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_less(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_less(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_either(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_either(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_turned(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_turned(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_back(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_back(&m[100], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } u8_two(&m[200], &o[0], &m[100], &o[90], n, (unsigned char)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u8_most(&m[n], n, (unsigned char)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u8_most(&m[n], n, (unsigned char)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u8_least(&m[n], n, (unsigned char)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u8_least(&m[n], n, (unsigned char)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u8_most_of(&m[n], n, (unsigned char)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (unsigned char)(x - 0); o[i] = (unsigned char)(x + i % 3); } h = h * 31 + (unsigned)(long long)(u8_most_of(&m[n], n, (unsigned char)200));
        h = h * 31 + (unsigned)u8_any(&m[3], n, m[n + 2]) + (unsigned)u8_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(u8_known(&m[n], (unsigned char)1));
        if (n % 10 == 9 || n < 3) { printf("u8 %d %u\n", n, h); }
    }
}
static __attribute__((noinline)) void i16_filled(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = k; } }
static __attribute__((noinline)) void i16_copied(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void i16_added(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = (short)(a[i] + b[i]); } }
static __attribute__((noinline)) void i16_less(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = (short)(a[i] - k); } }
static __attribute__((noinline)) void i16_either(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = a[i] < b[i] ? a[i] : b[i]; } }
static __attribute__((noinline)) void i16_turned(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = (short)(0 - a[i]); } }
static __attribute__((noinline)) void i16_back(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = a[n - 1 - i]; } }
static __attribute__((noinline)) void i16_two(short *c, short *d, short *a, short *b, int n, short k) { for (int i = 0; i < n; i++) { c[i] = a[i]; d[i] = b[i]; } }
static __attribute__((noinline)) short i16_most(short *a, int n, short s) { for (int i = 0; i < n; i++) { if (a[i] > s) { s = a[i]; } } return s; }
static __attribute__((noinline)) short i16_least(short *a, int n, short s) { for (int i = 0; i < n; i++) { if (a[i] < s) { s = a[i]; } } return s; }
static __attribute__((noinline)) short i16_most_of(short *a, int n, short s) { for (int i = 0; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i16_any(short *a, int n, short k) { int found = 0; for (int i = 0; i < n; i++) { if (a[i] == k) { found = 1; } } return found; }
static __attribute__((noinline)) short i16_known(short *a, short s) { for (int i = 0; i < 53; i++) { if (a[i] > s) { s = a[i]; } } return s; }
void i16_run() {
    short m[320]; short o[320]; unsigned h = 7;
    for (int n = 0; n < 71; n++) {
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_filled(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_filled(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_filled(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_filled(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_copied(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_copied(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_copied(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_copied(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_added(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_added(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_added(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_added(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_less(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_less(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_less(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_less(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_either(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_either(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_either(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_either(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_turned(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_turned(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_turned(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_turned(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_back(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_back(&m[100], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_back(&m[70 + n % 61], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_back(&m[200], &o[0], &m[100], &m[200 + n % 37 - 18], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } i16_two(&m[200], &o[0], &m[100], &o[90], n, (short)9); for (int i = 0; i < 320; i++) { h = h * 31 + (unsigned)(long long)(m[i]); }
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i16_most(&m[n], n, (short)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i16_most(&m[n], n, (short)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i16_least(&m[n], n, (short)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i16_least(&m[n], n, (short)200));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i16_most_of(&m[n], n, (short)0));
        for (int i = 0; i < 320; i++) { int x = (i * 7919) % 251; m[i] = (short)(x - 120); o[i] = (short)(x + i % 3); } h = h * 31 + (unsigned)(long long)(i16_most_of(&m[n], n, (short)200));
        h = h * 31 + (unsigned)i16_any(&m[3], n, m[n + 2]) + (unsigned)i16_any(&m[3], n, m[n + 3]);
        h = h * 31 + (unsigned)(long long)(i16_known(&m[n], (short)1));
        if (n % 10 == 9 || n < 3) { printf("i16 %d %u\n", n, h); }
    }
}
int main() {
    int_run();
    i64_run();
    f32_run();
    float_run();
    u32_run();
    u8_run();
    i16_run();
    return 0;
}
