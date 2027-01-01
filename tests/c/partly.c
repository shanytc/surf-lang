// What's in memory is known on one way to a place and not on the other: read there, and never where it may be something else by then.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct Node { struct Node *next; int n; short s; unsigned char b; signed char c; long long wide; } Node;
static Node *list, *spare;
static int made, count, limit = 3;
static long long total;

static __attribute__((noinline)) Node *more(int n) {
    Node *p = calloc(1, sizeof(Node));
    p->n = n;
    p->next = spare;
    spare = 0;
    made++;
    limit = limit * 2 + n % 3;
    return p;
}
static __attribute__((noinline)) void change(Node *p) { p->n += 5; p->s -= 3; p->b += 200; p->c -= 100; p->wide ^= 0x123456789abcll; }

// (a list whose head is read again right after it was written)
static Node *take(int n) { Node *p = list; if (p) list = p->next; else p = more(n); p->n += n; return p; }
static void give(Node *p) { p->next = list; list = p; }
static int three(int n) { Node *a = take(n), *b = take(n + 1), *c = take(n + 2); int r = a->n * 3 + b->n * 5 + c->n * 7; give(b); give(a); if (n % 4) give(c); else { c->next = spare; spare = c; } return r; }

// (the fields of every size, changed on one way only)
static long long fields(Node *p, int how) {
    long long r = p->n + p->s + p->b + p->c + p->wide;
    if (how & 1) change(p);
    r = r * 3 + p->n - p->s + p->b - p->c + p->wide;
    if (how & 2) { p->n = how; p->s = (short)(how * 1000); } else if (how & 4) p->b = (unsigned char)how;
    r = r * 3 + p->n + p->s * 2 + p->b * 3 + p->c * 4;
    if (how & 8) { change(p); p->wide++; } else p->wide = r & 0xffff;
    return r * 3 + p->wide + p->n + (unsigned char)p->c;
}

// (two pointers that may be the same)
static int either(int *a, int *b, int how) {
    int x = *a;
    if (how > 2) { *b = x + how; count++; }
    int y = *a + *b;
    if (how > 4) *a = y;
    return x + y * 3 + *a * 5 + *b * 7;
}
// (and what one points at is a field or the whole of a variable)
static int globals(int how) {
    int r = limit + count;
    if (how % 3 == 0) more(how);
    r = r * 5 + limit;
    if (how % 5 == 0) limit = how; else if (how % 5 == 1) total += limit;
    return r * 5 + limit + made;
}
// (read after a test only: a null pointer on the way that doesn't read it)
static int maybe(Node *p, int how) {
    int r = 0;
    if (p) r = p->n; else r = how;
    if (how & 1) r++;
    if (p) r = r * 2 + p->n + p->s;
    return r;
}
// (a loop where each round begins with what the one before left)
static long long rounds(Node *p, int n) {
    long long r = 0;
    for (int i = 0; i < n; i++) {
        if (i % 7 == 3) change(p);
        else p->n += i;
        r += p->n;
        if (i % 11 == 5) { p->wide = r; continue; }
        r ^= p->wide + p->n;
    }
    return r;
}
// (bytes of a wider number, and a part of one)
static int parts(unsigned *w, int how) {
    unsigned x = *w;
    if (how & 1) ((unsigned char *)w)[1] = (unsigned char)how;
    unsigned y = *w;
    if (how & 2) { ((unsigned char *)w)[2] = (unsigned char)(how * 99); ((unsigned char *)w)[3] = (unsigned char)how; }
    return (int)(x * 3 + y * 5 + *w * 7 + *(unsigned char *)w + *(signed char *)w);
}

int main(void) {
    long long sum = 0;
    for (int i = 0; i < 300; i++) sum = sum * 31 + three(i);
    printf("%lld %d %d\n", sum, made, limit);
    Node node = {0, 7, -300, 250, -5, 1ll << 40};
    for (int i = 0; i < 64; i++) sum = sum * 31 + fields(&node, i);
    printf("%lld %d %d %d %d %lld\n", sum, node.n, node.s, node.b, node.c, node.wide);
    int a = 3, b = 4;
    for (int i = 0; i < 8; i++) sum = sum * 31 + either(&a, &b, i) * 2 + either(&a, &a, i) + either(&b, &limit, i);
    printf("%lld %d %d %d %d\n", sum, a, b, limit, count);
    for (int i = 0; i < 40; i++) sum = sum * 31 + globals(i);
    printf("%lld %d %d %lld\n", sum, limit, made, total);
    for (int i = 0; i < 8; i++) sum = sum * 31 + maybe(i & 2 ? &node : 0, i);
    printf("%lld\n", sum);
    sum += rounds(&node, 100);
    unsigned w = 0x12345678;
    for (int i = 0; i < 16; i++) sum = sum * 31 + parts(&w, i * 7);
    printf("%lld %u\n", sum, w);
    return 0;
}
