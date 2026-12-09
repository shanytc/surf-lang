/* Remainders and masks only compared with 0, quotients and remainders by powers of two, and a
 * call with 16 arguments in a loop (see remainder_tests.sf) */
#include <stdio.h>
int main(void) {
    int xs[] = {0, 1, -1, 2, -2, 3, -3, 7, -7, 8, -8, 9, -9, 15, -15, 16, -16, 17, -17, 1000, -1000, 1001, -1001, 2147483647, -2147483647, (-2147483647-1), 123456789, -123456789};
    int sum = 0;
    for (int i = 0; i < 28; i++) {
        int x = xs[i];
        int a = x / 2, b = x % 2, c = x / 4, d = x % 4, e = x / 8, f = x % 8;
        int g = x / -2, h = x % -2, k = x / 1024, l = x % 1024, m = x / -16, n = x % -16;
        int y = x, evens = 0;
        if (y % 2 == 0) evens += 1;
        if (y % 8 != 0) evens += 10;
        if ((y & 6) == 0) evens += 100;
        int z = x; z = z / 2;
        int w = x; w = w % 4;
        printf("%d: %d %d %d %d %d %d %d %d %d %d %d %d %d %d %d\n", x, a, b, c, d, e, f, g, h, k, l, m, n, evens, z, w);
        sum += a + b + c + d + e + f;
    }
    int n = 27, steps = 0;
    while (n != 1) { if (n % 2 == 0) n = n / 2; else n = 3 * n + 1; steps++; }
    printf("%d %d\n", sum, steps);
}
