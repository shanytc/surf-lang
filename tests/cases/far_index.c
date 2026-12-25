#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int64_t one(void) { puts("one"); return 1; }
static uint64_t hash(const uint8_t *p) {
    uint64_t h = 0;
    while (*p != ';') h = (h ^ *p++) * 0x9E3779B97F4A7C15u;
    return h;
}
int main(void) {
    int v[] = {7, 8, 9}, a[] = {10, 20, 30};
    const char *s = "hello";
    int64_t n = 1, qn = 2;
    uint64_t u = 2, qm = 1;
    int k = v[one()];
    printf("%d%d%d%d%d%d%d%d%d\n", v[n], v[u], v[1], v[3 - n], v[n + 1], v[qn], v[qm], k, v[n * 2 - 1]);
    k = a[one()];
    printf("%d%d%d%d%d%d%d\n", a[n], a[u], a[1], a[n + 1], a[qn], k, a[n << 1]);
    printf("%c%c%c%c\n", s[n], s[u], s[5 - n], s[qn + 1]);
    v[n] = 80; v[qn] += 1; a[u] = 33; a[qm] -= 5;
    printf("[%d, %d, %d]%d%d\n", v[0], v[1], v[2], a[1], a[2]);
    int total = 0;
    for (int64_t i = 0; i < 3; i++) total += v[i] * a[i];
    printf("%d\n", total);
    int64_t far = 5000000000;
    printf("%lld\n%lld %lld\n%lld %lld\n3000000000 12000000000 -3000000000\ntrue\n", (long long)far, (long long)far, (long long)-far, (long long)-far * 4, (long long)far * 4);
    int squares[8];
    for (int i = 0; i < 8; i++) squares[i] = i * i;
    printf("%d%d%d%d\n", squares[n], squares[u], *(squares + n * 3), squares[qn + 4]);
    squares[3] += 5; squares[2] += 1; squares[4] *= 2;
    printf("%d%d%d%d%d%c\n", squares[3], squares[2], squares[4], squares[3], v[2], s[3]);
    uint8_t byte = 200;
    uint16_t half = 65535;
    uint32_t small = 4294967295u;
    printf("%llu %llu %u %u %s %s\n", (unsigned long long)(u ^ byte), (unsigned long long)(u * byte + half), small + byte, small ^ half, byte < u ? "true" : "false", u * u > half ? "true" : "false");
    printf("%llu %llu %llu\n", (unsigned long long)hash((const uint8_t *)"abc;"), (unsigned long long)(u * 0x9E3779B97F4A7C15u), (unsigned long long)(u * 11400714819323198485u));
    return 0;
}
