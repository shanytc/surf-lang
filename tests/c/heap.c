#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <malloc.h>

#include <stdint.h>
static unsigned seed = 7;
static unsigned next(void) { seed = seed * 1103515245u + 12345u; return seed >> 8; }
#define N 3000
static unsigned char *held[N]; static size_t size[N];
static void fill(int i) { for (size_t k = 0; k < size[i]; k++) held[i][k] = (unsigned char)(i * 7 + k); }
static void check(int i, size_t n) { for (size_t k = 0; k < n; k++) if (held[i][k] != (unsigned char)(i * 7 + k)) { printf("wrong in %d at %d\n", i, (int)k); exit(1); } }
int main(void) {
    for (size_t n = 0; n < 40000; n += n < 1100 ? 1 : 37) {
        char *p = malloc(n), *q = malloc(n);
        if (!p || !q || p == q || ((uintptr_t)p | (uintptr_t)q) % 16 || _msize(p) < n) { printf("bad %d\n", (int)n); return 1; }
        memset(p, 1, n); memset(q, 2, n);
        for (size_t k = 0; k < n; k++) if (p[k] != 1) { printf("overlap %d\n", (int)n); return 1; }
        free(p); free(q);
        char *z = calloc(n, 1); for (size_t k = 0; k < n; k++) if (z[k]) { printf("not 0 %d\n", (int)n); return 1; }
        free(z);
    }
    for (int round = 0; round < 400000; round++) {
        int i = next() % N; size_t n = next() % 8 ? next() % 300 : next() % 70000;
        switch (next() % 4) {
        case 0: if (held[i]) { check(i, size[i]); free(held[i]); held[i] = NULL; } break;
        case 1: case 2: if (!held[i]) { held[i] = malloc(n); size[i] = n; fill(i); } break;
        default: if (held[i] && n) { size_t was = size[i]; held[i] = realloc(held[i], n); check(i, was < n ? was : n); size[i] = n; fill(i); } break;
        }
    }
    for (int i = 0; i < N; i++) if (held[i]) { check(i, size[i]); free(held[i]); }
    char *d = _strdup("from Windows"); d = realloc(d, 100); strcat(d, ", bigger"); puts(d); free(d); free(NULL);
    void *(*get)(size_t) = malloc; void (*give)(void *) = free; char *g = get(20); strcpy(g, "by address"); puts(g); give(g);
    printf("%d %d\n", realloc(NULL, 5) != NULL, calloc((size_t)1 << 40, (size_t)1 << 40) == NULL);
    int *r = calloc(4, sizeof(int)); r[3] = 5; r = _recalloc(r, 900, 4); printf("%d %d %d\n", r[3], r[4], r[899]); free(r);
    puts("right");
}
