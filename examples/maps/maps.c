/* Maps: keys and their values in a hash table, in C, as a C programmer writes them without a
 * library: an array of entries in the order they were added (key, value, hash), and an index
 * of slots that points into it, found by the key's hash and the slots after it (open
 * addressing, linear probing), doubled when two thirds full. The same work as maps.sf, whose
 * maps are Surf's own dictionaries, to compare the two in size and speed: the frequencies of
 * the words of a generated text (string keys) and the ten most frequent, the lengths of the
 * Collatz chains below 100,000 remembered in a map (int keys), and the distances found by a
 * breadth-first search of a graph kept as a map from each node to the list of its neighbours.
 *
 *   run it:            gcc -o maps maps.c && ./maps
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what maps.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define WORDS 30000
#define COLLATZ 10000
#define NODES 2000
#else
#define WORDS 300000
#define COLLATZ 100000
#define NODES 20000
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

/* ---------------------------------------------------------------- a map's index */

/* the slots of an index: -1 where empty, else the number of an entry */
typedef struct {
    int32_t *slots;
    uint32_t mask;
} index_t;

static void index_make(index_t *ix, uint32_t size) {
    ix->slots = malloc(size * sizeof(int32_t));
    memset(ix->slots, 0xff, size * sizeof(int32_t));
    ix->mask = size - 1;
}

/* ---------------------------------------------------------------- string -> int */

typedef struct {
    char *key;
    uint32_t hash;
    int value;
} word_entry;

typedef struct {
    word_entry *entries;
    int count, room;
    index_t ix;
} word_map;

static uint32_t text_hash(const char *s, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h ^ (uint8_t)s[i]) * 16777619u;
    return h;
}

static void word_map_make(word_map *m) {
    m->count = 0;
    m->room = 8;
    m->entries = malloc(m->room * sizeof(word_entry));
    index_make(&m->ix, 16);
}

static void word_map_grow(word_map *m) {
    free(m->ix.slots);
    index_make(&m->ix, (m->ix.mask + 1) * 2);
    for (int e = 0; e < m->count; e++) {
        uint32_t at = m->entries[e].hash & m->ix.mask;
        while (m->ix.slots[at] >= 0) at = (at + 1) & m->ix.mask;
        m->ix.slots[at] = e;
    }
}

/* the value of word `s` (`n` bytes), added with 0 if it isn't there */
static int *word_map_at(word_map *m, const char *s, int n) {
    uint32_t h = text_hash(s, n);
    uint32_t at = h & m->ix.mask;
    for (;;) {
        int32_t e = m->ix.slots[at];
        if (e < 0) break;
        word_entry *w = &m->entries[e];
        if (w->hash == h && (int)strlen(w->key) == n && memcmp(w->key, s, n) == 0) return &w->value;
        at = (at + 1) & m->ix.mask;
    }
    if (m->count == m->room) {
        m->room *= 2;
        m->entries = realloc(m->entries, m->room * sizeof(word_entry));
    }
    word_entry *w = &m->entries[m->count];
    w->key = malloc(n + 1);
    memcpy(w->key, s, n);
    w->key[n] = 0;
    w->hash = h;
    w->value = 0;
    m->ix.slots[at] = m->count++;
    if ((uint32_t)m->count * 3 >= (m->ix.mask + 1) * 2) word_map_grow(m);
    return &w->value;
}

static void word_map_free(word_map *m) {
    for (int e = 0; e < m->count; e++) free(m->entries[e].key);
    free(m->entries);
    free(m->ix.slots);
}

/* ---------------------------------------------------------------- int -> int */

typedef struct {
    int key, value;
} int_entry;

typedef struct {
    int_entry *entries;
    int count, room;
    index_t ix;
} int_map;

static uint32_t int_hash(int k) {
    uint32_t h = (uint32_t)k * 2654435769u;
    return h ^ (h >> 16);
}

static void int_map_make(int_map *m) {
    m->count = 0;
    m->room = 8;
    m->entries = malloc(m->room * sizeof(int_entry));
    index_make(&m->ix, 16);
}

static void int_map_grow(int_map *m) {
    free(m->ix.slots);
    index_make(&m->ix, (m->ix.mask + 1) * 2);
    for (int e = 0; e < m->count; e++) {
        uint32_t at = int_hash(m->entries[e].key) & m->ix.mask;
        while (m->ix.slots[at] >= 0) at = (at + 1) & m->ix.mask;
        m->ix.slots[at] = e;
    }
}

/* the entry of key `k`, or -1 */
static int int_map_find(const int_map *m, int k) {
    uint32_t at = int_hash(k) & m->ix.mask;
    for (;;) {
        int32_t e = m->ix.slots[at];
        if (e < 0) return -1;
        if (m->entries[e].key == k) return e;
        at = (at + 1) & m->ix.mask;
    }
}

static void int_map_set(int_map *m, int k, int v) {
    uint32_t at = int_hash(k) & m->ix.mask;
    for (;;) {
        int32_t e = m->ix.slots[at];
        if (e < 0) break;
        if (m->entries[e].key == k) {
            m->entries[e].value = v;
            return;
        }
        at = (at + 1) & m->ix.mask;
    }
    if (m->count == m->room) {
        m->room *= 2;
        m->entries = realloc(m->entries, m->room * sizeof(int_entry));
    }
    m->entries[m->count].key = k;
    m->entries[m->count].value = v;
    m->ix.slots[at] = m->count++;
    if ((uint32_t)m->count * 3 >= (m->ix.mask + 1) * 2) int_map_grow(m);
}

static void int_map_free(int_map *m) {
    free(m->entries);
    free(m->ix.slots);
}

/* ---------------------------------------------------------------- int -> list of ints */

typedef struct {
    int *items;
    int count, room;
} list;

typedef struct {
    int key;
    list value;
} list_entry;

typedef struct {
    list_entry *entries;
    int count, room;
    index_t ix;
} list_map;

static void list_map_make(list_map *m) {
    m->count = 0;
    m->room = 8;
    m->entries = malloc(m->room * sizeof(list_entry));
    index_make(&m->ix, 16);
}

static void list_map_grow(list_map *m) {
    free(m->ix.slots);
    index_make(&m->ix, (m->ix.mask + 1) * 2);
    for (int e = 0; e < m->count; e++) {
        uint32_t at = int_hash(m->entries[e].key) & m->ix.mask;
        while (m->ix.slots[at] >= 0) at = (at + 1) & m->ix.mask;
        m->ix.slots[at] = e;
    }
}

/* key `k` given list `l` (it mustn't be there yet) */
static void list_map_add(list_map *m, int k, list l) {
    uint32_t at = int_hash(k) & m->ix.mask;
    while (m->ix.slots[at] >= 0) at = (at + 1) & m->ix.mask;
    if (m->count == m->room) {
        m->room *= 2;
        m->entries = realloc(m->entries, m->room * sizeof(list_entry));
    }
    m->entries[m->count].key = k;
    m->entries[m->count].value = l;
    m->ix.slots[at] = m->count++;
    if ((uint32_t)m->count * 3 >= (m->ix.mask + 1) * 2) list_map_grow(m);
}

/* the list of key `k`, or NULL */
static const list *list_map_get(const list_map *m, int k) {
    uint32_t at = int_hash(k) & m->ix.mask;
    for (;;) {
        int32_t e = m->ix.slots[at];
        if (e < 0) return NULL;
        if (m->entries[e].key == k) return &m->entries[e].value;
        at = (at + 1) & m->ix.mask;
    }
}

static void list_push(list *l, int v) {
    if (l->count == l->room) {
        l->room = l->room ? l->room * 2 : 8;
        l->items = realloc(l->items, l->room * sizeof(int));
    }
    l->items[l->count++] = v;
}

static void list_map_free(list_map *m) {
    for (int e = 0; e < m->count; e++) free(m->entries[e].value.items);
    free(m->entries);
    free(m->ix.slots);
}

/* ---------------------------------------------------------------- the work */

static const char *SYLLABLES[24] = {"ka", "lo", "mi", "ne", "ru", "to", "sa", "vi", "pe", "do", "ri", "na",
                                    "ze", "fu", "ga", "hi", "jo", "ku", "li", "mo", "no", "pi", "qu", "so"};

/* the words of a text made by chance (the first syllables likelier than the last), counted */
static void words(int show) {
    word_map counts;
    word_map_make(&counts);
    char word[8];
    for (int i = 0; i < WORDS; i++) {
        int syllables = 1 + (int)(next() % 3), n = 0;
        for (int s = 0; s < syllables; s++) {
            int which = (int)(next() % 24) * (int)(next() % 24) / 24;
            word[n++] = SYLLABLES[which][0];
            word[n++] = SYLLABLES[which][1];
        }
        *word_map_at(&counts, word, n) += 1;
    }
    /* the ten most frequent: of two as frequent, the one seen first */
    int top[10], found = 0;
    for (int e = 0; e < counts.count; e++) {
        int c = counts.entries[e].value, at = found;
        while (at > 0 && counts.entries[top[at - 1]].value < c) at--;
        if (at >= 10) continue;
        if (found < 10) found++;
        for (int k = found - 1; k > at; k--) top[k] = top[k - 1];
        top[at] = e;
    }
    checksum += counts.count + counts.entries[top[0]].value;
    if (show) {
        printf("Words: %d read, %d different\n", WORDS, counts.count);
        for (int k = 0; k < found; k++) printf("  %s: %d\n", counts.entries[top[k]].key, counts.entries[top[k]].value);
    }
    word_map_free(&counts);
}

/* the number of steps from n to 1 (n / 2 if n is even, else 3n + 1), each remembered */
static int chain(int_map *known, int n) {
    if (n == 1) return 0;
    int e = int_map_find(known, n);
    if (e >= 0) return known->entries[e].value;
    int steps = 1 + chain(known, n % 2 == 0 ? n / 2 : 3 * n + 1);
    int_map_set(known, n, steps);
    return steps;
}

static void collatz(int show) {
    int_map known;
    int_map_make(&known);
    int longest = 0, start = 1;
    for (int n = 1; n < COLLATZ; n++) {
        int steps = chain(&known, n);
        if (steps > longest) {
            longest = steps;
            start = n;
        }
    }
    checksum += start + longest;
    if (show) printf("Collatz: below %d the longest chain starts at %d (%d steps), %d numbers remembered\n", COLLATZ, start, longest, known.count);
    int_map_free(&known);
}

/* a graph of NODES nodes, each with three edges to nodes chosen by chance, searched from 0 */
static void graph(int show) {
    list_map edges;
    list_map_make(&edges);
    for (int a = 0; a < NODES; a++) {
        list near = {NULL, 0, 0};
        for (int k = 0; k < 3; k++) list_push(&near, (int)(next() % NODES));
        list_map_add(&edges, a, near);
    }
    int_map distance;
    int_map_make(&distance);
    int *queue = malloc(NODES * sizeof(int)), head = 0, tail = 0;
    int_map_set(&distance, 0, 0);
    queue[tail++] = 0;
    int farthest = 0;
    long long total = 0;
    while (head < tail) {
        int a = queue[head++];
        int d = distance.entries[int_map_find(&distance, a)].value;
        total += d;
        if (d > farthest) farthest = d;
        const list *next_ones = list_map_get(&edges, a);
        for (int k = 0; k < next_ones->count; k++) {
            int b = next_ones->items[k];
            if (int_map_find(&distance, b) < 0) {
                int_map_set(&distance, b, d + 1);
                queue[tail++] = b;
            }
        }
    }
    checksum += total + distance.count;
    if (show) printf("Graph: %d nodes, %d reached from 0, the farthest %d steps away, distances adding up to %lld\n", NODES, distance.count, farthest, total);
    free(queue);
    int_map_free(&distance);
    list_map_free(&edges);
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        seed = 2024;
        checksum = 0;
        words(show);
        collatz(show);
        graph(show);
        if (show) printf("Checksum: %lld\n", checksum);
    }
    return 0;
}
