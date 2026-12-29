#include <stdio.h>

int same_steps(long long* a, long long* b, int n) {
    long long s = 0;
    for (int i = 0; i < n; i++) { s += a[i] * b[i]; }
    return (int)(s % 1000003);
}
long long before(long long* a, long long* c, int n) {
    long long s = 0;
    for (int i = 0; i < n; i++) { s += a[i]; c[i] = s; }
    return s;
}
void most(long long* a, long long* c, long long k, int n) {
    for (int i = 0; i < n; i++) { long long x = a[i] * 3; c[i] = x > k ? k : x; }
}
void along(long long* a, int n) {
    for (int i = 1; i < n; i++) { a[i] = a[i - 1] + a[i]; }
}
void ahead(long long* a, int n) {
    for (int i = 0; i < n - 1; i++) { a[i] = a[i + 1] * 5; }
}
long long last(long long* a, int n) {
    long long x = 7;
    for (int i = 0; i < n; i++) { x = a[i] * 9; }
    return x;
}
long long stepped(long long* a, long long* b, int n) {
    long long s = 0;
    for (int i = 0; i < n; i += 3) { s += a[i] * b[i]; }
    return s;
}
long long known_even(long long* a, long long* b) {
    long long s = 0;
    for (int i = 0; i < 40; i++) { s += a[i] * b[i]; }
    return s;
}
long long known_odd(long long* a, long long* b) {
    long long s = 0;
    for (int i = 0; i < 41; i++) { s += a[i] * b[i]; }
    return s;
}
long long known_threes(long long* a, long long* b) {
    long long s = 0;
    for (int i = 2; i < 41; i += 3) { s += a[i] * b[i]; }
    return s;
}
long long again(long long* a, long long* b, int times) {
    long long s = 0;
    int i = 0;
    for (int t = 0; t < times; t++) {
        do { s += a[i] * b[i]; i++; } while (i < 20);
    }
    return s * 100 + i;
}
long long at_least_once(long long* a, long long* b, int i, int n) {
    long long s = 0;
    do { s += a[i] * b[i]; i++; } while (i < n);
    return s * 100 + i;
}
int hashed(int* p, int n) {
    int h = 17;
    for (int i = 0; i < n; i++) { h = (h ^ p[i]) + 5; }
    return h;
}
int two_sums(int* p, int* q, int n) {
    int s = 1; int t = 2;
    for (int i = 0; i < n; i++) { s += p[i] * q[i]; t ^= s; }
    return s + t;
}
int main() {
    long long a[64]; long long b[64]; long long c[64];
    int p[64]; int q[64];
    for (int i = 0; i < 64; i++) { a[i] = (long long)(i * 7919 % 101 - 50) * 1000000007; b[i] = i * 31 % 17 - 8; c[i] = 0; p[i] = i * 7919 % 1009 - 400; q[i] = i * 13 % 29; }
    for (int n = 0; n < 24; n++) {
        printf("%d: %d %lld", n, same_steps(a, b, n), before(a, c, n));
        most(a, c, 2000000000, n);
        printf(" %lld %lld %lld", c[n], n > 0 ? c[n - 1] : 5, last(a, n));
        along(b, n); ahead(b, n);
        printf(" %lld %lld", b[0], b[(n >> 1) + 1]);
        for (int i = 0; i < 64; i++) { b[i] = i * 31 % 17 - 8; }
        printf(" %lld %lld %d %d\n", stepped(a, b, n), at_least_once(a, b, 3, n), hashed(p, n), two_sums(p, q, n));
    }
    printf("%lld %lld %lld\n", known_even(a, b), known_odd(a, b), known_threes(a, b));
    for (int t = 0; t < 5; t++) { printf("%lld ", again(a, b, t)); }
    printf("%lld %lld\n", at_least_once(a, b, 5, -2147483647 - 1), at_least_once(a, b, 0, 2));
    return 0;
}
