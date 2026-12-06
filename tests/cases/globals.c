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
#define RS(x) repr((x), 1)

static const char *truth(int value) { return value ? "true" : "false"; }

typedef struct { int x, y; } Point;
static int square(int n);

int calls = 0;
int TOTAL = 100;
enum { LIMIT = 4 };
const char *GREETING = "hello";
double ratio = 2.5;
const char *label = "globals";
float third;
Point origin = {7, 8};
int squares, doubled;
int table[LIMIT] = {1, 2, 3};
int flags[3] = {0, 1, 0};
int later = 10;

static int square(int n) {
    calls += 1;
    return n * n;
}

static void bump(int by) {
    TOTAL -= by;
    origin.x += 1;
    table[calls % LIMIT] += by;
    later += 1;
}

static int depth(int n) {
    calls += 1;
    return n == 0 ? 0 : 1 + depth(n - 1);
}

static void show_ints(const int *a, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%d", i ? ", " : "", a[i]);
    printf("]");
}

int main(void) {
    third = 1.0 / 3;
    squares = square(LIMIT) + square(2);
    doubled = squares * 2;
    printf("%d %d %d %d\n", calls, squares, doubled, LIMIT);
    for (int i = 0; i < LIMIT; i++) bump(i);
    printf("%d %d Point { x: %d, y: %d } ", calls, TOTAL, origin.x, origin.y);
    show_ints(table, LIMIT);
    printf("\n%s %s %s %s\n", R(ratio * 2), label, GREETING, RS(third));
    int d = depth(5);
    printf("%d %d %d ", d, calls, later);
    printf("[%s, %s, %s]", truth(flags[0]), truth(flags[1]), truth(flags[2]));
    printf("\n%d %d %d\n", -1, squares, 77);
    int *total = &TOTAL;
    *total = 1;
    printf("%d\n", TOTAL);
    return 0;
}
