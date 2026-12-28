#include <stdio.h>
#include <string.h>
typedef struct { int at[40000]; int front, back; } Q;
static Q q;
static int len(Q *q) { return q->back - q->front; }
static void append(Q *q, int x) { q->at[q->back++] = x; }
static void appendleft(Q *q, int x) { q->at[--q->front] = x; }
static int pop(Q *q) { return q->at[--q->back]; }
static int popleft(Q *q) { return q->at[q->front++]; }
static void filled(Q *q, int n) {
    q->front = q->back = 20000;
    for (int i = 0; i < n; i++) append(q, i * 3 + 1);
}
static void show(int what, Q *q) {
    long long sum = 0;
    for (int i = q->front; i < q->back; i++) sum = sum * 31 % 1000003 + q->at[i];
    printf("%d: %d %lld\n", what, len(q), sum);
}
static void at_most(int n, int times) {
    filled(&q, 0);
    for (int i = 0; i < times; i++) {
        if (len(&q) >= n) popleft(&q);
        append(&q, i);
        if (i % 5 == 2) { if (len(&q) >= n) pop(&q); appendleft(&q, -i); }
    }
    show(12, &q);
}
static void put(Q *q, int n, int x) { if (len(q) >= n) popleft(q); append(q, x); }
static void putleft(Q *q, int n, int x) { if (len(q) >= n) pop(q); appendleft(q, x); }
static void around(int n, int times) {
    filled(&q, n);
    for (int i = 0; i < times; i++) { int x = popleft(&q); put(&q, n, (x + i) & 1023); put(&q, n, i); }
    show(1, &q);
    for (int i = 0; i < times; i++) { int x = pop(&q); putleft(&q, n, (x + i) & 1023); putleft(&q, n, i); }
    show(2, &q);
}
int main(void) {
    int sizes[] = {1, 7, 8, 9, 16, 64};
    at_most(8, 30); around(8, 30);
    for (int s = 0; s < 6; s++) { at_most(sizes[s], 100); around(sizes[s], 100); }
}
