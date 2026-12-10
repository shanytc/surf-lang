/* Loops whose bodies call small functions (see vector_calls.sf) */
#include <stdio.h>


int moves = 0;
int seen = 0;
int *watch;

void put(int *a, int i, int value) {
    a[i] = value;
    moves += 1;
}

void put_seen(int *a, int i, int value) {
    a[i] = value;
    seen += 1;
}

void twice(int *a, int i, int value) {
    a[i] = value;
    a[i] = a[i] + value;
}

void copy_back(int *a, int *from, int lo, int hi) {
    for (int k = lo; k < hi; k++) put(a, k, from[k]);
}

int sum(int *a, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 31 + a[i];
    return s;
}

typedef struct Heap {
    int *a;
    int n;
} Heap;

void sift(Heap *h, int start, int end) {
    int root = start;
    while (2 * root + 1 < end) {
        int child = 2 * root + 1;
        if (child + 1 < end && h->a[child] < h->a[child + 1]) child++;
        if (h->a[root] >= h->a[child]) break;
        int t = h->a[root];
        h->a[root] = h->a[child];
        h->a[child] = t;
        moves += 1;
        root = child;
    }
}

void heap_sort(Heap *h) {
    for (int s = h->n / 2 - 1; s >= 0; s--) sift(h, s, h->n);
    for (int e = h->n - 1; e > 0; e--) {
        int t = h->a[0];
        h->a[0] = h->a[e];
        h->a[e] = t;
        sift(h, 0, e);
    }
}

Heap *kept;

void grow(void) {
    kept->n = kept->n + 1;
}

int counted(Heap *h) {
    int total = 0;
    for (int i = 0; i < h->n; i++) {
        total += h->a[i];
        if (i == 2) grow();
    }
    return total;
}

int main(void) {
    int a[40];
    int b[40];
    for (int i = 0; i < 40; i++) {
        a[i] = 0;
        b[i] = (i * 37 + 11) % 101;
    }
    int lens[8] = {0, 1, 3, 4, 5, 8, 17, 40};
    for (int t = 0; t < 8; t++) {
        for (int i = 0; i < 40; i++) a[i] = -1;
        copy_back(a, b, 40 - lens[t], 40);
        copy_back(a, b, 1, 1 + lens[t] / 2);
        printf("%d %d %d\n", lens[t], moves, sum(a, 40));
    }
    // (overlapping: each element from the one after it, then the one before)
    for (int k = 0; k < 39; k++) put(b, k, b[k + 1]);
    printf("%d %d\n", moves, sum(b, 40));
    for (int k = 39; k > 0; k--) put(b, k, b[k - 1]);
    for (int k = 1; k < 38; k++) put(&b[1], k, b[k]);
    printf("%d %d\n", moves, sum(b, 40));
    // (a global whose address is taken: the stores may be to it)
    watch = &seen;
    for (int k = 0; k < 20; k++) put_seen(a, k, b[k] + seen);
    printf("%d %d\n", seen, sum(a, 40));
    for (int k = 0; k < 30; k++) twice(a, k, b[k]);
    printf("%d %d\n", *watch, sum(a, 40));
    // (a struct's fields through `self`)
    int c[25];
    for (int i = 0; i < 25; i++) c[i] = (i * 53 + 7) % 29;
    Heap h = {c, 25};
    heap_sort(&h);
    printf("%d %d %d %d\n", moves, c[0], c[24], sum(c, 25));
    // (and one whose address goes elsewhere: a call changes its length)
    Heap g = {c, 5};
    kept = &g;
    int total = counted(&g);
    printf("%d %d\n", total, g.n);
    return 0;
}
