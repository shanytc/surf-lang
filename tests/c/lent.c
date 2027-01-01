/* Variables whose address only calls are given (`f(&x)`), which keep it no longer than they run: of every size, written by the
   call each time, now and then or never, given twice, kept after all, and in functions that call themselves. */
#include <stdio.h>
#include <string.h>

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef long long i64;

#define APART __attribute__((noinline))

APART static int read_one(const u8 *p, u32 *to) {
    if (*p < 0x80) {
        *to = *p;
        return 1;
    }
    *to = (u32)(*p & 0x7f) << 7 | p[1];
    return 2;
}

APART static u32 size_of(u32 type) {
    static const u8 small[] = {0, 1, 2, 3, 4, 6, 8, 8, 0, 0, 0, 0};
    return type >= 12 ? (type - 12) / 2 : small[type];
}

/* (the loop of SQLite's OP_Column: `t` is given by address on the rare way only) */
APART static u32 columns(const u8 *head, const u8 *end, u32 *types, i64 *offsets, int most) {
    i64 offset = end - head;
    u32 t;
    int i = 0;
    offsets[0] = offset;
    do {
        if ((types[i] = t = head[0]) < 0x80) {
            head++;
            offset += size_of(t);
        } else {
            head += read_one(head, &t);
            types[i] = t;
            offset += size_of(t);
        }
        offsets[++i] = offset;
    } while (i < most && head < end);
    return t;
}

APART static void halve(u8 *a, u16 *b, u32 *c, i64 *d, double *e, float *f, signed char *g, short *h) {
    *a /= 2; *b /= 2; *c /= 2; *d /= 2; *e /= 2; *f /= 2; *g /= 2; *h /= 2;
}

APART static void of_every_size(int n) {
    u8 a = 250; u16 b = 65000; u32 c = 4000000000u; i64 d = -(1LL << 60); double e = 1e10; float f = 1e10f; signed char g = -120; short h = -32000;
    for (int i = 0; i < n; i++) {
        if (i % 3 == 0) halve(&a, &b, &c, &d, &e, &f, &g, &h);
        a += 200; b += 60000; c += 4000000000u; d += 5; e += 0.5; f += 0.25f; g -= 100; h -= 30000;
        printf("%d %d %u %lld %.17g %.9g %d %d\n", a, b, c, d, e, (double)f, g, h);
    }
}

APART static int seldom(int i, int *to) {
    if (i % 4) return 0;
    *to += i;
    return 1;
}

APART static int now_and_then(int n) {
    int x = 7, times = 0;
    for (int i = 0; i < n; i++) {
        times += seldom(i, &x);
        x ^= i;
    }
    return x * 100 + times;
}

APART static void both(int *a, int *b) { *a += 1; *b *= 2; }

APART static int twice(int n) {
    int x = 1, y = 3;
    for (int i = 0; i < n; i++) {
        both(&x, &x);
        both(&x, &y);
        both(&y, &x);
        y = y % 1000 - x % 7;
    }
    return x % 100000 + y;
}

static int *kept;
APART static void keep(int *p) { kept = p; *p = 5; }
APART static void through(void) { *kept += 10; }

APART static int keeps(int n) {
    int x = 0, sum = 0;
    keep(&x);
    for (int i = 0; i < n; i++) {
        x++;
        through();
        sum += x;
    }
    return sum;
}

APART static int *back(int *p) { *p += 1; return p; }

APART static int given_back(int n) {
    int x = 0;
    for (int i = 0; i < n; i++) {
        int *p = back(&x);
        *p += i;
        x += 2;
    }
    return x;
}

APART static int deep(int n, int *out) {
    int mine = n, sum = 0;
    if (n > 0) {
        sum = deep(n - 1, &mine);
        mine += n;
        sum += deep(n - 2, &mine);
    }
    *out += mine;
    return sum + mine;
}

struct two { int a, b; i64 c; };
APART static void set(struct two *t, int *a) { t->b += *a; t->c += t->b; }

APART static i64 fields(int n) {
    struct two t = {1, 2, 3};
    for (int i = 0; i < n; i++) {
        t.a += i;
        set(&t, &t.a);
        t.b ^= t.a;
    }
    return t.a + t.b * 1000LL + t.c;
}

APART static int next(const char **at) {
    while (**at == ' ') ++*at;
    int n = 0;
    while (**at >= '0' && **at <= '9') n = n * 10 + *(*at)++ - '0';
    return n;
}

APART static int words(const char *text) {
    const char *end = text + strlen(text);
    int sum = 0;
    while (text < end) sum = sum * 3 + next(&text);
    return sum;
}

APART static void leaves(int *x, int n) { if (n > 2) return; *x = n; }

APART static int not_set(int n) {
    int x;
    int sum = 0;
    for (int i = 0; i < n; i++) {
        if (i < 3) leaves(&x, i);
        sum = sum * 2 + x;
    }
    return sum;
}

int main(void) {
    u8 head[] = {1, 2, 0x81, 5, 7, 12, 0x82, 0x10, 30, 4, 9};
    u32 types[16] = {0};
    i64 offsets[17] = {0};
    for (int most = 1; most <= 9; most += 4) {
        u32 last = columns(head, head + sizeof head, types, offsets, most);
        printf("%u:", last);
        for (int i = 0; i <= most; i++) printf(" %u/%lld", types[i], offsets[i]);
        printf("\n");
    }
    of_every_size(7);
    printf("%d %d %d %d\n", now_and_then(50), twice(20), keeps(9), given_back(12));
    int out = 1;
    int sum = deep(9, &out);
    printf("%d %d %lld %d %d\n", sum, out, fields(11), words("12 7  1000 5 88"), not_set(9));
    return 0;
}
