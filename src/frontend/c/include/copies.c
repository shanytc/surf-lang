// `memcpy` and `memcmp` of a number of bytes that isn't known before the program runs, and mostly is small: a name, a number's
// digits, a line. More than 32 is the system's.
typedef unsigned long long size_t;
void *memcpy(void *to, const void *from, size_t n);
int memcmp(const void *a, const void *b, size_t n);

// (two reads and two writes, which may lie over each other, for any number up to 16, and four of each above)
void *__surf_memcpy(void *to, const void *from, size_t n) {
    char *a = to;
    const char *b = from;
    if (n > 16) {
        if (n > 32) return memcpy(to, from, n);
        unsigned long long p = *(unsigned long long *)b, q = *(unsigned long long *)(b + 8);
        unsigned long long r = *(unsigned long long *)(b + n - 16), s = *(unsigned long long *)(b + n - 8);
        *(unsigned long long *)a = p;
        *(unsigned long long *)(a + 8) = q;
        *(unsigned long long *)(a + n - 16) = r;
        *(unsigned long long *)(a + n - 8) = s;
        return to;
    }
    if (n >= 8) {
        unsigned long long p = *(unsigned long long *)b, q = *(unsigned long long *)(b + n - 8);
        *(unsigned long long *)a = p;
        *(unsigned long long *)(a + n - 8) = q;
        return to;
    }
    if (n >= 4) {
        unsigned p = *(unsigned *)b, q = *(unsigned *)(b + n - 4);
        *(unsigned *)a = p;
        *(unsigned *)(a + n - 4) = q;
        return to;
    }
    if (n) {
        char first = b[0], middle = b[n >> 1], last = b[n - 1];
        a[0] = first;
        a[n >> 1] = middle;
        a[n - 1] = last;
    }
    return to;
}

// (8 bytes at a time, the last 8 over those before; fewer put together as one number. Which comes first is told by the first byte
// that differs: of two numbers read from there, the one that's less with its bytes the other way round)
int __surf_memcmp(const void *x, const void *y, size_t n) {
    const unsigned char *a = x, *b = y;
    unsigned long long p, q;
    if (n >= 8) {
        if (n > 32) return memcmp(x, y, n);
        size_t last = n - 8;
        for (size_t i = 0; i < last; i += 8) {
            p = *(const unsigned long long *)(a + i);
            q = *(const unsigned long long *)(b + i);
            if (p != q) return __builtin_bswap64(p) < __builtin_bswap64(q) ? -1 : 1;
        }
        p = *(const unsigned long long *)(a + last);
        q = *(const unsigned long long *)(b + last);
    } else if (n >= 4) {
        p = *(const unsigned *)a | (unsigned long long)*(const unsigned *)(a + n - 4) << 32;
        q = *(const unsigned *)b | (unsigned long long)*(const unsigned *)(b + n - 4) << 32;
    } else if (n) {
        p = a[0] | a[n >> 1] << 8 | a[n - 1] << 16;
        q = b[0] | b[n >> 1] << 8 | b[n - 1] << 16;
    } else {
        return 0;
    }
    if (p == q) return 0;
    return __builtin_bswap64(p) < __builtin_bswap64(q) ? -1 : 1;
}
