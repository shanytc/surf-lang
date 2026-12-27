// See queues.sf. C has no queue: a ring written by hand, twice as big each time it's full.
#include "../common.h"
typedef struct { int *items; unsigned front, back, mask; } Queue; // (`mask`: its size, a power of two, less 1)

static Queue queue(void) { return (Queue){malloc(8 * sizeof(int)), 0, 0, 7}; }
static void grow(Queue *q) {
    unsigned size = q->mask + 1;
    int *items = malloc(2 * (size_t)size * sizeof(int));
    unsigned first = q->front & q->mask;
    memcpy(items, q->items + first, (size - first) * sizeof(int));
    memcpy(items + (size - first), q->items, first * sizeof(int));
    free(q->items);
    q->items = items;
    q->front = 0;
    q->back = size;
    q->mask = 2 * size - 1;
}
static inline void append(Queue *q, int v) {
    if (q->back - q->front > q->mask) grow(q);
    q->items[q->back++ & q->mask] = v;
}
static inline int popleft(Queue *q) { return q->items[q->front++ & q->mask]; }
static inline int pop(Queue *q) { return q->items[--q->back & q->mask]; }
static inline int first(Queue *q) { return q->items[q->front & q->mask]; }
static inline int last(Queue *q) { return q->items[(q->back - 1) & q->mask]; }
static inline int empty(Queue *q) { return q->back == q->front; }

static long long flood(int w, int h) {
    int *far = malloc((size_t)w * h * sizeof(int));
    for (int i = 0; i < w * h; i++) far[i] = next() % 100 < 30 ? -2 : -1;
    Queue q = queue();
    far[0] = 0;
    append(&q, 0);
    long long sum = 0;
    while (!empty(&q)) {
        int at = popleft(&q);
        int d = far[at] + 1;
        sum += d;
        int x = at % w;
        if (x > 0 && far[at - 1] == -1) { far[at - 1] = d; append(&q, at - 1); }
        if (x + 1 < w && far[at + 1] == -1) { far[at + 1] = d; append(&q, at + 1); }
        if (at >= w && far[at - w] == -1) { far[at - w] = d; append(&q, at - w); }
        if (at + w < w * h && far[at + w] == -1) { far[at + w] = d; append(&q, at + w); }
    }
    free(far);
    free(q.items);
    return sum;
}

static long long greatest(int n, int k) {
    int *v = malloc((size_t)n * sizeof(int));
    for (int i = 0; i < n; i++) v[i] = (int)(next() >> 40);
    Queue q = queue();
    long long sum = 0;
    for (int i = 0; i < n; i++) {
        while (!empty(&q) && v[last(&q)] <= v[i]) pop(&q);
        append(&q, i);
        if (first(&q) <= i - k) popleft(&q);
        if (i >= k - 1) sum += v[first(&q)];
    }
    free(v);
    free(q.items);
    return sum;
}

static long long around(int n, int times) {
    Queue q = queue();
    for (int i = 0; i < n; i++) append(&q, i);
    long long sum = 0;
    for (int i = 0; i < times; i++) {
        int one = popleft(&q);
        sum += one;
        append(&q, (one + i) & 1048575);
    }
    free(q.items);
    return sum;
}

int main(void) {
#if VARIANT
    printf("%lld\n", around(1000, 30000000));
#else
    printf("%lld\n", flood(3000, 2000));
    printf("%lld\n", greatest(5000000, 1000));
#endif
}
