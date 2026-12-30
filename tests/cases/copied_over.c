#include <stdio.h>
typedef struct { int at[100]; int last; } Block;
typedef struct { long long a, b; double x, y; } Small;
static int both(Block *p, Block *q, int i) { int a = p->at[i]; *p = *q; int b = p->at[i]; return a * 1000 + b; }
static int before(Block *p, Block *q, int i, int k) { int a = p->at[i]; *p = *q; return k + a; }
static int compared(Block *p, Block *q, int i, int k) { int a = p->at[i]; *p = *q; return a == k; }
static int last(Block *p, Block *q) { int a = p->last; *p = *q; return a * 10 + p->last; }
static long long small(Small *p, Small *q) { long long a = p->a; double x = p->x; *p = *q; double s = p->x + x; return a * 1000 + p->a + (long long)s; }
static int cleared(int i, int k) {
    int s = 0;
    for (int r = 0; r < 3; r++) { int t[300] = {0}; s = s * 10 + t[i]; t[i] = k + r; int u = t[i]; s = s * 10 + t[i] + u; }
    return s;
}
static int rounds(Block *p, Block *q, int i) {
    unsigned s = 0;
    for (int r = 0; r < 5; r++) {
        s = s * 3 + p->at[i]; *p = *q; s = s * 3 + p->at[i]; p->at[i] = r; q->at[i] = r * 7; *q = *p; s = s * 3 + q->at[i]; q->at[i] = q->at[i] + 40;
    }
    return (int)s;
}
int main(void) {
    static Block x, y;
    for (int i = 0; i < 100; i++) { x.at[i] = i; y.at[i] = i + 500; }
    x.last = 1; y.last = 2;
    printf("%d\n", both(&x, &y, 7));
    for (int i = 0; i < 100; i++) x.at[i] = i;
    printf("%d\n", before(&x, &y, 9, 10000));
    for (int i = 0; i < 100; i++) x.at[i] = i;
    int one = compared(&x, &y, 9, 9), two = compared(&x, &y, 9, 9);
    printf("%d %d\n", one, two);
    x.last = 1;
    printf("%d\n", last(&x, &y));
    printf("%d %d\n", cleared(5, 3), cleared(299, 1));
    for (int i = 0; i < 100; i++) x.at[i] = i;
    printf("%d\n", rounds(&x, &y, 31));
    Small v = {3, 4, 1.5, 2.5}, w = {30, 40, 10.5, 20.5};
    printf("%lld\n", small(&v, &w));
    printf("%lld %lld %g %g\n", v.a, v.b, v.x, v.y);
    return 0;
}
