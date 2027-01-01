#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef long long i64; typedef unsigned long long u64; typedef uint8_t u8;
static i64 count(const u8 *xs, int n) { i64 t = 0; for (int i = 0; i < n; i++) if (xs[i] > 9) t += 1; return t; }
static i64 places(const u8 *xs, int n) { i64 t = 0; for (int i = 0; i < n; i++) if (xs[i] != 0) t += i; return t; }
static u64 sums(const u8 *xs, int n) { u64 t = 0; for (int i = 0; i < n; i++) if (xs[i] >= 100) t += xs[i]; return t; }
static i64 flags(const bool *xs, int n) { i64 t = 0; for (int i = 0; i < n; i++) if (xs[i]) t += i; return t; }
static i64 int_places(const int *xs, int n) { i64 t = 7; for (int i = 0; i < n; i++) if (xs[i] < 0) t += i; return t; }
static i64 int_sums(const int *xs, int n) { i64 t = 7; for (int i = 0; i < n; i++) if (xs[i] > 1000) t += xs[i]; return t; }
static i64 between(const int *xs, int n, int a, int b) { i64 t = 0; for (int i = 0; i < n; i++) if (xs[i] >= a && xs[i] < b) t += xs[i]; return t; }
static i64 of_range(const int *xs, int n) { i64 t = 0; for (int i = 0; i < n; i++) if (xs[i] % 2 == 0) t += i; return t; }
static i64 each(const int *xs, int n) { i64 t = 0; for (int i = 0; i < n; i++) if (xs[i] > 5) t += xs[i]; return t; }

int main(void) {
    int n = 777;
    u8 *bytes = calloc(n, 1);
    bool *marks = calloc(n, 1);
    int *ints = malloc(n * sizeof(int));
    uint32_t x = 99;
    for (int i = 0; i < n; i++) {
        x = x * 1664525u + 1013904223u;
        if ((x >> 20) % 3 != 0) bytes[i] = (u8)((x >> 8) & 255);
        marks[i] = ((x >> 21) & 1) == 1;
        ints[i] = (int)(x >> 1) - 1073741824;
    }
    u64 sum = 0;
    for (int k = 0; k < 100; k++) {
        sum = sum * 31 + (u64)count(bytes, k); sum = sum * 31 + (u64)places(bytes, k); sum = sum * 31 + sums(bytes, k);
        sum = sum * 31 + (u64)flags(marks, k); sum = sum * 31 + (u64)int_places(ints, k); sum = sum * 31 + (u64)int_sums(ints, k);
        sum = sum * 31 + (u64)between(ints, k, -50000000, 700000000);
    }
    printf("%llu\n", sum);
    printf("%lld %lld %llu %lld\n", count(bytes, n), places(bytes, n), sums(bytes, n), flags(marks, n));
    printf("%lld %lld %lld\n", int_places(ints, n), int_sums(ints, n), between(ints, n, -50000000, 700000000));
    printf("%lld %lld\n", of_range(ints, n), each(ints, n));
    i64 total = 0;
    for (int i = 0; i < n; i++) if (marks[i]) total += i;
    printf("%lld\n", total);
    for (int i = 0; i < n; i++) if (bytes[i] == 7) total += 1000;
    printf("%lld %d\n", total, n);
    return 0;
}
