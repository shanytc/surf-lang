#include <stdio.h>
#include <string.h>
typedef struct { int at[40000]; int front, back; } Q;
static Q q, r;
static int len(Q *q) { return q->back - q->front; }
static void append(Q *q, int x) { q->at[q->back++] = x; }
static void appendleft(Q *q, int x) { q->at[--q->front] = x; }
static int pop(Q *q) { return q->at[--q->back]; }
static int popleft(Q *q) { return q->at[q->front++]; }
static void turn(Q *q, int k) {
    if (len(q) < 2) return;
    if (k > 0) appendleft(q, pop(q)); else append(q, popleft(q));
}
static void filled(Q *q, int n) {
    q->front = q->back = 20000;
    for (int i = 0; i < n; i++) append(q, i * 3 + 1);
}
static void show(int what, Q *q) {
    long long sum = 0;
    for (int i = q->front; i < q->back; i++) sum = sum * 31 % 1000003 + q->at[i];
    printf("%d: %d %lld\n", what, len(q), sum);
}
static void from_elsewhere(int n, int times) {
    filled(&q, n);
    for (int i = 0; i < times; i++) append(&q, (popleft(&q) * 5 + i) & 1023);
    show(0, &q);
}
static void one_each(int n, int times) {
    filled(&q, n);
    for (int i = 0; i < times; i++) append(&q, (popleft(&q) + i) & 1023);
    show(1, &q);
    for (int i = 0; i < times; i++) appendleft(&q, (pop(&q) + i) & 1023);
    show(2, &q);
    for (int i = 0; i < times; i++) append(&q, (pop(&q) ^ i) & 1023);
    show(3, &q);
    for (int i = 0; i < times; i++) appendleft(&q, (popleft(&q) ^ i) & 1023);
    show(4, &q);
}
static void two_for_one(int n, int times) {
    filled(&q, n);
    for (int i = 0; i < times; i++) { int x = popleft(&q); append(&q, x + 1); append(&q, x + i); }
    show(5, &q);
    for (int i = 0; i < times; i++) { int x = pop(&q); appendleft(&q, x - 1); append(&q, x - i); }
    show(6, &q);
}
static void turned(int n, int times) {
    filled(&q, n);
    for (int i = 0; i < times; i++) { turn(&q, 1); append(&q, i); turn(&q, -1); appendleft(&q, i + 7); }
    show(7, &q);
    filled(&r, n);
    for (int i = 0; i < times; i++) { int x = popleft(&r); turn(&r, 1); append(&r, x + i); turn(&r, -1); append(&r, x); }
    show(8, &r);
}
static void some(int n, int times) {
    filled(&q, n);
    for (int i = 0; i < times; i++) {
        if (i % 3 == 0) popleft(&q);
        append(&q, i * 5);
        if (i % 4 == 1) { pop(&q); appendleft(&q, i); } else appendleft(&q, -i);
    }
    show(9, &q);
    while (len(&q) > n) {
        int x = popleft(&q);
        if (x % 2 == 0) { append(&q, x / 2 + 1); pop(&q); }
    }
    show(10, &q);
}
static void neighbours(int n) {
    static int seen[4096];
    q.front = q.back = 0;
    append(&q, 1);
    seen[1] = 1;
    long long sum = 0;
    while (len(&q)) {
        int x = popleft(&q);
        sum += x;
        if (x * 2 < n && !seen[x * 2]) { seen[x * 2] = 1; append(&q, x * 2); }
        if (x * 2 + 1 < n && !seen[x * 2 + 1]) { seen[x * 2 + 1] = 1; append(&q, x * 2 + 1); }
        if (x > 2 && !seen[x - 2]) { seen[x - 2] = 1; append(&q, x - 2); }
    }
    printf("11: %lld\n", sum);
}
static void words(int n, int times) {
    static char w[400][16];
    int front = 0, back = 0;
    for (int i = 0; i < n; i++) sprintf(w[back++], "word %d", i);
    for (int i = 0; i < times; i++) { strcpy(w[back++], w[front++]); if (i % 7 == 0) sprintf(w[back++], "more %d", i); }
    int sum = 0;
    for (int i = front; i < back; i++) sum = (sum * 33 + (int)strlen(w[i])) & 1048575;
    printf("13: %d %d %s %s\n", back - front, sum, w[front], w[back - 1]);
}
int main(void) {
    one_each(8, 40); two_for_one(8, 30); turned(8, 30); some(8, 30); words(8, 30);
    int sizes[] = {1, 7, 8, 9, 16, 64};
    for (int s = 0; s < 6; s++) {
        int n = sizes[s];
        from_elsewhere(n, 100); one_each(n, 200); two_for_one(n, 90); turned(n, 70); some(n, 100); words(n, 50);
    }
    neighbours(4096);
}
