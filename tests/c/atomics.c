/* `volatile`, `_Atomic`, `stdatomic.h` and gcc's functions for them, numbers of every size */
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>

static atomic_int ready, answered;
static volatile int seen_volatile;
static int payload;
static atomic_char c1; static _Atomic uint8_t u1; static atomic_short c2; static _Atomic uint16_t u2;
static atomic_uint u4; static atomic_llong c8; static _Atomic(uint64_t) u8;
static atomic_flag gate = ATOMIC_FLAG_INIT;
static long long guarded;
static struct { char before; volatile short middle; char after; volatile double d; volatile float f; volatile unsigned char small; } mix = {1, 2, 3, 4.5, 5.5f, 250};

static void *waits(void *arg) {
    while (!atomic_load(&ready)) {}
    printf("payload %d\n", payload);
    atomic_store_explicit(&answered, 1, memory_order_release);
    while (!seen_volatile) {}
    return arg;
}

static void *adds(void *arg) {
    int k = *(int *)arg;
    for (int i = 0; i < 20000; i++) {
        c1++; u1 += 3; --c2; u2 -= k; u4 ^= (unsigned)i; c8 += 1ll << 33; atomic_fetch_or(&u8, 1ull << (i % 64));
        while (atomic_flag_test_and_set(&gate)) {}
        guarded += k;
        atomic_flag_clear(&gate);
    }
    return 0;
}

int main(void) {
    pthread_t t, many[4];
    pthread_create(&t, 0, waits, 0);
    payload = 42;
    atomic_store(&ready, 1);
    while (!answered) {}
    seen_volatile = 1;
    pthread_join(t, 0);

    int ks[4] = {1, 2, 3, 4};
    for (int i = 0; i < 4; i++) pthread_create(&many[i], 0, adds, &ks[i]);
    for (int i = 0; i < 4; i++) pthread_join(many[i], 0);
    printf("%d %d %d %d %u %lld %llu %lld\n", c1, u1, c2, u2, u4, (long long)c8, (unsigned long long)u8, guarded);

    /* what each gives */
    _Atomic int n = 10;
    int a = n++, b = ++n, c = n--, d = --n, e = (n += 5), f = (n &= 6), g = (n |= 9), h = (n ^= 3), i = (n = 77);
    printf("%d %d %d %d %d %d %d %d %d %d\n", a, b, c, d, e, f, g, h, i, n);
    _Atomic int8_t s = 120;
    int s1 = s++, s2 = (s += 10), s3 = s;
    printf("%d %d %d\n", s1, s2, s3);
    int arr[4] = {1, 2, 3, 4};
    int *_Atomic p = arr;
    int *was = p++;
    printf("%d %d\n", *was, *p);
    p += 2; p--;
    printf("%d\n", *p);
    /* (gcc's own count bytes) */
    int *plain = arr;
    int *before = __atomic_fetch_add(&plain, 8, __ATOMIC_SEQ_CST);
    printf("%d %d\n", (int)(before - arr), (int)(plain - arr));

    int64_t want = 5; _Atomic int64_t big = 6;
    int ok = atomic_compare_exchange_strong(&big, &want, 9);
    printf("%d %lld %lld\n", ok, (long long)want, (long long)big);
    ok = atomic_compare_exchange_weak(&big, &want, -9);
    printf("%d %lld %lld\n", ok, (long long)want, (long long)big);
    uint8_t w1 = 7; _Atomic uint8_t small = 7;
    ok = atomic_compare_exchange_strong(&small, &w1, 200);
    printf("%d %d %d ", ok, w1, small); printf("%d\n", atomic_exchange(&small, 3));

    /* volatile */
    volatile int v = 3; volatile long long w = 1ll << 40; volatile unsigned char x = 255; volatile double y = 1.5; volatile float z = 2.5f;
    v += 4; w -= 1; x++; y *= 3; z /= 2;
    int v1 = v++, v2 = ++v;
    printf("%d %d %d %lld %d %g %g\n", v1, v2, v, w, x, y, z);
    volatile int grid[2][3] = {{1, 2, 3}, {4, 5, 6}};
    int sum = 0;
    for (int r = 0; r < 2; r++) for (int k = 0; k < 3; k++) { grid[r][k] *= 2; sum += grid[r][k]; }
    printf("%d %d\n", sum, (int)sizeof(grid));
    mix.middle += 1000; mix.d += 1; mix.f -= 1; mix.small += 10;
    printf("%d %d %d %g %g %d\n", mix.before, mix.middle, mix.after, mix.d, mix.f, mix.small);
    *(volatile int *)&payload = 8;
    printf("%d\n", payload);

    /* gcc's own */
    long long q = 100;
    printf("%lld ", __sync_fetch_and_add(&q, 5)); printf("%lld ", __sync_sub_and_fetch(&q, 10));
    printf("%d ", __sync_bool_compare_and_swap(&q, 95, 1)); printf("%lld ", __sync_val_compare_and_swap(&q, 95, 2));
    printf("%lld ", __atomic_exchange_n(&q, 50, __ATOMIC_ACQ_REL)); printf("%lld\n", __atomic_load_n(&q, __ATOMIC_RELAXED));
    __sync_synchronize();
    return 0;
}
