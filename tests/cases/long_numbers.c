// 64-bit numbers printed with nothing but %lld, %d, %s and %%: the least, the greatest, and every length between.
#include <stdio.h>

int main(void) {
    long long least = -9223372036854775807LL - 1;
    printf("%lld %lld %lld\n", least, 9223372036854775807LL, 0LL);
    long long x = 1;
    for (int i = 0; i < 19; i++) {
        printf("%d%%: %lld %lld|%lld %s\n", i, x, -x, x - 1, i % 2 == 0 ? "even" : "odd");
        if (i < 18) { x = x * 10 + i % 9; }
    }
    long long y = 88172645463325252LL;
    for (int i = 0; i < 200; i++) {
        y ^= (long long)((unsigned long long)y << 13); y ^= y >> 7; y ^= (long long)((unsigned long long)y << 17);
        printf("%lld%lld,", y, y >> (i % 63));
        if (i % 8 == 7) { printf("\n"); }
    }
    printf("%lldd %d\n", y, -5);
    return 0;
}
