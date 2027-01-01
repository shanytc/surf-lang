// gcc's and Visual C++'s functions that are part of the compiler, for a program that names one of them.
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

static inline int __builtin_popcountll(unsigned long long x) {
    x -= x >> 1 & 0x5555555555555555ull;
    x = (x & 0x3333333333333333ull) + (x >> 2 & 0x3333333333333333ull);
    x = x + (x >> 4) & 0x0F0F0F0F0F0F0F0Full;
    return (int)(x * 0x0101010101010101ull >> 56);
}
static inline int __builtin_popcount(unsigned x) {
    x -= x >> 1 & 0x55555555u;
    x = (x & 0x33333333u) + (x >> 2 & 0x33333333u);
    x = x + (x >> 4) & 0x0F0F0F0Fu;
    return (int)(x * 0x01010101u >> 24);
}
static inline int __builtin_popcountl(unsigned long x) { return __builtin_popcountll(x); }
int __sf_low_zeros(unsigned long long x);
static inline int __builtin_ctz(unsigned x) { return __sf_low_zeros(x); }
static inline int __builtin_ctzll(unsigned long long x) { return __sf_low_zeros(x); }
static inline int __builtin_ctzl(unsigned long x) { return __builtin_ctzll(x); }
static inline int __builtin_clzll(unsigned long long x) {
    int n = 0;
    if (!(x >> 32)) n += 32, x <<= 32;
    if (!(x >> 48)) n += 16, x <<= 16;
    if (!(x >> 56)) n += 8, x <<= 8;
    if (!(x >> 60)) n += 4, x <<= 4;
    if (!(x >> 62)) n += 2, x <<= 2;
    return n + (int)(~x >> 63);
}
static inline int __builtin_clz(unsigned x) { return __builtin_clzll((unsigned long long)x << 32); }
static inline int __builtin_clzl(unsigned long x) { return __builtin_clzll(x) - (64 - 8 * (int)sizeof(long)); }
static inline int __builtin_ffs(int x) { return x ? __builtin_ctz((unsigned)x) + 1 : 0; }
static inline int __builtin_ffsl(long x) { return x ? __builtin_ctzll((unsigned long long)x) + 1 : 0; }
static inline int __builtin_ffsll(long long x) { return x ? __builtin_ctzll((unsigned long long)x) + 1 : 0; }
static inline int __builtin_parity(unsigned x) { return __builtin_popcount(x) & 1; }
static inline int __builtin_parityl(unsigned long x) { return __builtin_popcountll(x) & 1; }
static inline int __builtin_parityll(unsigned long long x) { return __builtin_popcountll(x) & 1; }

static inline unsigned short __builtin_bswap16(unsigned short x) { return (unsigned short)(x >> 8 | x << 8); }
static inline unsigned __builtin_bswap32(unsigned x) { return x >> 24 | x >> 8 & 0xFF00u | x << 8 & 0xFF0000u | x << 24; }
static inline unsigned long long __builtin_bswap64(unsigned long long x) {
    return (unsigned long long)__builtin_bswap32((unsigned)x) << 32 | __builtin_bswap32((unsigned)(x >> 32));
}
static inline void __builtin_trap(void) { abort(); }
static inline void __builtin_abort(void) { abort(); }
static inline void *__builtin_malloc(size_t n) { return malloc(n); }
static inline void __builtin_free(void *p) { free(p); }
static inline void *__builtin_memcpy(void *to, const void *from, size_t n) { return memcpy(to, from, n); }
static inline void *__builtin_memmove(void *to, const void *from, size_t n) { return memmove(to, from, n); }
static inline void *__builtin_memset(void *to, int c, size_t n) { return memset(to, c, n); }
static inline int __builtin_memcmp(const void *a, const void *b, size_t n) { return memcmp(a, b, n); }
static inline size_t __builtin_strlen(const char *s) { return strlen(s); }
static inline int __builtin_strcmp(const char *a, const char *b) { return strcmp(a, b); }
static inline char *__builtin_strcpy(char *to, const char *from) { return strcpy(to, from); }
static inline char *__builtin_strchr(const char *s, int c) { return strchr(s, c); }
static inline int __builtin_abs(int x) { return x < 0 ? -x : x; }
static inline long long __builtin_llabs(long long x) { return x < 0 ? -x : x; }
static inline double __builtin_fabs(double x) {
    unsigned long long bits;
    memcpy(&bits, &x, 8);
    bits &= ~(1ull << 63);
    memcpy(&x, &bits, 8);
    return x;
}
static inline float __builtin_fabsf(float x) { return (float)__builtin_fabs(x); }
static inline double __builtin_copysign(double x, double y) {
    unsigned long long a, b;
    memcpy(&a, &x, 8);
    memcpy(&b, &y, 8);
    a = a & ~(1ull << 63) | b & 1ull << 63;
    memcpy(&x, &a, 8);
    return x;
}
static inline int __builtin_isnan(double x) { return x != x; }
static inline int __builtin_isinf(double x) { return __builtin_fabs(x) > 1.7976931348623157e308; }
static inline int __builtin_isfinite(double x) { return __builtin_fabs(x) <= 1.7976931348623157e308; }
static inline int __builtin_signbit(double x) {
    long long bits;
    memcpy(&bits, &x, 8);
    return bits < 0;
}
static inline void *__builtin_assume_aligned(const void *p, size_t n, ...) { return (void *)p; }
static inline void __builtin_prefetch(const void *p, ...) {
    void __sf_fetch(const void *);
    __sf_fetch(p);
}

#ifdef _WIN32
// the upper half of a product
static inline unsigned long long __umulh(unsigned long long a, unsigned long long b) {
    unsigned long long low = (a & 0xFFFFFFFFu) * (b & 0xFFFFFFFFu);
    unsigned long long one = (a >> 32) * (b & 0xFFFFFFFFu) + (low >> 32), two = (a & 0xFFFFFFFFu) * (b >> 32) + (one & 0xFFFFFFFFu);
    return (a >> 32) * (b >> 32) + (one >> 32) + (two >> 32);
}
static inline long long __mulh(long long a, long long b) {
    return (long long)(__umulh((unsigned long long)a, (unsigned long long)b) - (a < 0 ? (unsigned long long)b : 0) - (b < 0 ? (unsigned long long)a : 0));
}
static inline unsigned long long _umul128(unsigned long long a, unsigned long long b, unsigned long long *high) { *high = __umulh(a, b); return a * b; }
#endif
