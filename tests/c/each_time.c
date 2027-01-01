/* `volatile` and `_Atomic` of every size: read and written each time the program says so, in order, whatever is around them. */
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>

struct all {
    volatile signed char c;
    volatile unsigned char uc;
    volatile short s;
    volatile unsigned short us;
    volatile int i;
    volatile unsigned u;
    volatile long long l;
    volatile unsigned long long ul;
    volatile float f;
    volatile double d;
    volatile _Bool b;
    int *volatile p;
};

static volatile int total;
static volatile double sum;
static volatile unsigned char bytes[7];
static _Atomic unsigned char small;
static _Atomic short half;
static _Atomic int whole;
static _Atomic long long eight;
static _Atomic _Bool flag;
static int numbers[4] = {10, 20, 30, 40};

__attribute__((noinline)) static void fill(struct all *a, long long x, double y) {
    a->c = x;
    a->uc = x;
    a->s = x;
    a->us = x;
    a->i = x;
    a->u = x;
    a->l = x;
    a->ul = x;
    a->f = y;
    a->d = y;
    a->b = x;
    a->p = &numbers[x & 3];
}

__attribute__((noinline)) static void show(const struct all *a) {
    int c = a->c, uc = a->uc, s = a->s, us = a->us, i = a->i, b = a->b;
    unsigned u = a->u;
    long long l = a->l;
    unsigned long long ul = a->ul;
    double f = a->f, d = a->d;
    printf("%d %d %d %d %d %u %lld %llu %.9g %.17g %d %d\n", c, uc, s, us, i, u, l, ul, f, d, b, *a->p);
}

/* (the sum of many with what each addition loses: right only if each is worked out as written) */
__attribute__((noinline)) static void step(volatile double *at, volatile double *lost, volatile double r) {
    volatile double s = *at;
    volatile double t = s + r;
    if ((s < 0 ? -s : s) > (r < 0 ? -r : r)) {
        *lost += (s - t) + r;
    } else {
        *lost += (r - t) + s;
    }
    *at = t;
}

__attribute__((noinline)) static int count(int n) {
    total = 0;
    for (int i = 0; i < n; i++) {
        total += i & 3;
    }
    return total;
}

__attribute__((noinline)) static unsigned locals(unsigned x) {
    volatile unsigned a = x;
    volatile unsigned short b = x;
    volatile signed char c = x;
    volatile unsigned long long d = a;
    a = a + 1;
    a = a + 1;
    b++;
    c -= 3;
    d = (d << 32) | b;
    x = (unsigned)(d >> 32) ^ (unsigned)d;
    (void)a;
    return x + a + b + (unsigned)c;
}

__attribute__((noinline)) static int twice(volatile int *p) {
    return *p * 1000 + *p;
}

__attribute__((noinline)) static long long wide(volatile long long *p, volatile unsigned *q) {
    *p = *p + *q;
    *q = (unsigned)(*p >> 3);
    return *p - *q;
}

int main(void) {
    struct all a;
    long long xs[] = {0, 1, -1, 127, 128, 255, 256, -32769, 65535, 2147483648LL, -9223372036854775807LL};
    for (int i = 0; i < (int)(sizeof xs / sizeof *xs); i++) {
        fill(&a, xs[i], (double)xs[i] / 3);
        show(&a);
    }
    a.i += 5;
    a.c++;
    a.us--;
    a.f *= 1.5f;
    a.d /= 7;
    a.l <<= 2;
    a.ul >>= 1;
    a.p++;
    a.p--;
    show(&a);

    double lost = 0;
    for (int i = 1; i <= 1000; i++) {
        step(&sum, &lost, i % 7 == 0 ? 1e16 : 1.0 / i);
        step(&sum, &lost, i % 7 == 0 ? -1e16 : 0.1);
    }
    double at = sum;
    printf("%.17g %.17g\n", at, at + lost);

    printf("%d\n", count(1001));
    for (unsigned x = 0; x < 5; x++) {
        printf("%u ", locals(x * 50021u));
    }
    printf("\n");
    for (int i = 0; i < 70; i++) {
        bytes[i % 7] += i;
    }
    for (int i = 0; i < 7; i++) {
        printf("%d ", bytes[i]);
    }
    int seven = 7;
    printf("%d\n", twice(&seven));
    long long big = 1LL << 40;
    unsigned less = 4000000000u;
    long long gave = wide(&big, &less);
    printf("%lld %lld %u\n", gave, big, less);

    small = 250;
    small += 10;
    half = -3;
    half -= 4;
    half = half * 2;
    whole = 5;
    whole ^= 12;
    eight = 1LL << 50;
    eight |= 9;
    flag = 3;
    int old = atomic_exchange(&small, 77), now = atomic_load(&small);
    atomic_store(&half, 1234);
    atomic_store_explicit(&eight, eight + 1, memory_order_release);
    int h = half, w = whole, g = flag;
    long long e = eight;
    printf("%d %d %d %d %lld %d\n", old, now, h, w, e, g);
    return 0;
}
