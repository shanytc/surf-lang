/* Small numbers put in registers (see small_numbers.sf) */
#include <stdio.h>
#include <stdlib.h>

static long long wide(long long a, long long b, long long c) { return a * 1000 + b * 10 + c; }
static int narrow(int a, int b, int c, int d) { return a * 1000000 + b * 1000 + c * 10 + d; }

int main(void) {
    int table[8] = {10, 20, 30, 40, 50, 60, 70, 80};
    printf("%d %d %d\n", narrow(1, 127, 2, 100), narrow(-2, -128, 126, 7), narrow(0, -1, 128, -129));
    printf("%lld %lld %lld\n", wide(-5, -128, 127), wide(1, -2, -100), (long long)-7 * 3);
    printf("%lld %lld\n", -11LL, -128LL);
    int k = -3;
    long long widened = k;
    int at = k + 5;
    printf("%d %lld %d %d\n", k, widened, table[at], table[-k]);
    for (int i = -4; i < 4; i++) printf("%d ", table[i + 4] + i);
    printf("\n");
    return 0;
}
