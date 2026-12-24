#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
static uint8_t a[1000], b[1000];
static int8_t c[1000];
static bool f[1000];

static int count0(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] == k) t++; return t; }
static int count1(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] != k) t++; return t; }
static int count2(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] < k) t++; return t; }
static int count3(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] <= k) t++; return t; }
static int count4(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] > k) t++; return t; }
static int count5(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] >= k) t++; return t; }
static int count6(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (k < a[i]) t++; return t; }
static int count7(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] < b[i]) t++; return t; }
static int count8(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] >= b[i] && a[i] != 7) t++; return t; }
static int count9(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] == 1 || b[i] > 200) t++; return t; }
static int count10(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (f[i]) t++; return t; }
static int count11(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (!f[i]) t++; return t; }
static int count12(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] != 0) t++; return t; }
static int count13(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (c[i] < 0) t++; return t; }
static int count14(int n, uint8_t k, int m) { int t = 0; (void)k; (void)m; for (int i = 0; i < n; i++) if (a[i] == m) t++; return t; }
static int sums(int n) { unsigned s = 5, t = 0, u = 2147483000; for (int i = 0; i < n; i++) { s += a[i]; t += a[i] > 99; u += b[i]; } return (int)(s * 3 + t * 5 + u); }
static int signed_sum(int n) { int s = 0; for (int i = 0; i < n; i++) s += c[i]; return s; }

int main(void) {
    uint32_t x = 12345;
    for (int i = 0; i < 1000; i++) {
        x = x * 1103515245u + 12345u;
        a[i] = i % 3 == 0 ? (uint8_t)(x >> 30) : (uint8_t)(x >> 16);
        b[i] = (uint8_t)(x >> 9);
        c[i] = (int8_t)(x >> 11);
        f[i] = (x & 65536u) != 0;
    }
    int sizes[] = {0, 1, 7, 15, 16, 17, 31, 32, 33, 64, 100, 999, 1000}, ks[] = {0, 1, 2, 127, 128, 255};
    for (int s = 0; s < 13; s++) {
        int n = sizes[s];
        for (int q = 0; q < 6; q++) {
            int k = ks[q];
            printf("%d %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d\n", n, k, count0(n, (uint8_t)k, k - 1), count1(n, (uint8_t)k, k - 1), count2(n, (uint8_t)k, k - 1), count3(n, (uint8_t)k, k - 1), count4(n, (uint8_t)k, k - 1), count5(n, (uint8_t)k, k - 1), count6(n, (uint8_t)k, k - 1), count7(n, (uint8_t)k, k - 1), count8(n, (uint8_t)k, k - 1), count9(n, (uint8_t)k, k - 1), count10(n, (uint8_t)k, k - 1), count11(n, (uint8_t)k, k - 1), count12(n, (uint8_t)k, k - 1), count13(n, (uint8_t)k, k - 1), count14(n, (uint8_t)k, k - 1));
        }
        printf("%d %d\n", sums(n), signed_sum(n));
    }
    return 0;
}
