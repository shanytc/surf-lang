// Functions of C's library that Windows' own hasn't, or does in its own way, and those that give a struct: read after a
// program that includes their header, for those it names and doesn't write itself.
#ifdef __SURF_MATH_H
// (to the nearest whole number, a half away from 0)
double round(double x) {
    double whole = trunc(x);
    return fabs(x - whole) >= 0.5 ? whole + (x < 0 ? -1.0 : 1.0) : whole;
}
float roundf(float x) { return (float)round(x); }
long double roundl(long double x) { return round(x); }
#ifdef _WIN32
long lround(double x) { return (long)round(x); }
long long llround(double x) { return (long long)round(x); }
long lrint(double x) { return (long)rint(x); }
long long llrint(double x) { return (long long)rint(x); }
double nearbyint(double x) { return rint(x); }
float nearbyintf(float x) { return (float)rint(x); }
long double nearbyintl(long double x) { return rint(x); }
double copysign(double x, double y) {
    void *memcpy(void *, const void *, unsigned long long);
    unsigned long long a, b;
    memcpy(&a, &x, 8);
    memcpy(&b, &y, 8);
    a = a & 0x7FFFFFFFFFFFFFFFull | b & 0x8000000000000000ull;
    memcpy(&x, &a, 8);
    return x;
}
float copysignf(float x, float y) { return (float)copysign(x, y); }
long double copysignl(long double x, long double y) { return copysign(x, y); }
double fmin(double x, double y) { return x < y || y != y ? x : y; }
float fminf(float x, float y) { return x < y || y != y ? x : y; }
long double fminl(long double x, long double y) { return x < y || y != y ? x : y; }
double fmax(double x, double y) { return x > y || y != y ? x : y; }
float fmaxf(float x, float y) { return x > y || y != y ? x : y; }
long double fmaxl(long double x, long double y) { return x > y || y != y ? x : y; }
double fdim(double x, double y) { return x <= y ? 0 : x - y; }
double scalbn(double x, int power) { return ldexp(x, power); }
double remainder(double x, double y) {
    if (y == 0 || x - x != 0 || y != y) return x * y / (x * y);
    double a = fabs(x), b = fabs(y);
    if (b <= 0x1p1022) a = fmod(a, b + b);
    if (b < 0x1p-1021) {
        if (a + a > b) {
            a -= b;
            if (a + a >= b) a -= b;
        }
    } else if (a > 0.5 * b) {
        a -= b;
        if (a >= 0.5 * b) a -= b;
    }
    return copysign(1, x) < 0 ? -a : a;
}
#endif
#endif

#ifdef __SURF_STDLIB_H
div_t div(int a, int b) { return (div_t){a / b, a % b}; }
ldiv_t ldiv(long a, long b) { return (ldiv_t){a / b, a % b}; }
lldiv_t lldiv(long long a, long long b) { return (lldiv_t){a / b, a % b}; }
#ifdef _WIN32
// The digits at `text` in base `base` (0: as they're written), after spaces and a sign: the number, or `most` (`least` below 0)
// if it's beyond that.
static unsigned long long __surf_whole(const char *text, char **end, int base, unsigned long long most, unsigned long long least) {
    int *_errno(void);
    const char *p = text;
    while (*p == ' ' || *p >= 9 && *p <= 13) p++;
    int minus = *p == '-', any = 0, over = 0;
    if (minus || *p == '+') p++;
    if ((base == 0 || base == 16) && *p == '0' && (p[1] | 32) == 'x') {
        int c = p[2] | 32;
        if (p[2] >= '0' && p[2] <= '9' || c >= 'a' && c <= 'f') p += 2, base = 16;
    }
    if (base == 0) base = *p == '0' ? 8 : 10;
    unsigned long long limit = minus ? least : most, n = 0;
    for (;; p++) {
        int c = *p | 32, d = *p >= '0' && *p <= '9' ? *p - '0' : c >= 'a' && c <= 'z' ? c - 'a' + 10 : 99;
        if (d >= base) break;
        any = 1;
        if ((unsigned)d > limit || n > (limit - (unsigned)d) / (unsigned)base) over = 1;
        else n = n * (unsigned)base + (unsigned)d;
    }
    if (end) *end = (char *)(any ? p : text);
    if (over) {
        *_errno() = 34;
        return minus && least != most ? 0 - least : limit;
    }
    return minus ? 0 - n : n;
}
long long strtoll(const char *text, char **end, int base) { return (long long)__surf_whole(text, end, base, 0x7FFFFFFFFFFFFFFFull, 0x8000000000000000ull); }
unsigned long long strtoull(const char *text, char **end, int base) { return __surf_whole(text, end, base, ~0ull, ~0ull); }
unsigned long strtoul(const char *text, char **end, int base) { return (unsigned long)__surf_whole(text, end, base, 0xFFFFFFFFu, 0xFFFFFFFFu); }
long long atoll(const char *text) { return strtoll(text, 0, 10); }
#endif
#endif

#if defined(__SURF_STRING_H) && defined(_WIN32)
char *strndup(const char *text, size_t most) {
    void *malloc(size_t);
    size_t n = 0;
    while (n < most && text[n]) n++;
    char *to = malloc(n + 1);
    if (!to) return 0;
    memcpy(to, text, n);
    to[n] = 0;
    return to;
}
#endif

#if defined(__SURF_MALLOC_H) && defined(_WIN32)
// (`msvcrt.dll` has none)
void *_recalloc(void *p, size_t count, size_t size) {
    void *memset(void *, int, size_t);
    size_t n = count * size, had = p ? _msize(p) : 0;
    if (count && n / count != size) return 0;
    char *to = realloc(p, n);
    if (to && n > had) memset(to + had, 0, n - had);
    return to;
}
#endif

#if defined(__SURF_STDIO_H) && defined(_WIN32)
long long _ftelli64(FILE *f) {
    fpos_t at;
    return fgetpos(f, &at) ? -1 : at;
}
int _getc_nolock(FILE *f) { return getc(f); }
// (`msvcrt.dll`'s makes it in the disk's first folder, where few may write)
FILE *tmpfile(void) {
    char *_tempnam(const char *, const char *);
    void free(void *);
    char *name = _tempnam(0, "t");
    if (!name) return 0;
    FILE *f = fopen(name, "w+bTD");
    free(name);
    return f;
}
#endif

#if defined(__SURF_TIME_H) && defined(_WIN32)
#ifndef __SURF_WINDOWS_H
int QueryPerformanceCounter(void *);
int QueryPerformanceFrequency(void *);
void GetSystemTimePreciseAsFileTime(void *);
void Sleep(unsigned long);
#endif
int clock_gettime(int clock, struct timespec *to) {
    if (clock == CLOCK_REALTIME) {
        unsigned long long now;
        GetSystemTimePreciseAsFileTime((void *)&now);
        now -= 116444736000000000ull;
        to->tv_sec = (time_t)(now / 10000000);
        to->tv_nsec = (long)(now % 10000000 * 100);
        return 0;
    }
    long long now, second;
    QueryPerformanceCounter((void *)&now);
    QueryPerformanceFrequency((void *)&second);
    to->tv_sec = now / second;
    to->tv_nsec = (long)(now % second * 1000000000 / second);
    return 0;
}
int nanosleep(const struct timespec *time, struct timespec *left) {
    Sleep((unsigned long)(time->tv_sec * 1000 + (time->tv_nsec + 999999) / 1000000));
    if (left) left->tv_sec = 0, left->tv_nsec = 0;
    return 0;
}
#endif
