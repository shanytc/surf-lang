#include <stdio.h>
typedef struct { int v[1000]; int n; } L;
static int total(L *xs, int n) { int s = 0; for (int i = 0; i < n; i++) s += xs->v[i]; return s; }
static void add(L *xs, int by) { for (int i = 0; i < xs->n; i++) xs->v[i] += by; }
static void push(L *xs, int x) { xs->v[xs->n++] = x; }
static void into(L *c, L *a, L *b, int n) { for (int i = 0; i < n; i++) c->v[i] = a->v[i] * 3 + b->v[i]; }
static void grows(void) {
    static L xs; int seen = 0;
    for (int r = 0; r < 200; r++) {
        push(&xs, r * 7 % 31);
        if (r % 3 == 0) push(&xs, r);
        add(&xs, r % 5);
        seen = (seen * 31 + total(&xs, xs.n)) % 1000003;
    }
    printf("%d %d\n", seen, xs.n);
}
static void shrinks(void) {
    static L xs, ys; int seen = 0;
    for (int i = 0; i < 300; i++) { push(&xs, i * i % 97); push(&ys, i); }
    while (xs.n > 3) {
        seen = (seen * 31 + total(&xs, xs.n)) % 1000003;
        int at = xs.n - 1, last = xs.v[--xs.n];
        ys.v[at] = last;
        if (xs.n % 4 == 1) push(&ys, xs.v[0]);
        into(&xs, &xs, &ys, xs.n);
        for (int i = 0; i < xs.n; i++) xs.v[i] %= 1009;
    }
    printf("%d %d %d\n", seen, xs.n, total(&ys, ys.n));
}
static void renamed(void) {
    static L xs, zs; int seen = 0;
    for (int i = 0; i < 50; i++) { push(&xs, i); push(&zs, 100 - i); }
    for (int r = 0; r < 100; r++) {
        push(&xs, r);
        L *either = r % 2 == 0 ? &xs : &zs;
        push(either, r % 9);
        add(either, 1);
        seen = (seen * 31 + total(&xs, xs.n) + total(&zs, zs.n) * 3) % 1000003;
    }
    printf("%d %d %d %d\n", seen, xs.n, xs.n, zs.n);
}
static void others(void) {
    static L one, two; L *xs = &one, *ys = &two; int seen = 0;
    for (int i = 0; i < 64; i++) { push(xs, i); push(ys, i * 5 % 13); }
    for (int r = 0; r < 60; r++) {
        L zs; zs.n = 0;
        for (int i = 0; i < r + 20; i++) push(&zs, i ^ r);
        into(&zs, xs, ys, r + 4);
        L *t = xs; xs = ys; ys = t;
        seen = (seen * 31 + total(&zs, zs.n) + total(xs, 64)) % 1000003;
        if (r % 7 == 0) push(xs, r);
    }
    printf("%d %d %d\n", seen, xs->n, ys->n);
}
static void reals(void) {
    float a[1000], b[1000]; int n = 0; double s = 0;
    for (int r = 0; r < 150; r++) {
        a[n] = (float)(r * 37 % 101) * 0.25f; b[n] = (float)(r % 11) - 4.5f; n++;
        float t = 0; for (int i = 0; i < n; i++) t += a[i] * b[i];
        s = s * 0.5 + (double)t;
        if (r % 10 == 9) n--;
        if (r % 40 == 39) n = 0;
    }
    printf("%.17g %d %d\n", s, n, n);
}
int main(void) { grows(); shrinks(); renamed(); others(); reals(); return 0; }
