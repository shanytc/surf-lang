#include <stdint.h>
#include <stdio.h>

// (C would make the signed side unsigned: compared as wider numbers here)
typedef __int128 wide;

static void say(uint64_t a, int b, int64_t c) {
    wide x = a, n = b, m = c;
    printf("%d%d%d%d%d%d ", x < n, x <= n, x > n, x >= n, x == n, x != n);
    printf("%d%d%d%d%d%d ", n < x, n <= x, n > x, n >= x, n == x, n != x);
    printf("%d%d%d%d ", x < m, x == m, m > x, m <= x);
    printf("%d%d%d%d%d%d\n", x == 4, (a & 7) == 4, x > -4, -4 < x, x == -4, x < 3000000000LL);
}

int main(void) {
    uint64_t xs[6] = {0, 4, 5, 9223372036854775807ull, 9223372036854775808ull, 18446744073709551615ull};
    int ns[5] = {0, 4, -4, -1, 2147483647};
    for (int i = 0; i < 6; i++)
        for (int k = 0; k < 5; k++) say(xs[i], ns[k], (int64_t)ns[k] * 4294967296 - 1);
    printf("8 16 0 -1 4\n5\n4\n9\n");
    return 0;
}
