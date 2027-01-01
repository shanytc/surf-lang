// Functions that are often done before they've called anything, or have put anything on the stack: what's run till then
// saves no registers, and what's run after it finds every value where it was. (One call in each `printf`: C doesn't say which
// of two goes first.)
#include <stdio.h>
#include <string.h>

#define APART __attribute__((noinline))

typedef struct Page { unsigned key; struct Page *next, *newer, *older; char text[16]; } Page;
typedef struct { int count; unsigned size; Page **pages; Page *last; int asked; } Cache;

static int calls;

APART int told(const char *what, int n) { calls++; printf("%s %d\n", what, n); return n + 1; }
APART Page *pinned(Cache *c, Page *p) { c->asked++; p->older = p->newer; p->newer = 0; return p; }
APART Page *made(Cache *c, unsigned key, int how) { told("made", (int)key + how); return c->last; }

// (a loop on the way out, two calls made jumps, and one way that needs all three parameters after a call)
APART Page *fetch(Cache *c, unsigned key, int make) {
    Page *p = c->pages[key & (c->size - 1)];
    while (p && p->key != key) p = p->next;
    if (p) {
        if (p->newer) return pinned(c, p);
        return p;
    }
    if (!make) return 0;
    if (c->count > 2) c->count = told("full", c->count);
    return made(c, key, make + c->count);
}

// (arguments that come on the stack, read before the frame is made and after)
APART long long seven(int a, int b, int c, int d, int e, int f, long long g) {
    if (e == 0) return f - g;
    if (a > b && f) return g * e;
    int t = told("seven", a + e);
    t += told("again", b + f);
    return t + c * 1000ll + d * 100 + e * 10 + f + g;
}

// (floats that are read on both sides)
APART double steps(double x, double y, int n) {
    if (x <= 0) return y;
    if (n == 0) return x * y;
    double most = x > y ? x : y;
    int k = told("steps", n);
    return most * k + x - y / n;
}

// (a big frame, and the value kept over it)
APART int text(const char *s, int n) {
    if (!s) return -1;
    if (!*s) return n;
    char room[9000];
    memset(room, 0, sizeof room);
    for (int i = 0; i < n && s[i]; i++) room[i * 40] = s[i];
    int sum = told(s, n);
    for (int i = 0; i < n; i++) sum += room[i * 40];
    return sum;
}

// (it calls itself)
APART int depth(const Page *p, int most) {
    if (!p) return 0;
    if (most == 0) return -1;
    int a = depth(p->next, most - 1), b = depth(p->older, most - 1);
    return 1 + (a > b ? a : b);
}

// (the way to what needs a frame comes from two sides, and goes back to what's before)
APART int rounds(const int *v, int n, int limit) {
    int sum = 0;
    for (int i = 0; i < n; i++) {
        sum += v[i];
        if (sum > limit) { sum = told("over", sum) / 2; }
        else if (v[i] < 0) return sum;
    }
    return sum;
}

// (more values before than there are registers a call may change)
APART int many(const int *v, int n) {
    int a = v[0], b = v[1], c = v[2], d = v[3], e = v[4], f = v[5], g = v[6], h = v[7], i = v[8], j = v[9];
    if (a * b + c * d + e * f + g * h + i * j == n) return a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9 + j * 10;
    n = told("many", n);
    return a ^ b ^ c ^ d ^ e ^ f ^ g ^ h ^ i ^ j ^ n;
}

// (nothing is given back, and the last call is a jump)
APART void which(int k) {
    if (k == 1) { told("one", k); return; }
    if (k == 2) return;
    if (k > 5) told("more", told("less", k) - 2);
    else told("few", k);
}

// (a value changed on the way, and its first read again after)
APART unsigned hashed(const char *s, unsigned h) {
    unsigned first = h;
    for (; *s; s++) h = h * 31 + (unsigned char)*s;
    if (h & 1) return h ^ first;
    unsigned t = (unsigned)told(s, (int)(h >> 20));
    return t * first + h;
}

typedef int (*By)(int);
APART int twice(int x) { return 2 * x; }
// (called by its address)
APART int by(By f, int x, int y) { if (!f) return x; if (y < 0) return f(x); return f(x) + f(y) + x; }

int main(void) {
    Page a = {5, 0, 0, 0, "a"}, b = {13, &a, &a, &a, "b"}, *pages[8] = {0};
    Cache c = {2, 8, pages, &b, 0};
    pages[5] = &b;
    for (unsigned k = 3; k < 15; k += 2)
        for (int make = 0; make < 2; make++) {
            Page *p = fetch(&c, k, make);
            printf("%u %s %d %d\n", k, p ? p->text : "none", c.count, c.asked);
            c.count++;
        }
    printf("%lld\n", seven(1, 2, 3, 4, 0, 6, 70000000000ll));
    printf("%lld\n", seven(9, 2, 3, 4, 5, 6, 70000000000ll));
    printf("%lld\n", seven(1, 2, 3, 4, 5, 6, 70000000000ll));
    printf("%g\n", steps(-1, 2.5, 3));
    printf("%g\n", steps(2, 2.5, 0));
    printf("%g\n", steps(2, 2.5, 4));
    printf("%g\n", steps(3.5, 2.5, 7));
    printf("%d\n", text(0, 4));
    printf("%d\n", text("", 5));
    printf("%d\n", text("hello", 5));
    printf("%d\n", text("ab", 9));
    Page x = {1, &a, 0, &b, ""};
    printf("%d\n", depth(&x, 9));
    printf("%d\n", depth(&x, 2));
    printf("%d\n", depth(0, 1));
    int v[] = {4, 9, -2, 30, 50, 1, -7, 8, 3, 6};
    printf("%d\n", rounds(v, 10, 1000));
    printf("%d\n", rounds(v, 10, 12));
    printf("%d\n", rounds(v, 2, 3));
    int s = 4 * 9 - 2 * 30 + 50 - 7 * 8 + 3 * 6;
    printf("%d\n", many(v, s));
    printf("%d\n", many(v, s + 1));
    for (int k = 0; k < 8; k++) which(k);
    printf("%u\n", hashed("a", 7));
    printf("%u\n", hashed("ab", 7));
    printf("%u\n", hashed("hello there", 9));
    printf("%d\n", by(0, 3, 4));
    printf("%d\n", by(twice, 3, -4));
    printf("%d\n", by(twice, 3, 4));
    printf("%d\n", calls);
    return 0;
}
