#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define MANY 120000

typedef unsigned long long u64;
static u64 x = 88172645463325252ULL;
static u64 next(void) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; return x; }

/* a map from keys to values: a chain for each of 65536 */
typedef struct { long long key, value; int next, used; } Entry;
typedef struct { Entry *entries; int *first; int many, count; } Map;
static Map new_map(void) {
    Map m = { malloc(400000 * sizeof(Entry)), malloc(65536 * sizeof(int)), 0, 0 };
    memset(m.first, 255, 65536 * sizeof(int));
    return m;
}
static int chain(long long k) { return (int)((u64)k * 0x9E3779B97F4A7C15ULL >> 48); }
static Entry *find(Map *m, long long k) {
    int e;
    for (e = m->first[chain(k)]; e >= 0; e = m->entries[e].next)
        if (m->entries[e].key == k) return m->entries[e].used ? &m->entries[e] : 0;
    return 0;
}
static long long *at(Map *m, long long k) {
    Entry *e = find(m, k);
    int c = chain(k);
    if (e) return &e->value;
    e = &m->entries[m->many];
    e->key = k; e->value = 0; e->used = 1; e->next = m->first[c];
    m->first[c] = m->many++;
    m->count++;
    return &e->value;
}
static long long get(Map *m, long long k, long long other) { Entry *e = find(m, k); return e ? e->value : other; }
static void clear(Map *m) { memset(m->first, 255, 65536 * sizeof(int)); m->many = m->count = 0; }
static void done(Map *m) { free(m->entries); free(m->first); }

static int count(int n, u64 many) {
    Map m = new_map();
    int i, most = 0, found = 0, r;
    for (i = 0; i < n; i++) { long long k = (long long)(next() % many * 977); ++*at(&m, k); }
    for (i = 0; i < n; i++) {
        int c = (int)get(&m, (long long)(next() % (many * 2) * 977), 0);
        if (c > most) most = c;
        if (c > 0) found++;
    }
    r = m.count * 7 + found * 3 + most;
    done(&m);
    return r;
}

int main(void) {
    int i, r, emptied = 0, rounds = 0, same = 0, inside = 0, on = 0;
    long long sum = 0, total = 0;
    unsigned state = 12345;
    int c1 = count(MANY, 100000), c2 = count(MANY, 500), c3 = count(300, 100000);
    Map squares = new_map(), m = new_map(), a = new_map(), b = new_map(), s = new_map(), points = new_map();
    printf("%d %d %d\n", c1, c2, c3);
    for (i = 0; i < MANY; i++) {
        *at(&squares, i * 13) = (long long)i * i;
        if (i % 3 == 2) { find(&squares, (i - 1) * 13)->used = 0; squares.count--; }
    }
    for (i = 0; i < MANY; i++) sum += get(&squares, i * 13, -1);
    printf("%d %lld\n", squares.count, sum);
    for (i = 0; i < 3 * MANY; i++) {
        *at(&m, (long long)(next() % 1000003)) = i;
        if (m.count == 90000) { clear(&m); emptied++; }
        if (i == 2 * MANY) { clear(&m); *at(&m, 5) = 6; }
    }
    printf("%d %d\n", m.count, emptied);
    for (;;) {
        int k;
        state = state * 1103515245u + 12345u;
        k = (int)(state >> 8);
        *at(&a, k) = rounds;
        *at(&b, k ^ 0x5555) = rounds + 1;
        rounds++;
        if (rounds == MANY) break;
        if (k % 2 == 0) continue;
        ++*at(&a, k);
    }
    state = 12345;
    for (i = 0; i < MANY; i++) {
        int k;
        state = state * 1103515245u + 12345u;
        k = (int)(state >> 8);
        if (find(&a, k) && *at(&a, k) + 1 >= *at(&b, k ^ 0x5555)) same++;
    }
    printf("%d %d %d\n", a.count, b.count, same);
    for (r = 0; r < 4; r++) {
        *at(&a, r) = r;
        for (i = 0; i < MANY / 4; i++) total += get(&b, (i * 7919 + r) & 0xFFFFFF, 1);
    }
    printf("%lld\n", total);
    for (i = 0; i < MANY; i++) *at(&s, (long long)(next() % 200000) - 100000) = 1;
    for (i = 0; i < MANY; i++) if (find(&s, (long long)(next() % 400000) - 200000)) inside++;
    for (i = 0; i < MANY; i++) { u64 n = next(); *at(&points, (long long)(n % 400) << 32 | (long long)(n / 400 % 500)) = 1; }
    for (i = 0; i < MANY; i++) { u64 n = next(); if (find(&points, (long long)(n % 400) << 32 | (long long)(n / 400 % 1000))) on++; }
    printf("%d %d %d %d\n", s.count, inside, points.count, on);
    done(&squares); done(&m); done(&a); done(&b); done(&s); done(&points);
    return 0;
}
