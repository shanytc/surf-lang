/* What a loop's test and the loops before it say of variables, used to make loops shorter (see
 * loop_facts.sf) */
#include <stdio.h>

unsigned seed = 12345;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

/* a column: how far down its first full square is, and the empty squares under it */
static int scan(const unsigned char *w, int col) {
    int top = 0;
    while (top < 20 && w[top * 10 + col] == 0) top++;
    int holes = 0;
    for (int row = top + 1; row < 20; row++)
        if (w[row * 10 + col] == 0) holes++;
    return top * 100 + holes;
}

/* rows all full, with a flag cleared at each empty square */
static int full_rows(const unsigned char *w) {
    int complete = 0, some = 0;
    for (int row = 0; row < 20; row++) {
        int full = 1, empty = 1;
        for (int col = 0; col < 10; col++) {
            if (w[row * 10 + col] == 0) full = 0;
            if (w[row * 10 + col] != 0) empty = 0;
        }
        complete += full;
        some += empty * 2 + full;
    }
    return complete * 1000 + some;
}

/* down to a limit, and a counter read after its loop */
static int down(const int *a, int n, int k) {
    int s = 0;
    for (int i = n - 1; i > 2; i--) s += a[i * 3 + k];
    int i;
    for (i = 0; i < 7; i++) s += a[i * 4 + 1];
    return s * 10 + i;
}

/* a counter that starts at, past or below its limit */
static int from(const int *a, int start) {
    int s = 0;
    for (int i = start; i < 9; i++) s += a[i * 5 + 15];
    return s;
}

static int bit(int shape, int r, int c) {
    return (shape >> (15 - r * 4 - c)) & 1;
}

/* a small function called in loops written out */
static int stamp(unsigned char *w, int shape, int y, int x) {
    int n = 0;
    for (int r = 0; r < 4; r++)
        for (int c = 0; c < 4; c++)
            if (bit(shape, r, c) && y + r >= 0) {
                w[(y + r) * 10 + x + c] = 1;
                n++;
            }
    return n;
}

static void copy_bytes(unsigned char *to, const unsigned char *from, int n) {
    for (int i = 0; i < n; i++) to[i] = from[i];
}

static int sum_bytes(const unsigned char *b, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 31 + b[i];
    return s;
}

/* arrays of the function's own, filled all through, partly, or from their own elements */
static int own(const unsigned char *src) {
    unsigned char b15[15], b16[16], b17[17], b33[33], b37[37];
    for (int i = 0; i < 15; i++) b15[i] = src[i];
    for (int i = 0; i < 16; i++) b16[i] = src[i + 1];
    for (int i = 0; i < 17; i++) b17[i] = src[i + 2];
    for (int i = 0; i < 33; i++) b33[i] = src[i];
    for (int i = 0; i < 37; i++) b37[i] = src[i] + 1;
    int s = sum_bytes(b15, 15) + sum_bytes(b16, 16) + sum_bytes(b17, 17) + sum_bytes(b33, 33) + sum_bytes(b37, 37);
    int part[20] = {0}; /* Surf clears an array it declares */
    for (int i = 0; i < 10; i++) part[i] = i * 3;
    int late[8] = {0};
    for (int i = 1; i < 8; i++) late[i] = 7;
    int chain[16];
    for (int i = 0; i < 16; i++) chain[i] = i > 0 ? chain[i - 1] + 2 : 5;
    int ints[10];
    for (int i = 0; i < 10; i++) ints[i] = src[i] * 2;
    for (int i = 0; i < 20; i++) s = s * 7 + part[i];
    for (int i = 0; i < 8; i++) s = s * 7 + late[i];
    for (int i = 0; i < 16; i++) s = s * 7 + chain[i];
    for (int i = 0; i < 10; i++) s = s * 7 + ints[i];
    /* changed where it is: each element once */
    for (int i = 0; i < 37; i++) b37[i] = b37[i] + 1;
    for (int i = 0; i < 37; i++) b37[i] = b37[i] * 3;
    return s + sum_bytes(b37, 37);
}

int main(void) {
    unsigned char w[200];
    for (int i = 0; i < 200; i++) w[i] = next(3) == 0 ? 1 : 0;
    for (int col = 0; col < 10; col++) w[col * 13 % 200] = 0;
    for (int row = 0; row < 20; row++) w[row * 10 + 4] = 0;
    for (int row = 5; row < 20; row++) w[row * 10 + 7] = 1;
    for (int col = 0; col < 10; col++) w[190 + col] = 1;
    for (int col = 0; col < 10; col++) printf("%d ", scan(w, col));
    printf("\n%d\n", full_rows(w));
    int a[64];
    for (int i = 0; i < 64; i++) a[i] = next(100) - 50;
    printf("%d %d %d\n", down(a, 20, 1), down(a, 3, 2), down(a, 0, 0));
    printf("%d %d %d %d\n", from(a, 0), from(a, 9), from(a, 12), from(a, -3));
    unsigned char well[200];
    for (int i = 0; i < 200; i++) well[i] = 0;
    int stamped = stamp(well, 0x4E00, 3, 2) + stamp(well, 0x6600, -1, 5) + stamp(well, 0xF000, 18, 0);
    printf("%d %d\n", stamped, sum_bytes(well, 200));
    unsigned char src[64];
    for (int i = 0; i < 64; i++) src[i] = next(256);
    printf("%d\n", own(src));
    /* copies where the arrays overlap, done an element at a time in order */
    unsigned char m[80];
    for (int i = 0; i < 80; i++) m[i] = i;
    copy_bytes(m + 1, m, 40);
    copy_bytes(m + 41, m + 44, 35);
    printf("%d\n", sum_bytes(m, 80));
    return 0;
}
