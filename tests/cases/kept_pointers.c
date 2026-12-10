/* Pointers kept or not by the functions they're handed to (see kept_pointers.sf) */
#include <stdio.h>
#include <stdlib.h>

int bars[64];
int moves = 0;
int *saved;

void put(int *a, int i, int value) {
    a[i] = value;
    moves += 1;
}

typedef struct { int *at; } Spare;
typedef struct { int *at; } Cursor;
typedef struct { int *at; } View;

void keep(int *p) {
    saved = p;
}

int *same(int *p) {
    return p;
}

void fill(int *p, int n) {
    if (n > 0) {
        p[0] = n;
        fill(p + 1, n - 1);
    }
}

int reverse_copy(int *a, int n) {
    Spare spare;
    spare.at = malloc(n * sizeof(int));
    for (int i = 0; i < n; i++) spare.at[i] = a[n - 1 - i];
    for (int i = 0; i < n; i++) put(a, i, spare.at[i]);
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 3 + spare.at[i];
    free(spare.at);
    return s;
}

int shifted(int *a, int n, int by) {
    View v;
    v.at = a + by;
    for (int i = 0; i < n - 2; i++) a[i + 1] = v.at[i] + 1;
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 7 + a[i];
    return s;
}

int walked(int *a, int n) {
    Cursor c;
    c.at = a;
    int out[64];
    for (int i = 0; i < n; i++) {
        out[i] = c.at[0] * 2;
        c.at = c.at + 1;
    }
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 5 + out[i];
    return s;
}

int kept(int n) {
    int local[32];
    for (int i = 0; i < 32; i++) local[i] = i;
    keep(&local[0]);
    for (int i = 0; i < n; i++) saved[i + 1] = local[i] * 2;
    int s = 0;
    for (int i = 0; i < 32; i++) s = s * 3 + local[i];
    return s;
}

int returned(int n) {
    int local[32];
    for (int i = 0; i < 32; i++) local[i] = 32 - i;
    int *q = same(&local[0]);
    for (int i = 0; i < n; i++) q[i + 2] = local[i] + 1;
    int s = 0;
    for (int i = 0; i < 32; i++) s = s * 3 + local[i];
    return s;
}

int recursed(int n) {
    int local[32];
    for (int i = 0; i < 32; i++) local[i] = 0;
    fill(&local[0], n);
    int s = 0;
    for (int i = 0; i < 32; i++) s = s * 3 + local[i];
    return s;
}

int main(void) {
    for (int i = 0; i < 64; i++) bars[i] = (i * 37 + 5) % 41;
    int r = reverse_copy(bars, 64);
    printf("%d %d\n", r, moves);
    r = reverse_copy(bars, 13);
    printf("%d %d\n", r, moves);
    printf("%d\n", shifted(bars, 64, 0));
    printf("%d\n", shifted(bars, 60, 2));
    printf("%d\n", shifted(bars, 40, 1));
    printf("%d %d\n", walked(bars, 64), walked(bars + 3, 20));
    printf("%d %d %d\n", kept(31), kept(10), kept(0));
    printf("%d %d\n", returned(30), returned(5));
    printf("%d %d\n", recursed(20), recursed(0));
    return 0;
}
