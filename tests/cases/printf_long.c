#include <stdio.h>
int main(void) {
    long long a = 3083333305524500ll, b = -42;
    unsigned long long u = 18446744073709551615ull;
    unsigned v = 4000000000u;
    int i = -7;
    double x = 1.5;
    printf("%lld %.1f\n", a, x);
    printf("%.1f %lld\n", x, b);
    printf("%5lld|%-20lld|%llx|%.2f|%020lld|%+lld\n", b, a, a, x, b, a);
    printf("%llu %lld %llX %llo %g\n", u, u, u, u, x);
    printf("%f %llx %llu%%\n", x, b, b);
    printf("%lf %5.1lf %d %u\n", x, x, i, v);
    printf("%*d|%.1f|%-*d|\n", 6, i, x, 6, i);
    printf("%.12lld %#llx %.1f\n", a, a, x);
    printf("%lld and %lld\n", a, b);
    return 0;
}
