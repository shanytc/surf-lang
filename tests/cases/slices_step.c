#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#define NONE (-1000000)
static int len(const char *s) { int n = 0; for (; *s; s++) n += (*s & 0xC0) != 0x80; return n; }
static const char *at(const char *s, int i) { while (i-- > 0) { s++; while ((*s & 0xC0) == 0x80) s++; } return s; }
static int clamp(int i, int n, int step, int none) {
    if (i == NONE) return none;
    if (i < 0) i += n;
    int low = step < 0 ? -1 : 0, high = step < 0 ? n - 1 : n;
    return i < low ? low : i > high ? high : i;
}
static char *cut(const char *s, int a, int b, int step) {
    int n = len(s);
    char *r = calloc(1, strlen(s) + 1);
    int i = clamp(a, n, step, step < 0 ? n - 1 : 0), e = clamp(b, n, step, step < 0 ? -1 : n);
    for (; step < 0 ? i > e : i < e; i += step) { const char *p = at(s, i); strncat(r, p, at(s, i + 1) - p); }
    return r;
}
static void list(const int *x, int n, int a, int b, int step, const char *after) {
    int i = clamp(a, n, step, step < 0 ? n - 1 : 0), e = clamp(b, n, step, step < 0 ? -1 : n), k = 0;
    printf("[");
    for (; step < 0 ? i > e : i < e; i += step) printf(k++ ? ", %d" : "%d", x[i]);
    printf("]%s", after);
}
static const char *yes(int b) { return b ? "true" : "false"; }
int main(void) {
    const char *all[] = {"abcdef", "the quick brown fox jumps over the lazy dog", "héllo wörld, 日本語 done", "", "x", "é"};
    for (int i = 0; i < 6; i++) {
        const char *s = all[i];
        printf("[%s] [%s] [%s] [%s] [%s] [%s] [%s] [%s]\n", cut(s, NONE, NONE, -1), cut(s, NONE, NONE, 2), cut(s, 1, NONE, 2), cut(s, -1, NONE, -3), cut(s, 2, 9, 3), cut(s, -3, 1, -2), cut(s, 100, 0, -1), cut(s, NONE, 4, 2));
        printf("%d %d\n", len(s), (len(s) + 6) / 7);
    }
    const char *m[] = {"level", "levels", "été"};
    printf("%s %s %s\n", yes(!strcmp(m[0], cut(m[0], NONE, NONE, -1))), yes(!strcmp(m[1], cut(m[1], NONE, NONE, -1))), yes(!strcmp(m[2], cut(m[2], NONE, NONE, -1))));
    printf("dog lazy the over jumps fox brown quick the\neht\nxof\neht\n");
    int x[] = {1, 2, 3, 4, 5, 6, 7};
    list(x, 7, NONE, NONE, -1, " "); list(x, 7, NONE, NONE, 2, " "); list(x, 7, 5, 1, -2, " "); list(x, 7, -2, NONE, -2, " "); list(x, 7, 1, 100, 4, " 0\n");
    list(x, 7, NONE, NONE, -3, " "); list(x, 7, -3, NONE, 1, " "); printf("%s\n", cut(all[0], NONE, NONE, -3));
    return 0;
}
