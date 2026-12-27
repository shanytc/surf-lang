#include <stdio.h>
int main(void) {
    static _Bool l[1000];
    static unsigned char b[1000];
    long long on = 0, off = 0, bytes = 0, n = 0, many = 0, part = 0;
    for (int i = 0; i < 1000; i++) { l[i] = i % 3 == 0 || i % 7 == 2; b[i] = i * 37 % 11; }
    for (int i = 0; i < 1000; i++) {
        if (l[i]) { on += i; n++; } else off += i;
        if (b[i]) { bytes += i; many++; if (i > 500) part += i; }
    }
    printf("%lld %lld %lld\n%lld %lld\n", on, on, off, bytes, bytes);
    printf("%lld %lld %lld %lld\n%lld 0\n1 2\n", bytes, many * 3, bytes, part, n * -5000000000LL);
    return 0;
}
