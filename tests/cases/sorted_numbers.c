#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
typedef struct Node { struct Node *left, *right; int64_t key; } Node;
#define ORDER(name, type) static int name(const void *a, const void *b) { type x = *(const type *)a, y = *(const type *)b; return (x > y) - (x < y); }
ORDER(ints, int32_t)
ORDER(u32s, uint32_t)
ORDER(i64s, int64_t)
ORDER(u64s, uint64_t)
static uint64_t x = 88172645463325252u;
static uint64_t next(void) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; return x; }
static Node *put(Node *at, int64_t key) {
    if (!at) { at = calloc(1, sizeof *at); at->key = key; return at; }
    if (key < at->key) at->left = put(at->left, key); else at->right = put(at->right, key);
    return at;
}
static uint64_t take(Node *at) {
    if (!at) return 0;
    uint64_t sum = take(at->left) * 3 + (uint64_t)at->key;
    sum += take(at->right);
    free(at);
    return sum;
}

int main(void) {
    static int32_t a[5000]; static uint32_t b[5000]; static int64_t c[5000]; static uint64_t d[5000];
    int sizes[] = {0, 1, 12, 13, 399, 400, 5000};
    for (int s = 0; s < 7; s++) {
        int n = sizes[s];
        for (int shape = 0; shape < 5; shape++) {
            for (int i = 0; i < n; i++) {
                next();
                uint64_t v = shape == 0 ? x : shape == 1 ? x >> 44 : shape == 2 ? (uint64_t)(n - i) : shape == 3 ? (x >> 62) << 61 : x & 0xFF00FF00FFu;
                a[i] = (int32_t)v; b[i] = (uint32_t)v; c[i] = (int64_t)v; d[i] = v;
            }
            qsort(a, n, 4, ints); qsort(b, n, 4, u32s); qsort(c, n, 8, i64s); qsort(d, n, 8, u64s);
            uint64_t h = 0;
            for (int i = 0; i < n; i++) h = h * 31 + (uint64_t)(int64_t)a[i] + (uint64_t)b[i] * 7 + (uint64_t)c[i] * 11 + d[i] * 13;
            printf("%d %d %llu\n", n, shape, (unsigned long long)h);
        }
    }
    for (int round = 0; round < 3; round++) {
        Node *tree = NULL;
        for (int i = 0; i < 500; i++) tree = put(tree, (int64_t)(next() >> 1));
        printf("%lld\n", (long long)take(tree));
    }
    return 0;
}
