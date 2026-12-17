/* Sets: values each held once, in a hash table, in C, as a C programmer writes one without a
 * library: an array of the values in the order they were added, and an index of slots that
 * points into it, found by the value's hash and the slots after it (open addressing, linear
 * probing), doubled when two thirds full; a value taken out leaves a hole, which a loop passes
 * over, squeezed out when the index is next made again. The same work as sets.sf, whose sets are
 * Surf's own (Python's), to compare the two in size and speed: the primes below 200,000 kept in
 * a set (twin primes, and Goldbach's sums of two primes), the words of two generated texts
 * (string sets: what they share, what only one has), a breadth-first search of a graph a level
 * at a time (the nodes seen, and the next level, as sets), and the numbers reached from 1 by
 * doubling, tripling and adding 7, a set of those still to do taken from one at a time.
 *
 *   run it:            gcc -o sets sets.c && ./sets
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what sets.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define LIMIT 20000
#define WORDS 20000
#define NODES 3000
#define REACH 30000
#else
#define LIMIT 200000
#define WORDS 200000
#define NODES 30000
#define REACH 300000
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

static uint32_t seed;
static int checksum;

static uint32_t next(void) {
    seed = seed * 1664525u + 1013904223u;
    return seed >> 8;
}

/* ---------------------------------------------------------------- a set of ints */

/* the values in the order they were added (`used` of them, holes among them where `hole` says),
 * and the slots of an index: -1 where empty, -2 where a value was taken out, else the place of
 * a value */
typedef struct {
    int *values;
    uint8_t *hole;
    int used, room, holes, first;
    int32_t *slots;
    uint32_t mask;
} int_set;

static uint32_t int_hash(int k) {
    uint32_t h = (uint32_t)k * 2654435769u;
    return h ^ (h >> 16);
}

static void int_set_make(int_set *s) {
    s->used = s->holes = s->first = 0;
    s->room = 8;
    s->values = malloc(s->room * sizeof(int));
    s->hole = calloc(s->room, 1);
    s->mask = 15;
    s->slots = malloc(16 * sizeof(int32_t));
    memset(s->slots, 0xff, 16 * sizeof(int32_t));
}

static void int_set_free(int_set *s) {
    free(s->values);
    free(s->hole);
    free(s->slots);
}

/* the index made again with `size` slots, the holes squeezed out first */
static void int_set_index(int_set *s, uint32_t size) {
    if (s->holes) {
        int kept = 0;
        for (int e = 0; e < s->used; e++)
            if (!s->hole[e]) s->values[kept++] = s->values[e];
        memset(s->hole, 0, (unsigned)s->used);
        s->used = kept;
        s->holes = s->first = 0;
        size = 16;
        while ((uint32_t)s->used * 3 > size) size *= 2;
    }
    free(s->slots);
    s->slots = malloc(size * sizeof(int32_t));
    memset(s->slots, 0xff, size * sizeof(int32_t));
    s->mask = size - 1;
    for (int e = 0; e < s->used; e++) {
        uint32_t at = int_hash(s->values[e]) & s->mask;
        while (s->slots[at] != -1) at = (at + 1) & s->mask;
        s->slots[at] = e;
    }
}

static int int_set_has(const int_set *s, int v) {
    uint32_t at = int_hash(v) & s->mask;
    for (;;) {
        int32_t e = s->slots[at];
        if (e == -1) return 0;
        if (e >= 0 && s->values[e] == v) return 1;
        at = (at + 1) & s->mask;
    }
}

static void int_set_add(int_set *s, int v) {
    uint32_t at = int_hash(v) & s->mask;
    for (;;) {
        int32_t e = s->slots[at];
        if (e == -1) break;
        if (e >= 0 && s->values[e] == v) return;
        at = (at + 1) & s->mask;
    }
    if (s->used == s->room) {
        s->room *= 2;
        s->values = realloc(s->values, s->room * sizeof(int));
        s->hole = realloc(s->hole, s->room);
        memset(s->hole + s->used, 0, s->room - s->used);
    }
    s->values[s->used] = v;
    s->slots[at] = s->used++;
    if ((uint32_t)s->used * 3 >= (s->mask + 1) * 2) int_set_index(s, (s->mask + 1) * 2);
}

/* the first value there is, taken out (there must be one) */
static int int_set_pop(int_set *s) {
    int e = s->first;
    while (s->hole[e]) e++;
    int v = s->values[e];
    uint32_t at = int_hash(v) & s->mask;
    while (s->slots[at] != e) at = (at + 1) & s->mask;
    s->slots[at] = -2;
    s->hole[e] = 1;
    s->holes++;
    s->first = e + 1;
    return v;
}

static int int_set_len(const int_set *s) {
    return s->used - s->holes;
}

/* ---------------------------------------------------------------- a set of strings */

typedef struct {
    char *text;
    uint32_t hash;
} word;

typedef struct {
    word *words;
    int count, room;
    int32_t *slots;
    uint32_t mask;
} word_set;

static uint32_t text_hash(const char *s, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h ^ (uint8_t)s[i]) * 16777619u;
    return h;
}

static void word_set_make(word_set *s) {
    s->count = 0;
    s->room = 8;
    s->words = malloc(s->room * sizeof(word));
    s->mask = 15;
    s->slots = malloc(16 * sizeof(int32_t));
    memset(s->slots, 0xff, 16 * sizeof(int32_t));
}

static void word_set_free(word_set *s) {
    for (int e = 0; e < s->count; e++) free(s->words[e].text);
    free(s->words);
    free(s->slots);
}

static void word_set_grow(word_set *s) {
    uint32_t size = (s->mask + 1) * 2;
    free(s->slots);
    s->slots = malloc(size * sizeof(int32_t));
    memset(s->slots, 0xff, size * sizeof(int32_t));
    s->mask = size - 1;
    for (int e = 0; e < s->count; e++) {
        uint32_t at = s->words[e].hash & s->mask;
        while (s->slots[at] >= 0) at = (at + 1) & s->mask;
        s->slots[at] = e;
    }
}

static int word_set_has(const word_set *s, const char *t, int n, uint32_t h) {
    uint32_t at = h & s->mask;
    for (;;) {
        int32_t e = s->slots[at];
        if (e < 0) return 0;
        const word *w = &s->words[e];
        if (w->hash == h && (int)strlen(w->text) == n && memcmp(w->text, t, n) == 0) return 1;
        at = (at + 1) & s->mask;
    }
}

static void word_set_add(word_set *s, const char *t, int n, uint32_t h) {
    uint32_t at = h & s->mask;
    for (;;) {
        int32_t e = s->slots[at];
        if (e < 0) break;
        const word *w = &s->words[e];
        if (w->hash == h && (int)strlen(w->text) == n && memcmp(w->text, t, n) == 0) return;
        at = (at + 1) & s->mask;
    }
    if (s->count == s->room) {
        s->room *= 2;
        s->words = realloc(s->words, s->room * sizeof(word));
    }
    word *w = &s->words[s->count];
    w->text = malloc(n + 1);
    memcpy(w->text, t, n);
    w->text[n] = 0;
    w->hash = h;
    s->slots[at] = s->count++;
    if ((uint32_t)s->count * 3 >= (s->mask + 1) * 2) word_set_grow(s);
}

static int word_set_has_word(const word_set *s, const word *w) {
    return word_set_has(s, w->text, (int)strlen(w->text), w->hash);
}

/* ---------------------------------------------------------------- the primes */

static void primes(int show) {
    char *composite = calloc(LIMIT, 1);
    int_set primes;
    int_set_make(&primes);
    int *ordered = malloc(LIMIT * sizeof(int));
    int count = 0;
    for (int n = 2; n < LIMIT; n++) {
        if (!composite[n]) {
            int_set_add(&primes, n);
            ordered[count++] = n;
            for (int m = n; m < LIMIT / n + 1; m++)
                if (n * m < LIMIT) composite[n * m] = 1;
        }
    }
    int twins = 0;
    for (int e = 0; e < primes.used; e++)
        if (!primes.hole[e] && int_set_has(&primes, primes.values[e] + 2)) twins++;
    int sum = 0;
    for (int n = 2; n < LIMIT / 20 + 1; n++) {
        int even = 2 * n;
        for (int k = 0; k < count; k++) {
            if (int_set_has(&primes, even - ordered[k])) {
                sum += ordered[k];
                break;
            }
        }
    }
    int many = int_set_len(&primes);
    checksum += many + twins + sum;
    if (show) printf("Primes: %d below %d, %d twin pairs, Goldbach's least primes up to %d adding up to %d\n", many, LIMIT, twins, LIMIT / 10, sum);
    free(composite);
    free(ordered);
    int_set_free(&primes);
}

/* ---------------------------------------------------------------- the words */

static const char *SYLLABLES[24] = {"ka", "lo", "mi", "ne", "ru", "to", "sa", "vi", "pe", "do", "ri", "na",
                                    "ze", "fu", "ga", "hi", "jo", "ku", "li", "mo", "no", "pi", "qu", "so"};

/* the different words of a text made by chance, from `first` syllables on */
static void text(word_set *words, int first) {
    word_set_make(words);
    char buffer[16];
    for (int i = 0; i < WORDS; i++) {
        int syllables = 1 + (int)(next() % 3);
        int n = 0;
        for (int s = 0; s < syllables; s++) {
            int a = (int)(next() % 24);
            int b = (int)(next() % 24);
            const char *syllable = SYLLABLES[(first + a * b / 24) % 24];
            buffer[n++] = syllable[0];
            buffer[n++] = syllable[1];
        }
        word_set_add(words, buffer, n, text_hash(buffer, n));
    }
}

static void words(int show) {
    word_set a, b, both, either, one, only;
    text(&a, 0);
    text(&b, 3);
    word_set_make(&both);
    word_set_make(&either);
    word_set_make(&one);
    word_set_make(&only);
    for (int e = 0; e < a.count; e++) {
        word *w = &a.words[e];
        int n = (int)strlen(w->text);
        word_set_add(&either, w->text, n, w->hash);
        if (word_set_has_word(&b, w)) {
            word_set_add(&both, w->text, n, w->hash);
        } else {
            word_set_add(&one, w->text, n, w->hash);
            word_set_add(&only, w->text, n, w->hash);
        }
    }
    for (int e = 0; e < b.count; e++) {
        word *w = &b.words[e];
        int n = (int)strlen(w->text);
        word_set_add(&either, w->text, n, w->hash);
        if (!word_set_has_word(&a, w)) word_set_add(&one, w->text, n, w->hash);
    }
    /* both <= a, both <= b, a <= either, and not either <= a */
    int fits = 1;
    for (int e = 0; e < both.count; e++)
        if (!word_set_has_word(&a, &both.words[e]) || !word_set_has_word(&b, &both.words[e])) fits = 0;
    for (int e = 0; e < a.count; e++)
        if (!word_set_has_word(&either, &a.words[e])) fits = 0;
    int all_in_a = either.count <= a.count;
    for (int e = 0; all_in_a && e < either.count; e++)
        if (!word_set_has_word(&a, &either.words[e])) all_in_a = 0;
    if (all_in_a) fits = 0;
    checksum += a.count + b.count + both.count + either.count + one.count + only.count;
    if (show) printf("Words: %d and %d different, %d in both, %d in either, %d in one only, %d in the first only (%s)\n", a.count, b.count, both.count, either.count, one.count, only.count, fits ? "true" : "false");
    word_set_free(&a);
    word_set_free(&b);
    word_set_free(&both);
    word_set_free(&either);
    word_set_free(&one);
    word_set_free(&only);
}

/* ---------------------------------------------------------------- the graph (node a's edges at 2a and 2a + 1) */

static void graph(int show) {
    int *edges = malloc(2 * NODES * sizeof(int));
    for (int a = 0; a < NODES; a++) {
        edges[2 * a] = (int)(next() % NODES);
        edges[2 * a + 1] = (int)(next() % NODES);
    }
    int_set seen, level;
    int_set_make(&seen);
    int_set_make(&level);
    int_set_add(&seen, 0);
    int_set_add(&level, 0);
    int levels = 0, far = 0;
    while (int_set_len(&level) > 0) {
        int_set after;
        int_set_make(&after);
        for (int e = 0; e < level.used; e++) {
            if (level.hole[e]) continue;
            int a = level.values[e];
            for (int k = 0; k < 2; k++)
                if (!int_set_has(&seen, edges[2 * a + k])) int_set_add(&after, edges[2 * a + k]);
        }
        for (int e = 0; e < after.used; e++) int_set_add(&seen, after.values[e]);
        int_set_free(&level);
        level = after;
        levels++;
        far += int_set_len(&after) * levels;
    }
    int many = int_set_len(&seen);
    checksum += many + levels + far;
    if (show) printf("Graph: %d nodes, %d reached from 0 in %d levels, their distances adding up to %d\n", NODES, many, levels - 1, far);
    int_set_free(&seen);
    int_set_free(&level);
    free(edges);
}

/* ---------------------------------------------------------------- what's reached */

static void reach(int show) {
    int_set todo, done;
    int_set_make(&todo);
    int_set_make(&done);
    int_set_add(&todo, 1);
    int sum = 0;
    while (int_set_len(&todo) > 0) {
        int x = int_set_pop(&todo);
        int_set_add(&done, x);
        sum += x % 1000;
        int after[3] = {x * 2, x * 3, x + 7};
        for (int k = 0; k < 3; k++)
            if (after[k] < REACH && !int_set_has(&done, after[k])) int_set_add(&todo, after[k]);
    }
    int many = int_set_len(&done);
    checksum += many + sum;
    if (show) printf("Reach: %d numbers below %d reached from 1, their last three digits adding up to %d\n", many, REACH, sum);
    int_set_free(&todo);
    int_set_free(&done);
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        seed = 2024;
        checksum = 0;
        primes(show);
        words(show);
        graph(show);
        reach(show);
        if (show) printf("Checksum: %d\n", checksum);
    }
    return 0;
}
