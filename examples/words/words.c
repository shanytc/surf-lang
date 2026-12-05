/* Words: small text tools in C, the same program as words.sf, to compare the two compilers. On a
 * text it counts lines, words and bytes (as `wc` does), finds the words used most (a hash table),
 * sorts the lines (quicksort), shows the lines a word is on (as `grep` does) and turns each line's
 * words around.
 *
 *   on a file:         gcc -o words words.c && ./words < file.txt
 *   the demo:          gcc -DDEMO -o words words.c && ./words      (its own text)
 *   for timing:        gcc -DDEMO -DROUNDS=200 ...   (the demo 200 times, printed once)
 *
 * The demo must show exactly what words.sf's does (tests/demos.rs checks it). */
#include <stdio.h>
#include <stdlib.h>

#define MAX_TEXT 1048576
#define MAX_LINES 4096
#define TABLE 4096
#define POOL 65536
#define TOP 12
#define SHOWN_LINES 12
#define PATTERN "the"
#ifndef ROUNDS
#define ROUNDS 1
#endif

#define DEMO_TEXT "A compiler reads a program and writes another one that does the same.\nThe first is for people: it has names, loops, structs and types.\nThe second is for the machine: moves, adds, jumps and calls.\nBetween the two, the compiler decides where each value lives.\nA value in a register is quick to reach; one in memory is slow.\nSo the compiler keeps the values used most in registers,\nand puts the rest in the frame, a piece of the stack.\nIt works out what it can before the program runs:\ntwo times twelve is twenty-four, and stays twenty-four.\nIt leaves out the code that never runs,\nand puts small functions where they are called.\nA good compiler and a careful person write much the same code;\nthe compiler is faster, and never gets tired.\nThe person still decides what the program is for.\n"

/* ---------------------------------------------------------------- the text and its lines */
typedef struct {
    char *bytes;
    int size;
    int starts[MAX_LINES], lengths[MAX_LINES];
    int lines;
} Text;

static void split(Text *t) {
    t->lines = 0;
    int start = 0;
    for (int i = 0; i < t->size; i++) {
        if (t->bytes[i] == '\n' && t->lines < MAX_LINES) {
            t->starts[t->lines] = start;
            t->lengths[t->lines] = i - start;
            t->lines++;
            start = i + 1;
        }
    }
    if (start < t->size && t->lines < MAX_LINES) {
        t->starts[t->lines] = start;
        t->lengths[t->lines] = t->size - start;
        t->lines++;
    }
}
static int is_letter(int c) { return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '\''; }
static int lower(int c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }

/* ---------------------------------------------------------------- wc */
static int count(const Text *t, int show) {
    int words = 0, longest = 0, inside = 0;
    for (int i = 0; i < t->size; i++) {
        int space = t->bytes[i] == ' ' || t->bytes[i] == '\n' || t->bytes[i] == '\t' || t->bytes[i] == '\r';
        if (!space && !inside) words++;
        inside = !space;
    }
    for (int l = 0; l < t->lines; l++)
        if (t->lengths[l] > longest) longest = t->lengths[l];
    if (show) printf("%d lines, %d words, %d bytes; the longest line has %d\n", t->lines, words, t->size, longest);
    return words;
}

/* ---------------------------------------------------------------- the words used most */
typedef struct {
    char pool[POOL];
    int used;
    int start[TABLE], length[TABLE], times[TABLE];
    int slots[TABLE];
    int entries;
} Table;

static int same(const char *a, int alen, const char *b, int blen) {
    if (alen != blen) return 0;
    for (int i = 0; i < alen; i++)
        if (a[i] != b[i]) return 0;
    return 1;
}
/* add one use of the word (lower case, `length` bytes at `word`) */
static void add(Table *table, const char *word, int length) {
    int hash = 0;
    for (int i = 0; i < length; i++) hash = (hash * 31 + word[i]) % 1000003;
    int slot = hash % TABLE;
    while (table->slots[slot] >= 0) {
        int e = table->slots[slot];
        if (same(table->pool + table->start[e], table->length[e], word, length)) {
            table->times[e]++;
            return;
        }
        slot = (slot + 1) % TABLE;
    }
    if (table->entries >= TABLE / 2 || table->used + length > POOL) return;
    int e = table->entries;
    table->entries++;
    table->start[e] = table->used;
    table->length[e] = length;
    table->times[e] = 1;
    for (int i = 0; i < length; i++) table->pool[table->used + i] = word[i];
    table->used += length;
    table->slots[slot] = e;
}
/* whether entry a comes before entry b: used more, or as often and first in the alphabet */
static int before(const Table *table, int a, int b) {
    if (table->times[a] != table->times[b]) return table->times[a] > table->times[b];
    const char *x = table->pool + table->start[a];
    const char *y = table->pool + table->start[b];
    int n = table->length[a] < table->length[b] ? table->length[a] : table->length[b];
    for (int i = 0; i < n; i++)
        if (x[i] != y[i]) return x[i] < y[i];
    return table->length[a] < table->length[b];
}
static int frequencies(Table *table, const Text *t, int show) {
    table->used = 0;
    table->entries = 0;
    for (int i = 0; i < TABLE; i++) table->slots[i] = -1;
    char word[64];
    int length = 0;
    for (int i = 0; i <= t->size; i++) {
        int c = i < t->size ? t->bytes[i] : ' ';
        if (is_letter(c)) {
            if (length < 64) word[length] = (char)lower(c);
            if (length < 64) length++;
        } else if (length > 0) {
            add(table, word, length);
            length = 0;
        }
    }
    /* the TOP first, by choosing each in turn */
    int order[TOP];
    int chosen = 0;
    while (chosen < TOP && chosen < table->entries) {
        int best = -1;
        for (int e = 0; e < table->entries; e++) {
            int taken = 0;
            for (int k = 0; k < chosen; k++)
                if (order[k] == e) taken = 1;
            if (!taken && (best < 0 || before(table, e, best))) best = e;
        }
        order[chosen] = best;
        chosen++;
    }
    int sum = 0;
    if (show) printf("%d different words; the most used:\n", table->entries);
    for (int k = 0; k < chosen; k++) {
        int e = order[k];
        sum = sum * 7 + table->times[e];
        if (show) printf("  %3d %.*s\n", table->times[e], table->length[e], table->pool + table->start[e]);
    }
    return sum % 1000003;
}

/* ---------------------------------------------------------------- sorting lines */
static int compare(const Text *t, int a, int b) {
    const char *x = t->bytes + t->starts[a];
    const char *y = t->bytes + t->starts[b];
    int n = t->lengths[a] < t->lengths[b] ? t->lengths[a] : t->lengths[b];
    for (int i = 0; i < n; i++) {
        int cx = lower(x[i]), cy = lower(y[i]);
        if (cx != cy) return cx - cy;
    }
    return t->lengths[a] - t->lengths[b];
}
static void quicksort(const Text *t, int *order, int low, int high) {
    if (low >= high) return;
    int pivot = order[(low + high) / 2];
    int i = low, j = high;
    while (i <= j) {
        while (compare(t, order[i], pivot) < 0) i++;
        while (compare(t, order[j], pivot) > 0) j--;
        if (i <= j) {
            int swap = order[i];
            order[i] = order[j];
            order[j] = swap;
            i++;
            j--;
        }
    }
    quicksort(t, order, low, j);
    quicksort(t, order, i, high);
}
static int sort_lines(const Text *t, int *order, int show) {
    for (int l = 0; l < t->lines; l++) order[l] = l;
    quicksort(t, order, 0, t->lines - 1);
    int sum = 0;
    if (show) printf("The lines in order:\n");
    for (int k = 0; k < t->lines; k++) {
        sum = (sum * 31 + order[k]) % 1000003;
        if (show && k < SHOWN_LINES) printf("  %.*s\n", t->lengths[order[k]], t->bytes + t->starts[order[k]]);
    }
    return sum;
}

/* ---------------------------------------------------------------- grep */
static int contains(const char *line, int length, const char *pattern) {
    int n = 0;
    while (pattern[n] != 0) n++;
    for (int at = 0; at + n <= length; at++) {
        int i = 0;
        while (i < n && lower(line[at + i]) == pattern[i]) i++;
        if (i == n) return 1;
    }
    return 0;
}
static int grep(const Text *t, const char *pattern, int show) {
    int found = 0;
    if (show) printf("The lines with \"%s\":\n", pattern);
    for (int l = 0; l < t->lines; l++) {
        if (!contains(t->bytes + t->starts[l], t->lengths[l], pattern)) continue;
        found++;
        if (show && found <= SHOWN_LINES) printf("  %3d: %.*s\n", l + 1, t->lengths[l], t->bytes + t->starts[l]);
    }
    if (show) printf("  (%d lines)\n", found);
    return found;
}

/* ---------------------------------------------------------------- each line's words turned around */
static int reverse(const Text *t, char *out, int show) {
    int sum = 0;
    if (show) printf("The first lines backwards:\n");
    for (int l = 0; l < t->lines; l++) {
        const char *line = t->bytes + t->starts[l];
        int length = t->lengths[l], n = 0, end = length;
        while (end > 0) {
            int start = end;
            while (start > 0 && line[start - 1] != ' ') start--;
            for (int i = start; i < end; i++) {
                out[n] = line[i];
                n++;
            }
            if (start > 0) {
                out[n] = ' ';
                n++;
            }
            end = start - 1;
        }
        out[n] = 0;
        for (int i = 0; i < n; i++) sum = (sum * 31 + out[i]) % 1000003;
        if (show && l < 3) printf("  %s\n", out);
    }
    return sum;
}

/* ---------------------------------------------------------------- all of them */
int main(void) {
    Text *t = malloc(sizeof(Text));
    Table *table = malloc(sizeof(Table));
    int *order = malloc(MAX_LINES * sizeof(int));
    char *out = malloc(MAX_TEXT);
#ifdef DEMO
    t->bytes = DEMO_TEXT;
    t->size = 0;
    while (t->bytes[t->size] != 0) t->size++;
#else
    t->bytes = malloc(MAX_TEXT);
    t->size = 0;
    int c = getchar();
    while (c != -1 && t->size < MAX_TEXT) {
        t->bytes[t->size] = (char)c;
        t->size++;
        c = getchar();
    }
#endif
    int checksum = 0;
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        split(t);
        checksum = (checksum * 7 + count(t, show)) % 1000003;
        if (show) printf("\n");
        checksum = (checksum * 7 + frequencies(table, t, show)) % 1000003;
        if (show) printf("\n");
        checksum = (checksum * 7 + sort_lines(t, order, show)) % 1000003;
        if (show) printf("\n");
        checksum = (checksum * 7 + grep(t, PATTERN, show)) % 1000003;
        if (show) printf("\n");
        checksum = (checksum * 7 + reverse(t, out, show)) % 1000003;
    }
    printf("\nChecksum %d\n", checksum);
    free(out);
    free(order);
    free(table);
    free(t);
    return 0;
}
