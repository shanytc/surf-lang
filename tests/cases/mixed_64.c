#include <stdio.h>
#include <stdint.h>
typedef __int128 big;
static const uint64_t us[9] = {0, 1, 7, 1000, 4294967295u, 4294967296u, 9223372036854775807u, 9223372036854775808u, 18446744073709551615u};
static const int ns[7] = {0, 1, -1, 7, -1000, 2147483647, -2147483647 - 1};
static const int64_t ls[6] = {1, -1, 12345678901, -12345678901, 9223372036854775807, -9223372036854775807 - 1};
static void show(big n) {
    char text[60]; int k = 59; text[k] = 0;
    unsigned __int128 v = n < 0 ? -(unsigned __int128)n : (unsigned __int128)n;
    do { text[--k] = '0' + (int)(v % 10); v /= 10; } while (v);
    if (n < 0) text[--k] = '-';
    printf("%s", text + k);
}
static const char *t(int b) { return b ? "true" : "false"; }
static void real(double d) { printf("%.1f", d); }
int main(void) {
    uint64_t sum = 0;
    for (int i = 0; i < 9; i++) {
        uint64_t x = us[i]; big X = x;
        for (int j = 0; j < 7; j++) {
            int n = ns[j];
            uint64_t a = (uint64_t)(X + n), b = (uint64_t)(X - n), c = (uint64_t)(X * n + 3);
            int d = (int)((big)(x & 255) + (big)(int)((unsigned)n * 3u)), e = (int)((big)(x >> 33) % (n == 0 ? 1 : n));
            printf("%llu %llu %llu %d %d ", (unsigned long long)a, (unsigned long long)b, (unsigned long long)c, d, e);
            show((big)(x >> 1) ^ n);
            printf(" %s%s%s%s%s ", t(X < n), t(X == n), t(X >= n), t((big)(x >> 40) > n), t(X + n < 5));
            show(X * n); printf("\n");
            sum ^= a * 31 + b * 7 + c;
            if (n != 0) {
                show(X % n); printf(" "); show(X / n); printf(" %d %lld %d ", (int)(X % n), (long long)(X / n), (int)((big)(x >> 3) / n));
                show((X % n + 1) % 10); printf(" "); real((double)(X % n)); printf("\n");
            }
        }
        for (int j = 0; j < 6; j++) {
            int64_t n = ls[j];
            printf("%llu %lld ", (unsigned long long)(X + n), (long long)(X * n));
            show(X % n); printf(" "); show(X / n); printf(" "); show((big)(x >> 1) % n); printf(" "); show((big)(x >> 1) / n);
            printf(" %s%s %llu %llu ", t(X > n), t((big)(x >> 2) < n), (unsigned long long)(X | n), (unsigned long long)(X & n)); show(X - n); printf("\n");
        }
        show((X - 1) >> 3); printf(" "); show(((big)(x >> 2) + ns[5]) >> 4); printf(" "); show(((big)(x >> 2) - ns[5]) >> 70);
        printf(" %lld ", (long long)(X * -1)); real((double)(X - 1)); printf("\n");
    }
    printf("%llu\n", (unsigned long long)sum);
    uint64_t state = 88172645463325252u; int total = 0;
    for (int i = 0; i < 1000; i++) {
        state ^= state << 13; state ^= state >> 7; state ^= state << 17;
        total += (int)((state >> 33) % 1000) + (int)(state % 1000);
    }
    printf("%d\n", total);
    return 0;
}
