#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* A float as Python shows it (Surf's `{}`): the shortest digits that read back as the same
   number (the same float if `single`), plain for exponents -4 to 15, else 1.5e+16; whole numbers
   end in `.0`. */
static const char *repr(double x, int single) {
    static char outs[16][64];
    static int next;
    char *out = outs[next++ % 16];
    char work[64];
    if (x != x) return "nan";
    if (x - x != 0) return x < 0 ? "-inf" : "inf";
    int p = 0;
    for (; p < 16; p++) {
        snprintf(work, sizeof work, "%.*e", p, x);
        double back = strtod(work, 0);
        if (single ? (float)back == (float)x : back == x) break;
    }
    snprintf(work, sizeof work, "%.*e", p, x);
    int start = work[0] == '-' ? 1 : 0, digits = 0, at = start;
    while (work[at] != 'e' && work[at] != 'E') {
        if (work[at] != '.') work[start + digits++] = work[at];
        at++;
    }
    int power = atoi(work + at + 1), o = 0;
    if (start) out[o++] = '-';
    if (-4 <= power && power < 16) {
        if (power < 0) {
            out[o++] = '0';
            out[o++] = '.';
            for (int z = 0; z < -power - 1; z++) out[o++] = '0';
            for (int d = 0; d < digits; d++) out[o++] = work[start + d];
        } else {
            for (int d = 0; d < power + 1; d++) out[o++] = d < digits ? work[start + d] : '0';
            out[o++] = '.';
            if (digits > power + 1) {
                for (int d = power + 1; d < digits; d++) out[o++] = work[start + d];
            } else {
                out[o++] = '0';
            }
        }
        out[o] = 0;
        return out;
    }
    out[o++] = work[start];
    if (digits > 1) {
        out[o++] = '.';
        for (int d = 1; d < digits; d++) out[o++] = work[start + d];
    }
    out[o++] = 'e';
    if (power < 0) {
        out[o] = '-';
        power = -power;
    } else {
        out[o] = '+';
    }
    o++;
    sprintf(out + o, "%02d", power);
    return out;
}
#define R(x) repr((x), 0)

static const char *truth(int value) { return value ? "true" : "false"; }

typedef struct { int x, y; } Point;
typedef struct { int cells[4]; const char *name; } Grid;
typedef struct { int marks[3]; double weights[2]; } Board;

int totals[3];

static void ints(const int *a, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%d", i ? ", " : "", a[i]);
    printf("]");
}

static void floats(const double *a, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%s", i ? ", " : "", R(a[i]));
    printf("]");
}

static int sum(const int *a) {
    int total = 0;
    for (int i = 0; i < 5; i++) total += a[i];
    return total;
}

static void reversed(const int *a, int *out) {
    for (int i = 0; i < 5; i++) out[4 - i] = a[i];
}

static void fill(int a[], int n, int value) {
    for (int i = 0; i < n; i++) a[i] = value + i;
}

static int same(const int *a, const int *b, int n) {
    for (int i = 0; i < n; i++) if (a[i] != b[i]) return 0;
    return 1;
}

int main(void) {
    int c[5] = {1, 2, 3};
    int r[5] = {10, 20, 30, 40, 50};
    double g[3] = {0};
    int zeros[4] = {0};
    double mixed[3] = {1.5, 2, 3};
    int counted[] = {7, 8, 9};
    int go[4] = {5, 6};
    int nested[2][2] = {{1, 2}, {3, 4}};
    ints(c, 5); ints(r, 5); floats(g, 3); printf("\n");
    ints(zeros, 4); floats(mixed, 3); ints(counted, 3); ints(go, 4);
    printf("["); ints(nested[0], 2); printf(", "); ints(nested[1], 2); printf("][7, 7, 7]\n");
    printf("%d%d%d%d%d\n", 5, 5, 3, 12, 4);

    printf("%d%d\n", sum(r), r[0]);
    int copy[5];
    for (int i = 0; i < 5; i++) copy[i] = r[i];
    copy[0] = -1;
    r[2] = r[1] + c[2];
    int c2[5] = {1, 2, 3, 0, 0};
    ints(r, 5); ints(copy, 5); printf("%s%s%s\n", truth(same(r, copy, 5)), truth(!same(r, copy, 5)), truth(same(c, c2, 5)));
    int rev[5], rev2[5];
    reversed(r, rev);
    reversed(rev, rev2);
    ints(rev, 5); printf("%s\n", truth(same(rev2, r, 5)));
    printf("%s%s\n", truth(0), truth(1));

    int k = 1;
    r[k + 2] = r[k] * 2;
    r[k] += 5;
    r[k]++;
    ints(r, 5); printf("\n");
    fill(c, 3, 100);
    ints(c, 5); printf("%d%d\n", r[0], r[3]);
    int *p = r;
    printf("%d%d%d%d\n", p[1], *(p + 2), *r, *(r + 4));

    int m[2][3] = {{0}};
    m[1][2] = 5;
    int grid[2][3] = {{1, 2, 3}, {4, 5, 6}};
    for (int i = 0; i < 2; i++) {
        int total = 0;
        for (int j = 0; j < 3; j++) total += grid[i][j];
        ints(grid[i], 3); printf(" %d\n", total);
    }
    printf("["); ints(m[0], 3); printf(", "); ints(m[1], 3); printf("]");
    printf("%d%s\n", grid[1][0] + grid[0][2], truth(m[0][0] == 0 && m[1][2] == 5));

    for (int i = 0; i < 3; i++) printf("%d: %.2f\n", i, mixed[i]);
    for (int i = 0; i < 4; i++) {
        if (go[i] == 0) continue;
        printf("%d\n", go[i]);
    }

    Point pts[2] = {{1, 2}, {3, 4}};
    pts[1].x = 30;
    Grid grid2 = {{1, 2, 3, 4}, "g"};
    grid2.cells[3] = 40;
    Board board = {{1, 0, 1}, {0.5, 1.5}};
    printf("[Point { x: %d, y: %d }, Point { x: %d, y: %d }]", pts[0].x, pts[0].y, pts[1].x, pts[1].y);
    printf("Grid { cells: "); ints(grid2.cells, 4); printf(", name: \"%s\" }\n", grid2.name);
    printf("Board { marks: "); ints(board.marks, 3); printf(", weights: "); floats(board.weights, 2);
    printf(" }%s\n", R((mixed[0] + mixed[1] + mixed[2]) / 3));
    for (int i = 0; i < 3; i++) totals[i] = i * i;
    ints(totals, 3); printf("3\n");

    printf("[\"ann\", \"bob\"] [\"ann\", \"bob\"] ['a', 'b']\n");
    printf("[%.1f, %.1f, %.1f] [%6.2f, %6.2f]|\n", mixed[0], mixed[1], mixed[2], 1.25, 2.5);
    return 0;
}
