// memcpy, memmove, memset and memcmp of few bytes: as many as known once a function is put in place, and as many as are found out
#include <stdio.h>
#include <string.h>

static unsigned char from[200], to[200], same[200];
static inline void *copy(void *a, const void *b, size_t n) { return memcpy(a, b, n); }
static inline void *move(void *a, const void *b, size_t n) { return memmove(a, b, n); }
static inline void *fill(void *a, int c, size_t n) { return memset(a, c, n); }

static void *copy_known(void *a, const void *b, int n) {
    void *r = NULL;
    switch (n) {
    case 0: r = copy(a, b, 0); break;
    case 1: r = copy(a, b, 1); break;
    case 2: r = copy(a, b, 2); break;
    case 3: r = copy(a, b, 3); break;
    case 4: r = copy(a, b, 4); break;
    case 5: r = copy(a, b, 5); break;
    case 6: r = copy(a, b, 6); break;
    case 7: r = copy(a, b, 7); break;
    case 8: r = copy(a, b, 8); break;
    case 9: r = copy(a, b, 9); break;
    case 10: r = copy(a, b, 10); break;
    case 11: r = copy(a, b, 11); break;
    case 12: r = copy(a, b, 12); break;
    case 13: r = copy(a, b, 13); break;
    case 14: r = copy(a, b, 14); break;
    case 15: r = copy(a, b, 15); break;
    case 16: r = copy(a, b, 16); break;
    case 17: r = copy(a, b, 17); break;
    case 18: r = copy(a, b, 18); break;
    case 19: r = copy(a, b, 19); break;
    case 20: r = copy(a, b, 20); break;
    case 21: r = copy(a, b, 21); break;
    case 22: r = copy(a, b, 22); break;
    case 23: r = copy(a, b, 23); break;
    case 24: r = copy(a, b, 24); break;
    case 25: r = copy(a, b, 25); break;
    case 26: r = copy(a, b, 26); break;
    case 27: r = copy(a, b, 27); break;
    case 28: r = copy(a, b, 28); break;
    case 29: r = copy(a, b, 29); break;
    case 30: r = copy(a, b, 30); break;
    case 31: r = copy(a, b, 31); break;
    case 32: r = copy(a, b, 32); break;
    case 33: r = copy(a, b, 33); break;
    case 34: r = copy(a, b, 34); break;
    case 35: r = copy(a, b, 35); break;
    case 36: r = copy(a, b, 36); break;
    case 37: r = copy(a, b, 37); break;
    case 38: r = copy(a, b, 38); break;
    case 39: r = copy(a, b, 39); break;
    case 40: r = copy(a, b, 40); break;
    }
    return r;
}
static void *move_known(void *a, const void *b, int n) {
    void *r = NULL;
    switch (n) {
    case 0: r = move(a, b, 0); break;
    case 1: r = move(a, b, 1); break;
    case 2: r = move(a, b, 2); break;
    case 3: r = move(a, b, 3); break;
    case 4: r = move(a, b, 4); break;
    case 5: r = move(a, b, 5); break;
    case 6: r = move(a, b, 6); break;
    case 7: r = move(a, b, 7); break;
    case 8: r = move(a, b, 8); break;
    case 9: r = move(a, b, 9); break;
    case 10: r = move(a, b, 10); break;
    case 11: r = move(a, b, 11); break;
    case 12: r = move(a, b, 12); break;
    case 13: r = move(a, b, 13); break;
    case 14: r = move(a, b, 14); break;
    case 15: r = move(a, b, 15); break;
    case 16: r = move(a, b, 16); break;
    case 17: r = move(a, b, 17); break;
    case 18: r = move(a, b, 18); break;
    case 19: r = move(a, b, 19); break;
    case 20: r = move(a, b, 20); break;
    case 21: r = move(a, b, 21); break;
    case 22: r = move(a, b, 22); break;
    case 23: r = move(a, b, 23); break;
    case 24: r = move(a, b, 24); break;
    case 25: r = move(a, b, 25); break;
    case 26: r = move(a, b, 26); break;
    case 27: r = move(a, b, 27); break;
    case 28: r = move(a, b, 28); break;
    case 29: r = move(a, b, 29); break;
    case 30: r = move(a, b, 30); break;
    case 31: r = move(a, b, 31); break;
    case 32: r = move(a, b, 32); break;
    case 33: r = move(a, b, 33); break;
    case 34: r = move(a, b, 34); break;
    case 35: r = move(a, b, 35); break;
    case 36: r = move(a, b, 36); break;
    case 37: r = move(a, b, 37); break;
    case 38: r = move(a, b, 38); break;
    case 39: r = move(a, b, 39); break;
    case 40: r = move(a, b, 40); break;
    }
    return r;
}
static void *clear_known(void *a, int n) {
    void *r = NULL;
    switch (n) {
    case 0: r = fill(a, 0, 0); break;
    case 1: r = fill(a, 0, 1); break;
    case 2: r = fill(a, 0, 2); break;
    case 3: r = fill(a, 0, 3); break;
    case 4: r = fill(a, 0, 4); break;
    case 5: r = fill(a, 0, 5); break;
    case 6: r = fill(a, 0, 6); break;
    case 7: r = fill(a, 0, 7); break;
    case 8: r = fill(a, 0, 8); break;
    case 9: r = fill(a, 0, 9); break;
    case 10: r = fill(a, 0, 10); break;
    case 11: r = fill(a, 0, 11); break;
    case 12: r = fill(a, 0, 12); break;
    case 13: r = fill(a, 0, 13); break;
    case 14: r = fill(a, 0, 14); break;
    case 15: r = fill(a, 0, 15); break;
    case 16: r = fill(a, 0, 16); break;
    case 17: r = fill(a, 0, 17); break;
    case 18: r = fill(a, 0, 18); break;
    case 19: r = fill(a, 0, 19); break;
    case 20: r = fill(a, 0, 20); break;
    case 21: r = fill(a, 0, 21); break;
    case 22: r = fill(a, 0, 22); break;
    case 23: r = fill(a, 0, 23); break;
    case 24: r = fill(a, 0, 24); break;
    case 25: r = fill(a, 0, 25); break;
    case 26: r = fill(a, 0, 26); break;
    case 27: r = fill(a, 0, 27); break;
    case 28: r = fill(a, 0, 28); break;
    case 29: r = fill(a, 0, 29); break;
    case 30: r = fill(a, 0, 30); break;
    case 31: r = fill(a, 0, 31); break;
    case 32: r = fill(a, 0, 32); break;
    case 33: r = fill(a, 0, 33); break;
    case 34: r = fill(a, 0, 34); break;
    case 35: r = fill(a, 0, 35); break;
    case 36: r = fill(a, 0, 36); break;
    case 37: r = fill(a, 0, 37); break;
    case 38: r = fill(a, 0, 38); break;
    case 39: r = fill(a, 0, 39); break;
    case 40: r = fill(a, 0, 40); break;
    }
    return r;
}
static void *fill_known(void *a, int n) {
    void *r = NULL;
    switch (n) {
    case 0: r = fill(a, 0x1a5, 0); break;
    case 1: r = fill(a, 0x1a5, 1); break;
    case 2: r = fill(a, 0x1a5, 2); break;
    case 3: r = fill(a, 0x1a5, 3); break;
    case 4: r = fill(a, 0x1a5, 4); break;
    case 5: r = fill(a, 0x1a5, 5); break;
    case 6: r = fill(a, 0x1a5, 6); break;
    case 7: r = fill(a, 0x1a5, 7); break;
    case 8: r = fill(a, 0x1a5, 8); break;
    case 9: r = fill(a, 0x1a5, 9); break;
    case 10: r = fill(a, 0x1a5, 10); break;
    case 11: r = fill(a, 0x1a5, 11); break;
    case 12: r = fill(a, 0x1a5, 12); break;
    case 13: r = fill(a, 0x1a5, 13); break;
    case 14: r = fill(a, 0x1a5, 14); break;
    case 15: r = fill(a, 0x1a5, 15); break;
    case 16: r = fill(a, 0x1a5, 16); break;
    case 17: r = fill(a, 0x1a5, 17); break;
    case 18: r = fill(a, 0x1a5, 18); break;
    case 19: r = fill(a, 0x1a5, 19); break;
    case 20: r = fill(a, 0x1a5, 20); break;
    case 21: r = fill(a, 0x1a5, 21); break;
    case 22: r = fill(a, 0x1a5, 22); break;
    case 23: r = fill(a, 0x1a5, 23); break;
    case 24: r = fill(a, 0x1a5, 24); break;
    case 25: r = fill(a, 0x1a5, 25); break;
    case 26: r = fill(a, 0x1a5, 26); break;
    case 27: r = fill(a, 0x1a5, 27); break;
    case 28: r = fill(a, 0x1a5, 28); break;
    case 29: r = fill(a, 0x1a5, 29); break;
    case 30: r = fill(a, 0x1a5, 30); break;
    case 31: r = fill(a, 0x1a5, 31); break;
    case 32: r = fill(a, 0x1a5, 32); break;
    case 33: r = fill(a, 0x1a5, 33); break;
    case 34: r = fill(a, 0x1a5, 34); break;
    case 35: r = fill(a, 0x1a5, 35); break;
    case 36: r = fill(a, 0x1a5, 36); break;
    case 37: r = fill(a, 0x1a5, 37); break;
    case 38: r = fill(a, 0x1a5, 38); break;
    case 39: r = fill(a, 0x1a5, 39); break;
    case 40: r = fill(a, 0x1a5, 40); break;
    }
    return r;
}

static int wrong, done;
static void fresh(void) { for (int i = 0; i < 200; i++) { from[i] = (unsigned char)(i * 7 + 3); to[i] = same[i] = (unsigned char)(i ^ 0x5a); } }
static void check(const unsigned char *got, const void *gives, const void *wanted) { done++; wrong += memcmp(got, same, 200) != 0 || gives != wanted; }

int main(void) {
    volatile int shaky = 0;
    for (int n = 0; n <= 100; n++) for (int a = 0; a < 9; a++) for (int b = 0; b < 9; b++) {
        fresh();
        size_t many = (size_t)(n + shaky);
        void *r = memcpy(to + 20 + a, from + 20 + b, many);
        for (int i = 0; i < n; i++) same[20 + a + i] = from[20 + b + i];
        check(to, r, to + 20 + a);
        if (n > 40) continue;
        fresh();
        r = copy_known(to + 20 + a, from + 20 + b, n);
        for (int i = 0; i < n; i++) same[20 + a + i] = from[20 + b + i];
        check(to, r, to + 20 + a);
        // (over itself, before and after)
        fresh();
        r = move_known(to + 20 + a * 3, to + 20 + b * 3, n);
        unsigned char held[200];
        for (int i = 0; i < 200; i++) held[i] = same[i];
        for (int i = 0; i < n; i++) same[20 + a * 3 + i] = held[20 + b * 3 + i];
        check(to, r, to + 20 + a * 3);
        if (b) continue;
        fresh();
        r = clear_known(to + 20 + a, n);
        for (int i = 0; i < n; i++) same[20 + a + i] = 0;
        check(to, r, to + 20 + a);
        fresh();
        r = fill_known(to + 20 + a, n);
        for (int i = 0; i < n; i++) same[20 + a + i] = 0xa5;
        check(to, r, to + 20 + a);
    }
    // (which comes first, and whether they're the same: where they differ, by how much, after that the other way round)
    int compared = 0, off = 0;
    for (int n = 0; n <= 70; n++) for (int at = -1; at < n; at++) for (int by = 0; by < 4; by++) for (int a = 0; a < 8; a += 3) {
        fresh();
        size_t many = (size_t)(n + shaky);
        unsigned char *x = to + 3 + a, *y = same + 5 + (a * 5 & 7);
        for (int i = 0; i < n; i++) x[i] = y[i] = (unsigned char)(i * 37 + by * 90);
        x[n] = 1, y[n] = 2;
        int wanted = 0;
        if (at >= 0) {
            x[at] = (unsigned char)(y[at] + (by & 1 ? 1 : 128));
            wanted = x[at] < y[at] ? -1 : 1;
            if (at + 1 < n) { x[n - 1] = (unsigned char)(wanted < 0 ? 255 : 0); y[n - 1] = (unsigned char)(wanted < 0 ? 0 : 255); }
        }
        int got = memcmp(x, y, many), back = memcmp(y, x, many);
        compared += 3;
        off += ((got > 0) - (got < 0)) != wanted;
        off += ((back > 0) - (back < 0)) != -wanted;
        off += (memcmp(x, y, many) == 0) != (wanted == 0);
    }
    fresh();
    memcpy(same, from, 200);
    same[9] ^= 128;
    int first = memcmp(from, same, 0) + (memcmp(from, same, 9) ? 2 : 0) + (memcmp(from, same, 10) > 0 ? 4 : 8) + (memcmp(from + 8, same + 8, 2) > 0 ? 16 : 32);
    first += (memcmp(from, same, 32) > 0 ? 64 : 128) + (memcmp(from, same, 33) > 0 ? 256 : 512) + (memcmp(from, same, 200) > 0 ? 1024 : 2048) + (memcmp(from + 10, same + 10, sizeof from - 10) ? 4096 : 0);
    printf("%d compared, %d wrong, %d %d\n", compared, off, first, from[9] > same[9]);
    char line[64];
    size_t size = 0;
    for (int i = 0; i < 3; i++) { copy(line + size, "line ", 5); size += 5; copy(line + size, ": ", 2); size += 2; line[size++] = (char)('0' + i); }
    printf("%d copies, %d wrong, %.*s\n", done, wrong, (int)size, line);
    return 0;
}
