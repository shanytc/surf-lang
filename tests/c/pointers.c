// Pointers, arrays, texts, and functions by their address.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int twice(int n) { return n * 2; }
static int square(int n) { return n * n; }
static double half(double x) { return x / 2; }
static float third(float x) { return x / 3; }
static long long wide(long long a, int b) { return a * b; }
typedef int (*Op)(int);
static Op ops[] = {twice, &square, abs};
struct Button { const char *name; int (*press)(struct Button *, int); int presses; };
static int pressed(struct Button *b, int n) { return b->presses += n; }
static Op pick(int n) { return ops[n]; }
static int apply(int (*f)(int), int n) { return (*f)(n) + f(1); }
static int by_value(const void *a, const void *b) { int x = *(const int *)a, y = *(const int *)b; return (x > y) - (x < y); }
static int by_text(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }
static const char *const words[] = {"pear", "apple", "fig", "banana"};
static int grid[3][4] = {{1, 2}, {3, 4, 5}, {[3] = 6}};
static char *where = "global text" + 7;
static int *into = &grid[1][2];
static char text[] = "array";
static char fixed[8] = "ab";
static int counter(void) { static int n = 10; static int calls; calls++; return n++ * 100 + calls; }
static int total(int rows, int m[][4]) { int t = 0; for (int i = 0; i < rows; i++) for (int j = 0; j < 4; j++) t += m[i][j]; return t; }

int main(void) {
    int a[5] = {5, 3, 9, 1, 7}, *p = a, *end = a + 5;
    int first = *p++;
    printf("%d %d %d %td\n", first, *p, *(p + 1), end - p);
    printf("%d ", ++*p); printf("%d ", (*p)++); printf("%d ", *p--); printf("%d\n", *p);
    printf("%d %d\n", 2[a], (a + 1)[1]);
    qsort(a, 5, sizeof *a, by_value);
    for (p = a; p < end; p++) printf("%d ", *p);
    puts("");
    const char *sorted[4];
    memcpy(sorted, words, sizeof words);
    qsort(sorted, 4, sizeof *sorted, by_text);
    for (int i = 0; i < 4; i++) printf("%s ", sorted[i]);
    puts("");
    for (int i = 0; i < 3; i++) printf("%d ", ops[i](-7));
    printf("%d %d\n", apply(square, 5), pick(1)(6));
    double (*h)(double) = half;
    float (*t)(float) = third;
    long long (*w)(long long, int) = wide;
    printf("%g %g %lld\n", h(5), t(1.5f), w(3000000000LL, -3));
    struct Button b = {"ok", pressed}, *q = &b;
    q->press(q, 2);
    int presses = q->press(&b, 3);
    printf("%s %d %d\n", b.name, presses, b.presses);
    printf("%s %d %zu %zu\n", where, *into, sizeof text, sizeof fixed);
    text[0] = 'A';
    printf("%s %s %d\n", text, fixed, fixed[7]);
    printf("%d %d %d\n", counter(), 0, 0);
    printf("%d\n", counter());
    printf("%d %d\n", total(3, grid), (int)(sizeof grid / sizeof grid[0]));
    int (*row)[4] = grid + 1;
    printf("%d %d\n", (*row)[2], row[1][3]);
    char *copy = malloc(20), *d = copy;
    const char *s = "copied by hand";
    while ((*d++ = *s++)) {}
    printf("%s %td\n", copy, d - copy);
    char **list = malloc(3 * sizeof *list);
    for (int i = 0; i < 3; i++) {
        list[i] = malloc(8);
        sprintf(list[i], "#%d", i);
    }
    printf("%s%s%s %c\n", list[0], list[1], list[2], list[2][1]);
    for (int i = 0; i < 3; i++) free(list[i]);
    free(list);
    free(copy);
    void *any = &a[2];
    printf("%d %d\n", *(int *)any, *((int *)((char *)any + 4)));
    int matrix[2][2][2] = {1, 2, 3, 4, 5, 6, 7, 8};
    printf("%d %d %zu\n", matrix[1][0][1], *matrix[1][1], sizeof matrix[0]);
    printf("%s|%s|%d\n", "joined " "text", "tab\tq\"\\", "abc"[1]);
    printf("%d %d\n", p == end, !p);
    int n = 0;
    int *np = &n;
    *np += 5, ++n;
    printf("%d\n", n);
    return 0;
}
