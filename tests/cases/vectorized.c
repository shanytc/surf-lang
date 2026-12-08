#include <stdio.h>

/* What vectorized.sf must print: the same loops, one element at a time. */
typedef unsigned char u8;

static int max(int a, int b) { return a > b ? a : b; }
static int min(int a, int b) { return a < b ? a : b; }
typedef struct {
    u8 cells[200];
    int count;
} Board;

int squares[300];
u8 text[300];

static int mix(int h, int x) {
    return h * 31 + x;
}

static int hash(const int *a, int n) {
    int h = 7;
    for (int i = 0; i < n; i++) h = mix(h, a[i]);
    return h;
}

static int hash_bytes(const u8 *a, int n) {
    int h = 7;
    for (int i = 0; i < n; i++) h = mix(h, a[i]);
    return h;
}

/* every operation there is, on two arrays and what stays the same */
static void ops(int *out, const int *a, const int *b, int n, int k) {
    for (int i = 0; i < n; i++) out[i] = a[i] + b[i];
    printf("add %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = a[i] - b[i] * 3;
    printf("sub mul %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = (a[i] & b[i]) | (a[i] ^ k);
    printf("bits %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = (a[i] << 5) + (b[i] >> 3) - (a[i] >> 31);
    printf("shifts %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = ~a[i] + -b[i];
    printf("not neg %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = i * i - i * k + 7;
    printf("counter %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = a[i] * a[i] * b[i];
    printf("products %d\n", hash(out, n));
    for (int i = 0; i < n; i++) out[i] = max(a[i], b[i]) - min(a[i], k);
    printf("max min %d\n", hash(out, n));
    for (int i = 0; i <= n - 2; i++) out[i] = a[i + 1] + b[i];
    printf("at most %d\n", hash(out, n - 1));
}

/* what's folded into one variable */
static void folds(const int *a, int n, int k) {
    int sum = 5;
    for (int i = 0; i < n; i++) sum += a[i];
    int less = 1000;
    for (int i = 0; i < n; i++) less = less - a[i] * 2;
    int high = -2000000000;
    for (int i = 0; i < n; i++) high = max(high, a[i]);
    int low = 2000000000;
    for (int i = 0; i < n; i++) low = min(a[i] + k, low);
    int top = 0;
    for (int i = 0; i < n; i++) if (a[i] > top) top = a[i];
    int bottom = 0;
    for (int i = 0; i < n; i++) if (bottom > a[i]) bottom = a[i];
    int under = 100;
    for (int i = 0; i < n; i++) if (a[i] <= under) under = a[i];
    printf("sums %d %d, max %d %d, min %d %d %d\n", sum, less, high, top, low, bottom, under);
    int equal = 0, other = 0, below = 0, at_most = 0, above = 0, at_least = 0;
    for (int i = 0; i < n; i++) if (a[i] == k) equal++;
    for (int i = 0; i < n; i++) if (a[i] != k) other += 1;
    for (int i = 0; i < n; i++) if (a[i] < k) below += 3;
    for (int i = 0; i < n; i++) if (a[i] <= k) at_most++;
    for (int i = 0; i < n; i++) if (a[i] > k) above++;
    for (int i = 0; i < n; i++) if (k <= a[i]) at_least += 2;
    printf("counts %d %d %d %d %d %d\n", equal, other, below, at_most, above, at_least);
}

/* bytes */
static void bytes(u8 *out, const u8 *a, int n, int k) {
    for (int i = 0; i < n; i++) out[i] = a[i];
    printf("copy %d\n", hash_bytes(out, n));
    for (int i = 0; i < n; i++) out[i] = a[i] + 200;
    printf("add %d\n", hash_bytes(out, n));
    for (int i = 0; i < n; i++) out[i] = (a[i] ^ k) - (a[i] & 15);
    printf("bits %d\n", hash_bytes(out, n));
    for (int i = 0; i < n; i++) out[i] = ~a[i] | (u8)k;
    printf("not %d\n", hash_bytes(out, n));
    for (int i = 0; i < n; i++) out[i] = 0;
    printf("zero %d\n", hash_bytes(out, n));
}

/* arrays that overlap, by any amount either way: as if one element at a time */
static void overlaps(int shift) {
    int a[300];
    for (int i = 0; i < 300; i++) a[i] = i * 7 + 1;
    int *from = &a[100];
    int *to = &a[100 + shift];
    for (int i = 0; i < 90; i++) to[i] = from[i] + 1;
    u8 b[400];
    for (int i = 0; i < 400; i++) b[i] = (u8)(i * 5);
    u8 *bytes_from = &b[100];
    u8 *bytes_to = &b[100 + shift];
    for (int i = 0; i < 150; i++) bytes_to[i] = bytes_from[i] ^ 1;
    printf("overlap %d: %d %d\n", shift, hash(a, 300), hash_bytes(b, 400));
}

/* the same array at two places: element i from element i + 1, and from far ahead */
static void neighbours(void) {
    int a[200];
    for (int i = 0; i < 200; i++) a[i] = i * 3;
    for (int i = 0; i < 199; i++) a[i] = a[i + 1] - a[i];
    for (int i = 0; i < 150; i++) a[i] = a[i + 20] + 1;
    for (int i = 0; i < 100; i++) a[i + 50] = a[i] * 2;
    printf("neighbours %d\n", hash(a, 200));
}

/* a struct's array through a pointer, a row of a grid, and from a negative start */
static void places(Board *board, int row) {
    for (int i = 0; i < 200; i++) board->cells[i] = (u8)i;
    u8 copy[200];
    for (int i = 0; i < 200; i++) copy[i] = board->cells[i];
    for (int x = 0; x < 20; x++) board->cells[row * 20 + x] = board->cells[(row - 1) * 20 + x];
    int grid[400];
    for (int i = 0; i < 400; i++) grid[i] = i;
    int *middle = &grid[200];
    int total = 0;
    for (int i = -150; i < 150; i++) total += middle[i];
    for (int i = -100; i < 33; i++) middle[i] = middle[i] + i;
    printf("places %d %d %d %d\n", hash_bytes(board->cells, 200), hash_bytes(copy, 200), total, hash(grid, 400));
}

int main(void) {
    int a[300], b[300], out[300];
    for (int i = 0; i < 300; i++) {
        a[i] = (i * 7919) % 1000 - 500;
        b[i] = (i * 104729) % 777 - 300;
    }
    /* every count of elements: none, fewer than a round, some rounds and some left */
    int sizes[12] = {0, 1, 3, 7, 8, 15, 16, 17, 33, 64, 100, 299};
    for (int s = 0; s < 12; s++) {
        int n = sizes[s];
        printf("n = %d\n", n);
        ops(out, a, b, n, 37);
        folds(a, n, a[n / 2]);
        for (int i = 0; i < n; i++) text[i] = (u8)(a[i] + 500);
        u8 copied[300];
        bytes(copied, text, n, 90);
    }
    /* overlapping by up to two of the widest rounds, either way */
    for (int shift = -70; shift <= 70; shift += 1) {
        if (shift % 5 == 0 || (shift > -18 && shift < 18) || shift == 31 || shift == 32 || shift == 33 || shift == -64 || shift == 64 || shift == 65) {
            overlaps(shift);
        }
    }
    neighbours();
    Board board;
    places(&board, 4);
    /* a global array, and one given to the same loop twice */
    for (int i = 0; i < 300; i++) squares[i] = i * i;
    ops(squares, squares, squares, 250, 3);
    folds(squares, 300, 900);
    return 0;
}
