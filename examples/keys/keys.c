/* Keys: maps and sets whose keys are pairs and triples of numbers, in C, as a C programmer writes
 * them without a library: each pair packed into one 64-bit number (a triple too, its numbers
 * being small), kept in a hash table as Surf keeps its keys: an array of the keys (and their
 * values) in the order they were added, and an index of slots that points into it, found by the
 * key's hash and the slots after it (open addressing, linear probing), doubled when two thirds
 * full. The same work as keys.sf, whose
 * keys are Surf's tuples (Python's), to compare the two in size and speed: Conway's game of
 * life on a board without edges (the live cells a set of points, their neighbours counted in a
 * map), a maze searched breadth first (each open cell's distance in a map), the edit distance of
 * two made-up sequences worked out by a function that remembers what it has worked out (in a map
 * keyed by the two places), the states three jugs of water can be brought to (a set of
 * triples), and right triangles with whole sides (a map of squares).
 *
 *   run it:            gcc -o keys keys.c && ./keys
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what keys.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define BOX 20
#define GENERATIONS 30
#define SIDE 60
#define LETTERS 60
#define JUGS 1
#define ROOTS 60
#else
#define BOX 64
#define GENERATIONS 150
#define SIDE 320
#define LETTERS 420
#define JUGS 4
#define ROOTS 1500
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

static uint32_t seed;
static long long checksum;

static uint32_t next(void) {
    seed = seed * 1664525u + 1013904223u;
    return seed >> 8;
}

/* ---------------------------------------------------------------- a map of 64-bit keys */

/* the keys in the order they were added (`count` of them), each with its value, and the slots
 * of an index: -1 where empty, else the place of a key */
typedef struct {
    uint64_t *keys;
    int *values;
    int count, room;
    int32_t *slots;
    uint32_t mask;
} table;

static uint32_t key_hash(uint64_t k) {
    k *= 0x9E3779B97F4A7C15ull;
    return (uint32_t)(k >> 32);
}

static void table_make(table *t) {
    t->count = 0;
    t->room = 8;
    t->keys = malloc(t->room * sizeof(uint64_t));
    t->values = malloc(t->room * sizeof(int));
    t->mask = 15;
    t->slots = malloc(16 * sizeof(int32_t));
    memset(t->slots, 0xff, 16 * sizeof(int32_t));
}

static void table_free(table *t) {
    free(t->keys);
    free(t->values);
    free(t->slots);
}

/* the index made again with `size` slots */
static void table_index(table *t, uint32_t size) {
    free(t->slots);
    t->slots = malloc(size * sizeof(int32_t));
    memset(t->slots, 0xff, size * sizeof(int32_t));
    t->mask = size - 1;
    for (int e = 0; e < t->count; e++) {
        uint32_t at = key_hash(t->keys[e]) & t->mask;
        while (t->slots[at] != -1) at = (at + 1) & t->mask;
        t->slots[at] = e;
    }
}

/* where key `k` is among the keys, or -1 */
static int table_find(const table *t, uint64_t k) {
    uint32_t at = key_hash(k) & t->mask;
    for (;;) {
        int32_t e = t->slots[at];
        if (e == -1) return -1;
        if (t->keys[e] == k) return e;
        at = (at + 1) & t->mask;
    }
}

/* where key `k`'s value is, the key added (with `value`) if it isn't there */
static int *table_at(table *t, uint64_t k, int value) {
    uint32_t at = key_hash(k) & t->mask;
    for (;;) {
        int32_t e = t->slots[at];
        if (e == -1) break;
        if (t->keys[e] == k) return &t->values[e];
        at = (at + 1) & t->mask;
    }
    if (t->count == t->room) {
        t->room *= 2;
        t->keys = realloc(t->keys, t->room * sizeof(uint64_t));
        t->values = realloc(t->values, t->room * sizeof(int));
    }
    int e = t->count++;
    t->keys[e] = k;
    t->values[e] = value;
    t->slots[at] = e;
    if ((uint32_t)t->count * 3 >= (t->mask + 1) * 2) table_index(t, (t->mask + 1) * 2);
    return &t->values[e];
}

static int table_has(const table *t, uint64_t k) {
    return table_find(t, k) >= 0;
}

/* a pair of ints as one number, and back */
static uint64_t pair(int x, int y) {
    return ((uint64_t)(uint32_t)x << 32) | (uint32_t)y;
}

static int first(uint64_t k) {
    return (int)(int32_t)(uint32_t)(k >> 32);
}

static int second(uint64_t k) {
    return (int)(int32_t)(uint32_t)k;
}

/* ---------------------------------------------------------------- the work */

/* the game of life: cells alive by chance in a BOX by BOX square, then GENERATIONS steps, each
 * cell's live neighbours counted in a map, a cell alive after with 3 of them (or 2, if it was) */
static void life(int show) {
    table live;
    table_make(&live);
    for (int x = 0; x < BOX; x++)
        for (int y = 0; y < BOX; y++)
            if (next() % 3 == 0) table_at(&live, pair(x, y), 1);
    for (int g = 0; g < GENERATIONS; g++) {
        table counts;
        table_make(&counts);
        for (int i = 0; i < live.count; i++) {
            int x = first(live.keys[i]), y = second(live.keys[i]);
            for (int dx = -1; dx <= 1; dx++)
                for (int dy = -1; dy <= 1; dy++)
                    if (dx != 0 || dy != 0) (*table_at(&counts, pair(x + dx, y + dy), 0))++;
        }
        table after;
        table_make(&after);
        for (int i = 0; i < counts.count; i++) {
            int n = counts.values[i];
            if (n == 3 || (n == 2 && table_has(&live, counts.keys[i]))) table_at(&after, counts.keys[i], 1);
        }
        table_free(&counts);
        table_free(&live);
        live = after;
    }
    long long sum = 0;
    for (int i = 0; i < live.count; i++) sum += first(live.keys[i]) * 7 + second(live.keys[i]) * 13;
    checksum += live.count + sum;
    if (show) printf("Life: %d cells alive after %d generations, their places adding up to %lld\n", live.count, GENERATIONS, sum);
    table_free(&live);
}

/* a SIDE by SIDE maze, a cell a wall by chance (three in ten, none by the corner), searched
 * breadth first from the corner: each open cell reached a distance in a map, the cells to go on
 * from in an array */
static void maze(int show) {
    table walls, dist;
    table_make(&walls);
    table_make(&dist);
    for (int x = 0; x < SIDE; x++)
        for (int y = 0; y < SIDE; y++)
            if (next() % 10 < 3 && x + y > 2) table_at(&walls, pair(x, y), 1);
    uint64_t *todo = malloc(SIDE * SIDE * sizeof(uint64_t));
    int count = 0, at = 0, far = 0;
    long long total = 0;
    table_at(&dist, pair(0, 0), 0);
    todo[count++] = pair(0, 0);
    static const int moves[4][2] = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};
    while (at < count) {
        uint64_t cell = todo[at++];
        int x = first(cell), y = second(cell);
        int d = *table_at(&dist, cell, 0);
        total += d;
        if (d > far) far = d;
        for (int m = 0; m < 4; m++) {
            int sx = x + moves[m][0], sy = y + moves[m][1];
            uint64_t step = pair(sx, sy);
            if (0 <= sx && sx < SIDE && 0 <= sy && sy < SIDE && !table_has(&walls, step) && !table_has(&dist, step)) {
                table_at(&dist, step, d + 1);
                todo[count++] = step;
            }
        }
    }
    checksum += dist.count + total + far;
    if (show) printf("Maze: %d of %d cells reached from the corner, the farthest %d steps away, the distances adding up to %lld\n", dist.count, SIDE * SIDE, far, total);
    free(todo);
    table_free(&walls);
    table_free(&dist);
}

static int la[LETTERS], lb[LETTERS];

/* the fewest changes (a letter put in, taken out or replaced) that make `la` from place `i` on
 * into `lb` from place `j` on, each pair of places worked out once (kept in `known`) */
static int edits(int i, int j, table *known) {
    if (i == LETTERS) return LETTERS - j;
    if (j == LETTERS) return LETTERS - i;
    uint64_t key = pair(i, j);
    if (table_has(known, key)) return *table_at(known, key, 0);
    int fewest;
    if (la[i] == lb[j]) {
        fewest = edits(i + 1, j + 1, known);
    } else {
        int a = edits(i + 1, j, known), b = edits(i, j + 1, known), c = edits(i + 1, j + 1, known);
        int least = a < b ? a : b;
        fewest = 1 + (least < c ? least : c);
    }
    *table_at(known, key, 0) = fewest;
    return fewest;
}

/* the edit distance of two sequences of LETTERS letters (of 4) made by chance, the second a
 * copy of the first with some changed */
static void distance(int show) {
    for (int i = 0; i < LETTERS; i++) {
        int letter = (int)(next() % 4);
        la[i] = letter;
        lb[i] = next() % 5 == 0 ? (int)(next() % 4) : letter;
    }
    table known;
    table_make(&known);
    int d = edits(0, 0, &known);
    checksum += d + known.count;
    if (show) printf("Edits: %d letters made into another %d in %d changes, %d pairs of places worked out\n", LETTERS, LETTERS, d, known.count);
    table_free(&known);
}

/* three jugs' water as one number (each below 64) */
static uint64_t triple(int x, int y, int z) {
    return (uint64_t)x | (uint64_t)y << 21 | (uint64_t)z << 42;
}

/* the states three jugs of these sizes can be brought to from empty (filling one, emptying one,
 * pouring one into another until it's empty or the other's full): a set of triples, searched
 * breadth first */
static void jugs(int show) {
    static const int sizes[4][3] = {{41, 37, 29}, {43, 31, 23}, {47, 29, 19}, {53, 23, 17}};
    long long states = 0, sum = 0;
    for (int k = 0; k < JUGS; k++) {
        const int *caps = sizes[k];
        table seen;
        table_make(&seen);
        int room = (caps[0] + 1) * (caps[1] + 1) * (caps[2] + 1);
        int(*todo)[3] = malloc(room * sizeof *todo);
        int count = 0, at = 0;
        table_at(&seen, triple(0, 0, 0), 1);
        todo[count][0] = todo[count][1] = todo[count][2] = 0;
        count++;
        while (at < count) {
            int w[3] = {todo[at][0], todo[at][1], todo[at][2]};
            at++;
            int after[12][3];
            int n = 0;
            for (int i = 0; i < 3; i++) {
                /* fill jug i, then empty it */
                memcpy(after[n], w, sizeof w);
                after[n++][i] = caps[i];
            }
            for (int i = 0; i < 3; i++) {
                memcpy(after[n], w, sizeof w);
                after[n++][i] = 0;
            }
            for (int i = 0; i < 3; i++) {
                for (int j = 0; j < 3; j++) {
                    if (i == j) continue;
                    memcpy(after[n], w, sizeof w);
                    int amount = w[i] < caps[j] - w[j] ? w[i] : caps[j] - w[j];
                    after[n][i] -= amount;
                    after[n][j] += amount;
                    n++;
                }
            }
            for (int s = 0; s < n; s++) {
                uint64_t state = triple(after[s][0], after[s][1], after[s][2]);
                if (!table_has(&seen, state)) {
                    table_at(&seen, state, 1);
                    memcpy(todo[count++], after[s], sizeof w);
                    sum += after[s][0] * 3 + after[s][1] * 5 + after[s][2] * 7;
                }
            }
        }
        states += seen.count;
        free(todo);
        table_free(&seen);
    }
    checksum += states + sum;
    if (show) printf("Jugs: %lld states reached by %d sets of three jugs, adding up to %lld\n", states, JUGS, sum);
}

static int compare_keys(const void *x, const void *y) {
    uint64_t a = *(const uint64_t *)x, b = *(const uint64_t *)y;
    return (a > b) - (a < b);
}

/* right triangles: the squares below ROOTS * ROOTS in a map (each square with its root), and each
 * two sides whose squares add up to one of them; then the largest square taken out (the last key
 * added, the index made again without it), and the others gone through in order */
static void triangles(int show) {
    table roots;
    table_make(&roots);
    for (int n = 1; n < ROOTS; n++) *table_at(&roots, (uint64_t)n * n, n) = n;
    long long found = 0, hypotenuses = 0;
    for (int a = 1; a < ROOTS; a++)
        for (int b = a; b < ROOTS; b++) {
            int e = table_find(&roots, (uint64_t)(a * a + b * b));
            if (e >= 0) {
                found++;
                hypotenuses += roots.values[e];
            }
        }
    roots.count--;
    uint64_t largest = roots.keys[roots.count];
    int largest_root = roots.values[roots.count];
    table_index(&roots, roots.mask + 1);
    uint64_t *sorted = malloc(roots.count * sizeof(uint64_t));
    memcpy(sorted, roots.keys, roots.count * sizeof(uint64_t));
    qsort(sorted, roots.count, sizeof(uint64_t), compare_keys);
    long long order = 0;
    for (int i = 0; i < roots.count; i++) order = (order * 31 + (long long)sorted[i]) % 1000003;
    free(sorted);
    table_free(&roots);
    checksum += found + hypotenuses + largest_root + order;
    if (show) printf("Triangles: %lld with sides below %d, their longest sides adding up to %lld; the largest square %llu, the rest in order %lld\n", found, ROOTS, hypotenuses, (unsigned long long)largest, order);
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        seed = 2024;
        checksum = 0;
        life(show);
        maze(show);
        distance(show);
        jugs(show);
        triangles(show);
        if (show) printf("Checksum: %lld\n", checksum);
    }
    return 0;
}
