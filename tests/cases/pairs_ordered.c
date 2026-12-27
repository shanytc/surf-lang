#include <stdio.h>
#include <stdlib.h>
static unsigned seed = 7;
static int next(int n) { seed = seed * 1664525u + 1013904223u; return (int)(seed >> 8) % n; }
typedef struct { int a, b; } P;
static int before(P x, P y) { return x.a != y.a ? x.a < y.a : x.b < y.b; }
/* the least (or greatest) of `n`, taken out: slowly, by looking at all */
static P taken(P *v, int *n, int most) {
    int at = 0;
    for (int i = 1; i < *n; i++) if (most ? before(v[at], v[i]) : before(v[i], v[at])) at = i;
    P x = v[at];
    v[at] = v[--*n];
    return x;
}
/* Python's heapq, as CPython writes it */
static void down(P *h, int from, int at) {
    P x = h[at];
    while (at > from) { int above = (at - 1) >> 1; if (!before(x, h[above])) break; h[at] = h[above]; at = above; }
    h[at] = x;
}
static void up(P *h, int n, int at) {
    int from = at, c = 2 * at + 1;
    P x = h[at];
    while (c < n) {
        if (c + 1 < n && !before(h[c], h[c + 1])) c++;
        h[at] = h[c]; at = c; c = 2 * at + 1;
    }
    h[at] = x;
    down(h, from, at);
}
static void push(P *h, int *n, P x) { h[(*n)++] = x; down(h, 0, *n - 1); }
static P pop(P *h, int *n) {
    P last = h[--*n];
    if (*n == 0) return last;
    P top = h[0];
    h[0] = last;
    up(h, *n, 0);
    return top;
}
static void heaps(int n, int range) {
    P *least = malloc(n * sizeof(P)), *most = malloc(n * sizeof(P)), *python = malloc(n * sizeof(P)), *numbers = malloc(n * sizeof(P));
    int nl = 0, nm = 0, np = 0, nn = 0;
    unsigned sum = 0;
    for (int i = 0; i < n; i++) {
        P x;
        x.a = next(range) - range / 2;
        x.b = next(range) - range / 2;
        least[nl++] = x;
        most[nm++] = x;
        push(python, &np, x);
        push(numbers, &nn, (P){x.a, 0});
        if (i % 3 == 2) {
            P a = taken(least, &nl, 0), c = taken(most, &nm, 1), e = pop(python, &np);
            sum = sum * 31 + (unsigned)((a.a ^ a.b * 3) + (c.a ^ c.b * 5) + (e.a ^ e.b * 7));
            sum = sum * 31 + (unsigned)pop(numbers, &nn).a;
        }
    }
    for (int i = 0; i < np; i++) sum = sum * 31 + (unsigned)(python[i].a * 3 + python[i].b);
    for (int i = 0; i < nn; i++) sum = sum * 31 + (unsigned)numbers[i].a;
    python[0] = (P){range, -range};
    up(python, np, 0);
    for (int i = nn / 2 - 1; i >= 0; i--) up(numbers, nn, i);
    printf("%d %d %d %d\n", python[0].a, python[0].b, numbers[0].a, python[np - 1].a);
    while (nl) {
        P a = taken(least, &nl, 0), c = taken(most, &nm, 1);
        sum = sum * 31 + (unsigned)((a.a ^ a.b * 3) + (c.a ^ c.b * 5));
    }
    printf("%u\n", sum);
    free(least); free(most); free(python); free(numbers);
}
int main(void) {
    int ints[] = {-2147483647 - 1, -65537, -1, 0, 1, 65535, 2147483647}, less = 0;
    for (int a = 0; a < 7; a++) for (int b = 0; b < 7; b++) for (int c = 0; c < 7; c++) for (int d = 0; d < 7; d++)
        less += before((P){ints[a], ints[b]}, (P){ints[c], ints[d]});
    printf("0 %d\n", less);
    heaps(30, 5);
    heaps(5000, 40);
    heaps(20000, 1000000);
    return 0;
}
