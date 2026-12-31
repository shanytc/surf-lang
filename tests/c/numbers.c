// C's numbers: what each sign works in, what it wraps to, and what a value is turned into.
#include <limits.h>
#include <stdint.h>
#include <stdio.h>

static unsigned char bytes[4] = {250, 251, 252, 253};
static int side(int n) { printf("(%d)", n); return n; }

int main(void) {
    printf("%d %d %d %d\n", 7 / 2, -7 / 2, 7 % -3, -7 % 3);
    printf("%d %d\n", 'a' + 1, (char)200);
    unsigned char uc = 200;
    signed char sc = (signed char)uc;
    printf("%d %d %d %d\n", uc, sc, uc + uc, (unsigned char)(uc + uc));
    uc += 100;
    sc -= 100;
    printf("%d %d\n", uc, sc);
    unsigned u = 1;
    int minus = -1;
    printf("%d %d %d\n", minus < 1, (unsigned)minus > u, minus > (int)u);
    printf("%u %d\n", u - 2, (int)(u - 2));
    printf("%d\n", sizeof(int) > (size_t)-1);
    long long big = 1LL << 40;
    printf("%lld %lld %llu\n", big, -big >> 3, (unsigned long long)-1);
    printf("%d %d\n", (int)big, (int)(big >> 20));
    short s = 32767;
    s++;
    printf("%d %d\n", s, (short)70000);
    printf("%u %u\n", 0x80000000u >> 31, 1u << 31);
    printf("%d %d\n", -8 >> 1, ~5);
    printf("%d %d %d\n", !5, !!5, !0);
    float f = 0.1f;
    double d = 0.1;
    printf("%d %.10f %.10f\n", f == d, f, d);
    printf("%d %d %u\n", (int)3.99, (int)-3.99, (unsigned)3e9);
    printf("%.3f %.3f\n", 7 / 2 * 1.0, 7 / 2.0);
    printf("%d\n", bytes[0] + bytes[1] * bytes[2] - bytes[3]);
    int i = 5;
    int j = i++ * 2 + 1;
    j += --i;
    printf("%d %d\n", i, j);
    int x = side(1) && side(0) && side(3);
    int y = side(0) || side(2) || side(4);
    printf("%d %d\n", x, y);
    x = (side(1), side(2));
    printf("%d\n", x);
    printf("%d %d\n", INT_MAX, INT_MIN);
    printf("%lld %llu\n", LLONG_MIN, ULLONG_MAX);
    int64_t wide = INT64_C(-9000000000);
    printf("%lld %lld %lld\n", (long long)(wide / 7), (long long)(wide % 7), (long long)(wide * 3));
    uint64_t all = UINT64_MAX;
    printf("%llu %llu %.1f\n", (unsigned long long)(all / 10), (unsigned long long)(all % 10), (double)all);
    printf("%d %d %d\n", 010, 0x1F, 0b101);
    printf("%d %d %d\n", '\n', '\x41', '\101');
    printf("%d\n", 1 ? 2 : 3 ? 4 : 5);
    unsigned short a = 65535, b = 65535;
    printf("%u\n", (unsigned)a * b);
    int shifts = 0;
    for (int n = 0; n < 32; n += 5) shifts ^= 0x12345678 >> n;
    printf("%x\n", shifts);
    i = 3;
    i <<= 2; i |= 1; i ^= 7; i &= ~2; i %= 7;
    printf("%d\n", i);
    d = 10; d /= 4; d -= 1; d *= -3;
    printf("%g\n", d);
    char c = 'z';
    c -= 'a' - 'A';
    printf("%c %zu %zu\n", c, sizeof c, sizeof(c + c));
    return 0;
}
