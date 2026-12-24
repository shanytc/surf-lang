#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef uint64_t u64;
typedef int64_t i64;
typedef uint32_t u32;

static u64 poly(const uint8_t *v, int n, u64 h, u64 by) {
    for (int i = 0; i < n; i++) h = h * by + v[i];
    return h;
}
static int ints(const int *v, int from, int n) {
    u32 h = 1;
    for (int i = from; i < n; i++) h = h * (u32)-7 + (u32)v[i];
    return (int)h;
}
static i64 two(int *v, int n) {
    u64 a = 3;
    u32 b = 5;
    int count = 0;
    for (int i = 0; i < n; i++) {
        a = a * 1000003 + (u64)(i64)v[i];
        b = (u32)(i ^ 5) + b * 33 + (u32)v[i];
        if (v[i] < 0) count++;
        v[i]++;
    }
    return (i64)(a + (u64)((i64)(int)b * 3) + (u64)count);
}
static int past(const int *v, int i, int n) {
    u32 h = 1;
    do { h = h * 31 + (u32)v[i]; i++; } while (i < n);
    return (int)(h + (u32)i);
}

int main(void) {
    uint8_t b[40];
    int v[40];
    for (int i = 0; i < 40; i++) {
        b[i] = (uint8_t)(i * 37 + 11);
        v[i] = i * 7919 * (i % 3 - 1) + 5;
    }
    for (int n = 0; n < 14; n++) {
        printf("%llu %llu %d %d %d\n", (unsigned long long)poly(b, n, 7, 31), (unsigned long long)poly(b, n, 14695981039346656037ull, 1099511628211ull), ints(v, 0, n), ints(v, 3, n), past(v, 4, n));
        printf("%lld\n", (long long)two(v, n * 3));
    }
    printf("%d %d %d\n", 2147483, 987654321, 12);
    u64 t = 0, s = 0;
    for (int i = 0; i < 10; i++) {
        t = t * 3 + ((u64)(i + 5) << 40) + ((0xF123456789ABCDEFull - (u64)i) >> 36);
        s = s * 3 + (u64)((-1234567890123456789ll + i) >> 33) + (3ull << 50) + (u64)(-9000000000ll >> 32);
    }
    printf("%llu %lld %llu %llu %lld\n", (unsigned long long)t, (long long)s, 3ull << 40, 0xF123456789ABCDEFull >> 60, -1234567890123456789ll >> 60);

    printf("1\n9\n");

    static char text[2000];
    int at = 0, n = 1, wide = 0;
    for (int i = 0; i < 11; i++) {
        at += sprintf(text + at, "%d, %d%s%d\n%d", n, -n, i % 2 == 0 ? "\xc3\xa9" : "abcdef", n - 1, i);
        wide += i % 2 == 0;
        n = i == 9 ? 2147483647 : (int)((u32)n * 10u);
    }
    at += sprintf(text + at, "%d", -2147483647 - 1);
    printf("%s %d\n", text, at - wide);
    return 0;
}
