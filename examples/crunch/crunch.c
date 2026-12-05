/* Crunch: number work in C, the same program as crunch.sf, to compare the two compilers' speed
 * as well as their size. A Mandelbrot set drawn in text (with whole numbers standing for
 * fractions), the primes below two million (a sieve), the ways to place ten queens on a board
 * where none attacks another (backtracking), the longest Collatz chain below 100,000 (the most
 * whose chains stay within an int), and a product of two matrices.
 *
 *   run it:            gcc -o crunch crunch.c && ./crunch
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what crunch.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdio.h>
#include <stdlib.h>

#ifdef DEMO
#define PRIMES_BELOW 100000
#define QUEENS 8
#define COLLATZ_BELOW 30000
#define MATRIX 24
#else
#define PRIMES_BELOW 2000000
#define QUEENS 10
#define COLLATZ_BELOW 100000
#define MATRIX 120
#endif
#define COLUMNS 64
#define ROWS 24
#define ITERATIONS 200
#define ONE 4096
#ifndef ROUNDS
#define ROUNDS 1
#endif

/* ---------------------------------------------------------------- the Mandelbrot set */
/* a number x stands for x / ONE */
static int mandelbrot(int show) {
    char line[COLUMNS + 1];
    const char *shades = " .:-=+*#%@";
    int total = 0;
    for (int row = 0; row < ROWS; row++) {
        int ci = (row * 2 * ONE * 12 / 10) / ROWS - ONE * 12 / 10;
        for (int col = 0; col < COLUMNS; col++) {
            int cr = (col * 3 * ONE) / COLUMNS - 2 * ONE - ONE / 4;
            int zr = 0, zi = 0, n = 0;
            while (n < ITERATIONS) {
                int rr = zr * zr / ONE, ii = zi * zi / ONE;
                if (rr + ii > 4 * ONE) break;
                zi = 2 * zr * zi / ONE + ci;
                zr = rr - ii + cr;
                n++;
            }
            total += n;
            line[col] = shades[n == ITERATIONS ? 9 : n % 9];
        }
        line[COLUMNS] = 0;
        if (show) printf("%s\n", line);
    }
    return total;
}

/* ---------------------------------------------------------------- primes */
static int primes(char *composite, int show) {
    for (int i = 0; i < PRIMES_BELOW; i++) composite[i] = 0;
    int count = 0, last = 0;
    for (int i = 2; i < PRIMES_BELOW; i++) {
        if (composite[i]) continue;
        count++;
        last = i;
        for (int j = i + i; j < PRIMES_BELOW; j += i) composite[j] = 1;
    }
    if (show) printf("%d primes below %d, the last %d\n", count, PRIMES_BELOW, last);
    return count;
}

/* ---------------------------------------------------------------- queens */
/* the ways to finish the board from row `row`; a column, or a diagonal either way, that a queen
 * holds already is a bit in `columns`, `left` or `right` */
static int place(int row, int columns, int left, int right) {
    if (row == QUEENS) return 1;
    int ways = 0;
    int spots = ~(columns | left | right) & ((1 << QUEENS) - 1);
    while (spots != 0) {
        int bit = spots & -spots;
        spots -= bit;
        ways += place(row + 1, columns | bit, (left | bit) << 1, (right | bit) >> 1);
    }
    return ways;
}
static int queens(int show) {
    int ways = place(0, 0, 0, 0);
    if (show) printf("%d ways to place %d queens\n", ways, QUEENS);
    return ways;
}

/* ---------------------------------------------------------------- Collatz */
static int collatz(int show) {
    int best = 1, longest = 1;
    for (int start = 1; start < COLLATZ_BELOW; start++) {
        int n = start, steps = 1;
        while (n != 1) {
            if (n % 2 == 0) n = n / 2;
            else n = 3 * n + 1;
            steps++;
        }
        if (steps > longest) {
            longest = steps;
            best = start;
        }
    }
    if (show) printf("below %d, %d takes the most steps to reach 1: %d\n", COLLATZ_BELOW, best, longest);
    return best;
}

/* ---------------------------------------------------------------- matrices */
static int matrices(int *a, int *b, int *c, int show) {
    for (int i = 0; i < MATRIX; i++)
        for (int j = 0; j < MATRIX; j++) {
            a[i * MATRIX + j] = (i * 7 + j * 3) % 19 - 9;
            b[i * MATRIX + j] = (i * 5 + j * 11) % 23 - 11;
        }
    for (int i = 0; i < MATRIX; i++)
        for (int j = 0; j < MATRIX; j++) {
            int sum = 0;
            for (int k = 0; k < MATRIX; k++) sum += a[i * MATRIX + k] * b[k * MATRIX + j];
            c[i * MATRIX + j] = sum;
        }
    int trace = 0, checksum = 0;
    for (int i = 0; i < MATRIX; i++) trace += c[i * MATRIX + i];
    for (int i = 0; i < MATRIX * MATRIX; i++) checksum = (checksum * 31 + c[i]) % 1000003;
    if (show) printf("a %d x %d product: trace %d, checksum %d\n", MATRIX, MATRIX, trace, checksum);
    return checksum;
}

/* ---------------------------------------------------------------- all of it */
int main(void) {
    char *composite = malloc(PRIMES_BELOW);
    int *a = malloc(MATRIX * MATRIX * sizeof(int));
    int *b = malloc(MATRIX * MATRIX * sizeof(int));
    int *c = malloc(MATRIX * MATRIX * sizeof(int));
    int checksum = 0;
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        checksum = (checksum * 7 + mandelbrot(show)) % 1000003;
        checksum = (checksum * 7 + primes(composite, show)) % 1000003;
        checksum = (checksum * 7 + queens(show)) % 1000003;
        checksum = (checksum * 7 + collatz(show)) % 1000003;
        checksum = (checksum * 7 + matrices(a, b, c, show)) % 1000003;
    }
    printf("Checksum %d\n", checksum);
    free(c);
    free(b);
    free(a);
    free(composite);
    return 0;
}
