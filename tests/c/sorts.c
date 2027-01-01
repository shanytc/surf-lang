// qsort by comparisons of every kind: what's in order, and that nothing is lost
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { int id; unsigned char kind; long long when; const char *name; double weight; } Rec;
typedef struct { short a; unsigned short b; signed char c; } Small;
typedef struct { unsigned char b[3]; } Three;
typedef struct { float f; unsigned u; } Pair;

static int by_u64(const void *a, const void *b) { unsigned long long p = *(const unsigned long long *)a, q = *(const unsigned long long *)b; return (p > q) - (p < q); }
static int down_i64(const void *a, const void *b) { long long p = *(const long long *)a, q = *(const long long *)b; if (p < q) return 1; if (p > q) return -1; return 0; }
static int by_difference(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
static int down_difference(const void *a, const void *b) { return *(int *)b - *(int *)a; }
static int by_int(const void *a, const void *b) { int x = *(int *)a, y = *(int *)b; return x < y ? -1 : x > y; }
static int by_kind_when(const void *a, const void *b) { const Rec *x = a, *y = b; if (x->kind != y->kind) return x->kind - y->kind; return x->id < y->id ? 1 : x->id == y->id ? 0 : -1; }
static int by_three(const void *a, const void *b) {
    const Small *x = a, *y = b;
    int d = x->a - y->a;
    if (d) return d;
    if ((d = y->b - x->b) != 0) return d;
    return (x->c > y->c) - (x->c < y->c);
}
static int by_name(const void *a, const void *b) { return strcmp(((const Rec *)a)->name, ((const Rec *)b)->name); }
static int by_weight(const void *a, const void *b) { double x = ((const Rec *)a)->weight, y = ((const Rec *)b)->weight; return (x > y) - (x < y); }
static int by_float(const void *a, const void *b) { const Pair *x = a, *y = b; if (x->f < y->f) return 1; if (x->f > y->f) return -1; if (x->u < y->u) return -1; return x->u > y->u; }
static int by_bytes(const void *a, const void *b) { return memcmp(a, b, sizeof(Three)); }
static int by_short(const void *a, const void *b) { return *(const short *)a - *(const short *)b; }
static int by_char(const void *a, const void *b) { return *(const signed char *)a - *(const signed char *)b; }
static int by_what_it_points_to(const void *a, const void *b) { const Rec *x = *(Rec *const *)a, *y = *(Rec *const *)b; return (x->when > y->when) - (x->when < y->when); }
static int never_same(const void *a, const void *b) { return *(const unsigned *)a < *(const unsigned *)b ? -1 : 1; }
static int asked;
static int counted(const void *a, const void *b) { asked++; return by_int(a, b); }

static unsigned long long seed = 88172645463325252ull;
static unsigned long long next(void) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return seed; }
// what the `i`th of `n` is, of data of this kind: any, few kinds, in order, the other way round, nearly in order, all the same
static long long value(int data, int i, int n) {
    unsigned long long r = next();
    switch (data) {
    case 0: return (long long)r;
    case 1: return (long long)(r % 7) - 3;
    case 2: return i - n / 2;
    case 3: return n / 2 - i;
    case 4: return r % 50 == 0 ? (long long)(r >> 44) - 500000 : i;
    default: return 42;
    }
}
static unsigned long long sum(const unsigned char *p, size_t size, size_t n) {
    unsigned long long all = 0;
    for (size_t i = 0; i < n; i++) {
        unsigned long long h = 14695981039346656037ull;
        for (size_t k = 0; k < size; k++) h = (h ^ p[i * size + k]) * 1099511628211ull;
        all += h;
    }
    return all;
}

static char names[1000][8];
static Rec *recs;
static int wrong, done;
static const int COUNTS[] = {0, 1, 2, 5, 12, 13, 40, 41, 100, 399, 400, 1000, 5000, 70000, 150000};
#define COUNT(a) ((int)(sizeof(a) / sizeof *(a)))

// (`SET` says what `v[i]` is, of `x`; `by` is the comparison)
#define TRY(T, by, SET) \
    for (int data = 0; data < 6; data++) for (int c = 0; c < COUNT(COUNTS); c++) { \
        int n = COUNTS[c]; T *v = calloc(n + 1, sizeof(T)); \
        for (int i = 0; i < n; i++) { long long x = value(data, i, n); SET; } \
        memset(&v[n], 0x5a, sizeof(T)); \
        unsigned long long before = sum((unsigned char *)v, sizeof(T), n + 1); \
        qsort(v, n, sizeof(T), by); \
        int bad = before != sum((unsigned char *)v, sizeof(T), n + 1); \
        for (int i = 1; i < n; i++) bad |= by(&v[i - 1], &v[i]) > 0 && by(&v[i], &v[i - 1]) <= 0; \
        for (size_t k = 0; k < sizeof(T); k++) bad |= ((unsigned char *)&v[n])[k] != 0x5a; \
        if (bad) { wrong++; printf("%s: %d of data %d\n", #by, n, data); } \
        done++; free(v); \
    }
#define REC v[i].id = (int)x; v[i].kind = (unsigned char)(x >> 3); v[i].when = x; v[i].name = names[(unsigned long long)x % 1000]; v[i].weight = (double)x / 7

int main(void) {
    for (int i = 0; i < 1000; i++) sprintf(names[i], "n%d", i * 7919 % 1000);
    recs = calloc(1000, sizeof *recs);
    for (int i = 0; i < 1000; i++) recs[i].when = (long long)next();
    TRY(unsigned long long, by_u64, v[i] = (unsigned long long)x)
    TRY(long long, down_i64, v[i] = x)
    TRY(int, by_difference, v[i] = (int)(x % 1000000000))
    TRY(int, down_difference, v[i] = (int)(x % 1000000000))
    TRY(int, by_int, v[i] = (int)x)
    TRY(Rec, by_kind_when, REC)
    TRY(Small, by_three, (v[i].a = (short)x, v[i].b = (unsigned short)(x >> 2), v[i].c = (signed char)(x >> 1)))
    TRY(Rec, by_name, REC)
    TRY(Rec, by_weight, REC)
    TRY(Pair, by_float, (v[i].f = x % 9 == 0 ? -0.0f : (float)x / 3, v[i].u = (unsigned)(x >> 1)))
    TRY(Three, by_bytes, memcpy(&v[i], &x, 3))
    TRY(short, by_short, v[i] = (short)x)
    TRY(signed char, by_char, v[i] = (signed char)x)
    TRY(Rec *, by_what_it_points_to, v[i] = &recs[(unsigned long long)x % 1000])
    TRY(unsigned, never_same, v[i] = (unsigned)x)
    TRY(int, counted, v[i] = (int)x)
    // (numbers further apart than an int's difference: compared by one that says so)
    int far[6] = {2000000000, -2000000000, 0, 1, -1, 2147483647};
    qsort(far, 6, sizeof *far, by_int);
    for (int i = 0; i < 6; i++) printf("%d ", far[i]);
    Rec few[4] = {{3, 1, 5, "c", 2.5}, {1, 2, 4, "a", -1}, {2, 0, 9, "b", 0}, {0, 3, 1, "d", 1e300}};
    qsort(few, 4, sizeof *few, by_weight);
    for (int i = 0; i < 4; i++) printf("%s", few[i].name);
    printf("\n%d sorted, %d wrong, %s\n", done, wrong, asked > 0 ? "asked" : "never asked");
    return 0;
}
