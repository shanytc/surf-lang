#include <stdio.h>

int main(void) {
    int a = 12, b = 10, n = -12;
    printf("%d %d %d\n", a & b, a | b, a ^ b);
    printf("%d %d %d %d\n", a << 3, a >> 2, n >> 2, n << 4);
    printf("%d %d %d %d\n", ~a, ~n, ~0, ~(-1));
    printf("%d %d %d %d\n", !a, !0, !!a, !(a - 12));
    printf("%d %d\n", 1 << 31, (1 << 31) >> 31);
    printf("%d\n", 1 + 2 * 3 << 1);
    printf("%d\n", 1 << 2 + 1);
    printf("%d\n", 1 << 2 < 5);
    printf("%d\n", 6 | 3 & 1 ^ 4);
    printf("%d\n", 1 || 0 && 0);
    printf("%d\n", -a >> 1 + 1);
    printf("%d\n", !a + 1);
    printf("%d\n", ~a * 2);
    int x = 5;
    x &= 6;
    printf("%d\n", x);
    x |= 9;
    printf("%d\n", x);
    x ^= 15;
    printf("%d\n", x);
    x <<= 3;
    printf("%d\n", x);
    x >>= 2;
    printf("%d\n", x);
    int c = (a & 4) == 4, d = (a == 12) & (b == 10);
    printf("%d %d\n", c, d);
    return 0;
}
