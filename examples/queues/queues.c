/* Queues: values taken out in the order they went in, from both ends, or the least first. C has none of them: here
 * they're a ring (its size a power of two, twice as big each time it's full) and a heap with four below each, written
 * by hand, as Surf's are in its library. The same work as queues.sf, to compare the two in size and speed.
 *
 *   gcc -O2 queues.c -o queues && ./queues
 *   for timing: -DROUNDS=5 (all of it 5 times, printed once)
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define WIDTH 200
#define HEIGHT 120
#define MANY 20000
#define RUN 100
#define PEOPLE 500
#else
#define WIDTH 1200
#define HEIGHT 800
#define MANY 1000000
#define RUN 500
#define PEOPLE 200000
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

static unsigned seed = 2024;

static int next(void) {
    seed = seed * 1664525u + 1013904223u;
    return (int)(seed >> 8);
}

static void *room(size_t bytes) {
    void *p = malloc(bytes);
    if (!p) {
        fprintf(stderr, "error: out of memory\n");
        exit(1);
    }
    return p;
}

/* a queue open at both ends: value number `i` is at `i & mask`, those from `front` up to `back` are in it */
typedef struct {
    int *items;
    unsigned front, back, mask;
} Queue;

static Queue queue(void) {
    Queue q = {room(8 * sizeof(int)), 0, 0, 7};
    return q;
}

static void grow(Queue *q) {
    unsigned size = q->mask + 1, first = q->front & q->mask;
    int *items = room(2 * (size_t)size * sizeof(int));
    memcpy(items, q->items + first, (size - first) * sizeof(int));
    memcpy(items + (size - first), q->items, first * sizeof(int));
    free(q->items);
    q->items = items;
    q->front = 0;
    q->back = size;
    q->mask = 2 * size - 1;
}

static void append(Queue *q, int x) {
    if (q->back - q->front > q->mask) grow(q);
    q->items[q->back++ & q->mask] = x;
}

static void none(void) {
    fprintf(stderr, "error: an empty queue\n");
    exit(1);
}

static int popleft(Queue *q) {
    if (q->back == q->front) none();
    return q->items[q->front++ & q->mask];
}

static int pop(Queue *q) {
    if (q->back == q->front) none();
    return q->items[--q->back & q->mask];
}

static int first(const Queue *q) {
    if (q->back == q->front) none();
    return q->items[q->front & q->mask];
}

static int last(const Queue *q) {
    if (q->back == q->front) none();
    return q->items[(q->back - 1) & q->mask];
}

static int filled(const Queue *q) {
    return q->back != q->front;
}

static long long maze(int show) {
    int *far = room(WIDTH * HEIGHT * sizeof(int));
    for (int i = 0; i < WIDTH * HEIGHT; i++) far[i] = next() % 100 < 30 ? -2 : -1;
    Queue q = queue();
    far[0] = 0;
    append(&q, 0);
    int reached = 0, farthest = 0;
    long long sum = 0;
    while (filled(&q)) {
        int at = popleft(&q);
        int d = far[at];
        reached++;
        sum += d;
        farthest = d;
        int x = at % WIDTH;
        if (x > 0 && far[at - 1] == -1) {
            far[at - 1] = d + 1;
            append(&q, at - 1);
        }
        if (x + 1 < WIDTH && far[at + 1] == -1) {
            far[at + 1] = d + 1;
            append(&q, at + 1);
        }
        if (at >= WIDTH && far[at - WIDTH] == -1) {
            far[at - WIDTH] = d + 1;
            append(&q, at - WIDTH);
        }
        if (at + WIDTH < WIDTH * HEIGHT && far[at + WIDTH] == -1) {
            far[at + WIDTH] = d + 1;
            append(&q, at + WIDTH);
        }
    }
    if (show) printf("Maze: %d places reached, the farthest %d steps away, %lld steps in all\n", reached, farthest, sum);
    free(far);
    free(q.items);
    return sum;
}

static long long runs(int show) {
    int *v = room(MANY * sizeof(int));
    for (int i = 0; i < MANY; i++) v[i] = next() % 1000000;
    Queue most = queue(), least = queue();
    long long sum = 0;
    int widest = 0;
    for (int i = 0; i < MANY; i++) {
        int x = v[i];
        while (filled(&most) && v[last(&most)] <= x) pop(&most);
        append(&most, i);
        if (first(&most) <= i - RUN) popleft(&most);
        while (filled(&least) && v[last(&least)] >= x) pop(&least);
        append(&least, i);
        if (first(&least) <= i - RUN) popleft(&least);
        if (i >= RUN - 1) {
            int apart = v[first(&most)] - v[first(&least)];
            sum += apart;
            if (apart > widest) widest = apart;
        }
    }
    if (show) printf("Runs of %d: the widest spans %d, %lld in all\n", RUN, widest, sum);
    free(v);
    free(most.items);
    free(least.items);
    return sum;
}

static long long circle(int show) {
    Queue q = queue();
    for (int i = 0; i < PEOPLE; i++) append(&q, i);
    long long sum = 0;
    while (q.back - q.front > 1) {
        for (int k = 0; k < 6; k++) append(&q, popleft(&q));
        sum = (sum * 31 + popleft(&q)) & 1073741823;
    }
    if (show) printf("Circle: number %d of %d is left (%lld)\n", first(&q), PEOPLE, sum);
    free(q.items);
    return sum;
}

/* heaps, the least first, four below each: one of costs and places, one of numbers */
typedef struct {
    int cost, at;
} Way;

typedef struct {
    Way *items;
    int count, room;
} Ways;

static int sooner(Way a, Way b) {
    return a.cost != b.cost ? a.cost < b.cost : a.at < b.at;
}

static void put_way(Ways *h, Way x) {
    if (h->count == h->room) {
        h->room = h->room ? 2 * h->room : 8;
        h->items = realloc(h->items, h->room * sizeof(Way));
        if (!h->items) exit(1);
    }
    int i = h->count++;
    while (i > 0) {
        int above = (i - 1) >> 2;
        if (!sooner(x, h->items[above])) break;
        h->items[i] = h->items[above];
        i = above;
    }
    h->items[i] = x;
}

static Way take_way(Ways *h) {
    if (h->count == 0) none();
    Way *a = h->items, top = a[0], x = a[--h->count];
    int n = h->count, i = 0;
    if (n == 0) return top;
    while (4 * i + 1 < n) {
        int c = 4 * i + 1, best = c, end = c + 4 < n ? c + 4 : n;
        for (int k = c + 1; k < end; k++)
            if (sooner(a[k], a[best])) best = k;
        a[i] = a[best];
        i = best;
    }
    while (i > 0) {
        int above = (i - 1) >> 2;
        if (!sooner(x, a[above])) break;
        a[i] = a[above];
        i = above;
    }
    a[i] = x;
    return top;
}

static long long hills(int show) {
    int wide = WIDTH / 2, all = WIDTH * HEIGHT / 4;
    int *cost = room(all * sizeof(int)), *best = room(all * sizeof(int));
    for (int i = 0; i < all; i++) {
        cost[i] = next() % 9 + 1;
        best[i] = 1000000000;
    }
    Ways h = {0};
    best[0] = 0;
    put_way(&h, (Way){0, 0});
    long long sum = 0;
    int taken = 0;
    while (h.count) {
        Way w = take_way(&h);
        int d = w.cost, at = w.at;
        taken++;
        if (d > best[at]) continue;
        sum += d;
        int x = at % wide;
        if (x > 0 && d + cost[at - 1] < best[at - 1]) {
            best[at - 1] = d + cost[at - 1];
            put_way(&h, (Way){best[at - 1], at - 1});
        }
        if (x + 1 < wide && d + cost[at + 1] < best[at + 1]) {
            best[at + 1] = d + cost[at + 1];
            put_way(&h, (Way){best[at + 1], at + 1});
        }
        if (at >= wide && d + cost[at - wide] < best[at - wide]) {
            best[at - wide] = d + cost[at - wide];
            put_way(&h, (Way){best[at - wide], at - wide});
        }
        if (at + wide < all && d + cost[at + wide] < best[at + wide]) {
            best[at + wide] = d + cost[at + wide];
            put_way(&h, (Way){best[at + wide], at + wide});
        }
    }
    if (show) printf("Hills: the far corner costs %d, all of them %lld (%d taken from the heap)\n", best[all - 1], sum, taken);
    free(cost);
    free(best);
    free(h.items);
    return sum;
}

typedef struct {
    int *items;
    int count, room;
} Heap;

static void put(Heap *h, int x) {
    if (h->count == h->room) {
        h->room = h->room ? 2 * h->room : 8;
        h->items = realloc(h->items, h->room * sizeof(int));
        if (!h->items) exit(1);
    }
    int i = h->count++;
    while (i > 0) {
        int above = (i - 1) >> 2;
        if (x >= h->items[above]) break;
        h->items[i] = h->items[above];
        i = above;
    }
    h->items[i] = x;
}

static int take(Heap *h) {
    if (h->count == 0) none();
    int *a = h->items, top = a[0], x = a[--h->count];
    int n = h->count, i = 0;
    if (n == 0) return top;
    while (4 * i + 1 < n) {
        int c = 4 * i + 1, best = c, end = c + 4 < n ? c + 4 : n;
        for (int k = c + 1; k < end; k++)
            if (a[k] < a[best]) best = k;
        a[i] = a[best];
        i = best;
    }
    while (i > 0) {
        int above = (i - 1) >> 2;
        if (x >= a[above]) break;
        a[i] = a[above];
        i = above;
    }
    a[i] = x;
    return top;
}

static long long middles(int show) {
    Heap low = {0}, high = {0};
    long long sum = 0;
    for (int i = 0; i < MANY / 4; i++) {
        int x = next() % 1000000;
        if (low.count && x > -low.items[0])
            put(&high, x);
        else
            put(&low, -x);
        if (low.count > high.count + 1)
            put(&high, -take(&low));
        else if (high.count > low.count)
            put(&low, -take(&high));
        sum += -low.items[0];
    }
    if (show) printf("Middles: the last %d, %lld in all\n", -low.items[0], sum);
    free(low.items);
    free(high.items);
    return sum;
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        seed = 2024;
        long long checksum = 0;
        checksum = (checksum * 31 + maze(show)) & 1073741823;
        checksum = (checksum * 31 + runs(show)) & 1073741823;
        checksum = (checksum * 31 + circle(show)) & 1073741823;
        checksum = (checksum * 31 + hills(show)) & 1073741823;
        checksum = (checksum * 31 + middles(show)) & 1073741823;
        if (show) printf("Checksum: %lld\n", checksum);
    }
    return 0;
}
